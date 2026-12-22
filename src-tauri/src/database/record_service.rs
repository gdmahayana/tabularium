// SPDX-License-Identifier: AGPL-3.0-only
//! Baris bebas: impor, ubah, hapus, dan pembatalan. Spesifikasi: `docs/spec/baris-bebas.md`.
//!
//! Setiap perubahan baris dicatat utuh (isi lama dan baru) di audit, lalu rekap periodenya dihitung
//! ulang dalam transaksi yang sama, sehingga dasbor tidak pernah menerangkan baris yang berbeda.
//!
//! AREA BERISIKO: menulis ke data pengguna dan audit. Butuh tinjauan manusia.
use crate::database::audit::{buat_batch, catat_audit, EntriAudit};
use crate::database::record_column_service::{
    self as kolom_service, pengenal, perinci, teks_nilai, Isi, Kolom, Pembaca, Penampil, Salah,
};
use crate::database::{dataset_period_service as dps, personal_service, recap_service, ref_list_service};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Banyaknya contoh yang dikirim ke layar; jumlah seluruhnya selalu disebut terpisah.
const BATAS_CONTOH: usize = 200;

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

#[derive(Debug, Clone)]
pub(crate) struct Baris {
    pub id: i64,
    pub key: Option<String>,
    pub unit_id: i64,
    pub isi: Isi,
    /// Data pribadinya sudah dihapus; tinggal bagian yang dihitung rekap.
    pub terhapus: bool,
}

pub(crate) fn baca(conn: &Connection, dataset_id: i64, period: &str) -> Result<Vec<Baris>, String> {
    let mentah: Vec<(i64, Option<String>, i64, String, bool)> = conn
        .prepare(
            "SELECT id, record_key, unit_id, data_json, erased_at IS NOT NULL FROM record
             WHERE dataset_id = ?1 AND period_value = ?2 ORDER BY id",
        )
        .map_err(err)?
        .query_map(params![dataset_id, period], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    mentah
        .into_iter()
        .map(|(id, key, unit_id, isi, terhapus)| {
            let isi = serde_json::from_str(&isi).map_err(|e| format!("Isi baris {id} rusak: {e}"))?;
            Ok(Baris { id, key, unit_id, isi, terhapus })
        })
        .collect()
}

pub fn ada_baris(conn: &Connection, dataset_id: i64, period: &str) -> Result<bool, String> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM record WHERE dataset_id = ?1 AND period_value = ?2)",
        params![dataset_id, period],
        |r| r.get(0),
    )
    .map_err(err)
}

/// Pengenal dan baris rincian diturunkan dari isinya, jadi tidak pernah berbeda.
fn turunan(kolom: &[Kolom], isi: &Isi) -> Result<(Option<String>, i64), String> {
    let key = match pengenal(kolom) {
        Some(k) => Some(isi.get(&k.kunci()).map(teks_nilai).ok_or_else(|| format!("{} wajib diisi karena menjadi pengenal.", k.name))?),
        None => None,
    };
    let unit = match perinci(kolom) {
        Some(k) => isi
            .get(&k.kunci())
            .and_then(Value::as_i64)
            .ok_or_else(|| format!("{} wajib diisi karena menentukan rincian rekap.", k.name))?,
        None => ref_list_service::TUNGGAL,
    };
    Ok((key, unit))
}

// ── Penulisan satu baris ─────────────────────────────────────────────────────

struct Tulis<'a> {
    tx: &'a Transaction<'a>,
    dataset_id: i64,
    period: &'a str,
    batch: i64,
    alasan: Option<&'a str>,
    oleh: &'a str,
    /// Kolom yang isinya tidak boleh masuk audit.
    rahasia: HashSet<String>,
    /// Simpan isi aslinya supaya impor bisa dibatalkan.
    bekal: bool,
}

