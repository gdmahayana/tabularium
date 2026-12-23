// SPDX-License-Identifier: AGPL-3.0-only
//! Daftar acuan: apa yang diwakili satu baris dataset. Spesifikasi: `docs/spec/dataset-umum.md`.
//!
//! Wilayah hanya salah satu daftar. Daftar umum (OPD, sekolah, pasar, ...) dibuat pengguna dan
//! punya satu baris total sebagai induk, sehingga penjumlahan indikator berlaku sama untuk semua
//! daftar. Dataset tanpa acuan memakai satu baris tetap, id 0.
//!
//! AREA BERISIKO: menulis ref_list dan ref_unit. Butuh tinjauan manusia.
use crate::database::audit::{buat_batch, catat_audit, EntriAudit};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// Daftar bawaan untuk dataset tanpa acuan. Id-nya sama dengan id satu-satunya barisnya.
pub const TUNGGAL: i64 = 0;
pub const WILAYAH: i64 = 1;

#[derive(Debug, Clone, Serialize)]
pub struct DaftarAcuan {
    pub id: i64,
    pub name: String,
    /// wilayah | tunggal | umum
    pub kind: String,
    /// Banyaknya baris yang masih berlaku (tanpa baris total).
    pub jumlah: i64,
    /// Banyaknya kecamatan (daftar wilayah saja).
    pub kecamatan: i64,
    /// Daftar tujuan dan tingkat barisnya, bila daftar ini dihubungkan.
    pub link_list_id: Option<i64>,
    pub link_level: Option<String>,
    /// Baris yang belum dihubungkan (selalu 0 bila daftarnya tidak dihubungkan).
    pub belum_terhubung: i64,
    /// Dataset yang memakai daftar ini.
    pub dataset: i64,
}

