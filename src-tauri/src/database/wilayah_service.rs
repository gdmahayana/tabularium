// SPDX-License-Identifier: AGPL-3.0-only
//! Wilayah sebagai dataset: daerah dipilih pengguna, isinya bisa dilihat, dibandingkan dengan
//! rujukan atau berkas, dan diperbarui (docs/spec/wilayah.md).
//!
//! * Tidak ada nama daerah di kode. Rujukan kode seluruh Indonesia ada di `data/wilayah.csv`
//!   dan hanya disalin ke `ref_unit` untuk daerah yang dipilih.
//! * Id wilayah tidak pernah berubah saat nama atau kodenya diperbarui, sehingga data yang sudah
//!   menempel ikut. Wilayah yang tidak berlaku lagi dinonaktifkan, bukan dihapus.
//!
//! AREA BERISIKO: menulis ke data pengguna (ref_unit). Butuh tinjauan manusia.

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::database::audit::{buat_batch, catat_audit, EntriAudit};

const RUJUKAN: &str = include_str!("../../data/wilayah.csv");
pub const SUMBER_RUJUKAN: &str =
    "Kepmendagri 300.2.2-2138 Tahun 2025 dan pemutakhirannya (300.2.2-2430 Tahun 2025)";

const KUNCI_UTAMA: &str = "wilayah_utama";
const KUNCI_SUMBER: &str = "wilayah_sumber";
const KUNCI_INSTANSI: &str = "instansi_nama";
const KUNCI_SINGKATAN: &str = "instansi_singkatan";
const INSTANSI_BAWAAN: &str = "Dinas Pemberdayaan Masyarakat dan Desa";
const SINGKATAN_BAWAAN: &str = "DPMD";

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database wilayah: {e}")
}

// ── Kode dan nama ────────────────────────────────────────────────────────────

/// Satu baris wilayah dari rujukan atau berkas. Kode tanpa titik.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Baris {
    pub kode: String,
    pub nama: String,
}

/// Tingkat menurut panjang kode Kemendagri (2/4/6/10 digit).
pub fn tingkat(kode: &str) -> Option<&'static str> {
    match kode.len() {
        2 => Some("provinsi"),
        4 => Some("kabupaten"),
        6 => Some("kecamatan"),
        10 => Some("desa"),
        _ => None,
    }
}

pub fn kode_induk(kode: &str) -> Option<&str> {
    match kode.len() {
        4 => Some(&kode[..2]),
        6 => Some(&kode[..4]),
        10 => Some(&kode[..6]),
        _ => None,
    }
}

/// Digit ke-7 kode desa: `1` kelurahan, selain itu desa (termasuk desa adat).
fn jenis_desa(kode: &str) -> Option<&'static str> {
    (kode.len() == 10).then(|| if &kode[6..7] == "1" { "kelurahan" } else { "desa" })
}

/// Nama kabupaten/kota disimpan tanpa sebutan; sebutannya diturunkan dari kode (71 ke atas = kota).
fn nama_simpan(kode: &str, nama: &str) -> String {
    let nama = nama.trim();
    if kode.len() == 4 {
        for awalan in ["Kabupaten ", "Kota ", "KABUPATEN ", "KOTA ", "Kab. "] {
            if let Some(n) = nama.strip_prefix(awalan) {
                return n.trim().to_string();
            }
        }
    }
    nama.to_string()
}

/// "Kabupaten X" atau "Kota X".
pub fn nama_lengkap(kode: Option<&str>, nama: &str) -> String {
    let kota = kode.is_some_and(|k| k.len() == 4 && k.as_bytes()[2] >= b'7');
    format!("{} {nama}", if kota { "Kota" } else { "Kabupaten" })
}

// ── Rujukan seluruh Indonesia ────────────────────────────────────────────────

fn rujukan() -> impl Iterator<Item = (&'static str, &'static str)> {
    RUJUKAN.lines().filter_map(|b| b.split_once(','))
}

pub fn nama_rujukan(kode: &str) -> Option<&'static str> {
    rujukan().find(|(k, _)| *k == kode).map(|(_, n)| n)
}

#[derive(Debug, Clone, Serialize)]
pub struct Pilihan {
    pub kode: String,
    pub nama: String,
    pub kecamatan: usize,
    pub desa: usize,
    pub kelurahan: usize,
}

/// Semua provinsi (`induk` kosong) atau kabupaten/kota di satu provinsi.
pub fn pilihan_daerah(induk: Option<&str>) -> Vec<Pilihan> {
    let awalan = induk.unwrap_or("");
    let panjang = if induk.is_some() { 4 } else { 2 };
    let mut hasil: Vec<Pilihan> = Vec::new();
    for (k, n) in rujukan().filter(|(k, _)| k.starts_with(awalan)) {
        if k.len() == panjang {
            hasil.push(Pilihan { kode: k.into(), nama: n.into(), kecamatan: 0, desa: 0, kelurahan: 0 });
        } else if let Some(p) = hasil.last_mut().filter(|p| k.starts_with(&p.kode)) {
            match (k.len(), jenis_desa(k)) {
                (6, _) => p.kecamatan += 1,
                (_, Some("kelurahan")) => p.kelurahan += 1,
                (_, Some(_)) => p.desa += 1,
                _ => {}
            }
        }
    }
    hasil
}

/// Baris rujukan satu kabupaten/kota beserta provinsinya.
pub fn baris_rujukan(kode_kab: &str) -> Vec<Baris> {
    if kode_kab.len() != 4 {
        return Vec::new();
    }
    rujukan()
        .filter(|(k, _)| *k == &kode_kab[..2] || k.starts_with(kode_kab))
        .map(|(k, n)| Baris { kode: k.into(), nama: n.into() })
        .collect()
}

// ── Membaca berkas ───────────────────────────────────────────────────────────

const KOLOM_KODE: [&str; 3] = ["kode", "kode_wilayah", "code"];
const KOLOM_NAMA: [&str; 3] = ["nama", "nama_wilayah", "name"];

/// Apakah tabel dengan kolom ini bisa dibaca sebagai daftar wilayah.
pub fn kolom_cocok(kolom: &[&str]) -> bool {
    kolom.iter().any(|k| KOLOM_KODE.contains(k)) && kolom.iter().any(|k| KOLOM_NAMA.contains(k))
}

fn teks_sel(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_string(),
        // Excel sering menyimpan kode sebagai angka.
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 => format!("{f:.0}"),
            _ => n.to_string(),
        },
        _ => String::new(),
    }
}

/// Baris wilayah dari tabel Excel atau CSV. Nomor baris di pesan galat dihitung dari baris data.
pub fn baris_dari_tabel(tabel: &[Value]) -> Result<Vec<Baris>, String> {
    let ambil = |v: &Value, kolom: &[&str]| {
        kolom.iter().map(|k| teks_sel(&v[*k])).find(|s| !s.is_empty()).unwrap_or_default()
    };
    let mut hasil = Vec::new();
    let mut dilihat = HashSet::new();
    for (i, v) in tabel.iter().enumerate() {
        let (mentah, nama) = (ambil(v, &KOLOM_KODE), ambil(v, &KOLOM_NAMA));
        if mentah.is_empty() && nama.is_empty() {
            continue;
        }
        let kode: String = mentah.chars().filter(|c| !matches!(c, '.' | ' ')).collect();
        if tingkat(&kode).is_none() || !kode.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!(
                "Data ke-{} ({nama}): kode \"{mentah}\" bukan kode wilayah Kemendagri. Kode kecamatan \
                 6 angka dan kode desa 10 angka; di Excel, tulis kode sebagai teks.",
                i + 1
            ));
        }
        if nama.is_empty() {
            return Err(format!("Data ke-{} (kode {mentah}): nama wilayah kosong.", i + 1));
        }
        if !dilihat.insert(kode.clone()) {
            return Err(format!("Kode {mentah} ({nama}) tertulis lebih dari sekali di berkas."));
        }
        hasil.push(Baris { nama: nama_simpan(&kode, &nama), kode });
    }
    if hasil.is_empty() {
        return Err("Berkas tidak berisi daftar wilayah. Kolom yang dibutuhkan: Kode dan Nama.".into());
    }
    Ok(hasil)
}

