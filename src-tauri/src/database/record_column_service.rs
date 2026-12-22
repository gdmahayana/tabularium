// SPDX-License-Identifier: AGPL-3.0-only
//! Kolom dataset baris bebas dan pembacaan isinya. Spesifikasi: `docs/spec/baris-bebas.md`.
//!
//! AREA BERISIKO: menulis ke data pengguna dan audit. Butuh tinjauan manusia.
use crate::database::audit::{buat_batch, catat_audit, EntriAudit};
use crate::database::personal_service;
use crate::database::ref_list_service::{self, padat, BarisAcuan};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};

/// Isi satu baris: id kolom ke nilai. Kolom kosong tidak ada di dalamnya.
pub type Isi = Map<String, Value>;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Kolom {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub definition: Option<String>,
    /// integer | decimal | text | date | boolean | list
    pub data_type: String,
    pub unit: Option<String>,
    pub list_id: Option<i64>,
    pub list_level: Option<String>,
    pub list_name: Option<String>,
    /// key = pengenal, group = penentu rincian rekap
    pub role: Option<String>,
    pub is_required: bool,
    /// Mengenali orang, misalnya nama dan NIP. Isinya tidak masuk audit dan tidak keluar aplikasi.
    pub is_personal: bool,
}

impl Kolom {
    pub fn numerik(&self) -> bool {
        matches!(self.data_type.as_str(), "integer" | "decimal")
    }
    pub fn kunci(&self) -> String {
        self.id.to_string()
    }
    fn peran(&self, r: &str) -> bool {
        self.role.as_deref() == Some(r)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct KolomInput {
    pub id: Option<i64>,
    pub dataset_id: i64,
    pub name: String,
    /// Nama kolom di berkas; bawaan dari nama tampilannya.
    pub code: Option<String>,
    pub definition: Option<String>,
    pub data_type: String,
    pub unit: Option<String>,
    pub list_id: Option<i64>,
    pub list_level: Option<String>,
    #[serde(default)]
    pub is_required: bool,
    #[serde(default)]
    pub is_key: bool,
    #[serde(default)]
    pub is_personal: bool,
}

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

pub fn bebas(conn: &Connection, dataset_id: i64) -> Result<bool, String> {
    conn.query_row("SELECT row_kind = 'bebas' FROM dataset WHERE id = ?1", [dataset_id], |r| r.get(0))
        .optional()
        .map_err(err)?
        .ok_or_else(|| "Dataset tidak ditemukan.".to_string())
}

/// Nilai dataset baris bebas adalah rekap barisnya, jadi tidak pernah ditulis langsung.
pub fn tolak_bebas(conn: &Connection, dataset_id: i64) -> Result<(), String> {
    if bebas(conn, dataset_id)? {
        return Err("Nilai dataset ini direkap dari baris-barisnya. Ubah barisnya di Katalog, tab Data.".into());
    }
    Ok(())
}

pub fn wajib_bebas(conn: &Connection, dataset_id: i64) -> Result<(), String> {
    if bebas(conn, dataset_id)? { Ok(()) } else { Err("Dataset ini tidak memakai baris bebas.".into()) }
}

pub fn daftar(conn: &Connection, dataset_id: i64) -> Result<Vec<Kolom>, String> {
    conn.prepare(
        "SELECT c.id, c.code, c.name, c.definition, c.data_type, c.unit, c.list_id, c.list_level, l.name,
                c.role, c.is_required, c.is_personal
         FROM record_column c LEFT JOIN ref_list l ON l.id = c.list_id
         WHERE c.dataset_id = ?1 AND c.archived_at IS NULL
         ORDER BY c.role IS NOT 'key', c.sort_order, c.id",
    )
    .map_err(err)?
    .query_map([dataset_id], |r| {
        Ok(Kolom {
            id: r.get(0)?,
            code: r.get(1)?,
            name: r.get(2)?,
            definition: r.get(3)?,
            data_type: r.get(4)?,
            unit: r.get(5)?,
            list_id: r.get(6)?,
            list_level: r.get(7)?,
            list_name: r.get(8)?,
            role: r.get(9)?,
            is_required: r.get::<_, i64>(10)? != 0,
            is_personal: r.get::<_, i64>(11)? != 0,
        })
    })
    .map_err(err)?
    .collect::<Result<_, _>>()
    .map_err(err)
}

pub fn pengenal(kolom: &[Kolom]) -> Option<&Kolom> {
    kolom.iter().find(|k| k.peran("key"))
}

pub fn perinci(kolom: &[Kolom]) -> Option<&Kolom> {
    kolom.iter().find(|k| k.peran("group"))
}

/// Sama dengan pembersihan judul kolom di sidecar: huruf kecil, spasi menjadi garis bawah.
pub fn kode_kolom(nama: &str) -> String {
    let mut k = String::new();
    for c in nama.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            k.push(c);
        } else if c.is_whitespace() && !k.ends_with('_') {
            k.push('_');
        }
    }
    if k.is_empty() { "kolom".into() } else { k }
}