impl<'a> Tulis<'a> {
    /// Bekal pembatalan sebelumnya tidak berlaku lagi begitu ada perubahan baru.
    fn baru(tx: &'a Transaction<'a>, dataset_id: i64, period: &'a str, batch: i64, alasan: &'a str, oleh: &'a str) -> Result<Self, String> {
        personal_service::buang_bekal(tx, dataset_id, Some(period))?;
        Ok(Self {
            tx,
            dataset_id,
            period,
            batch,
            alasan: Some(alasan).filter(|a| !a.is_empty()),
            oleh,
            rahasia: personal_service::kolom_pribadi(tx, dataset_id)?,
            bekal: false,
        })
    }

    fn catat(&self, id: i64, action: &str, lama: Option<&Isi>, baru: Option<&Isi>) -> Result<(), String> {
        let utuh = |i: &Isi| Value::Object(i.clone()).to_string();
        // Isi pribadi hanya disimpan di bekal pembatalan, yang tidak menetap.
        if self.bekal && !self.rahasia.is_empty() {
            self.tx
                .execute(
                    "INSERT INTO record_undo (batch_id, dataset_id, period_value, record_id, action, old_json, new_json)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![self.batch, self.dataset_id, self.period, id, action, lama.map(utuh), baru.map(utuh)],
                )
                .map_err(err)?;
        }
        let samar = |i: &Isi, p: Option<&Isi>| utuh(&personal_service::samarkan(i, p, &self.rahasia));
        catat_audit(
            self.tx,
            &EntriAudit {
                entity_type: "record",
                entity_id: id,
                dataset_id: Some(self.dataset_id),
                action,
                field: None,
                old_value: lama.map(|i| samar(i, None)).as_deref(),
                new_value: baru.map(|i| samar(i, lama)).as_deref(),
                reason: self.alasan,
                batch_id: Some(self.batch),
                changed_by: self.oleh,
            },
        )
    }

    fn gagal(e: rusqlite::Error, key: &Option<String>) -> String {
        match (e.to_string().contains("UNIQUE"), key) {
            (true, Some(k)) => format!("Pengenal {k} sudah dipakai baris lain di periode ini."),
            _ => format!("Gagal menyimpan baris: {e}"),
        }
    }

    /// `id` hanya diisi saat memulihkan baris yang dihapus.
    fn tambah(&self, id: Option<i64>, kolom: &[Kolom], isi: &Isi) -> Result<i64, String> {
        let (key, unit) = turunan(kolom, isi)?;
        self.tx
            .execute(
                "INSERT INTO record (id, dataset_id, period_value, record_key, unit_id, data_json, batch_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, self.dataset_id, self.period, key, unit, Value::Object(isi.clone()).to_string(), self.batch],
            )
            .map_err(|e| Self::gagal(e, &key))?;
        let id = self.tx.last_insert_rowid();
        self.catat(id, "create", None, Some(isi))?;
        Ok(id)
    }

    fn ubah(&self, id: i64, kolom: &[Kolom], lama: &Isi, isi: &Isi) -> Result<(), String> {
        let (key, unit) = turunan(kolom, isi)?;
        self.tx
            .execute(
                "UPDATE record SET record_key = ?1, unit_id = ?2, data_json = ?3,
                        updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?4",
                params![key, unit, Value::Object(isi.clone()).to_string(), id],
            )
            .map_err(|e| Self::gagal(e, &key))?;
        self.catat(id, "update", Some(lama), Some(isi))
    }

    fn hapus(&self, id: i64, lama: &Isi) -> Result<(), String> {
        self.tx.execute("DELETE FROM record WHERE id = ?1", [id]).map_err(|e| format!("Gagal menghapus baris: {e}"))?;
        self.catat(id, "delete", Some(lama), None)
    }

    fn rekap(&self) -> Result<(), String> {
        recap_service::hitung(self.tx, self.dataset_id, self.period, self.batch, self.oleh)
    }
}