/// CSV berpemisah koma atau titik koma dengan baris judul kolom.
pub fn tabel_dari_csv(isi: &str) -> Vec<Value> {
    let isi = isi.trim_start_matches('\u{feff}');
    let pemisah = match isi.lines().next() {
        Some(b) if b.contains(';') => ';',
        _ => ',',
    };
    let pecah = |b: &str| -> Vec<String> {
        let (mut sel, mut kini, mut kutip) = (Vec::new(), String::new(), false);
        let mut huruf = b.chars().peekable();
        while let Some(c) = huruf.next() {
            match c {
                '"' if kutip && huruf.peek() == Some(&'"') => {
                    huruf.next();
                    kini.push('"');
                }
                '"' => kutip = !kutip,
                c if c == pemisah && !kutip => sel.push(std::mem::take(&mut kini)),
                c => kini.push(c),
            }
        }
        sel.push(kini);
        sel
    };
    let mut baris = isi.lines().filter(|b| !b.trim().is_empty());
    let kepala: Vec<String> = baris
        .next()
        .map(|b| pecah(b).iter().map(|k| k.trim().to_lowercase().replace(' ', "_")).collect())
        .unwrap_or_default();
    baris
        .map(|b| kepala.iter().cloned().zip(pecah(b).into_iter().map(Value::String)).collect())
        .collect()
}

// ── Pengaturan daerah ────────────────────────────────────────────────────────

fn baca_config(conn: &Connection, kunci: &str) -> Result<Option<String>, String> {
    conn.query_row("SELECT value FROM app_config WHERE key = ?1", [kunci], |r| r.get(0))
        .optional()
        .map_err(err)
}

fn tulis_config(conn: &Connection, kunci: &str, nilai: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO app_config (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
        params![kunci, nilai],
    )
    .map_err(err)?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Utama {
    pub id: i64,
    pub kode: Option<String>,
    pub nama: String,
}

/// Kabupaten/kota yang dikelola aplikasi. Bila belum dicatat, kabupaten aktif pertama menurut kode.
pub fn utama(conn: &Connection) -> Result<Option<Utama>, String> {
    conn.query_row(
        "SELECT id, code, name FROM ref_unit
         WHERE level = 'kabupaten' AND valid_to IS NULL
         ORDER BY id = (SELECT CAST(value AS INTEGER) FROM app_config WHERE key = ?1) DESC,
                  code IS NULL, code, id LIMIT 1",
        [KUNCI_UTAMA],
        |r| Ok(Utama { id: r.get(0)?, kode: r.get(1)?, nama: r.get(2)? }),
    )
    .optional()
    .map_err(err)
}

/// "Kabupaten X"/"Kota X"; teks umum bila daerah belum dipilih.
pub fn nama_daerah(conn: &Connection) -> Result<String, String> {
    Ok(utama(conn)?.map_or("Kabupaten/Kota".into(), |u| nama_lengkap(u.kode.as_deref(), &u.nama)))
}

/// Nama instansi lengkap dengan daerahnya, untuk isian bawaan metadata.
pub fn nama_instansi(conn: &Connection) -> Result<String, String> {
    let nama = baca_config(conn, KUNCI_INSTANSI)?.unwrap_or_else(|| INSTANSI_BAWAAN.into());
    Ok(format!("{nama} {}", nama_daerah(conn)?))
}

#[derive(Debug, Clone, Serialize)]
pub struct Profil {
    pub id: i64,
    pub kode: Option<String>,
    pub nama: String,
    /// "Kabupaten X" atau "Kota X".
    pub nama_lengkap: String,
    pub provinsi: Option<String>,
    pub kecamatan: i64,
    pub desa: i64,
    pub kelurahan: i64,
    pub sumber: Option<String>,
    pub instansi: String,
    pub singkatan: String,
    /// Daerah hanya bisa diganti selama belum ada data.
    pub bisa_diganti: bool,
}

pub fn profil(conn: &Connection) -> Result<Option<Profil>, String> {
    let Some(u) = utama(conn)? else { return Ok(None) };
    let hitung = |syarat: &str| -> Result<i64, String> {
        conn.query_row(
            &format!(
                "SELECT count(*) FROM ref_unit u LEFT JOIN ref_unit k ON k.id = u.parent_id
                 WHERE u.valid_to IS NULL AND (u.parent_id = ?1 OR k.parent_id = ?1) AND {syarat}"
            ),
            [u.id],
            |r| r.get(0),
        )
        .map_err(err)
    };
    Ok(Some(Profil {
        nama_lengkap: nama_lengkap(u.kode.as_deref(), &u.nama),
        provinsi: conn
            .query_row(
                "SELECT p.name FROM ref_unit k JOIN ref_unit p ON p.id = k.parent_id WHERE k.id = ?1",
                [u.id],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?,
        kecamatan: hitung("u.level = 'kecamatan'")?,
        desa: hitung("u.level = 'desa' AND COALESCE(u.village_type, 'desa') = 'desa'")?,
        kelurahan: hitung("u.village_type = 'kelurahan'")?,
        sumber: baca_config(conn, KUNCI_SUMBER)?,
        instansi: baca_config(conn, KUNCI_INSTANSI)?.unwrap_or_else(|| INSTANSI_BAWAAN.into()),
        singkatan: baca_config(conn, KUNCI_SINGKATAN)?.unwrap_or_else(|| SINGKATAN_BAWAAN.into()),
        bisa_diganti: !ada_observasi(conn)?,
        id: u.id,
        kode: u.kode,
        nama: u.nama,
    }))
}

fn ada_observasi(conn: &Connection) -> Result<bool, String> {
    conn.query_row("SELECT EXISTS (SELECT 1 FROM observation)", [], |r| r.get(0)).map_err(err)
}

pub fn simpan_instansi(conn: &Connection, nama: &str, singkatan: &str) -> Result<(), String> {
    let (nama, singkatan) = (nama.trim(), singkatan.trim());
    if nama.is_empty() || singkatan.is_empty() {
        return Err("Isi nama instansi dan singkatannya.".into());
    }
    tulis_config(conn, KUNCI_INSTANSI, nama)?;
    tulis_config(conn, KUNCI_SINGKATAN, singkatan)
}

/// Dijalankan saat aplikasi dibuka: database dari versi lama yang sudah punya wilayah dicatat
/// daerahnya. Database baru dibiarkan kosong sampai pengguna memilih daerah.
pub fn catat_daerah_lama(conn: &Connection) -> Result<(), String> {
    if baca_config(conn, KUNCI_UTAMA)?.is_some() {
        return Ok(());
    }
    if let Some(u) = utama(conn)? {
        tulis_config(conn, KUNCI_UTAMA, &u.id.to_string())?;
        if u.kode.as_deref().is_some_and(|k| nama_rujukan(k).is_some()) {
            tulis_config(conn, KUNCI_SUMBER, SUMBER_RUJUKAN)?;
        }
    }
    Ok(())
}

// ── Menulis dengan jejak ─────────────────────────────────────────────────────

/// Penulis `ref_unit`: setiap perubahan masuk audit dalam satu batch.
pub(crate) struct Penulis<'a, 'b> {
    tx: &'a Transaction<'b>,
    batch: i64,
    alasan: &'a str,
    oleh: &'a str,
}

struct Unit {
    id: i64,
    kode: Option<String>,
    nama: String,
    level: String,
    parent_id: Option<i64>,
    jenis: Option<String>,
    aktif: bool,
}

const PILIH_UNIT: &str = "SELECT id, code, name, level, parent_id, village_type, valid_to IS NULL FROM ref_unit";

fn ke_unit(r: &rusqlite::Row) -> rusqlite::Result<Unit> {
    Ok(Unit {
        id: r.get(0)?,
        kode: r.get(1)?,
        nama: r.get(2)?,
        level: r.get(3)?,
        parent_id: r.get(4)?,
        jenis: r.get(5)?,
        aktif: r.get(6)?,
    })
}

fn unit_id(conn: &Connection, id: i64) -> Result<Unit, String> {
    conn.query_row(&format!("{PILIH_UNIT} WHERE id = ?1"), [id], ke_unit)
        .map_err(|_| "Wilayah tidak ditemukan. Muat ulang halaman.".to_string())
}

/// Wilayah berkode ini; yang masih berlaku didahulukan.
fn unit_kode(conn: &Connection, kode: &str) -> Result<Option<Unit>, String> {
    conn.query_row(
        &format!("{PILIH_UNIT} WHERE code = ?1 ORDER BY valid_to IS NULL DESC, id LIMIT 1"),
        [kode],
        ke_unit,
    )
    .optional()
    .map_err(err)
}

/// Apakah baris wilayah dipakai data lain atau punya wilayah di bawahnya.
fn dipakai(conn: &Connection, id: i64) -> Result<bool, String> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM observation          WHERE unit_id   = ?1)
             OR EXISTS (SELECT 1 FROM import_unit_match    WHERE unit_id   = ?1)
             OR EXISTS (SELECT 1 FROM validation_issue     WHERE unit_id   = ?1)
             OR EXISTS (SELECT 1 FROM data_correction_item WHERE unit_id   = ?1)
             OR EXISTS (SELECT 1 FROM indicator_result     WHERE region_id = ?1)
             OR EXISTS (SELECT 1 FROM ref_unit             WHERE parent_id = ?1)",
        [id],
        |r| r.get(0),
    )
    .map_err(err)
}