fn rapi(t: &Option<String>) -> Option<String> {
    t.as_deref().map(str::trim).filter(|t| !t.is_empty()).map(String::from)
}

fn catat(tx: &Transaction, id: i64, ds: i64, action: &str, lama: Option<&str>, baru: Option<&str>, batch: i64, oleh: &str) -> Result<(), String> {
    catat_audit(
        tx,
        &EntriAudit {
            entity_type: "record_column",
            entity_id: id,
            dataset_id: Some(ds),
            action,
            field: None,
            old_value: lama,
            new_value: baru,
            reason: None,
            batch_id: Some(batch),
            changed_by: oleh,
        },
    )
}

/// Kolom penentu rincian, dibuat bersama datasetnya dan selalu wajib.
pub(crate) fn buat_perinci(tx: &Transaction, ds: i64, list: i64, level: &str, batch: i64, oleh: &str) -> Result<(), String> {
    let nama = match level {
        "desa" => "Desa atau kelurahan".to_string(),
        "kecamatan" => "Kecamatan".to_string(),
        _ => tx.query_row("SELECT name FROM ref_list WHERE id = ?1", [list], |r| r.get(0)).map_err(err)?,
    };
    tx.execute(
        "INSERT INTO record_column (dataset_id, code, name, data_type, list_id, list_level, role, is_required)
         VALUES (?1, ?2, ?3, 'list', ?4, ?5, 'group', 1)",
        params![ds, kode_kolom(&nama), nama, list, level],
    )
    .map_err(err)?;
    catat(tx, tx.last_insert_rowid(), ds, "create", None, Some(&nama), batch, oleh)
}

fn ringkas(k: &Kolom) -> String {
    json!({ "nama": k.name, "tipe": k.data_type, "satuan": k.unit, "definisi": k.definition,
            "wajib": k.is_required, "pengenal": k.peran("key"), "pribadi": k.is_personal })
    .to_string()
}

/// Tambah atau ubah kolom. Tipe kolom yang sudah berisi tidak bisa diganti karena isinya akan
/// salah baca. Mengembalikan id.
pub fn simpan(conn: &mut Connection, i: &KolomInput, oleh: &str) -> Result<i64, String> {
    let tx = conn.transaction().map_err(err)?;
    let batch = buat_batch(&tx, "manual", Some("Atur kolom dataset"), oleh)?;
    let id = simpan_tx(&tx, i, batch, oleh)?;
    tx.commit().map_err(err)?;
    Ok(id)
}

/// Seperti [simpan], untuk beberapa kolom sekaligus: semuanya tersimpan atau tidak sama sekali.
pub fn simpan_banyak(conn: &mut Connection, isi: &[KolomInput], oleh: &str) -> Result<Vec<i64>, String> {
    let tx = conn.transaction().map_err(err)?;
    let batch = buat_batch(&tx, "manual", Some("Buat kolom dari berkas"), oleh)?;
    let id = isi.iter().map(|i| simpan_tx(&tx, i, batch, oleh)).collect::<Result<_, _>>()?;
    tx.commit().map_err(err)?;
    Ok(id)
}