/// Satu baris yang bisa diisi di sebuah dataset.
#[derive(Debug, Clone, Serialize)]
pub struct BarisAcuan {
    pub id: i64,
    pub code: Option<String>,
    pub name: String,
    pub induk: Option<String>,
    /// Nama yang pasti berbeda dari baris lain; dipakai di templat Excel.
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Cocok {
    pub source_name: String,
    pub unit_id: Option<i64>,
    pub unit_name: Option<String>,
    /// persis | normalisasi | tidak_cocok
    pub match_kind: String,
}

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

pub fn daftar(conn: &Connection) -> Result<Vec<DaftarAcuan>, String> {
    conn.prepare(
        "SELECT l.id, l.name, l.kind,
                (SELECT count(*) FROM ref_unit u
                 WHERE u.list_id = l.id AND u.level IN ('desa','item') AND u.valid_to IS NULL),
                (SELECT count(*) FROM ref_unit u
                 WHERE u.list_id = l.id AND u.level = 'kecamatan' AND u.valid_to IS NULL),
                l.link_list_id, l.link_level,
                (SELECT count(*) FROM ref_unit u
                 WHERE u.list_id = l.id AND u.level = 'item' AND u.valid_to IS NULL
                   AND u.link_unit_id IS NULL AND l.link_list_id IS NOT NULL),
                (SELECT count(*) FROM dataset d WHERE d.list_id = l.id
                    OR d.id IN (SELECT c.dataset_id FROM record_column c WHERE c.list_id = l.id))
         FROM ref_list l ORDER BY l.kind = 'umum', l.name",
    )
    .map_err(err)?
    .query_map([], |r| {
        Ok(DaftarAcuan {
            id: r.get(0)?,
            name: r.get(1)?,
            kind: r.get(2)?,
            jumlah: r.get(3)?,
            kecamatan: r.get(4)?,
            link_list_id: r.get(5)?,
            link_level: r.get(6)?,
            belum_terhubung: r.get(7)?,
            dataset: r.get(8)?,
        })
    })
    .map_err(err)?
    .collect::<Result<_, _>>()
    .map_err(err)
}

pub fn jenis(conn: &Connection, list_id: i64) -> Result<String, String> {
    conn.query_row("SELECT kind FROM ref_list WHERE id = ?1", [list_id], |r| r.get(0))
        .optional()
        .map_err(err)?
        .ok_or_else(|| "Daftar acuan tidak ditemukan.".to_string())
}

/// Daftar dan tingkat baris untuk dataset baru. Bawaan: wilayah tingkat desa.
pub fn acuan_dataset(
    conn: &Connection,
    list_id: Option<i64>,
    row_level: Option<&str>,
) -> Result<(i64, String), String> {
    let list = list_id.unwrap_or(WILAYAH);
    let level = match jenis(conn, list)?.as_str() {
        "tunggal" => "total",
        "umum" => "item",
        _ => match row_level.unwrap_or("desa") {
            l @ ("desa" | "kecamatan") => l,
            l => return Err(format!("Tingkat wilayah '{l}' tidak dikenal.")),
        },
    };
    Ok((list, level.to_string()))
}

/// Huruf dan angka saja, huruf kecil: "Dinas  Kesehatan" sama dengan "dinas kesehatan".
pub(crate) fn padat(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn rapikan(nama: &[String]) -> Vec<String> {
    nama.iter()
        .map(|n| n.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|n| !n.is_empty())
        .collect()
}

fn catat(tx: &Transaction, tabel: &str, id: i64, nama: &str, batch: i64, oleh: &str) -> Result<(), String> {
    catat_audit(
        tx,
        &EntriAudit {
            entity_type: tabel,
            entity_id: id,
            dataset_id: None,
            action: "create",
            field: None,
            old_value: None,
            new_value: Some(nama),
            reason: None,
            batch_id: Some(batch),
            changed_by: oleh,
        },
    )
}

/// Buat daftar umum beserta baris-barisnya. Nama ganda ditolak supaya tidak ada baris yang hilang
/// tanpa diketahui.
pub fn buat(conn: &mut Connection, nama: &str, baris: &[String], oleh: &str) -> Result<i64, String> {
    let tx = conn.transaction().map_err(err)?;
    let batch = buat_batch(&tx, "manual", Some(&format!("Buat daftar acuan {}", nama.trim())), oleh)?;
    let id = buat_tx(&tx, nama, baris, batch, oleh)?;
    tx.commit().map_err(err)?;
    Ok(id)
}

/// Seperti [buat], di dalam transaksi dan batch pemanggil.
pub(crate) fn buat_tx(tx: &Transaction, nama: &str, baris: &[String], batch: i64, oleh: &str) -> Result<i64, String> {
    let nama = nama.trim();
    if nama.is_empty() {
        return Err("Nama daftar wajib diisi, misalnya OPD atau Sekolah.".into());
    }
    let baris = rapikan(baris);
    if baris.is_empty() {
        return Err("Isi minimal satu nama di daftar.".into());
    }
    let mut ada = HashSet::new();
    let ganda: Vec<&str> = baris.iter().filter(|b| !ada.insert(padat(b))).map(String::as_str).collect();
    if !ganda.is_empty() {
        return Err(format!("Nama ini ditulis lebih dari sekali: {}.", ganda.join(", ")));
    }
    tx.execute("INSERT INTO ref_list (name, kind) VALUES (?1, 'umum')", [nama]).map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            format!("Daftar bernama {nama} sudah ada.")
        } else {
            err(e)
        }
    })?;
    let id = tx.last_insert_rowid();
    catat(tx, "ref_list", id, nama, batch, oleh)?;
    tx.execute(
        "INSERT INTO ref_unit (list_id, name, level) VALUES (?1, ?2, 'total')",
        params![id, format!("Semua {nama}")],
    )
    .map_err(err)?;
    sisipkan(tx, id, &baris, batch, oleh)?;
    Ok(id)
}