impl<'a, 'b> Penulis<'a, 'b> {
    pub(crate) fn baru(
        tx: &'a Transaction<'b>,
        sumber: &str,
        catatan: &str,
        alasan: &'a str,
        oleh: &'a str,
    ) -> Result<Self, String> {
        Ok(Self { tx, batch: buat_batch(tx, sumber, Some(catatan), oleh)?, alasan, oleh })
    }

    fn audit(&self, entitas: (&str, i64), aksi: &str, kolom: Option<&str>, lama: Option<&str>, baru: Option<&str>) -> Result<(), String> {
        catat_audit(
            self.tx,
            &EntriAudit {
                entity_type: entitas.0,
                entity_id: entitas.1,
                dataset_id: None,
                action: aksi,
                field: kolom,
                old_value: lama,
                new_value: baru,
                reason: Some(self.alasan),
                batch_id: Some(self.batch),
                changed_by: self.oleh,
            },
        )
    }

    fn ganti(&self, id: i64, kolom: &str, lama: Option<&str>, baru: Option<&str>) -> Result<(), String> {
        if lama == baru {
            return Ok(());
        }
        // `kolom` selalu konstanta dari modul ini.
        self.tx
            .execute(&format!("UPDATE ref_unit SET {kolom} = ?1 WHERE id = ?2"), params![baru, id])
            .map_err(err)?;
        self.audit(("ref_unit", id), "update", Some(kolom), lama, baru)
    }

    fn induk(&self, b: &Baris) -> Result<Option<i64>, String> {
        let Some(k) = kode_induk(&b.kode) else { return Ok(None) };
        match unit_kode(self.tx, k)? {
            Some(u) if u.aktif => Ok(Some(u.id)),
            // Kabupaten boleh berdiri tanpa provinsi.
            _ if b.kode.len() == 4 => Ok(None),
            _ => Err(format!(
                "{} ({}) belum punya kecamatan berkode {k}. Tambahkan kecamatannya juga.",
                b.nama, b.kode
            )),
        }
    }

    /// Samakan satu wilayah yang sudah ada dengan `b`. Id tetap.
    pub(crate) fn samakan(&self, id: i64, b: &Baris) -> Result<(), String> {
        let u = unit_id(self.tx, id)?;
        let induk = self.induk(b)?;
        self.ganti(id, "code", u.kode.as_deref(), Some(&b.kode))?;
        self.ganti(id, "name", Some(&u.nama), Some(&nama_simpan(&b.kode, &b.nama)))?;
        self.ganti(id, "village_type", u.jenis.as_deref(), jenis_desa(&b.kode))?;
        if u.parent_id != induk {
            self.tx
                .execute("UPDATE ref_unit SET parent_id = ?1 WHERE id = ?2", params![induk, id])
                .map_err(err)?;
            let t = |v: Option<i64>| v.map(|v| v.to_string());
            self.audit(("ref_unit", id), "update", Some("parent_id"), t(u.parent_id).as_deref(), t(induk).as_deref())?;
        }
        self.aktifkan(id)
    }

    fn aktifkan(&self, id: i64) -> Result<(), String> {
        let lama: Option<String> = self
            .tx
            .query_row("SELECT valid_to FROM ref_unit WHERE id = ?1", [id], |r| r.get(0))
            .map_err(err)?;
        self.ganti(id, "valid_to", lama.as_deref(), None)
    }

    pub(crate) fn tambah(&self, b: &Baris) -> Result<i64, String> {
        let nama = nama_simpan(&b.kode, &b.nama);
        self.tx
            .execute(
                "INSERT INTO ref_unit (code, name, level, parent_id, village_type) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![b.kode, nama, tingkat(&b.kode), self.induk(b)?, jenis_desa(&b.kode)],
            )
            .map_err(|e| format!("Gagal menambah wilayah {} {nama}: {e}", b.kode))?;
        let id = self.tx.last_insert_rowid();
        self.audit(("ref_unit", id), "create", None, None, Some(&nama))?;
        Ok(id)
    }

    /// Tambah, atau samakan bila kodenya sudah ada.
    pub(crate) fn pasang(&self, b: &Baris) -> Result<i64, String> {
        match unit_kode(self.tx, &b.kode)? {
            Some(u) => self.samakan(u.id, b).map(|_| u.id),
            None => self.tambah(b),
        }
    }