pub(crate) fn simpan_tx(tx: &Transaction, i: &KolomInput, batch: i64, oleh: &str) -> Result<i64, String> {
    wajib_bebas(tx, i.dataset_id)?;
    let nama = i.name.trim();
    if nama.is_empty() {
        return Err("Nama kolom wajib diisi.".into());
    }
    let ada = daftar(tx, i.dataset_id)?;
    if ada.iter().any(|k| Some(k.id) != i.id && padat(&k.name) == padat(nama)) {
        return Err(format!("Kolom bernama {nama} sudah ada."));
    }
    let (list, level) = if i.data_type == "list" {
        let list = i.list_id.ok_or("Pilih daftar acuan untuk kolom ini.")?;
        let (_, level) = ref_list_service::acuan_dataset(tx, Some(list), i.list_level.as_deref())?;
        if level == "total" {
            return Err("Pilih daftar acuan yang punya baris.".into());
        }
        (Some(list), Some(level))
    } else {
        (None, None)
    };
    let (satuan, definisi) = (rapi(&i.unit), rapi(&i.definition));

    let id = match i.id {
        None => {
            // Kode kolom yang diarsipkan masih terpakai, jadi diberi akhiran.
            let dasar = kode_kolom(i.code.as_deref().unwrap_or(nama));
            let mut kode = dasar.clone();
            let mut n = 2;
            while tx
                .query_row("SELECT 1 FROM record_column WHERE dataset_id = ?1 AND code = ?2", params![i.dataset_id, kode], |_| Ok(()))
                .optional()
                .map_err(err)?
                .is_some()
            {
                kode = format!("{dasar}_{n}");
                n += 1;
            }
            tx.execute(
                "INSERT INTO record_column (dataset_id, code, name, definition, data_type, unit, list_id, list_level, is_required, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9,
                         (SELECT COALESCE(MAX(sort_order), 0) + 1 FROM record_column WHERE dataset_id = ?1))",
                params![i.dataset_id, kode, nama, definisi, i.data_type, satuan, list, level, i.is_required],
            )
            .map_err(|e| format!("Gagal menambah kolom {nama}: {e}"))?;
            tx.last_insert_rowid()
        }
        Some(id) => {
            let lama = ada.iter().find(|k| k.id == id).ok_or("Kolom tidak ditemukan.")?;
            // Bilangan bulat selalu sah sebagai desimal, jadi perluasan ini boleh kapan saja.
            let diperluas = lama.data_type == "integer" && i.data_type == "decimal" && !i.is_key;
            if diperluas {
                tx.execute(
                    "UPDATE variable SET data_type = 'decimal' WHERE id IN (SELECT variable_id FROM recap WHERE column_id = ?1)",
                    [id],
                )
                .map_err(err)?;
            }
            let beda_tipe = !diperluas
                && (lama.data_type != i.data_type || lama.list_id != list || lama.list_level != level);
            if beda_tipe && (lama.peran("group") || kolom_berisi(tx, i.dataset_id, id)?) {
                return Err(format!("Tipe kolom {} tidak bisa diganti karena sudah berisi. Buat kolom baru.", lama.name));
            }
            if beda_tipe && kolom_dipakai_rekap(tx, id)?.is_some() {
                return Err(format!("Tipe kolom {} tidak bisa diganti karena dipakai rekap.", lama.name));
            }
            tx.execute(
                "UPDATE record_column SET name = ?1, definition = ?2, data_type = ?3, unit = ?4, list_id = ?5,
                        list_level = ?6, is_required = ?7 WHERE id = ?8",
                params![nama, definisi, i.data_type, satuan, list, level, i.is_required || lama.peran("group"), id],
            )
            .map_err(|e| format!("Gagal mengubah kolom {nama}: {e}"))?;
            id
        }
    };
    let lama = ada.iter().find(|k| k.id == id);
    let ditandai = lama.is_some_and(|k| k.is_personal);
    if i.is_personal != ditandai {
        atur_pribadi(tx, i.dataset_id, id, i.is_personal, oleh)?;
    }
    if i.is_key != lama.is_some_and(|k| k.peran("key")) {
        atur_pengenal(tx, i.dataset_id, id, i.is_key)?;
    }
    let baru = daftar(tx, i.dataset_id)?.into_iter().find(|k| k.id == id).ok_or("Kolom tidak ditemukan.")?;
    if lama != Some(&baru) {
        let (action, sebelum) = lama.map_or(("create", None), |l| ("update", Some(ringkas(l))));
        catat(tx, id, i.dataset_id, action, sebelum.as_deref(), Some(&ringkas(&baru)), batch, oleh)?;
    }
    Ok(id)
}