fn sisipkan(tx: &Transaction, list_id: i64, baris: &[String], batch: i64, oleh: &str) -> Result<(), String> {
    for b in baris {
        tx.execute(
            "INSERT INTO ref_unit (list_id, name, level, parent_id)
             VALUES (?1, ?2, 'item', (SELECT id FROM ref_unit WHERE list_id = ?1 AND level = 'total'))",
            params![list_id, b],
        )
        .map_err(|e| format!("Gagal menambah {b}: {e}"))?;
        catat(tx, "ref_unit", tx.last_insert_rowid(), b, batch, oleh)?;
    }
    Ok(())
}

/// Tambah nama ke daftar umum. Nama yang sudah ada dilewati.
pub fn tambah_baris(conn: &mut Connection, list_id: i64, baris: &[String], oleh: &str) -> Result<usize, String> {
    let tx = conn.transaction().map_err(err)?;
    let batch = buat_batch(&tx, "manual", Some("Tambah baris daftar acuan"), oleh)?;
    let n = tambah_baris_tx(&tx, list_id, baris, batch, oleh)?;
    if n > 0 {
        tx.commit().map_err(err)?;
    }
    Ok(n)
}

/// Seperti [tambah_baris], di dalam transaksi dan batch pemanggil.
pub(crate) fn tambah_baris_tx(tx: &Transaction, list_id: i64, baris: &[String], batch: i64, oleh: &str) -> Result<usize, String> {
    if jenis(tx, list_id)? != "umum" {
        return Err("Baris baru hanya bisa ditambahkan ke daftar buatan sendiri.".into());
    }
    let mut ada: HashSet<String> = tx
        .prepare("SELECT name FROM ref_unit WHERE list_id = ?1 AND level = 'item'")
        .map_err(err)?
        .query_map([list_id], |r| r.get::<_, String>(0))
        .map_err(err)?
        .map(|n| n.map(|n| padat(&n)))
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let baru: Vec<String> = rapikan(baris).into_iter().filter(|b| ada.insert(padat(b))).collect();
    sisipkan(tx, list_id, &baru, batch, oleh)?;
    Ok(baru.len())
}

pub fn acuan(conn: &Connection, dataset_id: i64) -> Result<(i64, String), String> {
    conn.query_row("SELECT list_id, row_level FROM dataset WHERE id = ?1", [dataset_id], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })
    .optional()
    .map_err(err)?
    .ok_or_else(|| "Dataset tidak ditemukan.".to_string())
}