    pub(crate) fn nonaktifkan(&self, id: i64) -> Result<(), String> {
        let u = unit_id(self.tx, id)?;
        let anak: i64 = self
            .tx
            .query_row("SELECT count(*) FROM ref_unit WHERE parent_id = ?1 AND valid_to IS NULL", [id], |r| r.get(0))
            .map_err(err)?;
        if anak > 0 {
            return Err(format!(
                "Kecamatan {} masih punya {anak} desa atau kelurahan. Pindahkan atau nonaktifkan dulu.",
                u.nama
            ));
        }
        self.tx
            .execute(
                "UPDATE ref_unit SET valid_to = max(strftime('%Y-%m-%d','now'), COALESCE(valid_from, ''))
                 WHERE id = ?1 AND valid_to IS NULL",
                [id],
            )
            .map_err(err)?;
        let tgl: Option<String> = self
            .tx
            .query_row("SELECT valid_to FROM ref_unit WHERE id = ?1", [id], |r| r.get(0))
            .map_err(err)?;
        self.audit(("ref_unit", id), "archive", Some("valid_to"), None, tgl.as_deref())
    }

    /// Hapus bila tidak dipakai data apa pun, selain itu nonaktifkan. True bila dihapus.
    pub(crate) fn singkirkan(&self, id: i64) -> Result<bool, String> {
        if dipakai(self.tx, id)? {
            self.nonaktifkan(id)?;
            return Ok(false);
        }
        let u = unit_id(self.tx, id)?;
        self.tx.execute("DELETE FROM ref_unit WHERE id = ?1", [id]).map_err(err)?;
        self.audit(("ref_unit", id), "delete", None, Some(&u.nama), None)?;
        Ok(true)
    }

    /// Hasil indikator per wilayah perlu dihitung ulang karena susunan wilayah berubah.
    fn tandai_usang(&self) -> Result<(), String> {
        self.tx.execute("UPDATE indicator_result SET is_stale = 1 WHERE is_stale = 0", []).map_err(err)?;
        Ok(())
    }

    /// Ganti nama daerah lama di isian bawaan metadata, saat daerah diganti sebelum ada data.
    fn ganti_teks(&self, lama: &str, baru: &str) -> Result<(), String> {
        for (tabel, kunci, kolom) in [
            ("statistical_activity", "id", "organizer"),
            ("statistical_activity", "id", "responsible_unit"),
            ("statistical_activity", "id", "coverage_area"),
            ("dataset_metadata", "dataset_id", "primary_producer"),
            ("dataset_metadata", "dataset_id", "compiler"),
            ("indicator_metadata", "indicator_id", "legal_basis"),
        ] {
            let baris: Vec<(i64, String)> = self
                .tx
                .prepare(&format!("SELECT {kunci}, {kolom} FROM {tabel} WHERE instr({kolom}, ?1) > 0"))
                .map_err(err)?
                .query_map([lama], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(err)?
                .collect::<Result<_, _>>()
                .map_err(err)?;
            for (id, teks) in baris {
                let ganti = teks.replace(lama, baru);
                self.tx
                    .execute(&format!("UPDATE {tabel} SET {kolom} = ?1 WHERE {kunci} = ?2"), params![ganti, id])
                    .map_err(err)?;
                self.audit((tabel, id), "update", Some(kolom), Some(&teks), Some(&ganti))?;
            }
        }
        Ok(())
    }
}

// ── Memilih daerah ───────────────────────────────────────────────────────────

/// Pasang satu kabupaten/kota sebagai daerah aplikasi. Hanya bisa selama belum ada data.
pub fn pilih_daerah(conn: &mut Connection, baris: &[Baris], sumber: &str, oleh: &str) -> Result<(), String> {
    let kab: Vec<&Baris> = baris.iter().filter(|b| b.kode.len() == 4).collect();
    let [kab] = kab[..] else {
        return Err("Daftar wilayah harus memuat tepat satu kabupaten atau kota (kode 4 angka).".into());
    };
    if let Some(b) = baris.iter().find(|b| b.kode.len() > 4 && !b.kode.starts_with(&kab.kode)) {
        return Err(format!("{} ({}) bukan bagian dari {}.", b.nama, b.kode, kab.nama));
    }
    if !baris.iter().any(|b| b.kode.len() == 10) {
        return Err("Daftar wilayah belum memuat desa atau kelurahan (kode 10 angka).".into());
    }
    if ada_observasi(conn)? {
        return Err("Daerah tidak bisa diganti karena aplikasi sudah berisi data. Wilayah yang berubah \
                    bisa diperbarui di halaman Wilayah."
            .into());
    }
    let lama = utama(conn)?.map(|u| nama_lengkap(u.kode.as_deref(), &u.nama));
    let tx = conn.transaction().map_err(err)?;
    let p = Penulis::baru(&tx, "impor", &format!("Daerah dipilih: {}", kab.nama), "Pilih daerah", oleh)?;

    // Tanpa data, hasil indikator hanya berisi baris kosong milik daerah lama.
    tx.execute("DELETE FROM indicator_result", []).map_err(err)?;
    let kode: HashSet<&str> = baris.iter().map(|b| b.kode.as_str()).collect();
    let mut sisa: Vec<Unit> = tx
        .prepare(&format!("{PILIH_UNIT} WHERE valid_to IS NULL"))
        .map_err(err)?
        .query_map([], ke_unit)
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let urutan = |level: &str| ["desa", "kecamatan", "kabupaten", "provinsi"].iter().position(|l| *l == level);
    sisa.sort_by_key(|u| urutan(&u.level));
    for u in sisa.iter().filter(|u| !u.kode.as_deref().is_some_and(|k| kode.contains(k))) {
        p.singkirkan(u.id)?;
    }

    let prov = &kab.kode[..2];
    if !kode.contains(prov) {
        if let Some(n) = nama_rujukan(prov) {
            p.pasang(&Baris { kode: prov.into(), nama: n.into() })?;
        }
    }
    let mut urut: Vec<&Baris> = baris.iter().filter(|b| b.kode.starts_with(prov)).collect();
    urut.sort_by_key(|b| (b.kode.len(), b.kode.as_str()));
    let mut id_kab = 0;
    for b in urut {
        let id = p.pasang(b)?;
        if b.kode == kab.kode {
            id_kab = id;
        }
    }
    let baru = nama_lengkap(Some(&kab.kode), &nama_simpan(&kab.kode, &kab.nama));
    if let Some(l) = lama.filter(|l| *l != baru) {
        p.ganti_teks(&l, &baru)?;
    }
    tulis_config(&tx, KUNCI_UTAMA, &id_kab.to_string())?;
    tulis_config(&tx, KUNCI_SUMBER, sumber)?;
    tx.commit().map_err(err)
}

// ── Membandingkan dan memperbarui ────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Beda {
    pub kunci: String,
    /// baru | aktif (pernah dinonaktifkan) | nama | kode | hilang
    pub jenis: String,
    pub level: String,
    pub kode: String,
    pub nama: String,
    pub kode_lama: Option<String>,
    pub nama_lama: Option<String>,
    pub punya_data: bool,
}