fn kolom_berisi(conn: &Connection, ds: i64, id: i64) -> Result<bool, String> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM record WHERE dataset_id = ?1 AND json_type(data_json, ?2) IS NOT NULL)",
        params![ds, format!("$.\"{id}\"")],
        |r| r.get(0),
    )
    .map_err(err)
}

fn kolom_dipakai_rekap(conn: &Connection, id: i64) -> Result<Option<String>, String> {
    conn.query_row(
        "SELECT v.name FROM recap r JOIN variable v ON v.id = r.variable_id
         WHERE v.archived_at IS NULL AND ?1 IN (r.column_id, r.filter_column_id) LIMIT 1",
        [id],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

/// Tandai kolom sebagai data pribadi. Tanda pada kolom yang sudah berisi tidak bisa dicabut.
fn atur_pribadi(tx: &Transaction, ds: i64, id: i64, jadi: bool, oleh: &str) -> Result<(), String> {
    let kolom = daftar(tx, ds)?;
    let k = kolom.iter().find(|k| k.id == id).ok_or("Kolom tidak ditemukan.")?;
    if !jadi && kolom_berisi(tx, ds, id)? {
        return Err(format!("Tanda pribadi pada {} tidak bisa dicabut karena kolomnya sudah berisi.", k.name));
    }
    if jadi && k.peran("group") {
        return Err(format!("{} menentukan rincian rekap, jadi tidak bisa ditandai pribadi.", k.name));
    }
    if jadi {
        let saringan: Option<String> = tx
            .query_row(
                "SELECT v.name FROM recap r JOIN variable v ON v.id = r.variable_id
                 WHERE v.archived_at IS NULL AND r.filter_column_id = ?1 LIMIT 1",
                [id],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        if let Some(r) = saringan {
            return Err(format!("{} menjadi saringan rekap {r}. Arsipkan rekapnya dulu.", k.name));
        }
    }
    tx.execute("UPDATE record_column SET is_personal = ?1 WHERE id = ?2", params![jadi, id]).map_err(err)?;
    if jadi {
        personal_service::terapkan_tanda(tx, ds, id, oleh)?;
    }
    Ok(())
}

/// Jadikan kolom pengenal, atau lepas. Isinya harus lengkap dan tidak kembar di setiap periode.
fn atur_pengenal(tx: &Transaction, ds: i64, id: i64, jadi: bool) -> Result<(), String> {
    if jadi {
        let kolom = daftar(tx, ds)?;
        let k = kolom.iter().find(|k| k.id == id).ok_or("Kolom tidak ditemukan.")?;
        if !matches!(k.data_type.as_str(), "text" | "integer") {
            return Err("Pengenal harus kolom teks atau bilangan bulat, misalnya nomor register.".into());
        }
        if let Some(lain) = pengenal(&kolom) {
            return Err(format!("Dataset ini sudah memakai {} sebagai pengenal. Lepas dulu.", lain.name));
        }
        let baris: Vec<(i64, String, String)> = tx
            .prepare("SELECT id, period_value, data_json FROM record WHERE dataset_id = ?1 AND erased_at IS NULL")
            .map_err(err)?
            .query_map([ds], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(err)?
            .collect::<Result<_, _>>()
            .map_err(err)?;
        let mut ada = HashSet::new();
        for (rid, periode, isi) in baris {
            let isi: Isi = serde_json::from_str(&isi).map_err(|e| e.to_string())?;
            let nilai = isi.get(&k.kunci()).map(teks_nilai).ok_or_else(|| {
                format!("Kolom {} belum bisa menjadi pengenal: ada baris yang belum mengisinya.", k.name)
            })?;
            if !ada.insert((periode, nilai.to_lowercase())) {
                return Err(format!("Kolom {} belum bisa menjadi pengenal: {nilai} dipakai lebih dari satu baris.", k.name));
            }
            tx.execute("UPDATE record SET record_key = ?1 WHERE id = ?2", params![nilai, rid]).map_err(err)?;
        }
    } else {
        tx.execute("UPDATE record SET record_key = NULL WHERE dataset_id = ?1", [ds]).map_err(err)?;
    }
    tx.execute(
        "UPDATE record_column SET role = CASE WHEN ?1 THEN 'key' END, is_required = is_required OR ?1 WHERE id = ?2",
        params![jadi, id],
    )
    .map_err(err)?;
    Ok(())
}

/// Sembunyikan kolom. Isinya tetap tersimpan di setiap baris.
pub fn arsipkan(conn: &mut Connection, id: i64, oleh: &str) -> Result<(), String> {
    let tx = conn.transaction().map_err(err)?;
    let ds: i64 = tx
        .query_row("SELECT dataset_id FROM record_column WHERE id = ?1 AND archived_at IS NULL", [id], |r| r.get(0))
        .optional()
        .map_err(err)?
        .ok_or("Kolom tidak ditemukan.")?;
    let kolom = daftar(&tx, ds)?;
    let k = kolom.iter().find(|k| k.id == id).ok_or("Kolom tidak ditemukan.")?;
    if k.peran("group") {
        return Err(format!("Kolom {} menentukan rincian rekap, jadi tidak bisa diarsipkan.", k.name));
    }
    if k.peran("key") {
        return Err(format!("{} menjadi pengenal baris. Lepas dulu lewat Ubah, lalu arsipkan.", k.name));
    }
    if let Some(r) = kolom_dipakai_rekap(&tx, id)? {
        return Err(format!("Kolom {} dipakai rekap {r}. Arsipkan rekapnya dulu.", k.name));
    }
    let batch = buat_batch(&tx, "manual", Some("Arsipkan kolom"), oleh)?;
    tx.execute("UPDATE record_column SET archived_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1", [id])
        .map_err(err)?;
    catat(&tx, id, ds, "archive", Some(&k.name), None, batch, oleh)?;
    tx.commit().map_err(err)
}

// ── Membaca isi sel ──────────────────────────────────────────────────────────

/// 12.0 dari Excel ditulis "12", bukan "12.0".
pub fn teks_nilai(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{f:.0}"),
            _ => n.to_string(),
        },
        Value::Null => String::new(),
        lain => lain.to_string(),
    }
}

/// Angka gaya Indonesia atau polos: "Rp 1.500.000,50", "1.500", "2,5", "12.75".
/// Titik yang memisahkan tepat tiga angka dibaca sebagai pemisah ribuan.
fn baca_angka(t: &str) -> Option<f64> {
    let t = t.trim();
    let t = t.strip_prefix("Rp").or_else(|| t.strip_prefix("rp")).unwrap_or(t);
    let t = t.trim_start_matches('.').replace([' ', '\u{a0}'], "");
    let t = t.strip_suffix(",-").unwrap_or(&t);
    let (tanda, polos) = t.strip_prefix('-').map_or((1.0, t), |s| (-1.0, s));
    if polos.is_empty() || !polos.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') {
        return None;
    }
    let ribuan = |t: &str, pemisah: char| {
        let mut b = t.split(pemisah);
        b.next().is_some_and(|a| (1..=3).contains(&a.len())) && b.all(|x| x.len() == 3)
    };
    let polos = match (polos.contains('.'), polos.matches(',').count()) {
        (true, 0) if ribuan(polos, '.') => polos.replace('.', ""),
        (_, 0) => polos.to_string(),
        (_, 1) => {
            let (bulat, desimal) = polos.split_once(',')?;
            if desimal.contains('.') || (bulat.contains('.') && !ribuan(bulat, '.')) {
                return None;
            }
            format!("{}.{desimal}", bulat.replace('.', ""))
        }
        _ => return None,
    };
    polos.parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| n * tanda)
}