/// Siapkan periode untuk ditulisi. Data yang sudah diperiksa atau lebih kembali ke draf, dan itu
/// harus disetujui operator.
fn buka_periode(tx: &Transaction, ds: i64, period: &str, buka_revisi: bool, alasan: &str, oleh: &str) -> Result<(), String> {
    dps::pastikan(tx, ds, period, oleh)?;
    let dp = dps::ambil(tx, ds, period)?.ok_or("Periode tidak ditemukan.")?;
    if dp.status != "draf" {
        if !buka_revisi {
            return Err("Data ini sudah melewati status Draf. Setujui pembukaan revisi dulu sebelum mengubahnya.".into());
        }
        dps::kembalikan_ke_draf(tx, ds, period, alasan, oleh)?;
    }
    Ok(())
}

// ── Impor ────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
pub struct BerkasInput {
    pub dataset_id: i64,
    pub period_value: String,
    /// (judul kolom di berkas, id kolom)
    pub peta: Vec<(String, i64)>,
    pub rows: Vec<Value>,
    /// Nomor baris data di berkas, untuk pesan galat.
    pub nomor: Vec<usize>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PilihanImpor {
    /// Terapkan isi berkas ke baris yang pengenalnya sudah ada tetapi isinya berbeda.
    #[serde(default)]
    pub perbarui: bool,
    /// Hapus baris tersimpan yang tidak ada di berkas.
    #[serde(default)]
    pub hapus_hilang: bool,
    #[serde(default)]
    pub alasan: String,
    #[serde(default)]
    pub buka_revisi: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BedaNilai {
    pub kolom: String,
    pub lama: Option<String>,
    pub baru: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct BarisBerubah {
    pub sebutan: String,
    pub beda: Vec<BedaNilai>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct NamaBaru {
    pub list_id: i64,
    pub list_name: String,
    pub list_kind: String,
    pub nama: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct HasilBanding {
    pub baru: usize,
    pub sama: usize,
    pub jumlah_berubah: usize,
    pub berubah: Vec<BarisBerubah>,
    pub jumlah_hilang: usize,
    pub hilang: Vec<String>,
    /// Impor tidak bisa dilanjutkan selama masih ada galat atau nama baru.
    pub jumlah_galat: usize,
    pub galat: Vec<String>,
    pub nama_baru: Vec<NamaBaru>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct HasilImpor {
    pub batch_id: i64,
    pub baru: usize,
    pub berubah: usize,
    pub dihapus: usize,
}

#[derive(Default)]
struct Rencana {
    baru: Vec<Isi>,
    sama: usize,
    /// (indeks baris tersimpan, isi baru)
    berubah: Vec<(usize, Isi)>,
    hilang: Vec<usize>,
    galat: Vec<String>,
    nama_baru: BTreeMap<i64, Vec<String>>,
}

/// Teks yang sama untuk isi yang sama, apa pun urutan kolomnya.
pub(crate) fn sidik(isi: &Isi) -> String {
    let urut: BTreeMap<&String, &Value> = isi.iter().collect();
    json!(urut).to_string()
}

/// Bandingkan isi berkas dengan yang tersimpan. Dengan pengenal, baris dipasangkan menurut
/// pengenalnya. Tanpa pengenal, hanya baris yang isinya sama persis yang dianggap baris yang sama.
fn rencanakan(conn: &Connection, i: &BerkasInput, kolom: &[Kolom], ada: &[Baris]) -> Result<Rencana, String> {
    let peta: Vec<(&str, &Kolom)> = i
        .peta
        .iter()
        .map(|(judul, id)| {
            let k = kolom.iter().find(|k| k.id == *id).ok_or("Kolom tujuan tidak ada di dataset ini.")?;
            Ok((judul.as_str(), k))
        })
        .collect::<Result<_, String>>()?;
    if peta.iter().map(|p| p.1.id).collect::<HashSet<_>>().len() < peta.len() {
        return Err("Ada kolom dataset yang dipilih untuk lebih dari satu kolom berkas.".into());
    }
    let key = pengenal(kolom);
    for k in [key, perinci(kolom)].into_iter().flatten() {
        if !peta.iter().any(|p| p.1.id == k.id) {
            return Err(format!("Pilih kolom berkas yang berisi {}.", k.name));
        }
    }

    let terpasang: HashSet<String> = peta.iter().map(|p| p.1.kunci()).collect();
    let mut r = Rencana::default();
    let mut pembaca = Pembaca::baru(conn, kolom)?;
    let mut menurut_key: HashMap<String, usize> = HashMap::new();
    let mut menurut_isi: HashMap<String, Vec<usize>> = HashMap::new();
    for (n, b) in ada.iter().enumerate().rev().filter(|(_, b)| !b.terhapus) {
        match &b.key {
            Some(k) => {
                menurut_key.insert(k.to_lowercase(), n);
            }
            // Hanya kolom yang ada di berkas yang bisa dibandingkan; kolom yang diarsipkan atau
            // tidak dipasangkan tidak membuat baris lama tampak baru.
            None => {
                let mut isi = b.isi.clone();
                isi.retain(|k, _| terpasang.contains(k));
                menurut_isi.entry(sidik(&isi)).or_default().push(n);
            }
        }
    }
    let mut dipakai: HashSet<usize> = HashSet::new();
    let mut key_berkas: HashMap<String, usize> = HashMap::new();
    for (n, row) in i.rows.iter().enumerate() {
        let no = i.nomor.get(n).copied().unwrap_or(n + 1);
        let mut isi = Isi::new();
        let galat_awal = r.galat.len();
        let mut tunda = false;
        for (judul, k) in &peta {
            match pembaca.baca(k, &row[*judul]) {
                Ok(Some(v)) => {
                    isi.insert(k.kunci(), v);
                }
                Ok(None) => {}
                Err(Salah::Pesan(p)) => r.galat.push(format!("Baris {no}: {p}.")),
                Err(Salah::NamaBaru(nama)) => {
                    tunda = true;
                    let isi = r.nama_baru.entry(k.id).or_default();
                    if !isi.contains(&nama) {
                        isi.push(nama);
                    }
                }
            }
        }
        if isi.is_empty() && r.galat.len() == galat_awal && !tunda {
            continue; // baris kosong
        }
        if let Some(k) = key {
            if let Some(v) = isi.get(&k.kunci()) {
                let teks = teks_nilai(v);
                if let Some(dulu) = key_berkas.insert(teks.to_lowercase(), no) {
                    r.galat.push(format!("Baris {no}: {} {teks} sudah ada di baris {dulu}.", k.name));
                }
            }
        }
        if r.galat.len() > galat_awal || tunda {
            continue;
        }
        let lama = match key.and_then(|k| isi.get(&k.kunci())) {
            Some(v) => menurut_key.get(&teks_nilai(v).to_lowercase()).copied(),
            None => menurut_isi.get_mut(&sidik(&isi)).and_then(Vec::pop),
        };
        let Some(l) = lama else {
            match turunan(kolom, &isi) {
                Ok(_) => r.baru.push(isi),
                Err(p) => r.galat.push(format!("Baris {no}: {p}")),
            }
            continue;
        };
        dipakai.insert(l);
        // Sel kosong berarti tidak disebut, jadi isi lama dipertahankan.
        let mut gabung = ada[l].isi.clone();
        gabung.extend(isi);
        if gabung == ada[l].isi {
            r.sama += 1;
        } else {
            r.berubah.push((l, gabung));
        }
    }
    r.hilang = (0..ada.len()).filter(|n| !dipakai.contains(n) && !ada[*n].terhapus).collect();
    Ok(r)
}

/// Sebutan untuk catatan yang tersimpan. Pada data pribadi cukup nomor barisnya.
pub(crate) fn sebutan_tersimpan(kolom: &[Kolom], p: &Penampil, b: &Baris) -> String {
    if kolom.iter().any(|k| k.is_personal) { format!("#{}", b.id) } else { sebutan(kolom, p, b) }
}

/// Sebutan satu baris untuk manusia: pengenalnya, atau beberapa isian pertamanya.
pub(crate) fn sebutan(kolom: &[Kolom], p: &Penampil, b: &Baris) -> String {
    if let Some(k) = &b.key {
        return k.clone();
    }
    let isi: Vec<String> = kolom.iter().filter_map(|k| p.teks(k, &b.isi)).take(3).collect();
    if isi.is_empty() { format!("baris {}", b.id) } else { isi.join(" / ") }
}

/// Pratinjau impor: apa yang akan berubah, tanpa menulis apa pun.
pub fn banding(conn: &Connection, i: &BerkasInput) -> Result<HasilBanding, String> {
    kolom_service::wajib_bebas(conn, i.dataset_id)?;
    let kolom = kolom_service::daftar(conn, i.dataset_id)?;
    let ada = baca(conn, i.dataset_id, &i.period_value)?;
    let r = rencanakan(conn, i, &kolom, &ada)?;
    let p = Penampil::baru(conn, &kolom)?;
    let berubah = r
        .berubah
        .iter()
        .take(BATAS_CONTOH)
        .map(|(n, isi)| BarisBerubah {
            sebutan: sebutan(&kolom, &p, &ada[*n]),
            beda: kolom
                .iter()
                .filter(|k| ada[*n].isi.get(&k.kunci()) != isi.get(&k.kunci()))
                .map(|k| BedaNilai { kolom: k.name.clone(), lama: p.teks(k, &ada[*n].isi), baru: p.teks(k, isi) })
                .collect(),
        })
        .collect();
    // Dua kolom bisa memakai daftar yang sama; namanya ditawarkan sekali per daftar.
    let mut per_daftar: BTreeMap<i64, NamaBaru> = BTreeMap::new();
    for (id, nama) in &r.nama_baru {
        let k = kolom.iter().find(|k| k.id == *id).ok_or("Kolom tidak ditemukan.")?;
        let list = k.list_id.ok_or("Kolom tidak punya daftar acuan.")?;
        let isi = per_daftar.entry(list).or_insert(NamaBaru {
            list_id: list,
            list_name: k.list_name.clone().unwrap_or_default(),
            list_kind: ref_list_service::jenis(conn, list)?,
            nama: Vec::new(),
        });
        for n in nama {
            if !isi.nama.contains(n) {
                isi.nama.push(n.clone());
            }
        }
    }
    Ok(HasilBanding {
        baru: r.baru.len(),
        sama: r.sama,
        jumlah_berubah: r.berubah.len(),
        berubah,
        jumlah_hilang: r.hilang.len(),
        hilang: r.hilang.iter().take(BATAS_CONTOH).map(|n| sebutan(&kolom, &p, &ada[*n])).collect(),
        jumlah_galat: r.galat.len(),
        galat: r.galat.into_iter().take(BATAS_CONTOH).collect(),
        nama_baru: per_daftar.into_values().collect(),
        status: dps::ambil(conn, i.dataset_id, &i.period_value)?.map(|d| d.status),
    })
}

/// Simpan isi berkas dalam satu transaksi. Baris baru selalu ditambahkan; baris yang berubah atau
/// hilang hanya disentuh bila dipilih, dan alasannya wajib.
pub fn impor(conn: &mut Connection, i: &BerkasInput, p: &PilihanImpor, oleh: &str) -> Result<HasilImpor, String> {
    kolom_service::wajib_bebas(conn, i.dataset_id)?;
    let tx = conn.transaction().map_err(err)?;
    let kolom = kolom_service::daftar(&tx, i.dataset_id)?;
    let ada = baca(&tx, i.dataset_id, &i.period_value)?;
    let r = rencanakan(&tx, i, &kolom, &ada)?;
    if let Some(g) = r.galat.first() {
        return Err(format!("{g} Perbaiki berkasnya dulu."));
    }
    if let Some(n) = r.nama_baru.values().flatten().next() {
        return Err(format!("{n} belum ada di daftar acuan."));
    }
    let berubah = if p.perbarui { r.berubah.as_slice() } else { &[] };
    let hilang = if p.hapus_hilang { r.hilang.as_slice() } else { &[] };
    let alasan = p.alasan.trim();
    if alasan.is_empty() && !(berubah.is_empty() && hilang.is_empty()) {
        return Err("Alasan mengubah atau menghapus baris wajib diisi.".into());
    }
    if r.baru.is_empty() && berubah.is_empty() && hilang.is_empty() {
        return Err("Tidak ada yang perlu disimpan: isi berkas sudah sama dengan yang tersimpan.".into());
    }
    let catatan = if alasan.is_empty() { "Impor baris" } else { alasan };
    buka_periode(&tx, i.dataset_id, &i.period_value, p.buka_revisi, catatan, oleh)?;
    let batch = buat_batch(&tx, "impor", Some(catatan), oleh)?;
    let t = Tulis { bekal: true, ..Tulis::baru(&tx, i.dataset_id, &i.period_value, batch, alasan, oleh)? };
    // Dihapus lebih dulu, supaya pengenalnya boleh dipakai lagi.
    for n in hilang {
        t.hapus(ada[*n].id, &ada[*n].isi)?;
    }
    for (n, isi) in berubah {
        t.ubah(ada[*n].id, &kolom, &ada[*n].isi, isi)?;
    }
    for isi in &r.baru {
        t.tambah(None, &kolom, isi)?;
    }
    t.rekap()?;
    let hasil = HasilImpor { batch_id: batch, baru: r.baru.len(), berubah: berubah.len(), dihapus: hilang.len() };
    tx.commit().map_err(err)?;
    Ok(hasil)
}

// ── Satu baris ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
pub struct BarisInput {
    pub dataset_id: i64,
    pub period_value: String,
    /// Kosong untuk baris baru.
    pub id: Option<i64>,
    /// Id kolom ke isian. Untuk kolom daftar acuan isinya id baris daftar.
    pub nilai: HashMap<String, Value>,
    #[serde(default)]
    pub alasan: String,
    #[serde(default)]
    pub buka_revisi: bool,
}

/// Simpan satu baris dari formulir. Isian yang dikosongkan dihapus dari baris.
pub fn simpan(conn: &mut Connection, i: &BarisInput, oleh: &str) -> Result<i64, String> {
    kolom_service::wajib_bebas(conn, i.dataset_id)?;
    let alasan = i.alasan.trim();
    if i.id.is_some() && alasan.is_empty() {
        return Err("Alasan perubahan wajib diisi.".into());
    }
    let tx = conn.transaction().map_err(err)?;
    let kolom = kolom_service::daftar(&tx, i.dataset_id)?;
    let lama = match i.id {
        Some(id) => Some(
            baca(&tx, i.dataset_id, &i.period_value)?.into_iter().find(|b| b.id == id).ok_or("Baris tidak ditemukan.")?,
        ),
        None => None,
    };
    if lama.as_ref().is_some_and(|b| b.terhapus) {
        return Err("Data pribadi di baris ini sudah dihapus, jadi barisnya tidak bisa diubah.".into());
    }
    // Isi kolom yang diarsipkan ikut dipertahankan.
    let mut isi = lama.as_ref().map(|b| b.isi.clone()).unwrap_or_default();
    let mut pembaca = Pembaca::baru(&tx, &kolom)?;
    for k in &kolom {
        let Some(v) = i.nilai.get(&k.kunci()) else { continue };
        let baru = if let (Some(list), Some(id)) = (k.list_id, v.as_i64()) {
            let milik: bool = tx
                .query_row("SELECT EXISTS (SELECT 1 FROM ref_unit WHERE id = ?1 AND list_id = ?2)", [id, list], |r| r.get(0))
                .map_err(err)?;
            if !milik {
                return Err(format!("Pilihan {} tidak ada di daftarnya.", k.name));
            }
            Some(json!(id))
        } else {
            pembaca.baca(k, v).map_err(|s| match s {
                Salah::Pesan(p) => format!("{p}."),
                Salah::NamaBaru(n) => format!("{n} belum ada di daftar {}.", k.list_name.as_deref().unwrap_or("")),
            })?
        };
        match baru {
            Some(v) => isi.insert(k.kunci(), v),
            None => isi.remove(&k.kunci()),
        };
    }
    if isi.is_empty() {
        return Err("Isi minimal satu kolom.".into());
    }
    if lama.as_ref().is_some_and(|b| b.isi == isi) {
        return Err("Tidak ada isian yang berubah.".into());
    }
    let catatan = if alasan.is_empty() { "Tambah baris" } else { alasan };
    buka_periode(&tx, i.dataset_id, &i.period_value, i.buka_revisi, catatan, oleh)?;
    let batch = buat_batch(&tx, if lama.is_some() { "koreksi" } else { "manual" }, Some(catatan), oleh)?;
    let t = Tulis::baru(&tx, i.dataset_id, &i.period_value, batch, alasan, oleh)?;
    let id = match &lama {
        Some(b) => {
            t.ubah(b.id, &kolom, &b.isi, &isi)?;
            b.id
        }
        None => t.tambah(None, &kolom, &isi)?,
    };
    t.rekap()?;
    tx.commit().map_err(err)?;
    Ok(id)
}

pub fn hapus(conn: &mut Connection, dataset_id: i64, period: &str, id: i64, alasan: &str, buka_revisi: bool, oleh: &str) -> Result<(), String> {
    let alasan = alasan.trim();
    if alasan.is_empty() {
        return Err("Alasan menghapus wajib diisi.".into());
    }
    let tx = conn.transaction().map_err(err)?;
    let b = baca(&tx, dataset_id, period)?.into_iter().find(|b| b.id == id).ok_or("Baris tidak ditemukan.")?;
    buka_periode(&tx, dataset_id, period, buka_revisi, alasan, oleh)?;
    let batch = buat_batch(&tx, "koreksi", Some(alasan), oleh)?;
    let t = Tulis::baru(&tx, dataset_id, period, batch, alasan, oleh)?;
    t.hapus(id, &b.isi)?;
    t.rekap()?;
    tx.commit().map_err(err)
}

// ── Pembatalan ───────────────────────────────────────────────────────────────

/// (id baris, id dataset, tindakan, isi lama, isi baru)
type Jejak = (i64, i64, String, Option<String>, Option<String>);

fn jejak_dari(r: &rusqlite::Row) -> rusqlite::Result<Jejak> {
    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
}

/// Batalkan satu impor: yang ditambahkan dihapus, yang diubah dan dihapus dikembalikan. Ditolak bila
/// ada barisnya yang sudah berubah lagi sesudah impor itu.
pub fn batalkan(conn: &mut Connection, batch_id: i64, oleh: &str) -> Result<usize, String> {
    let tx = conn.transaction().map_err(err)?;
    let undone: Option<Option<String>> = tx
        .query_row("SELECT undone_at FROM batch WHERE id = ?1", [batch_id], |r| r.get(0))
        .optional()
        .map_err(err)?;
    if undone.flatten().is_some() {
        return Err("Impor ini sudah dibatalkan.".into());
    }
    let mut jejak: Vec<Jejak> = tx
        .prepare(
            "SELECT entity_id, dataset_id, action, old_value, new_value FROM audit_log
             WHERE batch_id = ?1 AND entity_type = 'record' ORDER BY id DESC",
        )
        .map_err(err)?
        .query_map([batch_id], jejak_dari)
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let ds = jejak.first().ok_or("Impor tidak ditemukan.")?.1;
    // Audit data pribadi disamarkan, jadi isi lamanya hanya ada di bekal pembatalan.
    if personal_service::pribadi(&tx, ds)? {
        jejak = tx
            .prepare(
                "SELECT record_id, dataset_id, action, old_json, new_json FROM record_undo
                 WHERE batch_id = ?1 ORDER BY id DESC",
            )
            .map_err(err)?
            .query_map([batch_id], jejak_dari)
            .map_err(err)?
            .collect::<Result<_, _>>()
            .map_err(err)?;
        if jejak.is_empty() {
            return Err("Impor ini tidak bisa dibatalkan lagi. Untuk data pribadi, hanya perubahan terakhir yang bisa dibatalkan.".into());
        }
    }
    // Periode batch ini dicatat di audit rekapnya.
    let period: String = tx
        .query_row(
            "SELECT reason FROM audit_log WHERE batch_id = ?1 AND entity_type = 'recap_run' LIMIT 1",
            [batch_id],
            |r| r.get(0),
        )
        .map_err(err)?;
    let kolom = kolom_service::daftar(&tx, ds)?;
    let ada: HashMap<i64, Isi> = baca(&tx, ds, &period)?.into_iter().map(|b| (b.id, b.isi)).collect();
    let alasan = format!("Pembatalan impor {batch_id}");
    if dps::ambil(&tx, ds, &period)?.is_some_and(|d| d.locked) {
        return Err("Periode ini sudah diserahkan dan terkunci. Buka revisi dulu di Katalog.".into());
    }
    buka_periode(&tx, ds, &period, true, &alasan, oleh)?;
    let batch = buat_batch(&tx, "koreksi", Some(&alasan), oleh)?;
    let t = Tulis::baru(&tx, ds, &period, batch, &alasan, oleh)?;
    let urai = |t: &Option<String>| -> Result<Option<Isi>, String> {
        t.as_deref().map(|t| serde_json::from_str(t).map_err(|e| e.to_string())).transpose()
    };
    for (id, _, action, lama, baru) in &jejak {
        let (lama, baru) = (urai(lama)?, urai(baru)?);
        if ada.get(id) != baru.as_ref() {
            return Err("Impor ini tidak bisa dibatalkan karena ada barisnya yang sudah diubah lagi.".into());
        }
        match (action.as_str(), lama, baru) {
            ("create", _, Some(b)) => t.hapus(*id, &b)?,
            ("update", Some(l), Some(b)) => t.ubah(*id, &kolom, &b, &l)?,
            ("delete", Some(l), _) => {
                t.tambah(Some(*id), &kolom, &l)?;
            }
            _ => return Err("Catatan impor ini tidak lengkap.".into()),
        }
    }
    t.rekap()?;
    personal_service::buang_bekal(&tx, ds, Some(&period))?;
    tx.execute("UPDATE batch SET undone_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1", [batch_id])
        .map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(jejak.len())
}

// ── Tampilan ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct BarisTampil {
    pub id: i64,
    /// Isi siap tampil, seurut kolom. Kosong tetap null.
    pub sel: Vec<Value>,
    /// Isi mentah untuk formulir: kolom daftar acuan berisi id barisnya.
    pub isi: Isi,
    /// Data pribadinya sudah dihapus.
    pub terhapus: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct HalamanBaris {
    pub kolom: Vec<Kolom>,
    pub baris: Vec<BarisTampil>,
    /// Banyaknya baris yang cocok dengan pencarian, dan seluruhnya.
    pub cocok: usize,
    pub total: usize,
}

/// Satu halaman baris. `cari` mencari di semua kolom; `limit` 0 berarti semuanya.
pub fn halaman(conn: &Connection, dataset_id: i64, period: &str, cari: &str, offset: usize, limit: usize) -> Result<HalamanBaris, String> {
    let kolom = kolom_service::daftar(conn, dataset_id)?;
    let p = Penampil::baru(conn, &kolom)?;
    let semua = baca(conn, dataset_id, period)?;
    let total = semua.len();
    let cari = cari.trim().to_lowercase();
    let mut cocok = 0;
    let mut baris = Vec::new();
    for b in semua {
        let sel: Vec<Value> = kolom.iter().map(|k| p.nilai(k, &b.isi).unwrap_or(Value::Null)).collect();
        // Temuan pada data pribadi menyebut nomor baris, misalnya #12.
        if !cari.is_empty() && cari != format!("#{}", b.id) && !sel.iter().any(|v| teks_nilai(v).to_lowercase().contains(&cari)) {
            continue;
        }
        if cocok >= offset && (limit == 0 || baris.len() < limit) {
            baris.push(BarisTampil { id: b.id, sel, isi: b.isi, terhapus: b.terhapus });
        }
        cocok += 1;
    }
    Ok(HalamanBaris { kolom, baris, cocok, total })
}
