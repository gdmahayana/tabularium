// SPDX-License-Identifier: AGPL-3.0-only
//! Riwayat perubahan seluruh aplikasi, dibaca dari `audit_log` (KF-18).
//!
//! Hanya membaca. Satu impor menulis ratusan catatan audit, jadi yang ditampilkan adalah peristiwa:
//! catatan satu batch digabung, dan catatan tanpa batch digabung per entitas per detik.
//! Spesifikasi: `docs/spec/riwayat-perubahan.md`.
use crate::database::record_column_service::{self as kolom_service, Isi, Kolom, Penampil};
use crate::database::{archive_service, form_import_service, institution_service, personal_service, quality_service};
use crate::pdf::Pdf;
use rusqlite::{named_params, params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

fn err(e: rusqlite::Error) -> String {
    format!("Gagal membaca riwayat perubahan: {e}")
}

/// Baris rincian yang ditampilkan untuk satu peristiwa.
const BATAS_RINCIAN: i64 = 200;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SaringanRiwayat {
    pub dataset_id: Option<i64>,
    /// data | status | struktur | acuan
    pub jenis: Option<String>,
    /// Batas waktu UTC (ISO 8601): `dari` termasuk, `sampai` tidak.
    pub dari: Option<String>,
    pub sampai: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Peristiwa {
    /// Catatan audit terakhir; dipakai untuk memuat halaman berikutnya.
    pub id: i64,
    pub id_awal: i64,
    pub kunci: String,
    pub waktu: String,
    pub judul: String,
    /// Dataset, daftar acuan, atau kegiatan yang berubah.
    pub objek: Option<String>,
    pub periode: Option<String>,
    /// Misalnya "390 nilai".
    pub jumlah: Option<String>,
    pub alasan: Option<String>,
    pub oleh: String,
    pub dibatalkan: bool,
    /// Datasetnya memuat data pribadi atau sudah dihapus, jadi isi barisnya tidak ditampilkan.
    pub isi_ditutup: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct HalamanRiwayat {
    pub peristiwa: Vec<Peristiwa>,
    pub masih_ada: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct BarisRincian {
    pub objek: String,
    pub aksi: String,
    /// Kode kolom, atau nama kolom untuk baris daftar rincian.
    pub kolom: Option<String>,
    pub lama: Option<String>,
    pub baru: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Rincian {
    pub baris: Vec<BarisRincian>,
    /// Catatan yang tidak ikut ditampilkan karena terlalu banyak.
    pub sisa: i64,
    pub isi_ditutup: bool,
    /// Ada nilai yang sudah dihapus dari dataset, sehingga desa dan variabelnya tidak diketahui lagi.
    pub ada_terhapus: bool,
}

/// Penentu catatan mana yang menjadi satu peristiwa. Perpindahan status selalu berdiri sendiri.
const KUNCI: &str = "CASE
    WHEN a.batch_id IS NOT NULL THEN 'b' || a.batch_id
    WHEN a.entity_type = 'dataset_period' AND a.field = 'status' THEN 's' || a.id
    WHEN a.entity_type = 'validation_rule' AND a.reason = 'Aturan standar'
        THEN 'r' || COALESCE(a.dataset_id, 0) || '|' || substr(a.changed_at, 1, 19)
    ELSE a.entity_type || '|' || a.entity_id || '|' || COALESCE(a.field = 'validation_note', 0)
        || '|' || substr(a.changed_at, 1, 19) END";

/// Pembatalan impor versi lama tidak mencatat datasetnya, jadi diambil dari impor yang dibatalkan.
const DATASET: &str = "COALESCE(a.dataset_id, CASE WHEN a.entity_type = 'observation' AND a.reason LIKE 'undo batch %'
    THEN (SELECT x.dataset_id FROM audit_log x
           WHERE x.batch_id = CAST(substr(a.reason, 12) AS INTEGER) AND x.dataset_id IS NOT NULL LIMIT 1) END)";

/// Id bisa dipakai lagi sesudah dihapus. Catatan sebelum penghapusan milik pemilik id yang lama.
const HAPUS_DATASET: &str = "SELECT id, old_value FROM audit_log
    WHERE entity_type = 'dataset' AND entity_id = ?1 AND action = 'delete' AND id > ?2 ORDER BY id LIMIT 1";

struct Grup {
    akhir: i64,
    awal: i64,
    kunci: String,
    waktu: String,
    dataset: Option<i64>,
    oleh: String,
    source: Option<String>,
    undone: bool,
}

struct Bagian {
    entitas: String,
    aksi: String,
    kolom: Option<String>,
    n: i64,
    entity_id: i64,
    lama: Option<String>,
    baru: Option<String>,
}

fn grup(conn: &Connection, s: &SaringanRiwayat, sebelum: Option<i64>, batas: i64) -> Result<Vec<Grup>, String> {
    let entitas = match s.jenis.as_deref() {
        None | Some("") => "1",
        Some("data") => "entity_type IN ('observation','record','recap_run')",
        Some("status") => "entity_type IN ('dataset_period','data_package')",
        Some("struktur") => {
            "entity_type IN ('dataset','variable','record_column','validation_rule','statistical_activity',
             'indicator','indicator_result')"
        }
        Some("acuan") => "entity_type IN ('ref_list','ref_unit')",
        Some(lain) => return Err(format!("Jenis perubahan '{lain}' tidak dikenal.")),
    };
    let sql = format!(
        "WITH a AS (
            SELECT a.id, a.entity_type, a.changed_at, a.changed_by, a.batch_id, {KUNCI} AS kunci, {DATASET} AS ds
            FROM audit_log a
            WHERE (:dari IS NULL OR a.changed_at >= :dari) AND (:sampai IS NULL OR a.changed_at < :sampai))
         SELECT max(a.id), min(a.id), a.kunci, max(a.changed_at), max(a.ds), max(a.changed_by), b.source,
                b.undone_at IS NOT NULL
         FROM a LEFT JOIN batch b ON b.id = a.batch_id
         GROUP BY a.kunci
         HAVING max({entitas})
            AND (:ds IS NULL OR max(COALESCE(a.ds = :ds, 0) AND a.id > (SELECT COALESCE(max(d.id), 0) FROM audit_log d
                    WHERE d.entity_type = 'dataset' AND d.entity_id = :ds AND d.action = 'delete')))
            AND (:sebelum IS NULL OR max(a.id) < :sebelum)
         ORDER BY max(a.id) DESC LIMIT :batas"
    );
    let isi = |t: &Option<String>| t.clone().filter(|t| !t.is_empty());
    conn.prepare(&sql)
        .map_err(err)?
        .query_map(
            named_params! {
                ":dari": isi(&s.dari), ":sampai": isi(&s.sampai), ":ds": s.dataset_id,
                ":sebelum": sebelum, ":batas": batas,
            },
            |r| {
                Ok(Grup {
                    akhir: r.get(0)?,
                    awal: r.get(1)?,
                    kunci: r.get(2)?,
                    waktu: r.get(3)?,
                    dataset: r.get(4)?,
                    oleh: r.get(5)?,
                    source: r.get(6)?,
                    undone: r.get(7)?,
                })
            },
        )
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)
}

/// Nama dataset, dan apakah id-nya masih milik dataset yang sama.
fn dataset(conn: &Connection, id: i64, pada: i64) -> Result<(String, bool), String> {
    let hapus: Option<Option<String>> =
        conn.query_row(HAPUS_DATASET, params![id, pada - 1], |r| r.get(1)).optional().map_err(err)?;
    if let Some(nama) = hapus {
        return Ok((format!("{} (sudah dihapus)", nama.unwrap_or_else(|| "Dataset".into())), false));
    }
    let nama: Option<String> =
        conn.query_row("SELECT name FROM dataset WHERE id = ?1", [id], |r| r.get(0)).optional().map_err(err)?;
    Ok(nama.map_or_else(|| ("Dataset yang sudah dihapus".into(), false), |n| (n, true)))
}

/// Isi baris hanya dibuka bila pasti tidak memuat data pribadi.
fn tertutup(conn: &Connection, ds: Option<i64>, pada: i64) -> Result<bool, String> {
    match ds {
        Some(id) => Ok(!dataset(conn, id, pada)?.1 || personal_service::pribadi(conn, id)?),
        None => Ok(true),
    }
}

/// Impor isian formulir (`form_import_service`), bukan impor data.
fn impor_isian(conn: &Connection, kunci: &str) -> Result<bool, String> {
    let Some(batch) = kunci.strip_prefix('b').and_then(|b| b.parse::<i64>().ok()) else { return Ok(false) };
    conn.query_row(
        "SELECT COALESCE(note, '') LIKE ?2 || '%' FROM batch WHERE id = ?1",
        params![batch, form_import_service::PENANDA_BATCH],
        |r| r.get(0),
    )
    .map_err(err)
}

fn status(kode: &str) -> &str {
    match kode {
        "draf" => "Draf",
        "diperiksa" => "Diperiksa",
        "disetujui" => "Disetujui Walidata Pendukung",
        "diserahkan" => "Diserahkan ke Walidata",
        "diterima" => "Diterima Walidata",
        "dikembalikan" => "Dikembalikan",
        lain => lain,
    }
}

fn peristiwa(conn: &Connection, g: Grup) -> Result<Peristiwa, String> {
    let bagian: Vec<Bagian> = conn
        .prepare(&format!(
            "SELECT a.entity_type, a.action, a.field, count(*), min(a.entity_id), a.old_value, a.new_value
             FROM audit_log a WHERE a.id BETWEEN ?1 AND ?2 AND {KUNCI} = ?3
             GROUP BY a.entity_type, a.action, a.field ORDER BY min(a.id)"
        ))
        .map_err(err)?
        .query_map(params![g.awal, g.akhir, g.kunci], |r| {
            Ok(Bagian {
                entitas: r.get(0)?,
                aksi: r.get(1)?,
                kolom: r.get(2)?,
                n: r.get(3)?,
                entity_id: r.get(4)?,
                lama: r.get(5)?,
                baru: r.get(6)?,
            })
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;

    // Alasan yang ditulis program (penanda batch, periode, kunci temuan) bukan alasan dari pengguna.
    let alasan: Option<String> = conn
        .query_row(
            &format!(
                "SELECT a.reason FROM audit_log a WHERE a.id BETWEEN ?1 AND ?2 AND {KUNCI} = ?3 AND trim(a.reason) <> ''
                   AND a.entity_type NOT IN ('recap_run','data_package')
                   AND NOT (a.entity_type = 'dataset_period' AND (a.action = 'create' OR a.field = 'validation_note'))
                   AND a.reason NOT IN ('Rekap otomatis','Aturan standar')
                   AND a.reason NOT LIKE 'undo batch %' AND a.reason NOT LIKE 'Pembatalan impor %'
                 ORDER BY a.id LIMIT 1"
            ),
            params![g.awal, g.akhir, g.kunci],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    let batal: bool = conn
        .query_row(
            &format!(
                "SELECT EXISTS (SELECT 1 FROM audit_log a WHERE a.id BETWEEN ?1 AND ?2 AND {KUNCI} = ?3
                   AND ((a.entity_type = 'observation' AND a.reason LIKE 'undo batch %')
                     OR (a.entity_type = 'record' AND a.reason LIKE 'Pembatalan impor %')))"
            ),
            params![g.awal, g.akhir, g.kunci],
            |r| r.get(0),
        )
        .map_err(err)?;

    let ds = g.dataset.map(|id| dataset(conn, id, g.akhir)).transpose()?;
    let hidup = ds.as_ref().is_some_and(|d| d.1);
    let mut objek = ds.map(|d| d.0);

    let jumlah = |e: &str, a: &str| -> i64 {
        bagian.iter().filter(|b| b.entitas == e && (a.is_empty() || b.aksi == a)).map(|b| b.n).sum()
    };
    let pertama = |e: &str, a: &str| bagian.iter().find(|b| b.entitas == e && b.aksi == a);
    let ada = |e: &str| bagian.iter().any(|b| b.entitas == e);
    // "Variabel ditambahkan: Jumlah kader" bila satu, "3 variabel ditambahkan" bila lebih.
    let sebut = |satuan: &str, kata: &str, n: i64, nama: Option<String>| -> String {
        let besar = satuan[..1].to_uppercase() + &satuan[1..];
        match (n, nama) {
            (1, Some(nama)) => format!("{besar} {kata}: {nama}"),
            (1, None) => format!("{besar} {kata}"),
            _ => format!("{n} {satuan} {kata}"),
        }
    };
    let berapa = |e: &str, satuan: &str| -> Option<String> {
        let b: Vec<String> = [("create", "baru"), ("update", "diubah"), ("delete", "dihapus")]
            .iter()
            .map(|(a, k)| (jumlah(e, a), k))
            .filter(|(n, _)| *n > 0)
            .map(|(n, k)| format!("{n} {satuan} {k}"))
            .collect();
        (!b.is_empty()).then(|| b.join(", "))
    };
    let kata = |a: &str| match a {
        "create" => "ditambahkan",
        "update" => "diubah",
        "delete" => "dihapus",
        _ => "diarsipkan",
    };
    let impor = g.source.as_deref() == Some("impor");
    let nama_di = |tabel: &str, kolom: &str, id: i64| -> Result<Option<String>, String> {
        conn.query_row(&format!("SELECT {kolom} FROM {tabel} WHERE id = ?1"), [id], |r| r.get(0)).optional().map_err(err)
    };

    let mut rinci = None;
    let judul = if bagian.iter().any(|b| b.kolom.as_deref() == Some("erased_at")) {
        rinci = Some(format!("{} baris", jumlah("record", "")));
        "Data pribadi dihapus".to_string()
    } else if batal {
        rinci = berapa("record", "baris").or_else(|| Some(format!("{} nilai dihapus", jumlah("observation", "delete"))));
        "Impor dibatalkan".into()
    } else if impor && impor_isian(conn, &g.kunci)? {
        if conn.query_row(
            &format!("SELECT count(DISTINCT a.dataset_id) FROM audit_log a WHERE a.id BETWEEN ?1 AND ?2 AND {KUNCI} = ?3"),
            params![g.awal, g.akhir, g.kunci],
            |r| r.get::<_, i64>(0),
        )
        .map_err(err)?
            > 1
        {
            objek = None;
        }
        let baru: Vec<String> = [
            ("ref_list", "daftar acuan"),
            ("statistical_activity", "kegiatan"),
            ("dataset", "dataset"),
            ("record_column", "kolom"),
            ("variable", "variabel"),
            ("validation_rule", "aturan"),
        ]
        .iter()
        .map(|(e, sebutan)| (jumlah(e, "create"), sebutan))
        .filter(|(n, _)| *n > 0)
        .map(|(n, sebutan)| format!("{n} {sebutan}"))
        .collect();
        rinci = (!baru.is_empty()).then(|| format!("{} baru", baru.join(", ")));
        "Isian diimpor dari berkas".into()
    } else if let Some(b) = bagian.iter().find(|b| b.entitas == "indicator" && !ada("dataset") && !ada("variable")) {
        let nama = nama_di("indicator", "name", b.entity_id)?;
        let periode: std::collections::BTreeSet<&str> =
            bagian.iter().filter(|b| b.entitas == "indicator_result").filter_map(|b| b.kolom.as_deref()).collect();
        rinci = (!periode.is_empty()).then(|| format!("hasil {} berubah", periode.into_iter().collect::<Vec<_>>().join(", ")));
        let kunci_arsip = b.kolom.as_deref() == Some(archive_service::KOLOM_ARSIP);
        let cara = bagian.iter().any(|b| matches!(b.kolom.as_deref(), Some("formula" | "sumber" | "aggregation_rule")));
        if b.aksi == "archive" || kunci_arsip {
            sebut("indikator", if kunci_arsip { "dipulihkan" } else { "diarsipkan" }, b.n, nama)
        } else {
            sebut(if cara { "cara hitung indikator" } else { "keterangan indikator" }, "diubah", 1, nama)
        }
    } else if ada("dataset") {
        if let Some(b) = pertama("dataset", "create") {
            objek = objek.or_else(|| b.baru.clone());
            "Dataset dibuat".into()
        } else if ada("dataset") && jumlah("dataset", "delete") > 0 {
            "Dataset dihapus".into()
        } else if jumlah("dataset", "archive") > 0
            || bagian.iter().any(|b| b.entitas == "dataset" && b.kolom.as_deref() == Some(archive_service::KOLOM_ARSIP))
        {
            let n = jumlah("indicator", "");
            rinci = (n > 0).then(|| format!("bersama {n} indikator"));
            if jumlah("dataset", "archive") > 0 { "Dataset diarsipkan" } else { "Dataset dipulihkan" }.into()
        } else if bagian.iter().any(|b| b.kolom.as_deref() == Some("variable_order")) {
            "Urutan variabel diubah".into()
        } else {
            "Keterangan dataset diubah".into()
        }
    } else if let Some(b) = bagian.iter().find(|b| b.entitas == "variable") {
        let n: i64 = conn
            .query_row(
                &format!(
                    "SELECT count(DISTINCT a.entity_id) FROM audit_log a
                     WHERE a.id BETWEEN ?1 AND ?2 AND {KUNCI} = ?3 AND a.entity_type = 'variable'"
                ),
                params![g.awal, g.akhir, g.kunci],
                |r| r.get(0),
            )
            .map_err(err)?;
        // Nama dari catatan dipakai bila variabelnya sudah ikut terhapus bersama datasetnya.
        let nama = if hidup { nama_di("variable", "name", b.entity_id)? } else { None };
        let nama = nama.or_else(|| match b.aksi.as_str() {
            "create" => b.baru.clone(),
            "archive" => b.lama.clone(),
            _ => None,
        });
        let satuan = if ada("recap_run") { "rekap" } else { "variabel" };
        sebut(satuan, kata(&b.aksi), n, nama)
    } else if let Some(b) = bagian.iter().find(|b| b.entitas == "record_column") {
        let nama = if hidup { nama_di("record_column", "name", b.entity_id)? } else { None };
        sebut("kolom", kata(&b.aksi), jumlah("record_column", ""), nama)
    } else if let Some(b) = bagian.iter().find(|b| b.entitas == "record") {
        rinci = berapa("record", "baris");
        if impor { "Data diimpor".into() } else { sebut("baris", kata(&b.aksi), 1, None) }
    } else if ada("recap_run") {
        rinci = berapa("observation", "nilai").or_else(|| Some("tidak ada nilai yang berubah".into()));
        "Rekap dihitung ulang".into()
    } else if ada("observation") {
        rinci = Some(format!("{} nilai", jumlah("observation", "")));
        match g.source.as_deref() {
            Some("impor") => "Data diimpor".into(),
            Some("koreksi") => "Nilai diperbaiki".into(),
            _ => "Data diisi langsung".into(),
        }
    } else if let Some(b) = bagian.iter().find(|b| b.entitas == "dataset_period") {
        if b.kolom.as_deref() == Some("validation_note") {
            rinci = Some(format!("{} catatan", b.n));
            "Catatan pemeriksaan diubah".into()
        } else if b.aksi == "create" {
            "Periode baru dibuka, status Draf".into()
        } else {
            format!("Status menjadi {}", status(b.baru.as_deref().unwrap_or("")))
        }
    } else if let Some(b) = bagian.iter().find(|b| b.entitas == "validation_rule") {
        sebut("aturan pemeriksaan", if b.aksi == "archive" { "dihapus" } else { kata(&b.aksi) }, b.n, None)
    } else if let Some(b) = bagian.iter().find(|b| b.entitas == "statistical_activity") {
        objek = nama_di("statistical_activity", "title", b.entity_id)?;
        format!("Kegiatan statistik {}", kata(&b.aksi))
    } else if ada("data_package") {
        "Paket serah data dibuat".into()
    } else if let Some(b) = bagian.iter().find(|b| b.entitas == "ref_list") {
        objek = nama_di("ref_list", "name", b.entity_id)?.or_else(|| b.lama.clone()).or_else(|| b.baru.clone());
        rinci = berapa("ref_unit", "baris");
        format!("Daftar acuan {}", if b.aksi == "create" { "dibuat" } else { kata(&b.aksi) })
    } else if let Some(b) = bagian.iter().find(|b| b.entitas == "ref_unit") {
        objek = conn
            .query_row(
                "SELECT l.name FROM ref_unit u JOIN ref_list l ON l.id = u.list_id WHERE u.id = ?1",
                [b.entity_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        rinci = berapa("ref_unit", "baris");
        "Isi daftar acuan diubah".into()
    } else if let Some(b) = bagian.iter().find(|b| b.entitas == institution_service::ENTITAS) {
        format!("Profil instansi {}", if b.aksi == "create" { "diisi" } else { "diubah" })
    } else {
        "Perubahan lain".into()
    };

    // Periode: dari penanda rekap atau paket, dari periodenya sendiri, atau dari nilai yang masih ada.
    let periode: Option<String> = if hidup || batal {
        conn.query_row(
            &format!(
                "SELECT p FROM (
                    SELECT a.id, CASE
                        WHEN a.entity_type IN ('recap_run','data_package') THEN a.reason
                        WHEN a.entity_type = 'dataset_period' THEN
                            (SELECT period_value FROM dataset_period WHERE id = a.entity_id)
                        WHEN a.entity_type = 'record' THEN (SELECT period_value FROM record WHERE id = a.entity_id)
                        WHEN a.entity_type = 'observation' AND NOT EXISTS (
                            SELECT 1 FROM audit_log d WHERE d.entity_type = 'observation' AND d.entity_id = a.entity_id
                               AND d.action = 'delete' AND d.id >= a.id)
                            THEN (SELECT period_value FROM observation WHERE id = a.entity_id)
                        END AS p
                    FROM audit_log a WHERE a.id BETWEEN ?1 AND ?2 AND {KUNCI} = ?3)
                 WHERE p IS NOT NULL AND p <> '' LIMIT 1"
            ),
            params![g.awal, g.akhir, g.kunci],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?
    } else {
        None
    };
    let isi_ditutup = ada("record") && tertutup(conn, g.dataset, g.awal)?;
    Ok(Peristiwa {
        id: g.akhir,
        id_awal: g.awal,
        kunci: g.kunci,
        waktu: g.waktu,
        judul,
        objek,
        periode,
        jumlah: rinci,
        alasan,
        oleh: g.oleh,
        dibatalkan: g.undone,
        isi_ditutup,
    })
}

/// Peristiwa terbaru dulu. `sebelum` adalah `id` peristiwa terakhir yang sudah dimuat.
pub fn daftar(conn: &Connection, s: &SaringanRiwayat, sebelum: Option<i64>, batas: i64) -> Result<HalamanRiwayat, String> {
    let batas = batas.clamp(1, 200);
    let mut g = grup(conn, s, sebelum, batas + 1)?;
    let masih_ada = g.len() as i64 > batas;
    g.truncate(batas as usize);
    let peristiwa = g.into_iter().map(|g| peristiwa(conn, g)).collect::<Result<_, _>>()?;
    Ok(HalamanRiwayat { peristiwa, masih_ada })
}

struct Catatan {
    id: i64,
    entitas: String,
    entity_id: i64,
    dataset: Option<i64>,
    aksi: String,
    kolom: Option<String>,
    lama: Option<String>,
    baru: Option<String>,
}

pub fn rincian(conn: &Connection, id_awal: i64, id: i64, kunci: &str) -> Result<Rincian, String> {
    let catatan: Vec<Catatan> = conn
        .prepare(&format!(
            "SELECT a.id, a.entity_type, a.entity_id, {DATASET}, a.action, a.field, a.old_value, a.new_value
             FROM audit_log a WHERE a.id BETWEEN ?1 AND ?2 AND {KUNCI} = ?3 AND a.entity_type <> 'recap_run'
             ORDER BY a.id LIMIT ?4"
        ))
        .map_err(err)?
        .query_map(params![id_awal, id, kunci, BATAS_RINCIAN], |r| {
            Ok(Catatan {
                id: r.get(0)?,
                entitas: r.get(1)?,
                entity_id: r.get(2)?,
                dataset: r.get(3)?,
                aksi: r.get(4)?,
                kolom: r.get(5)?,
                lama: r.get(6)?,
                baru: r.get(7)?,
            })
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let total: i64 = conn
        .query_row(
            &format!(
                "SELECT count(*) FROM audit_log a
                 WHERE a.id BETWEEN ?1 AND ?2 AND {KUNCI} = ?3 AND a.entity_type <> 'recap_run'"
            ),
            params![id_awal, id, kunci],
            |r| r.get(0),
        )
        .map_err(err)?;

    let ds = catatan.iter().find_map(|c| c.dataset);
    let hidup = ds.map(|d| dataset(conn, d, id_awal)).transpose()?.is_some_and(|d| d.1);
    let tutup = tertutup(conn, ds, id_awal)?;
    let kolom = match ds {
        Some(d) if hidup => kolom_semua(conn, d)?,
        _ => Vec::new(),
    };
    let penampil = Penampil::baru(conn, &kolom)?;
    let aturan: HashMap<i64, String> = match ds {
        Some(d) if hidup && catatan.iter().any(|c| c.entitas == "validation_rule") => {
            quality_service::daftar_aturan(conn, d)?.into_iter().map(|a| (a.id, a.judul)).collect()
        }
        _ => HashMap::new(),
    };
    let mut baris = Vec::new();
    let mut ada_terhapus = false;
    for c in &catatan {
        match c.entitas.as_str() {
            "record" => baris.extend(rincian_baris(c, &kolom, &penampil, tutup)),
            "record_column" => baris.extend(rincian_kolom(conn, c, hidup)?),
            _ => match rincian_umum(conn, c, hidup, tutup, &aturan)? {
                Some(b) => baris.push(b),
                None => ada_terhapus = true,
            },
        }
    }
    let sisa = if ada_terhapus && baris.is_empty() { 0 } else { total - catatan.len() as i64 };
    Ok(Rincian {
        baris,
        sisa,
        ada_terhapus,
        isi_ditutup: tutup && catatan.iter().any(|c| c.entitas == "record" || c.kolom.as_deref() == Some("validation_note")),
    })
}

/// Termasuk kolom yang sudah diarsipkan, karena riwayat lama masih menyebutnya.
fn kolom_semua(conn: &Connection, ds: i64) -> Result<Vec<Kolom>, String> {
    let mut semua = kolom_service::daftar(conn, ds)?;
    let arsip: Vec<(i64, String, String, Option<i64>)> = conn
        .prepare("SELECT id, name, data_type, list_id FROM record_column WHERE dataset_id = ?1 AND archived_at IS NOT NULL")
        .map_err(err)?
        .query_map([ds], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    if let Some(contoh) = semua.first().cloned() {
        for (id, name, data_type, list_id) in arsip {
            if semua.iter().all(|k| k.id != id) {
                semua.push(Kolom { id, name, data_type, list_id, ..contoh.clone() });
            }
        }
    }
    Ok(semua)
}

fn rincian_baris(c: &Catatan, kolom: &[Kolom], p: &Penampil, tutup: bool) -> Vec<BarisRincian> {
    let objek = format!("Baris #{}", c.entity_id);
    let urai = |t: &Option<String>| t.as_deref().and_then(|t| serde_json::from_str::<Isi>(t).ok()).unwrap_or_default();
    let (lama, baru) = (urai(&c.lama), urai(&c.baru));
    let satu = |kolom, lama, baru| BarisRincian { objek: objek.clone(), aksi: c.aksi.clone(), kolom, lama, baru };
    if c.kolom.is_some() {
        return vec![satu(Some("Data pribadi".into()), None, None)];
    }
    if c.aksi != "update" {
        let isi = if c.aksi == "delete" { &lama } else { &baru };
        let teks = (!tutup).then(|| {
            kolom.iter().filter_map(|k| p.teks(k, isi).map(|t| format!("{}: {t}", k.name))).collect::<Vec<_>>().join("; ")
        });
        return vec![if c.aksi == "delete" { satu(None, teks, None) } else { satu(None, None, teks) }];
    }
    // Isi pribadi sudah disamarkan saat ditulis; samarannya menyebut apakah isinya berubah.
    let berubah = |k: &Kolom| {
        let (l, b) = (lama.get(&k.kunci()), baru.get(&k.kunci()));
        let disamarkan = |v: Option<&Value>| v.and_then(Value::as_str).is_some_and(|t| t.starts_with("(pribadi"));
        if disamarkan(l) && disamarkan(b) { b.and_then(Value::as_str) == Some("(pribadi, diubah)") } else { l != b }
    };
    kolom
        .iter()
        .filter(|k| berubah(k))
        .map(|k| {
            let teks = |isi: &Isi| if tutup { None } else { p.teks(k, isi) };
            satu(Some(k.name.clone()), teks(&lama), teks(&baru))
        })
        .collect()
}

/// Pengaturan kolom dicatat sebagai JSON; yang ditampilkan hanya pengaturan yang berubah.
fn rincian_kolom(conn: &Connection, c: &Catatan, hidup: bool) -> Result<Vec<BarisRincian>, String> {
    let urai = |t: &Option<String>| t.as_deref().and_then(|t| serde_json::from_str::<Isi>(t).ok()).unwrap_or_default();
    let (lama, baru) = (urai(&c.lama), urai(&c.baru));
    let kini: Option<String> = if hidup {
        conn.query_row("SELECT name FROM record_column WHERE id = ?1", [c.entity_id], |r| r.get(0)).optional().map_err(err)?
    } else {
        None
    };
    let objek = kini
        .or_else(|| baru.get("nama").or(lama.get("nama")).and_then(Value::as_str).map(String::from))
        .unwrap_or_else(|| "Kolom".into());
    let satu = |kolom: Option<&str>, lama, baru| BarisRincian {
        objek: objek.clone(),
        aksi: c.aksi.clone(),
        kolom: kolom.map(String::from),
        lama,
        baru,
    };
    let teks = |v: Option<&Value>| match v {
        None | Some(Value::Null) => None,
        Some(Value::Bool(b)) => Some(if *b { "Ya" } else { "Tidak" }.to_string()),
        Some(v) => Some(kolom_service::teks_nilai(v)),
    };
    let berubah: Vec<BarisRincian> = [
        ("nama", "name"),
        ("definisi", "definition"),
        ("tipe", "data_type"),
        ("satuan", "unit"),
        ("wajib", "is_required"),
        ("pengenal", "Pengenal baris"),
        ("pribadi", "Data pribadi"),
    ]
    .iter()
    .filter(|(k, _)| c.aksi == "update" && lama.get(*k) != baru.get(*k))
    .map(|(k, label)| satu(Some(label), teks(lama.get(*k)), teks(baru.get(*k))))
    .collect();
    Ok(if berubah.is_empty() { vec![satu(None, None, None)] } else { berubah })
}

/// None bila nilainya sudah dihapus, sehingga tidak ada yang bisa disebut.
fn rincian_umum(
    conn: &Connection,
    c: &Catatan,
    hidup: bool,
    tutup: bool,
    aturan: &HashMap<i64, String>,
) -> Result<Option<BarisRincian>, String> {
    let satu = |sql: &str, id: i64| -> Result<Option<String>, String> {
        conn.query_row(sql, [id], |r| r.get::<_, Option<String>>(0)).optional().map(Option::flatten).map_err(err)
    };
    let (mut lama, mut baru) = (c.lama.clone(), c.baru.clone());
    let objek = match c.entitas.as_str() {
        "observation" => {
            let ada: Option<String> = conn
                .query_row(
                    "SELECT u.name || ', ' || v.name FROM observation o
                     JOIN ref_unit u ON u.id = o.unit_id JOIN variable v ON v.id = o.variable_id
                     WHERE o.id = ?1 AND NOT EXISTS (
                        SELECT 1 FROM audit_log d WHERE d.entity_type = 'observation' AND d.entity_id = ?1
                           AND d.action = 'delete' AND d.id >= ?2)",
                    params![c.entity_id, c.id],
                    |r| r.get(0),
                )
                .optional()
                .map_err(err)?;
            match ada {
                Some(o) => o,
                None => return Ok(None),
            }
        }
        "variable" if hidup => {
            satu("SELECT name FROM variable WHERE id = ?1", c.entity_id)?.unwrap_or_else(|| "Variabel".into())
        }
        "validation_rule" => {
            // Isinya berupa parameter teknis; yang terbaca manusia hanya aktif atau dimatikan.
            for v in [&mut lama, &mut baru] {
                *v = v.take().filter(|t| t == "aktif" || t == "dimatikan");
            }
            aturan.get(&c.entity_id).cloned().unwrap_or_else(|| "Aturan pemeriksaan".into())
        }
        "dataset_period" => {
            // Catatan bebas bisa menyebut orang yang datanya diperiksa.
            if c.kolom.as_deref() == Some("validation_note") && tutup {
                (lama, baru) = (None, None);
            }
            String::new()
        }
        "statistical_activity" => satu("SELECT title FROM statistical_activity WHERE id = ?1", c.entity_id)?
            .unwrap_or_else(|| "Kegiatan statistik".into()),
        "data_package" => "Folder paket".into(),
        "ref_list" => satu("SELECT name FROM ref_list WHERE id = ?1", c.entity_id)?.unwrap_or_else(|| "Daftar acuan".into()),
        "ref_unit" => satu("SELECT name FROM ref_unit WHERE id = ?1", c.entity_id)?
            .or_else(|| c.lama.clone())
            .unwrap_or_else(|| "Baris daftar acuan".into()),
        "indicator" if c.aksi == "archive" || c.kolom.as_deref() == Some(archive_service::KOLOM_ARSIP) => {
            satu("SELECT name FROM indicator WHERE id = ?1", c.entity_id)?.unwrap_or_else(|| "Indikator".into())
        }
        "indicator" => String::new(),
        "indicator_result" => {
            // Kolomnya berisi periode.
            let nama = satu("SELECT name FROM ref_unit WHERE id = ?1", c.entity_id)?.unwrap_or_else(|| "Hasil".into());
            return Ok(Some(BarisRincian {
                objek: format!("{nama}, {}", c.kolom.as_deref().unwrap_or("")),
                aksi: c.aksi.clone(),
                kolom: None,
                lama,
                baru,
            }));
        }
        institution_service::ENTITAS => String::new(),
        "variable" => "Variabel".into(),
        "dataset" if c.aksi == "update" => String::new(),
        _ => "Dataset".into(),
    };
    // Dibuat atau diarsipkan: isinya nama yang sudah disebut di depan.
    if c.entitas != "observation" && c.kolom.is_none() {
        for v in [&mut lama, &mut baru] {
            *v = v.take().and_then(|t| match t.strip_prefix(&objek) {
                Some("") => None,
                Some(sisa) => Some(sisa.strip_prefix(": ").unwrap_or(&t).to_string()),
                None => Some(t),
            });
        }
    }
    // Id dan kode diganti namanya supaya terbaca.
    let cari = match c.kolom.as_deref() {
        Some("activity_id") => Some("SELECT title FROM statistical_activity WHERE CAST(id AS TEXT) = ?1"),
        Some("link_unit_id") => Some("SELECT name FROM ref_unit WHERE CAST(id AS TEXT) = ?1"),
        Some("link_list_id") => Some("SELECT name FROM ref_list WHERE CAST(id AS TEXT) = ?1"),
        Some("cluster") => Some("SELECT name FROM ref_metadata_option WHERE kind = 'klaster' AND code = ?1"),
        Some("access_class") => Some("SELECT name FROM ref_metadata_option WHERE kind = 'klasifikasi' AND code = ?1"),
        Some("data_kind") => Some("SELECT name FROM ref_metadata_option WHERE kind = 'jenis_data' AND code = ?1"),
        Some("collection_way") => {
            Some("SELECT name FROM ref_metadata_option WHERE kind = 'cara_pengumpulan' AND code = ?1")
        }
        _ => None,
    };
    if let Some(sql) = cari {
        for v in [&mut lama, &mut baru] {
            if let Some(kode) = v.as_deref() {
                let nama: Option<String> = conn.query_row(sql, [kode], |r| r.get(0)).optional().map_err(err)?;
                *v = nama.or_else(|| v.clone());
            }
        }
    }
    Ok(Some(BarisRincian { objek, aksi: c.aksi.clone(), kolom: c.kolom.clone(), lama, baru }))
}

/// Zona waktu pembaca, supaya waktu di PDF sama dengan di layar.
#[derive(Debug, Clone, Deserialize)]
pub struct ZonaWaktu {
    pub menit: i64,
    pub nama: String,
}

/// Daftar peristiwa sebagai PDF. `keterangan` menjelaskan saringan yang dipakai.
/// Nilai lama dan baru tidak dicetak, dan alasan pada dataset berisi data pribadi tidak ikut.
pub fn cetak(conn: &Connection, s: &SaringanRiwayat, keterangan: &[(String, String)], z: &ZonaWaktu) -> Result<(Vec<u8>, usize), String> {
    let lokal = |t: &str| -> Result<String, String> {
        let (tgl, jam): (String, String) = conn
            .query_row(
                "SELECT strftime('%Y-%m-%d', ?1, ?2), strftime('%H.%M', ?1, ?2)",
                params![t, format!("{:+} minutes", z.menit)],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(err)?;
        Ok(format!("{} {jam}", tanggal(&tgl)))
    };
    let sekarang: String =
        conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| r.get(0)).map_err(err)?;
    let mut baris = Vec::new();
    for g in grup(conn, s, None, -1)? {
        let ds = g.dataset;
        let pada = g.akhir;
        let p = peristiwa(conn, g)?;
        let pribadi = ds.is_some() && tertutup(conn, ds, pada)?;
        let mut apa = p.judul;
        if let Some(j) = &p.jumlah {
            apa += &format!(" ({j})");
        }
        if p.dibatalkan {
            apa += ", kemudian dibatalkan";
        }
        let data = [p.objek, p.periode.map(|x| format!("periode {x}"))].into_iter().flatten().collect::<Vec<_>>().join(", ");
        let alasan = if pribadi { None } else { p.alasan };
        baris.push(vec![lokal(&p.waktu)?, apa, data, alasan.unwrap_or_default(), p.oleh]);
    }
    let mut pdf = Pdf::baru(&format!("Riwayat perubahan, dicetak {} {}", lokal(&sekarang)?, z.nama));
    pdf.judul("Riwayat Perubahan Data");
    let mut kepala: Vec<(&str, String)> = keterangan.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    kepala.push(("Jumlah perubahan", baris.len().to_string()));
    kepala.push(("Dicetak", format!("{} {}", lokal(&sekarang)?, z.nama)));
    pdf.pasangan(&kepala);
    pdf.subjudul("Daftar perubahan, terbaru dulu");
    if baris.is_empty() {
        pdf.paragraf("Tidak ada perubahan yang cocok dengan saringan ini.");
    } else {
        let waktu = format!("Waktu ({})", z.nama);
        pdf.tabel(&[0.15, 0.28, 0.23, 0.23, 0.11], &[&waktu, "Perubahan", "Data", "Alasan", "Oleh"], &baris);
    }
    Ok((pdf.selesai(), baris.len()))
}

fn tanggal(iso: &str) -> String {
    const BULAN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"];
    let b: Vec<&str> = iso.split('-').collect();
    match (b.as_slice(), b.get(1).and_then(|m| m.parse::<usize>().ok()).and_then(|m| BULAN.get(m.wrapping_sub(1)))) {
        ([t, _, h], Some(m)) => format!("{} {m} {t}", h.trim_start_matches('0')),
        _ => iso.to_string(),
    }
}