/// "2026-03-15", "15/03/2026", atau "15-3-2026" menjadi TTTT-BB-HH.
fn baca_tanggal(t: &str) -> Option<String> {
    let t = t.trim().split(['T', ' ']).next()?;
    let b: Vec<&str> = t.split(['-', '/', '.']).collect();
    let [a, m, z] = b.as_slice() else { return None };
    let (y, m, d) = if a.len() == 4 { (*a, *m, *z) } else if z.len() == 4 { (*z, *m, *a) } else { return None };
    let (y, m, d): (u32, u32, u32) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    let kabisat = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let akhir = match m {
        2 => 28 + kabisat as u32,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    (1..=akhir).contains(&d).then(|| format!("{y:04}-{m:02}-{d:02}"))
}

/// Isi sel yang belum bisa disimpan.
pub enum Salah {
    Pesan(String),
    /// Nama yang belum ada di daftar acuan kolomnya.
    NamaBaru(String),
}

pub struct Pembaca {
    acuan: HashMap<i64, (String, Vec<BarisAcuan>)>,
    cocok: HashMap<(i64, String), Option<i64>>,
}

impl Pembaca {
    pub fn baru(conn: &Connection, kolom: &[Kolom]) -> Result<Self, String> {
        let mut acuan = HashMap::new();
        for k in kolom {
            if let (Some(l), Some(t)) = (k.list_id, &k.list_level) {
                acuan.insert(k.id, (ref_list_service::jenis(conn, l)?, ref_list_service::baris_tingkat(conn, l, t)?));
            }
        }
        Ok(Self { acuan, cocok: HashMap::new() })
    }

    /// Nilai siap simpan; `None` bila selnya kosong.
    pub fn baca(&mut self, k: &Kolom, v: &Value) -> Result<Option<Value>, Salah> {
        let teks = teks_nilai(v).split_whitespace().collect::<Vec<_>>().join(" ");
        if teks.is_empty() {
            return Ok(None);
        }
        let salah = |harus: &str| Salah::Pesan(format!("{} berisi “{teks}”, seharusnya {harus}", k.name));
        Ok(Some(match k.data_type.as_str() {
            "integer" | "decimal" => {
                let n = match v {
                    Value::Number(n) => n.as_f64(),
                    _ => baca_angka(&teks),
                }
                .ok_or_else(|| salah("angka"))?;
                if k.data_type == "decimal" && n.fract() != 0.0 {
                    json!(n)
                } else if n.fract() == 0.0 && n.abs() < 9e15 {
                    json!(n as i64)
                } else {
                    return Err(salah("bilangan bulat"));
                }
            }
            "date" => json!(baca_tanggal(&teks).ok_or_else(|| salah("tanggal, misalnya 2026-03-15"))?),
            "boolean" => match teks.to_lowercase().as_str() {
                "ya" | "y" | "ada" | "true" | "1" => json!("Ya"),
                "tidak" | "t" | "tidak ada" | "false" | "0" => json!("Tidak"),
                _ => return Err(salah("Ya atau Tidak")),
            },
            "list" => {
                let (jenis, baris) = &self.acuan[&k.id];
                let id = *self.cocok.entry((k.id, teks.clone())).or_insert_with(|| {
                    ref_list_service::cocok_baris(baris, jenis, std::slice::from_ref(&teks))[0].unit_id
                });
                json!(id.ok_or(Salah::NamaBaru(teks))?)
            }
            // Excel hanya menyimpan 15 angka pertama, jadi nomor seperti NIP sudah berubah di berkasnya.
            _ if v.as_f64().is_some_and(|n| n.abs() >= 1e15) => {
                return Err(Salah::Pesan(format!(
                    "{} terbaca sebagai angka, sehingga ujungnya bisa dibulatkan Excel. Ubah format kolomnya menjadi Teks dan isi ulang nomornya",
                    k.name
                )))
            }
            _ => json!(teks),
        }))
    }
}

/// Isi siap tampil: id baris daftar acuan diganti namanya.
pub struct Penampil(HashMap<i64, String>);

impl Penampil {
    pub fn baru(conn: &Connection, kolom: &[Kolom]) -> Result<Self, String> {
        let mut nama = HashMap::new();
        for l in kolom.iter().filter_map(|k| k.list_id).collect::<HashSet<_>>() {
            let baris: Vec<(i64, String)> = conn
                .prepare("SELECT id, name FROM ref_unit WHERE list_id = ?1")
                .map_err(err)?
                .query_map([l], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(err)?
                .collect::<Result<_, _>>()
                .map_err(err)?;
            nama.extend(baris);
        }
        Ok(Self(nama))
    }

    pub fn nilai(&self, k: &Kolom, isi: &Isi) -> Option<Value> {
        let v = isi.get(&k.kunci())?;
        if k.data_type == "list" {
            return v.as_i64().and_then(|id| self.0.get(&id)).map(|n| json!(n));
        }
        Some(v.clone())
    }

    pub fn teks(&self, k: &Kolom, isi: &Isi) -> Option<String> {
        self.nilai(k, isi).map(|v| teks_nilai(&v))
    }
}

/// Tipe yang paling pas untuk isi kolom berkas. Angka berawalan nol dan angka sangat panjang tetap
/// teks karena biasanya kode.
pub fn tebak_tipe(isi: &[&Value]) -> &'static str {
    let isi: Vec<&Value> = isi.iter().copied().filter(|v| !teks_nilai(v).trim().is_empty()).collect();
    if isi.is_empty() {
        return "text";
    }
    let teks = |v: &Value| teks_nilai(v).trim().to_string();
    let kode = |t: &str| (t.len() > 1 && t.starts_with('0') && !t.contains([',', '.'])) || t.len() > 15;
    let angka: Option<Vec<f64>> = isi
        .iter()
        .map(|v| match v {
            Value::Number(n) => n.as_f64(),
            _ => Some(teks(v)).filter(|t| !kode(t)).and_then(|t| baca_angka(&t)),
        })
        .collect();
    if let Some(n) = angka {
        return if n.iter().all(|n| n.fract() == 0.0) { "integer" } else { "decimal" };
    }
    if isi.iter().all(|v| v.is_string() && baca_tanggal(&teks(v)).is_some()) {
        return "date";
    }
    if isi.iter().all(|v| matches!(teks(v).to_lowercase().as_str(), "ya" | "tidak")) {
        return "boolean";
    }
    "text"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angka_gaya_indonesia() {
        for (t, n) in [
            ("1.500.000", 1_500_000.0),
            ("Rp 1.500.000,50", 1_500_000.5),
            ("Rp. 250.000,-", 250_000.0),
            ("1.500", 1500.0),
            ("2,5", 2.5),
            ("12.75", 12.75),
            ("-3", -3.0),
        ] {
            assert_eq!(baca_angka(t), Some(n), "{t}");
        }
        for t in ["", "12 unit", "1,2,3", "1.50,2", "-", "."] {
            assert_eq!(baca_angka(t), None, "{t}");
        }
    }

    #[test]
    fn tanggal_dirapikan_dan_yang_mustahil_ditolak() {
        assert_eq!(baca_tanggal("15/3/2026").as_deref(), Some("2026-03-15"));
        assert_eq!(baca_tanggal("2024-02-29T00:00:00").as_deref(), Some("2024-02-29"));
        assert_eq!(baca_tanggal("2026-02-29"), None);
        assert_eq!(baca_tanggal("A/3/2026"), None);
    }

    #[test]
    fn tipe_ditebak_dari_isi() {
        let t = |v: Vec<Value>| tebak_tipe(&v.iter().collect::<Vec<_>>());
        assert_eq!(t(vec![json!(1.0), json!("2.500"), Value::Null]), "integer");
        assert_eq!(t(vec![json!(1.5), json!(2)]), "decimal");
        assert_eq!(t(vec![json!("001"), json!("002")]), "text");
        assert_eq!(t(vec![json!("2026-01-02"), json!("3/4/2026")]), "date");
        assert_eq!(t(vec![json!("Ya"), json!("tidak")]), "boolean");
        assert_eq!(t(vec![json!("Baik"), json!(3)]), "text");
        assert_eq!(t(vec![Value::Null]), "text");
    }
}