/// Baris yang mewakili seluruh daftar: kabupaten/kota untuk wilayah, baris total untuk lainnya.
pub fn total(conn: &Connection, list_id: i64) -> Result<Option<(i64, String)>, String> {
    conn.query_row(
        "SELECT id, name FROM ref_unit
         WHERE list_id = ?1 AND level IN ('kabupaten','total') AND valid_to IS NULL
         ORDER BY code IS NULL, code, id LIMIT 1",
        [list_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .map_err(err)
}

/// "Kabupaten X" atau "Kota X" untuk total daftar wilayah; daftar lain memakai namanya apa adanya.
pub fn nama_lengkap(conn: &Connection, unit: i64, nama: &str) -> Result<String, String> {
    let (level, kode): (String, Option<String>) = conn
        .query_row("SELECT level, code FROM ref_unit WHERE id = ?1", [unit], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?;
    if level != "kabupaten" || nama.starts_with("Kabupaten ") || nama.starts_with("Kota ") {
        return Ok(nama.to_string());
    }
    // Kode kota Kemendagri memakai angka 71 ke atas.
    let angka: String = kode.unwrap_or_default().chars().filter(char::is_ascii_digit).collect();
    let kota = angka.as_bytes().get(2).is_some_and(|b| *b >= b'7');
    Ok(format!("{} {nama}", if kota { "Kota" } else { "Kabupaten" }))
}

/// Baris tepat di bawah total: kecamatan untuk wilayah, setiap baris untuk daftar umum.
pub fn rincian(conn: &Connection, total: i64) -> Result<Vec<(i64, String)>, String> {
    conn.prepare(
        "SELECT id, name FROM ref_unit WHERE parent_id = ?1 AND valid_to IS NULL
         ORDER BY code IS NULL, code, name",
    )
    .map_err(err)?
    .query_map([total], |r| Ok((r.get(0)?, r.get(1)?)))
    .map_err(err)?
    .collect::<Result<_, _>>()
    .map_err(err)
}

/// Daftar yang dipakai variabel pembangun indikator. Yang pertama menentukan rinciannya; daftar
/// tanpa acuan selalu terakhir karena hanya punya total, dan daftar yang dihubungkan sesudah
/// daftar tujuannya karena bisa direkap menurut tujuannya.
pub fn acuan_indikator(conn: &Connection, indicator_id: i64) -> Result<Vec<i64>, String> {
    conn.prepare(
        "SELECT DISTINCT d.list_id FROM indicator_variable iv
         JOIN variable v ON v.id = iv.variable_id JOIN dataset d ON d.id = v.dataset_id
         JOIN ref_list l ON l.id = d.list_id
         WHERE iv.indicator_id = ?1 ORDER BY d.list_id = 0, l.link_list_id IS NOT NULL, d.list_id",
    )
    .map_err(err)?
    .query_map([indicator_id], |r| r.get(0))
    .map_err(err)?
    .collect::<Result<_, _>>()
    .map_err(err)
}

/// Baris di daftar `tujuan` yang setara dengan `unit`: dirinya sendiri bila daftarnya sama, atau
/// total daftar itu bila `unit` juga sebuah total. Bila daftar `tujuan` dihubungkan ke daftar
/// `unit`, padanannya `unit` itu sendiri: nilainya rekap semua baris yang terhubung ke sana. Selain
/// itu tidak ada, sehingga pegawai per OPD tidak pernah tercampur dengan penduduk per kecamatan.
pub fn setara(conn: &Connection, unit: i64, tujuan: i64) -> Result<Option<i64>, String> {
    let asal: Option<i64> = conn
        .query_row("SELECT list_id FROM ref_unit WHERE id = ?1", [unit], |r| r.get(0))
        .optional()
        .map_err(err)?;
    match asal {
        Some(l) if l == tujuan => Ok(Some(unit)),
        Some(l) if total(conn, l)?.is_some_and(|t| t.0 == unit) => Ok(total(conn, tujuan)?.map(|t| t.0)),
        Some(l) if tujuan_hubungan(conn, tujuan)?.is_some_and(|t| t.0 == l) => Ok(Some(unit)),
        _ => Ok(None),
    }
}

/// Yang bisa dihitung dari sebuah daftar: kode, sebutan, dan syarat barisnya. Desa tanpa keterangan
/// jenis dianggap desa, sama seperti di halaman daftarnya.
const JENIS_HITUNG: [(&str, &str, &str); 5] = [
    ("desa_kelurahan", "Desa dan kelurahan", "u.level = 'desa'"),
    ("desa", "Desa saja", "u.level = 'desa' AND u.village_type IS NOT 'kelurahan'"),
    ("kelurahan", "Kelurahan saja", "u.level = 'desa' AND u.village_type = 'kelurahan'"),
    ("kecamatan", "Kecamatan", "u.level = 'kecamatan'"),
    ("item", "Semua baris", "u.level = 'item'"),
];

fn jenis_hitung(kode: &str) -> Result<(&'static str, &'static str), String> {
    JENIS_HITUNG
        .iter()
        .find(|j| j.0 == kode)
        .map(|j| (j.1, j.2))
        .ok_or_else(|| format!("Jenis baris '{kode}' tidak dikenal."))
}

/// Satu pilihan "jumlah baris" untuk rumus indikator.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PilihanHitung {
    pub list_id: i64,
    pub list_name: String,
    pub unit_kind: String,
    pub label: String,
    /// Banyaknya baris yang berlaku sekarang di seluruh daftar.
    pub jumlah: i64,
}

pub fn pilihan_hitung(conn: &Connection) -> Result<Vec<PilihanHitung>, String> {
    let mut hasil = Vec::new();
    for d in daftar(conn)?.into_iter().filter(|d| d.kind != "tunggal") {
        for (kode, label, syarat) in JENIS_HITUNG.iter().filter(|j| (j.0 == "item") == (d.kind == "umum")) {
            let jumlah = conn
                .query_row(
                    &format!("SELECT count(*) FROM ref_unit u WHERE u.list_id = ?1 AND u.valid_to IS NULL AND {syarat}"),
                    [d.id],
                    |r| r.get(0),
                )
                .map_err(err)?;
            hasil.push(PilihanHitung {
                list_id: d.id,
                list_name: d.name.clone(),
                unit_kind: kode.to_string(),
                label: label.to_string(),
                jumlah,
            });
        }
    }
    Ok(hasil)
}

/// Tolak hitungan yang tidak ada di daftarnya, misalnya kecamatan di daftar OPD.
pub fn periksa_hitungan(conn: &Connection, list: i64, unit_kind: &str) -> Result<(), String> {
    let (label, _) = jenis_hitung(unit_kind)?;
    let sah = match jenis(conn, list)?.as_str() {
        "wilayah" => unit_kind != "item",
        "umum" => unit_kind == "item",
        _ => false,
    };
    if sah { Ok(()) } else { Err(format!("\"{label}\" tidak bisa dihitung dari daftar acuan ini.")) }
}

/// Sebutan hitungan untuk metadata: "Jumlah baris Wilayah (Desa dan kelurahan)".
pub fn sebutan_hitungan(conn: &Connection, list: i64, unit_kind: &str) -> Result<String, String> {
    let nama: String =
        conn.query_row("SELECT name FROM ref_list WHERE id = ?1", [list], |r| r.get(0)).map_err(err)?;
    Ok(format!("Jumlah baris {nama} ({})", jenis_hitung(unit_kind)?.0))
}

/// Banyaknya baris daftar `list` di bawah `unit`, termasuk `unit` itu sendiri dan baris yang
/// terhubung ke sana. Hanya baris yang masih berlaku yang dihitung. Kosong bila daftarnya belum
/// berisi, tidak sepadan dengan `unit`, atau `unit` lebih rinci daripada yang dihitung (banyaknya
/// kecamatan di satu desa); nol berarti memang tidak ada, misalnya kecamatan tanpa kelurahan.
pub fn banyak_baris(conn: &Connection, unit: i64, list: i64, unit_kind: &str) -> Result<Option<i64>, String> {
    let (_, syarat) = jenis_hitung(unit_kind)?;
    let Some(unit) = setara(conn, unit, list)? else { return Ok(None) };
    let (level, berisi): (String, bool) = conn
        .query_row(
            "SELECT level, EXISTS (SELECT 1 FROM ref_unit WHERE list_id = ?2 AND valid_to IS NULL
                                     AND level IN ('kecamatan','desa','item'))
             FROM ref_unit WHERE id = ?1",
            [unit, list],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(err)?;
    if !berisi || (unit_kind == "kecamatan" && level == "desa") {
        return Ok(None);
    }
    conn.query_row(
        &format!(
            "WITH RECURSIVE sub(id) AS (
                 SELECT ?1 UNION ALL SELECT a.id FROM ref_unit a JOIN sub s ON a.parent_id = s.id)
             SELECT count(*) FROM ref_unit u
             WHERE u.list_id = ?2 AND u.valid_to IS NULL AND {syarat}
               AND (u.id IN (SELECT id FROM sub) OR u.link_unit_id IN (SELECT id FROM sub))"
        ),
        [unit, list],
        |r| r.get(0),
    )
    .map(Some)
    .map_err(err)
}

/// Daftar tujuan dan tingkat barisnya, bila daftar ini dihubungkan.
pub fn tujuan_hubungan(conn: &Connection, list_id: i64) -> Result<Option<(i64, String)>, String> {
    conn.query_row(
        "SELECT link_list_id, link_level FROM ref_list WHERE id = ?1 AND link_list_id IS NOT NULL",
        [list_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .map_err(err)
}

/// Baris yang masih berlaku dan bisa diisi di dataset ini, urut kode lalu nama.
pub fn baris_dataset(conn: &Connection, dataset_id: i64) -> Result<Vec<BarisAcuan>, String> {
    let (list, level) = acuan(conn, dataset_id)?;
    baris_tingkat(conn, list, &level)
}

/// Baris satu tingkat di sebuah daftar yang masih berlaku, urut kode lalu nama.
pub fn baris_tingkat(conn: &Connection, list: i64, level: &str) -> Result<Vec<BarisAcuan>, String> {
    let mut hasil: Vec<BarisAcuan> = conn
        .prepare(
            "SELECT u.id, u.code, u.name, CASE WHEN u.level = 'desa' THEN p.name END
             FROM ref_unit u LEFT JOIN ref_unit p ON p.id = u.parent_id
             WHERE u.list_id = ?1 AND u.level = ?2 AND u.valid_to IS NULL
             ORDER BY u.code IS NULL, u.code, u.name, u.id",
        )
        .map_err(err)?
        .query_map(params![list, level], |r| {
            Ok(BarisAcuan {
                id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                induk: r.get(3)?,
                label: String::new(),
            })
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let mut jumlah: HashMap<String, usize> = HashMap::new();
    for b in &hasil {
        *jumlah.entry(padat(&b.name)).or_default() += 1;
    }
    for b in &mut hasil {
        b.label = match &b.induk {
            Some(i) if jumlah[&padat(&b.name)] > 1 => format!("{} ({i})", b.name),
            _ => b.name.clone(),
        };
    }
    Ok(hasil)
}

/// Buang sebutan di depan nama wilayah: "Desa Sukamaju" menjadi "Sukamaju".
fn tanpa_sebutan(nama: &str) -> &str {
    let n = nama.trim();
    for awalan in ["desa ", "ds. ", "ds ", "kelurahan ", "kel. ", "kel ", "kecamatan ", "kec. ", "kec "] {
        if n.get(..awalan.len()).is_some_and(|a| a.eq_ignore_ascii_case(awalan)) {
            return n[awalan.len()..].trim();
        }
    }
    n
}

/// "Sukamaju (Cikole)" atau "Sukamaju, Kec. Cikole" menjadi (desa, kecamatan).
fn pisah_induk(nama: &str) -> Option<(&str, &str)> {
    let (desa, kec) = nama.rsplit_once('(').or_else(|| nama.rsplit_once(','))?;
    Some((desa.trim(), tanpa_sebutan(kec.trim().trim_end_matches(')'))))
}

/// Cocokkan nama (atau kode) di berkas ke baris dataset.
pub fn cocokkan(conn: &Connection, dataset_id: i64, nama: &[String]) -> Result<Vec<Cocok>, String> {
    let kind = jenis(conn, acuan(conn, dataset_id)?.0)?;
    Ok(cocok_baris(&baris_dataset(conn, dataset_id)?, &kind, nama))
}

/// Nama yang cocok dengan lebih dari satu baris, atau hanya mirip, tidak dipilihkan supaya data
/// tidak masuk ke baris yang salah.
pub fn cocok_baris(baris: &[BarisAcuan], kind: &str, nama: &[String]) -> Vec<Cocok> {
    let satu = |f: &dyn Fn(&BarisAcuan) -> bool| {
        let mut c = baris.iter().filter(|u| f(u));
        c.next().filter(|_| c.next().is_none())
    };
    let cari = |n: &str| {
        let polos = padat(n);
        if polos.is_empty() {
            return None;
        }
        let angka: String = n.chars().filter(|c| *c != '.').collect();
        satu(&|u| u.code.as_deref().is_some_and(|k| k == n || k == angka))
            .or_else(|| satu(&|u| padat(&u.name) == polos))
            .or_else(|| {
                if kind != "wilayah" {
                    return None;
                }
                let tanpa = padat(tanpa_sebutan(n));
                satu(&|u| !tanpa.is_empty() && padat(tanpa_sebutan(&u.name)) == tanpa).or_else(|| {
                    let (d, k) = pisah_induk(n)?;
                    let (d, k) = (padat(tanpa_sebutan(d)), padat(k));
                    satu(&|u| {
                        padat(tanpa_sebutan(&u.name)) == d && u.induk.as_deref().is_some_and(|i| padat(i) == k)
                    })
                })
            })
    };
    nama.iter()
        .map(|asli| {
            let n = asli.trim();
            let persis = satu(&|u| u.name.trim().to_lowercase() == n.to_lowercase());
            // Dataset tanpa acuan hanya punya satu baris, apa pun isi berkasnya.
            let ketemu = if kind == "tunggal" { baris.first() } else { persis.or_else(|| cari(n)) };
            Cocok {
                source_name: asli.clone(),
                unit_id: ketemu.map(|u| u.id),
                unit_name: ketemu.map(|u| u.name.clone()),
                match_kind: match (persis, ketemu) {
                    (Some(_), _) => "persis",
                    (None, Some(_)) => "normalisasi",
                    _ => "tidak_cocok",
                }
                .into(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::{dataset_service, migrations, models::BuatDatasetInput};

    fn db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        migrations::configure(&c).unwrap();
        migrations::run_migrations(&mut c).unwrap();
        c.execute_batch(
            "INSERT INTO ref_unit (id, code, name, level, parent_id) VALUES
                 (100, '9901', 'Uji', 'kabupaten', NULL),
                 (101, '990101', 'Utara', 'kecamatan', 100),
                 (102, '990102', 'Selatan', 'kecamatan', 100),
                 (110, '9901012001', 'Sukamaju', 'desa', 101),
                 (111, '9901022001', 'Sukamaju', 'desa', 102),
                 (112, '9901022002', 'Purwa Kerti', 'desa', 102);",
        )
        .unwrap();
        c
    }

    fn teks(t: &[&str]) -> Vec<String> {
        t.iter().map(|s| s.to_string()).collect()
    }

    fn dataset(c: &mut Connection, nama: &str, list: i64, level: Option<&str>) -> i64 {
        let input = BuatDatasetInput {
            name: nama.into(),
            period_type: "tahunan".into(),
            list_id: Some(list),
            row_level: level.map(String::from),
            ..Default::default()
        };
        dataset_service::buat_dataset(c, input, "uji").unwrap().id
    }

    fn id_cocok(c: &Connection, ds: i64, nama: &str) -> Option<i64> {
        cocokkan(c, ds, &teks(&[nama])).unwrap()[0].unit_id
    }

    #[test]
    fn daftar_buatan_sendiri_punya_total_dan_jejak() {
        let mut c = db();
        let opd = buat(&mut c, " OPD ", &teks(&["Dinas  A", "", "Dinas B"]), "uji").unwrap();
        let (t, nama) = total(&c, opd).unwrap().unwrap();
        assert_eq!(nama, "Semua OPD");
        assert_eq!(rincian(&c, t).unwrap().iter().map(|b| b.1.as_str()).collect::<Vec<_>>(), ["Dinas A", "Dinas B"]);
        assert_eq!(tambah_baris(&mut c, opd, &teks(&["dinas a", "Dinas C", "Dinas C"]), "uji").unwrap(), 1);
        let n: i64 = c
            .query_row("SELECT count(*) FROM audit_log WHERE entity_type IN ('ref_list','ref_unit')", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 4);
        assert!(buat(&mut c, "opd", &teks(&["X"]), "uji").unwrap_err().contains("sudah ada"));
        assert!(buat(&mut c, "Pasar", &teks(&["Pasar A", "PASAR  a"]), "uji").unwrap_err().contains("lebih dari sekali"));
        assert!(buat(&mut c, "Kosong", &teks(&[" "]), "uji").is_err());
        assert!(tambah_baris(&mut c, WILAYAH, &teks(&["Desa Baru"]), "uji").is_err());
    }

    #[test]
    fn dataset_memilih_acuannya_sendiri() {
        let mut c = db();
        let opd = buat(&mut c, "OPD", &teks(&["Dinas A"]), "uji").unwrap();
        for (list, level, harap) in [(WILAYAH, None, "desa"), (WILAYAH, Some("kecamatan"), "kecamatan"), (opd, None, "item"), (TUNGGAL, None, "total")] {
            let id = dataset(&mut c, &format!("{list}{harap}"), list, level);
            assert_eq!(acuan(&c, id).unwrap(), (list, harap.to_string()));
        }
        assert!(acuan_dataset(&c, Some(77), None).is_err());
        assert!(acuan_dataset(&c, Some(WILAYAH), Some("dusun")).is_err());
    }

    #[test]
    fn nama_yang_hanya_mirip_tidak_dicocokkan() {
        let mut c = db();
        let opd = buat(&mut c, "OPD", &teks(&["Dinas Kesehatan", "Dinas Kesehatan Hewan"]), "uji").unwrap();
        let ds = dataset(&mut c, "Pegawai", opd, None);
        assert!(id_cocok(&c, ds, "dinas  kesehatan").is_some());
        assert_ne!(id_cocok(&c, ds, "Dinas Kesehatan"), id_cocok(&c, ds, "Dinas Kesehatan Hewan"));
        assert_eq!(id_cocok(&c, ds, "Dinas Kes"), None);
        assert_eq!(id_cocok(&c, ds, ""), None);
    }

    #[test]
    fn nama_wilayah_ganda_perlu_kecamatan() {
        let mut c = db();
        let desa = dataset(&mut c, "Desa", WILAYAH, None);
        let kec = dataset(&mut c, "Kec", WILAYAH, Some("kecamatan"));
        assert_eq!(id_cocok(&c, desa, "Sukamaju"), None);
        assert_eq!(id_cocok(&c, desa, "Sukamaju (Selatan)"), Some(111));
        assert_eq!(id_cocok(&c, desa, "Desa Sukamaju, Kec. Utara"), Some(110));
        assert_eq!(id_cocok(&c, desa, "99.01.02.2001"), Some(111));
        assert_eq!(id_cocok(&c, desa, "Desa Purwakerti"), Some(112));
        assert_eq!(id_cocok(&c, kec, "Kecamatan Utara"), Some(101));
        let label: Vec<String> = baris_dataset(&c, desa).unwrap().into_iter().map(|b| b.label).collect();
        assert_eq!(label, ["Sukamaju (Utara)", "Sukamaju (Selatan)", "Purwa Kerti"]);
        // Label di templat harus kembali ke baris yang sama saat diimpor.
        assert!(label.iter().all(|l| id_cocok(&c, desa, l).is_some()));
    }

    #[test]
    fn tanpa_acuan_selalu_satu_baris() {
        let mut c = db();
        let ds = dataset(&mut c, "Anggaran", TUNGGAL, None);
        assert_eq!(id_cocok(&c, ds, ""), Some(0));
        assert_eq!(baris_dataset(&c, ds).unwrap().len(), 1);
    }

    #[test]
    fn padanan_antardaftar_hanya_di_total() {
        let mut c = db();
        let opd = buat(&mut c, "OPD", &teks(&["Dinas A"]), "uji").unwrap();
        let t = total(&c, opd).unwrap().unwrap().0;
        assert_eq!(setara(&c, 100, opd).unwrap(), Some(t));
        assert_eq!(setara(&c, 0, WILAYAH).unwrap(), Some(100));
        assert_eq!(setara(&c, 101, opd).unwrap(), None);
        assert_eq!(setara(&c, 101, WILAYAH).unwrap(), Some(101));
    }
}