fn padat(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Perbedaan wilayah tersimpan dengan `baris`. Desa yang hilang dan muncul lagi dengan nama sama di
/// kode lain dianggap ganti kode, supaya datanya ikut pindah.
pub fn banding(conn: &Connection, baris: &[Baris]) -> Result<Vec<Beda>, String> {
    let u = utama(conn)?.ok_or("Pilih daerah dulu.")?;
    let kab = u.kode.clone().ok_or("Kabupaten/kota belum punya kode Kemendagri.")?;
    let ini = |k: &str| k.starts_with(&kab);
    if let Some(b) = baris.iter().find(|b| b.kode.len() >= 4 && !ini(&b.kode)) {
        return Err(format!(
            "{} ({}) bukan bagian dari {}. Pakai daftar wilayah daerah ini saja.",
            b.nama,
            b.kode,
            nama_lengkap(Some(&kab), &u.nama)
        ));
    }
    let semua: Vec<Unit> = conn
        .prepare(&format!("{PILIH_UNIT} WHERE code IS NOT NULL ORDER BY valid_to IS NULL, id DESC"))
        .map_err(err)?
        .query_map([], ke_unit)
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    // Baris aktif dan id terkecil ditulis terakhir, sehingga menang bila kodenya ganda.
    let ada: HashMap<&str, &Unit> =
        semua.iter().filter_map(|x| Some((x.kode.as_deref()?, x))).filter(|(k, _)| ini(k)).collect();
    let kode_baris: HashSet<&str> = baris.iter().map(|b| b.kode.as_str()).collect();
    let mut berdata = conn
        .prepare("SELECT EXISTS (SELECT 1 FROM observation WHERE unit_id = ?1)")
        .map_err(err)?;
    let mut beda = |jenis: &str, b: &Baris, x: Option<&Unit>| -> Result<Beda, String> {
        Ok(Beda {
            kunci: x.map_or(format!("kode:{}", b.kode), |x| format!("id:{}", x.id)),
            jenis: jenis.into(),
            level: tingkat(&b.kode).unwrap_or("desa").into(),
            kode: b.kode.clone(),
            nama: nama_simpan(&b.kode, &b.nama),
            kode_lama: x.and_then(|x| x.kode.clone()),
            nama_lama: x.map(|x| x.nama.clone()),
            punya_data: match x {
                Some(x) => berdata.query_row([x.id], |r| r.get(0)).map_err(err)?,
                None => false,
            },
        })
    };

    let mut hasil = Vec::new();
    let mut baru: Vec<&Baris> = Vec::new();
    for b in baris.iter().filter(|b| ini(&b.kode)) {
        match ada.get(b.kode.as_str()) {
            None => baru.push(b),
            Some(x) if !x.aktif => hasil.push(beda("aktif", b, Some(x))?),
            Some(x) if x.nama != nama_simpan(&b.kode, &b.nama) => hasil.push(beda("nama", b, Some(x))?),
            Some(_) => {}
        }
    }
    let hilang: Vec<&&Unit> = ada
        .values()
        .filter(|x| x.aktif && x.level != "kabupaten" && !kode_baris.contains(x.kode.as_deref().unwrap_or("")))
        .collect();
    let mut berpindah = HashSet::new();
    for b in baru {
        let kunci = (tingkat(&b.kode), padat(&b.nama));
        let kembar = baris.iter().filter(|c| !ada.contains_key(c.kode.as_str()) && (tingkat(&c.kode), padat(&c.nama)) == kunci).count();
        let calon: Vec<_> =
            hilang.iter().filter(|x| (Some(x.level.as_str()), padat(&x.nama)) == kunci).collect();
        match calon[..] {
            [x] if kembar == 1 => {
                berpindah.insert(x.id);
                hasil.push(beda("kode", b, Some(x))?);
            }
            _ => hasil.push(beda("baru", b, None)?),
        }
    }
    for x in hilang.iter().filter(|x| !berpindah.contains(&x.id)) {
        let b = Baris { kode: x.kode.clone().unwrap_or_default(), nama: x.nama.clone() };
        hasil.push(beda("hilang", &b, Some(x))?);
    }
    hasil.sort_by(|a, b| (&a.kode, &a.kunci).cmp(&(&b.kode, &b.kunci)));
    Ok(hasil)
}

/// Terapkan perbedaan yang dipilih (`kunci`). Mengembalikan jumlah wilayah yang berubah.
pub fn terapkan(
    conn: &mut Connection,
    baris: &[Baris],
    pilihan: &[String],
    sumber: &str,
    alasan: &str,
    oleh: &str,
) -> Result<usize, String> {
    if alasan.trim().is_empty() {
        return Err("Tulis alasan perubahan wilayah, misalnya dasar hukumnya.".into());
    }
    let mut dipilih: Vec<Beda> =
        banding(conn, baris)?.into_iter().filter(|b| pilihan.contains(&b.kunci)).collect();
    if dipilih.len() != pilihan.iter().collect::<HashSet<_>>().len() {
        return Err("Daftar wilayah sudah berubah sejak dibandingkan. Bandingkan lagi.".into());
    }
    if dipilih.is_empty() {
        return Err("Pilih minimal satu perubahan.".into());
    }
    // Kecamatan dulu saat menambah atau memindahkan, desa dulu saat menonaktifkan.
    dipilih.sort_by_key(|b| {
        let hilang = b.jenis == "hilang";
        let n = b.kode.len() as i64;
        (hilang, if hilang { -n } else { n })
    });
    let tx = conn.transaction().map_err(err)?;
    let p = Penulis::baru(&tx, "impor", &format!("Pembaruan wilayah: {sumber}"), alasan.trim(), oleh)?;
    for b in &dipilih {
        let isi = Baris { kode: b.kode.clone(), nama: b.nama.clone() };
        let id = b.kunci.strip_prefix("id:").and_then(|i| i.parse::<i64>().ok());
        match (b.jenis.as_str(), id) {
            ("hilang", Some(id)) => p.nonaktifkan(id)?,
            (_, Some(id)) => p.samakan(id, &isi)?,
            _ => {
                p.tambah(&isi)?;
            }
        }
    }
    p.tandai_usang()?;
    tulis_config(&tx, KUNCI_SUMBER, sumber)?;
    tx.commit().map_err(err)?;
    Ok(dipilih.len())
}

#[derive(Debug, Clone, Serialize)]
pub struct WilayahTersimpan {
    pub id: i64,
    pub kode: Option<String>,
    pub nama: String,
    /// kecamatan | desa | kelurahan
    pub jenis: String,
    pub kecamatan: String,
    pub valid_to: Option<String>,
}

/// Kecamatan, desa, dan kelurahan daerah ini, termasuk yang sudah tidak berlaku. Urut kode.
pub fn daftar(conn: &Connection) -> Result<Vec<WilayahTersimpan>, String> {
    let Some(u) = utama(conn)? else { return Ok(Vec::new()) };
    let mut st = conn
        .prepare(
            "SELECT u.id, u.code, u.name, CASE u.level WHEN 'desa' THEN COALESCE(u.village_type, 'desa') ELSE u.level END,
                    CASE u.level WHEN 'desa' THEN k.name ELSE u.name END, u.valid_to
             FROM ref_unit u LEFT JOIN ref_unit k ON k.id = u.parent_id
             WHERE (u.level = 'kecamatan' AND u.parent_id = ?1) OR (u.level = 'desa' AND k.parent_id = ?1)
             ORDER BY COALESCE(u.code, ''), u.name, u.id",
        )
        .map_err(err)?;
    let rows = st
        .query_map([u.id], |r| {
            Ok(WilayahTersimpan {
                id: r.get(0)?,
                kode: r.get(1)?,
                nama: r.get(2)?,
                jenis: r.get(3)?,
                kecamatan: r.get(4)?,
                valid_to: r.get(5)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Isian satu wilayah: `id` kosong = tambah baru.
#[derive(Debug, Clone, Deserialize)]
pub struct WilayahInput {
    pub id: Option<i64>,
    pub kode: String,
    pub nama: String,
    pub alasan: String,
}

pub fn simpan(conn: &mut Connection, i: &WilayahInput, oleh: &str) -> Result<(), String> {
    let u = utama(conn)?.ok_or("Pilih daerah dulu.")?;
    if i.alasan.trim().is_empty() {
        return Err("Tulis alasan perubahan wilayah.".into());
    }
    let b = baris_dari_tabel(&[serde_json::json!({ "kode": i.kode, "nama": i.nama })])?.remove(0);
    if b.kode.len() < 6 || !b.kode.starts_with(u.kode.as_deref().unwrap_or("")) {
        return Err(format!(
            "Kode harus kode kecamatan atau desa di {} (diawali {}).",
            nama_lengkap(u.kode.as_deref(), &u.nama),
            u.kode.as_deref().unwrap_or("")
        ));
    }
    if let Some(x) = unit_kode(conn, &b.kode)?.filter(|x| Some(x.id) != i.id) {
        return Err(format!(
            "Kode {} sudah dipakai {}{}.",
            b.kode,
            x.nama,
            if x.aktif { "" } else { " yang tidak berlaku. Aktifkan lagi wilayah itu" }
        ));
    }
    let lama = i.id.map(|id| unit_id(conn, id)).transpose()?;
    let kode_berubah = lama.as_ref().is_some_and(|l| l.kode.as_deref() != Some(&b.kode));
    if let Some(l) = &lama {
        if Some(l.level.as_str()) != tingkat(&b.kode) {
            return Err("Kode desa 10 angka dan kode kecamatan 6 angka; tingkat wilayah tidak bisa diubah.".into());
        }
        if kode_berubah && l.level == "kecamatan" {
            return Err("Kode kecamatan ikut dipakai kode desanya. Ubah lewat berkas supaya kode desanya ikut berubah.".into());
        }
    }
    let tx = conn.transaction().map_err(err)?;
    let p = Penulis::baru(&tx, "manual", "Ubah wilayah", i.alasan.trim(), oleh)?;
    match lama {
        Some(l) if l.aktif => p.samakan(l.id, &b)?,
        Some(_) => return Err("Wilayah ini tidak berlaku. Aktifkan lagi dulu sebelum mengubahnya.".into()),
        None => {
            p.tambah(&b)?;
        }
    }
    if kode_berubah || i.id.is_none() {
        p.tandai_usang()?;
    }
    tx.commit().map_err(err)
}

pub fn atur_aktif(conn: &mut Connection, id: i64, aktif: bool, alasan: &str, oleh: &str) -> Result<(), String> {
    if alasan.trim().is_empty() {
        return Err("Tulis alasan perubahan wilayah.".into());
    }
    let u = unit_id(conn, id)?;
    if !matches!(u.level.as_str(), "desa" | "kecamatan") {
        return Err("Hanya kecamatan, desa, dan kelurahan yang bisa dinonaktifkan.".into());
    }
    if u.aktif == aktif {
        return Ok(());
    }
    if aktif {
        if let Some(induk) = u.parent_id.map(|p| unit_id(conn, p)).transpose()?.filter(|p| !p.aktif) {
            return Err(format!("Aktifkan dulu kecamatan {}.", induk.nama));
        }
    }
    let tx = conn.transaction().map_err(err)?;
    let p = Penulis::baru(&tx, "manual", "Ubah masa berlaku wilayah", alasan.trim(), oleh)?;
    if aktif { p.aktifkan(id)? } else { p.nonaktifkan(id)? }
    p.tandai_usang()?;
    tx.commit().map_err(err)
}

// ── Mencocokkan nama di berkas impor ─────────────────────────────────────────

/// Desa dan kelurahan aktif dengan nama yang pasti berbeda satu sama lain: nama yang dipakai lebih
/// dari satu desa ditulis bersama kecamatannya, "Sukamaju (Cikole)", atau kodenya bila kecamatannya
/// juga sama.
pub fn nama_unik(conn: &Connection, hanya_desa: bool) -> Result<Vec<(i64, String)>, String> {
    let semua: Vec<WilayahTersimpan> = daftar(conn)?
        .into_iter()
        .filter(|w| w.valid_to.is_none() && w.jenis != "kecamatan")
        .collect();
    let polos = |w: &WilayahTersimpan| padat(tanpa_sebutan(&w.nama));
    let mut jumlah: HashMap<String, usize> = HashMap::new();
    let mut sekecamatan: HashMap<(String, String), usize> = HashMap::new();
    for w in &semua {
        *jumlah.entry(polos(w)).or_default() += 1;
        *sekecamatan.entry((polos(w), padat(&w.kecamatan))).or_default() += 1;
    }
    Ok(semua
        .into_iter()
        .filter(|w| !hanya_desa || w.jenis == "desa")
        .map(|w| {
            let nama = match &w.kode {
                Some(kode) if sekecamatan[&(polos(&w), padat(&w.kecamatan))] > 1 => format!("{} ({kode})", w.nama),
                _ if jumlah[&polos(&w)] > 1 => format!("{} ({})", w.nama, w.kecamatan),
                _ => w.nama.clone(),
            };
            (w.id, nama)
        })
        .collect())
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cocok {
    pub source_name: String,
    pub unit_id: Option<i64>,
    pub unit_name: Option<String>,
    pub match_kind: String,
}

fn tanpa_sebutan(nama: &str) -> &str {
    let n = nama.trim();
    for awalan in ["desa ", "ds. ", "ds ", "kelurahan ", "kel. ", "kel "] {
        if n.get(..awalan.len()).is_some_and(|a| a.eq_ignore_ascii_case(awalan)) {
            return n[awalan.len()..].trim();
        }
    }
    n
}

/// "Sukamaju (Cikole)" atau "Sukamaju, Kec. Cikole" menjadi (desa, kecamatan).
fn pisah_kecamatan(nama: &str) -> Option<(&str, &str)> {
    let (desa, kec) = nama.rsplit_once('(').or_else(|| nama.rsplit_once(','))?;
    let kec = kec.trim().trim_end_matches(')').trim();
    for awalan in ["kecamatan ", "kec. ", "kec "] {
        if kec.get(..awalan.len()).is_some_and(|a| a.eq_ignore_ascii_case(awalan)) {
            return Some((desa.trim(), kec[awalan.len()..].trim()));
        }
    }
    Some((desa.trim(), kec))
}

/// Cocokkan nama (atau kode) di berkas ke desa dan kelurahan aktif. Nama yang cocok dengan lebih
/// dari satu desa tidak dipilihkan, supaya data tidak masuk ke desa yang salah.
pub fn cocokkan(conn: &Connection, nama: &[String]) -> Result<Vec<Cocok>, String> {
    let units: Vec<WilayahTersimpan> = daftar(conn)?
        .into_iter()
        .filter(|w| w.valid_to.is_none() && w.jenis != "kecamatan")
        .collect();
    let satu = |f: &dyn Fn(&WilayahTersimpan) -> bool| {
        let mut c = units.iter().filter(|u| f(u));
        c.next().filter(|_| c.next().is_none())
    };
    Ok(nama
        .iter()
        .map(|asli| {
            let n = asli.trim();
            let angka: String = n.chars().filter(|c| *c != '.').collect();
            let polos = padat(n);
            let tanpa = padat(tanpa_sebutan(n));
            let persis = satu(&|u| u.nama.trim().to_lowercase() == n.to_lowercase());
            let ketemu = persis
                .or_else(|| satu(&|u| u.kode.as_deref() == Some(angka.as_str())))
                .or_else(|| satu(&|u| !polos.is_empty() && padat(&u.nama) == polos))
                .or_else(|| satu(&|u| !tanpa.is_empty() && padat(tanpa_sebutan(&u.nama)) == tanpa))
                .or_else(|| {
                    let (d, k) = pisah_kecamatan(n)?;
                    let kode: String = k.chars().filter(|c| *c != '.').collect();
                    if let Some(u) = satu(&|u| u.kode.as_deref() == Some(kode.as_str())) {
                        return Some(u);
                    }
                    let (d, k) = (padat(tanpa_sebutan(d)), padat(k));
                    satu(&|u| padat(tanpa_sebutan(&u.nama)) == d && padat(&u.kecamatan) == k)
                });
            Cocok {
                source_name: asli.clone(),
                unit_id: ketemu.map(|u| u.id),
                unit_name: ketemu.map(|u| u.nama.clone()),
                match_kind: match (persis, ketemu) {
                    (Some(_), _) => "persis",
                    (None, Some(_)) => "normalisasi",
                    _ => "tidak_cocok",
                }
                .into(),
            }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::{indeks_desa, migrations};
    use serde_json::json;

    fn db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        migrations::configure(&c).unwrap();
        migrations::run_migrations(&mut c).unwrap();
        c
    }

    fn b(kode: &str, nama: &str) -> Baris {
        Baris { kode: kode.into(), nama: nama.into() }
    }

    /// Daerah sintetis: dua kecamatan, nama desa Sukamaju dipakai dua kali.
    fn contoh() -> Vec<Baris> {
        vec![
            b("99", "Provinsi Uji"),
            b("9901", "Kabupaten Uji"),
            b("990101", "Utara"),
            b("9901011001", "Kota Lama"),
            b("9901012001", "Sukamaju"),
            b("9901012002", "Sumber Jaya"),
            b("990102", "Selatan"),
            b("9901022001", "Sukamaju"),
            b("9901022002", "Purwa Kerti"),
            b("9901021001", "Kembar"),
            b("9901022003", "Kembar"),
        ]
    }

    fn siap() -> Connection {
        let mut c = db();
        pilih_daerah(&mut c, &contoh(), "uji", "uji").unwrap();
        c
    }

    fn hitung(c: &Connection, sql: &str) -> i64 {
        c.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn id(c: &Connection, kode: &str) -> i64 {
        c.query_row("SELECT id FROM ref_unit WHERE code = ?1", [kode], |r| r.get(0)).unwrap()
    }

    fn isi_data(c: &Connection, unit: i64) {
        c.execute_batch(&format!(
            "INSERT INTO dataset (id, name, period_type) VALUES (900, 'Uji', 'tahunan');
             INSERT INTO variable (id, dataset_id, name, code, data_type) VALUES (900, 900, 'Jumlah', 'jumlah', 'integer');
             INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_status, value_num)
                 VALUES (900, 900, {unit}, '2025', 'terisi', 5);"
        ))
        .unwrap();
    }

    #[test]
    fn rujukan_lengkap_dan_setiap_wilayah_punya_induk() {
        let semua: Vec<_> = rujukan().collect();
        assert_eq!(semua.len(), RUJUKAN.lines().count());
        let kode: HashSet<&str> = semua.iter().map(|x| x.0).collect();
        assert_eq!(kode.len(), semua.len(), "kode ganda");
        for (k, n) in &semua {
            assert!(tingkat(k).is_some() && !n.is_empty(), "{k} {n}");
            assert!(kode_induk(k).is_none_or(|i| kode.contains(i)), "induk {k}");
        }
        let hitung = |p: usize| semua.iter().filter(|x| x.0.len() == p).count();
        assert_eq!((hitung(2), hitung(4)), (38, 514));
    }

    #[test]
    fn karangasem_di_rujukan_berisi_75_desa_dan_3_kelurahan() {
        let k = pilihan_daerah(Some("51")).into_iter().find(|p| p.kode == "5107").unwrap();
        assert_eq!((k.kecamatan, k.desa, k.kelurahan), (8, 75, 3));
        assert_eq!(k.nama, "Kabupaten Karangasem");
        assert_eq!(pilihan_daerah(None).len(), 38);
    }

    #[test]
    fn setiap_kabupaten_kota_di_indonesia_bisa_dipasang() {
        // Contoh dari tiap provinsi, termasuk kota tanpa desa dan kabupaten administrasi.
        for prov in pilihan_daerah(None) {
            let kab = pilihan_daerah(Some(&prov.kode));
            for p in [kab.first(), kab.last()].into_iter().flatten() {
                let mut c = db();
                pilih_daerah(&mut c, &baris_rujukan(&p.kode), "uji", "uji").unwrap_or_else(|e| panic!("{}: {e}", p.nama));
                let x = profil(&c).unwrap().unwrap();
                assert_eq!(x.nama_lengkap, p.nama);
                assert_eq!(x.provinsi.as_deref(), Some(prov.nama.as_str()));
                assert_eq!((x.kecamatan, x.desa, x.kelurahan), (p.kecamatan as i64, p.desa as i64, p.kelurahan as i64));
                assert!(banding(&c, &baris_rujukan(&p.kode)).unwrap().is_empty());
            }
        }
    }

    #[test]
    fn daerah_diganti_sebelum_ada_data_dan_ditolak_sesudahnya() {
        let mut c = siap();
        indeks_desa::siapkan_bawaan(&mut c, "uji").unwrap();
        assert_eq!(hitung(&c, "SELECT count(*) FROM statistical_activity WHERE coverage_area LIKE 'Kabupaten Uji%'"), 1);

        pilih_daerah(&mut c, &baris_rujukan("5171"), "uji", "uji").unwrap();
        let p = profil(&c).unwrap().unwrap();
        assert_eq!(p.nama_lengkap, "Kota Denpasar");
        assert_eq!(hitung(&c, "SELECT count(*) FROM ref_unit WHERE code LIKE '99%'"), 0);
        assert_eq!(hitung(&c, "SELECT count(*) FROM statistical_activity WHERE coverage_area LIKE 'Kota Denpasar%'"), 1);
        assert_eq!(hitung(&c, "SELECT count(*) FROM indicator_metadata WHERE legal_basis LIKE '%Kabupaten Uji%'"), 0);

        isi_data(&c, daftar(&c).unwrap()[1].id);
        assert!(pilih_daerah(&mut c, &contoh(), "uji", "uji").unwrap_err().contains("sudah berisi data"));
        assert!(!profil(&c).unwrap().unwrap().bisa_diganti);
    }

    #[test]
    fn isian_bawaan_menunggu_daerah_dipilih() {
        let mut c = db();
        indeks_desa::siapkan_bawaan(&mut c, "uji").unwrap();
        assert_eq!(hitung(&c, "SELECT count(*) FROM dataset"), 0);
        assert!(profil(&c).unwrap().is_none());
    }

    #[test]
    fn database_lama_dicatat_daerahnya_tanpa_mengubah_wilayah() {
        let c = db();
        c.execute_batch(
            "INSERT INTO ref_unit (id, code, name, level) VALUES (5, '5107', 'Karangasem', 'kabupaten');",
        )
        .unwrap();
        catat_daerah_lama(&c).unwrap();
        let p = profil(&c).unwrap().unwrap();
        assert_eq!((p.id, p.nama_lengkap.as_str()), (5, "Kabupaten Karangasem"));
        assert_eq!(p.sumber.as_deref(), Some(SUMBER_RUJUKAN));
        assert_eq!(hitung(&c, "SELECT count(*) FROM audit_log"), 0);
    }

    #[test]
    fn pembaruan_membedakan_nama_kode_baru_dan_hilang() {
        let mut c = siap();
        let kerti = id(&c, "9901022002");
        isi_data(&c, kerti);
        // Purwa Kerti pindah ke kecamatan baru, Sumber Jaya ganti nama, Kota Lama hilang.
        let mut baru = contoh();
        baru.retain(|x| x.kode != "9901022002" && x.kode != "9901011001");
        baru.iter_mut().find(|x| x.kode == "9901012002").unwrap().nama = "Sumber Makmur".into();
        baru.push(b("990103", "Timur"));
        baru.push(b("9901032001", "Purwakerti"));
        let beda = banding(&c, &baru).unwrap();
        let ringkas: Vec<_> = beda.iter().map(|x| (x.jenis.as_str(), x.kode.as_str(), x.punya_data)).collect();
        assert_eq!(
            ringkas,
            [("hilang", "9901011001", false), ("nama", "9901012002", false), ("baru", "990103", false), ("kode", "9901032001", true)]
        );

        let semua: Vec<String> = beda.iter().map(|x| x.kunci.clone()).collect();
        assert!(terapkan(&mut c, &baru, &semua, "uji", " ", "uji").unwrap_err().contains("alasan"));
        // Desa tanpa kecamatan barunya ditolak, tanpa perubahan setengah jalan.
        let e = terapkan(&mut c, &baru, &[beda[1].kunci.clone(), beda[3].kunci.clone()], "uji", "Perda", "uji");
        assert!(e.unwrap_err().contains("990103"));
        assert_eq!(hitung(&c, "SELECT count(*) FROM ref_unit WHERE name = 'Sumber Makmur'"), 0);

        assert_eq!(terapkan(&mut c, &baru, &semua, "uji", "Perda", "uji").unwrap(), 4);
        // Id tetap, jadi data ikut pindah.
        assert_eq!(id(&c, "9901032001"), kerti);
        let induk: i64 = c.query_row("SELECT parent_id FROM ref_unit WHERE id = ?1", [kerti], |r| r.get(0)).unwrap();
        assert_eq!(induk, id(&c, "990103"));
        assert_eq!(hitung(&c, "SELECT count(*) FROM ref_unit WHERE code = '9901011001' AND valid_to IS NOT NULL"), 1);
        assert!(banding(&c, &baru).unwrap().is_empty());
        // Muncul lagi di berkas: diaktifkan, bukan ditambah dobel.
        let lagi = banding(&c, &contoh()).unwrap();
        assert!(lagi.iter().any(|x| x.jenis == "aktif" && x.kode == "9901011001"));
    }

    #[test]
    fn nama_ganda_yang_hilang_tidak_ditebak_pindah() {
        let c = siap();
        let mut baru = contoh();
        baru.retain(|x| x.nama != "Sukamaju");
        baru.push(b("9901012009", "Sukamaju"));
        let jenis: Vec<_> = banding(&c, &baru).unwrap().into_iter().map(|x| x.jenis).collect();
        assert_eq!(jenis, ["hilang", "baru", "hilang"]);
    }

    #[test]
    fn berkas_daerah_lain_ditolak() {
        let c = siap();
        assert!(banding(&c, &baris_rujukan("5107")).unwrap_err().contains("bukan bagian"));
    }

    #[test]
    fn ubah_tambah_dan_nonaktifkan_satu_wilayah() {
        let mut c = siap();
        let input = |id, kode: &str, nama: &str| WilayahInput { id, kode: kode.into(), nama: nama.into(), alasan: "Perda".into() };
        simpan(&mut c, &input(None, "99.01.01.2003", "Baru"), "uji").unwrap();
        assert_eq!(profil(&c).unwrap().unwrap().desa, 6);
        let e = simpan(&mut c, &input(None, "9901012003", "Lain"), "uji").unwrap_err();
        assert!(e.contains("sudah dipakai Baru"), "{e}");
        assert!(simpan(&mut c, &input(None, "5107012001", "Luar"), "uji").is_err());
        let utara = id(&c, "990101");
        assert!(simpan(&mut c, &input(Some(utara), "990109", "Utara"), "uji").unwrap_err().contains("berkas"));
        simpan(&mut c, &input(Some(utara), "990101", "Utara Baru"), "uji").unwrap();
        assert!(atur_aktif(&mut c, utara, false, "Perda", "uji").unwrap_err().contains("masih punya"));
        let d = id(&c, "9901012003");
        atur_aktif(&mut c, d, false, "Digabung", "uji").unwrap();
        assert_eq!(profil(&c).unwrap().unwrap().desa, 5);
        atur_aktif(&mut c, d, true, "Salah klik", "uji").unwrap();
        assert_eq!(profil(&c).unwrap().unwrap().desa, 6);
        assert_eq!(hitung(&c, &format!("SELECT count(*) FROM audit_log WHERE entity_type = 'ref_unit' AND entity_id = {d}")), 3);
    }

    #[test]
    fn berkas_dibaca_dengan_kode_bertitik_angka_atau_teks() {
        let t = tabel_dari_csv("\u{feff}Kode;Nama\n99.01;Kabupaten Uji\n990101;\"Utara; Atas\"\n");
        let h = baris_dari_tabel(&t).unwrap();
        assert_eq!(h, [b("9901", "Uji"), b("990101", "Utara; Atas")]);
        let h = baris_dari_tabel(&[json!({"kode_wilayah": 9901012001.0, "nama_wilayah": "A"})]).unwrap();
        assert_eq!(h, [b("9901012001", "A")]);
        assert!(baris_dari_tabel(&[json!({"kode": 99.01, "nama": "A"}), json!({"kode": "99.1", "nama": "B"})]).is_err());
        assert!(baris_dari_tabel(&[json!({"kode": "9901", "nama": "A"}), json!({"kode": "99.01", "nama": "B"})]).is_err());
        assert!(baris_dari_tabel(&[]).is_err());
    }

    #[test]
    fn nama_desa_ganda_harus_menyebut_kecamatan() {
        let c = siap();
        let utara = id(&c, "9901012001");
        let nama = [
            "Sukamaju", "Sukamaju (Utara)", "Desa Sukamaju, Kec. Utara", "99.01.01.2001", "Purwakerti",
            "sumber jaya", "Kelurahan Kota Lama", "Sumber", "Sumber Jaya Baru", "",
        ]
        .map(String::from);
        let h: Vec<_> = cocokkan(&c, &nama).unwrap().into_iter().map(|x| (x.unit_id, x.match_kind)).collect();
        let harap = [
            (None, "tidak_cocok"),
            (Some(utara), "normalisasi"),
            (Some(utara), "normalisasi"),
            (Some(utara), "normalisasi"),
            (Some(id(&c, "9901022002")), "normalisasi"),
            (Some(id(&c, "9901012002")), "persis"),
            (Some(id(&c, "9901011001")), "normalisasi"),
            (None, "tidak_cocok"),
            (None, "tidak_cocok"),
            (None, "tidak_cocok"),
        ];
        assert_eq!(h, harap.map(|(i, k)| (i, k.to_string())));
        // Nama di template selalu cocok kembali ke desanya sendiri.
        for (id, n) in nama_unik(&c, false).unwrap() {
            assert_eq!(cocokkan(&c, &[n]).unwrap()[0].unit_id, Some(id));
        }
    }
}
