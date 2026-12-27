// SPDX-License-Identifier: AGPL-3.0-only
//! Indeks Desa: dataset bawaan, klasifikasi status desa, dan ringkasan per status.
//!
//! * Ambang status dibaca dari `ref_village_status` (migrasi 0008, Permendesa PDTT
//!   9/2024 Pasal 26), tidak ditanam di kode.
//! * Dataset bawaan "Indeks Desa" hanya berisi definisi (variabel). Nilainya diimpor
//!   pengguna dari lampiran Kepmendesa PDT tentang Status Kemajuan dan Kemandirian Desa
//!   (aturan keras 7: tidak ada data nyata di repo).
//! * "Persentase Desa Mandiri" (indikator RPJMD) = desa berstatus Mandiri dibagi desa
//!   yang punya status pada periode itu. Kelurahan tidak diukur Indeks Desa.
//!
//! AREA BERISIKO: membuat dataset dan variabel di database pengguna. Butuh tinjauan manusia.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::database::audit::{buat_batch, catat_audit, EntriAudit};
use crate::database::indicator_service::{
    self, IndicatorInput, IndicatorMetadata, IndicatorVariabel,
};
use crate::database::{dashboard_service, institution_service, ref_list_service};
use crate::database::metadata_service::{self, simpan_kegiatan_tx, Kegiatan};
use std::collections::HashMap;

/// Kunci `app_config` yang menyimpan id dataset bawaan Indeks Desa.
pub const KUNCI_DATASET: &str = "dataset_bawaan.indeks_desa";
pub const NAMA_DATASET: &str = "Indeks Desa";
pub const KODE_SKOR: &str = "skor_indeks_desa";
pub const KODE_STATUS: &str = "status_indeks_desa";

/// (kode, nama, tipe data, satuan, definisi). Urutan sama dengan kolom lampiran Kepmen.
pub const VARIABEL: &[(&str, &str, &str, &str, &str)] = &[
    (
        "dimensi_layanan_dasar",
        "Dimensi Layanan Dasar",
        "decimal",
        "skor",
        "Skor dimensi layanan dasar Indeks Desa.",
    ),
    (
        "dimensi_sosial",
        "Dimensi Sosial",
        "decimal",
        "skor",
        "Skor dimensi sosial Indeks Desa.",
    ),
    (
        "dimensi_ekonomi",
        "Dimensi Ekonomi",
        "decimal",
        "skor",
        "Skor dimensi ekonomi Indeks Desa.",
    ),
    (
        "dimensi_lingkungan",
        "Dimensi Lingkungan",
        "decimal",
        "skor",
        "Skor dimensi lingkungan Indeks Desa.",
    ),
    (
        "dimensi_aksesibilitas",
        "Dimensi Aksesibilitas",
        "decimal",
        "skor",
        "Skor dimensi aksesibilitas Indeks Desa.",
    ),
    (
        "dimensi_tata_kelola",
        "Dimensi Tata Kelola Pemerintahan Desa",
        "decimal",
        "skor",
        "Skor dimensi tata kelola pemerintahan desa Indeks Desa.",
    ),
    (
        KODE_SKOR,
        "Nilai Indeks Desa",
        "decimal",
        "persen",
        "Nilai Indeks Desa 0-100 (dua desimal) sesuai lampiran Kepmendesa PDT.",
    ),
    (
        KODE_STATUS,
        "Status Kemajuan dan Kemandirian Desa",
        "category",
        "",
        "Sangat Tertinggal, Tertinggal, Berkembang, Maju, atau Mandiri, sesuai lampiran \
      Kepmendesa PDT. Ambang: Permendesa PDTT 9/2024 Pasal 26.",
    ),
];

const SUMBER: &str = "Lampiran Keputusan Menteri Desa dan Pembangunan Daerah Tertinggal tentang \
    Status Kemajuan dan Kemandirian Desa (2025: Nomor 343 Tahun 2025; 2026: Nomor 728 Tahun 2026)";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatusDesa {
    pub code: String,
    pub name: String,
    pub min_score: f64,
    pub max_score: f64,
    pub sort_order: i64,
    pub legal_basis: String,
}

fn err(e: rusqlite::Error) -> String {
    format!("Gagal membaca data Indeks Desa: {e}")
}

pub fn daftar_status(conn: &Connection) -> Result<Vec<StatusDesa>, String> {
    let mut st = conn
        .prepare(
            "SELECT code, name, min_score, max_score, sort_order, legal_basis
             FROM ref_village_status ORDER BY sort_order",
        )
        .map_err(err)?;
    let rows = st
        .query_map([], |r| {
            Ok(StatusDesa {
                code: r.get(0)?,
                name: r.get(1)?,
                min_score: r.get(2)?,
                max_score: r.get(3)?,
                sort_order: r.get(4)?,
                legal_basis: r.get(5)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}

/// Seperseratus, agar perbandingan dua desimal tidak terganggu pembulatan biner.
fn ratusan(x: f64) -> i64 {
    (x * 100.0).round() as i64
}

/// Status menurut skor. Skor dibulatkan ke dua desimal (seperti di lampiran Kepmen).
/// `None` bila skor bukan angka atau di luar 0-100.
pub fn klasifikasi(daftar: &[StatusDesa], skor: f64) -> Option<&StatusDesa> {
    if !skor.is_finite() {
        return None;
    }
    let s = ratusan(skor);
    daftar
        .iter()
        .find(|d| ratusan(d.min_score) <= s && s <= ratusan(d.max_score))
}

/// Cocokkan teks status hasil impor ("MANDIRI", "Sangat Tertinggal", "mandiri") ke kode.
pub fn kenali_status<'a>(daftar: &'a [StatusDesa], teks: &str) -> Option<&'a StatusDesa> {
    let t = teks.trim().trim_matches('"').trim().to_lowercase();
    let t = t.strip_prefix("desa ").unwrap_or(&t);
    let sebagai_kode = t.split_whitespace().collect::<Vec<_>>().join("_");
    daftar
        .iter()
        .find(|d| d.code == sebagai_kode || d.name.to_lowercase() == t)
}

/// Siapkan dataset bawaan Indeks Desa beserta variabelnya. Aman dijalankan berulang:
/// variabel yang belum ada ditambahkan, yang sudah ada tidak diubah.
/// Bila pengguna sudah punya dataset lain bernama "Indeks Desa", dataset itu tidak disentuh.
pub fn pastikan_dataset(conn: &mut Connection, oleh: &str) -> Result<i64, String> {
    pastikan_dataset_di(conn, ref_list_service::WILAYAH, oleh)
}

/// Dataset bawaan ini, bila sudah dipasang. Namanya bisa sudah diganti operator.
pub fn id_dataset(conn: &Connection) -> Result<Option<i64>, String> {
    conn.query_row(
        "SELECT d.id FROM app_config c JOIN dataset d ON d.id = CAST(c.value AS INTEGER) WHERE c.key = ?1",
        [KUNCI_DATASET],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

/// Apakah dataset bawaan ini sudah dipasang di database, termasuk yang diarsipkan.
pub fn terpasang(conn: &Connection) -> Result<bool, String> {
    Ok(id_dataset(conn)?.is_some())
}

/// Lengkapi dataset bawaan yang sudah dipasang; tidak melakukan apa pun bila belum.
pub fn perbarui(conn: &mut Connection, oleh: &str) -> Result<(), String> {
    if !terpasang(conn)? {
        return Ok(());
    }
    let id = pastikan_dataset(conn, oleh)?;
    let n = pastikan_indikator(conn, id)?;
    if n > 0 {
        eprintln!("Indikator Indeks Desa didaftarkan: {n}");
    }
    pastikan_metadata(conn, id, oleh)?;
    Ok(())
}

/// Pasang dataset Indeks Desa untuk satu daftar wilayah, lengkap dengan indikator, metadata, dan
/// isi dasbornya. Isian yang sudah ada tidak ditimpa.
pub fn pasang(conn: &mut Connection, list_id: i64, oleh: &str) -> Result<i64, String> {
    if ref_list_service::jenis(conn, list_id)? != "wilayah" || ref_list_service::total(conn, list_id)?.is_none() {
        return Err("Indeks Desa membutuhkan daftar wilayah yang sudah berisi desa.".into());
    }
    let id = pastikan_dataset_di(conn, list_id, oleh)?;
    pastikan_indikator(conn, id)?;
    pastikan_metadata(conn, id, oleh)?;
    dashboard_service::pastikan_bawaan(conn)?;
    Ok(id)
}

/// "Kabupaten X" atau "Kota X" dari daftar wilayah dataset ini.
fn nama_daerah(conn: &Connection, dataset_id: i64) -> Result<String, String> {
    match ref_list_service::total(conn, ref_list_service::acuan(conn, dataset_id)?.0)? {
        Some((id, nama)) => ref_list_service::nama_lengkap(conn, id, &nama),
        None => Ok("Kabupaten/Kota".into()),
    }
}

fn pastikan_dataset_di(conn: &mut Connection, list_id: i64, oleh: &str) -> Result<i64, String> {
    let tx = conn
        .transaction()
        .map_err(|e| format!("Gagal memulai transaksi Indeks Desa: {e}"))?;
    let tercatat: Option<i64> = tx
        .query_row(
            "SELECT CAST(c.value AS INTEGER) FROM app_config c
             JOIN dataset d ON d.id = CAST(c.value AS INTEGER)
             WHERE c.key = ?1",
            [KUNCI_DATASET],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    let mut batch: Option<i64> = None;
    let mut ambil_batch = |tx: &rusqlite::Transaction| -> Result<i64, String> {
        if let Some(b) = batch {
            return Ok(b);
        }
        let b = buat_batch(
            tx,
            "sistem",
            Some("Siapkan dataset bawaan Indeks Desa"),
            oleh,
        )?;
        batch = Some(b);
        Ok(b)
    };

    let dataset_id = match tercatat {
        Some(id) => id,
        None => {
            let bentrok: bool = tx
                .query_row(
                    "SELECT 1 FROM dataset WHERE name = ?1",
                    [NAMA_DATASET],
                    |_| Ok(()),
                )
                .optional()
                .map_err(err)?
                .is_some();
            if bentrok {
                return Err(format!(
                    "Sudah ada dataset bernama \"{NAMA_DATASET}\" buatan pengguna. Ganti nama \
                     dataset itu agar dataset bawaan Indeks Desa bisa disiapkan."
                ));
            }
            let b = ambil_batch(&tx)?;
            tx.execute(
                "INSERT INTO dataset (name, description, domain, grain_desc, period_type, owner, source, list_id)
                 VALUES (?1, ?2, ?3, ?4, 'tahunan', ?5, ?6, ?7)",
                params![
                    NAMA_DATASET,
                    "Skor enam dimensi, nilai, dan status kemajuan dan kemandirian desa \
                     hasil pengukuran Indeks Desa.",
                    "Pemerintahan Desa",
                    "1 desa per tahun",
                    "Kementerian Desa dan Pembangunan Daerah Tertinggal",
                    SUMBER,
                    list_id,
                ],
            )
            .map_err(|e| format!("Gagal membuat dataset Indeks Desa: {e}"))?;
            let id = tx.last_insert_rowid();
            catat_audit(
                &tx,
                &EntriAudit {
                    entity_type: "dataset",
                    entity_id: id,
                    dataset_id: Some(id),
                    action: "create",
                    field: None,
                    old_value: None,
                    new_value: Some(NAMA_DATASET),
                    reason: Some("Dataset bawaan"),
                    batch_id: Some(b),
                    changed_by: oleh,
                },
            )?;
            tx.execute(
                "INSERT INTO app_config (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value,
                     updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
                params![KUNCI_DATASET, id.to_string()],
            )
            .map_err(|e| format!("Gagal mencatat dataset Indeks Desa: {e}"))?;
            id
        }
    };

    for (urutan, (kode, nama, tipe, satuan, definisi)) in VARIABEL.iter().enumerate() {
        let ada = tx
            .query_row(
                "SELECT 1 FROM variable WHERE dataset_id = ?1 AND code = ?2",
                params![dataset_id, kode],
                |_| Ok(()),
            )
            .optional()
            .map_err(err)?
            .is_some();
        if ada {
            continue;
        }
        let b = ambil_batch(&tx)?;
        let satuan = (!satuan.is_empty()).then_some(*satuan);
        tx.execute(
            "INSERT INTO variable (dataset_id, name, code, definition, data_type, unit, is_required, sort_order)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)",
            params![dataset_id, nama, kode, definisi, tipe, satuan, urutan as i64 + 1],
        )
        .map_err(|e| format!("Gagal membuat variabel {kode}: {e}"))?;
        let id = tx.last_insert_rowid();
        catat_audit(
            &tx,
            &EntriAudit {
                entity_type: "variable",
                entity_id: id,
                dataset_id: Some(dataset_id),
                action: "create",
                field: None,
                old_value: None,
                new_value: Some(nama),
                reason: Some("Dataset bawaan"),
                batch_id: Some(b),
                changed_by: oleh,
            },
        )?;
    }
    tx.commit()
        .map_err(|e| format!("Gagal menyelesaikan transaksi Indeks Desa: {e}"))?;
    Ok(dataset_id)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JumlahStatus {
    pub code: String,
    pub name: String,
    pub jumlah: i64,
    /// Persen dari desa yang berstatus; `None` bila belum ada desa berstatus.
    pub persen: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RingkasanStatus {
    pub period: String,
    pub region_id: i64,
    /// Desa (bukan kelurahan) di wilayah ini menurut master wilayah.
    pub jumlah_desa: i64,
    /// Desa yang punya status yang dikenali pada periode ini (penyebut persen).
    pub jumlah_berstatus: i64,
    /// Desa tanpa status pada periode ini.
    pub tanpa_status: i64,
    /// Desa dengan teks status yang tidak dikenali.
    pub status_tidak_dikenal: i64,
    pub per_status: Vec<JumlahStatus>,
}

struct BarisDesa {
    unit_id: i64,
    nama: String,
    skor: Option<f64>,
    status: Option<String>,
}

/// Desa aktif (bukan kelurahan) di bawah `region_id`, dengan skor dan status periode itu.
fn desa_di_wilayah(
    conn: &Connection,
    dataset_id: i64,
    period: &str,
    region_id: i64,
) -> Result<Vec<BarisDesa>, String> {
    let mut st = conn
        .prepare(
            "WITH RECURSIVE sub(id) AS (
                 SELECT ?1
                 UNION ALL
                 SELECT u.id FROM ref_unit u JOIN sub s ON u.parent_id = s.id
             )
             SELECT u.id, u.name,
                    (SELECT o.value_num FROM observation o
                       JOIN variable v ON v.id = o.variable_id
                      WHERE o.dataset_id = ?2 AND o.unit_id = u.id AND o.period_value = ?3
                        AND o.dimension_value_id = 0 AND o.value_status = 'terisi'
                        AND v.code = ?4),
                    (SELECT o.value_text FROM observation o
                       JOIN variable v ON v.id = o.variable_id
                      WHERE o.dataset_id = ?2 AND o.unit_id = u.id AND o.period_value = ?3
                        AND o.dimension_value_id = 0 AND o.value_status = 'terisi'
                        AND v.code = ?5)
             FROM ref_unit u
             WHERE u.id IN (SELECT id FROM sub)
               AND u.level = 'desa'
               AND COALESCE(u.village_type, 'desa') = 'desa'
               AND u.valid_to IS NULL
             ORDER BY u.code, u.id",
        )
        .map_err(err)?;
    let rows = st
        .query_map(
            params![region_id, dataset_id, period, KODE_SKOR, KODE_STATUS],
            |r| {
                Ok(BarisDesa {
                    unit_id: r.get(0)?,
                    nama: r.get(1)?,
                    skor: r.get(2)?,
                    status: r.get(3)?,
                })
            },
        )
        .map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}

/// Jumlah dan persen desa per status di satu wilayah dan periode.
/// Persentase Desa Mandiri = `per_status` berkode `mandiri`.
pub fn ringkasan_status(
    conn: &Connection,
    dataset_id: i64,
    period: &str,
    region_id: i64,
) -> Result<RingkasanStatus, String> {
    let daftar = daftar_status(conn)?;
    let desa = desa_di_wilayah(conn, dataset_id, period, region_id)?;
    let mut jumlah = vec![0i64; daftar.len()];
    let (mut tanpa, mut tak_dikenal) = (0i64, 0i64);
    for d in &desa {
        match d.status.as_deref() {
            None => tanpa += 1,
            Some(t) => match kenali_status(&daftar, t) {
                Some(s) => {
                    let i = daftar.iter().position(|x| x.code == s.code).unwrap_or(0);
                    jumlah[i] += 1;
                }
                None => tak_dikenal += 1,
            },
        }
    }
    let berstatus: i64 = jumlah.iter().sum();
    let per_status = daftar
        .iter()
        .zip(jumlah)
        .map(|(s, n)| JumlahStatus {
            code: s.code.clone(),
            name: s.name.clone(),
            jumlah: n,
            persen: (berstatus > 0).then(|| n as f64 * 100.0 / berstatus as f64),
        })
        .collect();
    Ok(RingkasanStatus {
        period: period.to_string(),
        region_id,
        jumlah_desa: desa.len() as i64,
        jumlah_berstatus: berstatus,
        tanpa_status: tanpa,
        status_tidak_dikenal: tak_dikenal,
        per_status,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatusTidakSesuai {
    pub unit_id: i64,
    pub nama_desa: String,
    pub skor: Option<f64>,
    pub status_tercatat: Option<String>,
    /// Kode status menurut ambang Pasal 26; `None` bila skor kosong atau di luar 0-100.
    pub status_menurut_skor: Option<String>,
    pub keterangan: String,
}

/// Periksa status tercatat terhadap skor dan ambang Permendesa PDTT 9/2024.
/// Desa yang skor dan statusnya sama-sama kosong tidak dilaporkan.
pub fn periksa_status(
    conn: &Connection,
    dataset_id: i64,
    period: &str,
    region_id: i64,
) -> Result<Vec<StatusTidakSesuai>, String> {
    let daftar = daftar_status(conn)?;
    let mut hasil = Vec::new();
    for d in desa_di_wilayah(conn, dataset_id, period, region_id)? {
        let menurut_skor = d.skor.and_then(|s| klasifikasi(&daftar, s));
        let tercatat = d.status.as_deref().map(|t| kenali_status(&daftar, t));
        let keterangan = match (d.skor, tercatat, menurut_skor) {
            (None, None, _) => continue,
            (None, Some(_), _) => "Skor kosong, status terisi.".to_string(),
            (Some(_), _, None) => "Skor di luar rentang 0-100.".to_string(),
            (Some(_), None, Some(_)) => "Status kosong, skor terisi.".to_string(),
            (Some(_), Some(None), Some(_)) => "Teks status tidak dikenali.".to_string(),
            (Some(_), Some(Some(a)), Some(b)) if a.code == b.code => continue,
            (Some(s), Some(Some(_)), Some(b)) => {
                format!("Skor {s:.2} masuk rentang {} ({}).", b.name, b.legal_basis)
            }
        };
        hasil.push(StatusTidakSesuai {
            unit_id: d.unit_id,
            nama_desa: d.nama,
            skor: d.skor,
            status_tercatat: d.status,
            status_menurut_skor: menurut_skor.map(|s| s.code.clone()),
            keterangan,
        });
    }
    Ok(hasil)
}

// ============================================================
// METADATA BAWAAN
// ============================================================

/// Isi metadata dataset bawaan sekali saja, bila belum pernah diisi. Isian pengguna tidak ditimpa.
/// Klaster dan jenis data adalah usulan sampai PP pelaksana UU 28/2026 terbit (Pasal 26).
pub fn pastikan_metadata(conn: &mut Connection, dataset_id: i64, oleh: &str) -> Result<bool, String> {
    let sudah: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM dataset_metadata WHERE dataset_id = ?1)",
            [dataset_id],
            |r| r.get(0),
        )
        .map_err(err)?;
    if sudah {
        return Ok(false);
    }
    let s = |t: &str| Some(t.to_string());
    let daerah = nama_daerah(conn, dataset_id)?;
    let instansi = institution_service::nama_lengkap(conn)?.unwrap_or_else(|| format!("{DPMD} {daerah}"));
    let tx = conn.transaction().map_err(err)?;
    let judul = "Kompilasi Status Kemajuan dan Kemandirian Desa";
    let ada: Option<i64> = tx
        .query_row("SELECT id FROM statistical_activity WHERE title = ?1", [judul], |r| r.get(0))
        .optional()
        .map_err(err)?;
    let kegiatan = match ada {
        Some(id) => id,
        None => simpan_kegiatan_tx(
            &tx,
            &Kegiatan {
                title: judul.into(),
                collection_way: s("kompilasi"),
                organizer: s(&instansi),
                responsible_unit: s(&instansi),
                objective: s("Menyediakan data status kemajuan dan kemandirian desa sebagai dasar \
                    perencanaan dan evaluasi pembangunan desa."),
                schedule: s("Setelah Keputusan Menteri tentang Status Kemajuan dan Kemandirian Desa \
                    tahun berjalan ditetapkan"),
                frequency: s("Tahunan"),
                coverage_area: s(&format!("{daerah}, seluruh desa")),
                collection_method: s("Pengumpulan data sekunder"),
                collection_tool: s("Lampiran Keputusan Menteri, disalin ke templat Excel"),
                observation_unit: s("Desa"),
                presentation_level: s("Kabupaten, kecamatan, desa"),
                ..Default::default()
            },
            None,
            oleh,
        )?,
    };
    let mut m = metadata_service::ambil_dataset(&tx, dataset_id)?;
    m.activity_id = Some(kegiatan);
    m.cluster = s("sosial");
    m.access_class = s("terbuka");
    m.data_kind = s("statistik");
    m.primary_producer = s("Kementerian Desa dan Pembangunan Daerah Tertinggal, dari isian pemerintah desa");
    m.compiler = s(&instansi);
    m.collection_time = s("Setelah Keputusan Menteri tahun berjalan ditetapkan");
    m.update_schedule = s("Tahunan");
    metadata_service::simpan_dataset_tx(&tx, &m, None, oleh)?;
    for mut v in metadata_service::daftar_variabel(&tx, dataset_id)? {
        if v.concept.is_none() && VARIABEL.iter().any(|b| b.0 == v.code) {
            v.concept = s(if v.code == KODE_STATUS { KONSEP_STATUS } else { KONSEP_INDEKS });
            metadata_service::simpan_variabel_tx(&tx, &v, None, oleh)?;
        }
    }
    tx.commit().map_err(err)?;
    Ok(true)
}

// ============================================================
// INDIKATOR BAWAAN
// ============================================================

const DASAR_HUKUM: &str = "Permendesa PDTT 9/2024 tentang Indeks Desa (Pasal 26); \
    Kepmendesa PDT 343/2025 dan 728/2026 tentang Status Kemajuan dan Kemandirian Desa";
const DPMD: &str = "Dinas Pemberdayaan Masyarakat dan Desa";
const KEGIATAN: &str = "Kompilasi produk administrasi: Status Kemajuan dan Kemandirian Desa \
    (lampiran Kepmendesa PDT, tahunan)";
const PENYAJIAN: &str = "Kabupaten, kecamatan; tahunan";
const LEVEL: &str = "Kabupaten/kota, kecamatan";
const KONSEP_STATUS: &str = "Status kemajuan dan kemandirian desa adalah klasifikasi desa menjadi \
    Sangat Tertinggal, Tertinggal, Berkembang, Maju, dan Mandiri berdasarkan Nilai Indeks Desa \
    (Permendesa PDTT 9/2024 Pasal 26), yang ditetapkan tiap tahun dengan Keputusan Menteri Desa \
    dan Pembangunan Daerah Tertinggal.";
const KONSEP_INDEKS: &str = "Indeks Desa adalah ukuran komposit kemajuan dan kemandirian desa \
    yang disusun dari enam dimensi: layanan dasar, sosial, ekonomi, lingkungan, aksesibilitas, dan \
    tata kelola pemerintahan desa (Permendesa PDTT 9/2024). Nilainya 0 sampai 100.";

/// Satu indikator bawaan: input registry dan MS-Ind-nya.
pub struct IndikatorBawaan {
    pub input: IndicatorInput,
    pub metadata: IndicatorMetadata,
}

fn var_hitung(
    vars: &HashMap<String, i64>,
    kode: &str,
    alias: &str,
    aggregate: &str,
    filter: Option<&str>,
    offset: i64,
) -> Result<IndicatorVariabel, String> {
    let id = *vars
        .get(kode)
        .ok_or_else(|| format!("Variabel {kode} tidak ada di dataset Indeks Desa."))?;
    Ok(IndicatorVariabel {
        variable_id: id,
        alias: alias.to_string(),
        aggregate: aggregate.to_string(),
        filter_text: filter.map(str::to_string),
        period_offset: offset,
    })
}

fn meta(konsep: &str, metode: String, ukuran: &str) -> IndicatorMetadata {
    IndicatorMetadata {
        concept: Some(konsep.to_string()),
        method_text: Some(metode),
        measure: Some(ukuran.to_string()),
        presentation_classification: Some(PENYAJIAN.to_string()),
        is_composite: false,
        builder_indicators: None,
        producing_activity: Some(KEGIATAN.to_string()),
        estimation_level: Some(LEVEL.to_string()),
        is_public: true,
        legal_basis: Some(DASAR_HUKUM.to_string()),
    }
}

/// Indikator resmi dari dataset Indeks Desa. Semua dihitung per tahun untuk setiap wilayah;
/// yang bermakna disajikan untuk kabupaten dan kecamatan.
pub fn daftar_indikator_bawaan(
    conn: &Connection,
    dataset_id: i64,
) -> Result<Vec<IndikatorBawaan>, String> {
    let daerah = nama_daerah(conn, dataset_id)?;
    let mut st = conn
        .prepare("SELECT code, id FROM variable WHERE dataset_id = ?1 AND archived_at IS NULL")
        .map_err(err)?;
    let vars: HashMap<String, i64> = st
        .query_map([dataset_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let mut hasil = Vec::new();

    for s in daftar_status(conn)? {
        let rentang = format!("{:.2} sampai {:.2}", s.min_score, s.max_score).replace('.', ",");
        hasil.push(IndikatorBawaan {
            input: IndicatorInput {
                code: format!("indeks_desa_jumlah_{}", s.code),
                name: format!("Jumlah Desa {}", s.name),
                definition: Some(format!(
                    "Banyaknya desa berstatus {} menurut Keputusan Menteri Desa dan Pembangunan \
                     Daerah Tertinggal tentang Status Kemajuan dan Kemandirian Desa pada tahun \
                     tersebut. Status {} berlaku untuk Nilai Indeks Desa {}.",
                    s.name, s.name, rentang
                )),
                interpretation: Some(format!(
                    "Makin banyak desa {}, makin besar bagian wilayah yang berada pada tingkat \
                     kemajuan tersebut. Kelurahan tidak diukur Indeks Desa.",
                    s.name
                )),
                unit: Some("desa".into()),
                formula: "n".into(),
                aggregation_rule: None,
                unit_counts: vec![], variables: vec![var_hitung(
                    &vars,
                    KODE_STATUS,
                    "n",
                    "count_text",
                    Some(&s.name),
                    0,
                )?],
            },
            metadata: meta(
                KONSEP_STATUS,
                format!(
                    "Banyaknya desa di wilayah dengan status {} pada tahun t.",
                    s.name
                ),
                "jumlah",
            ),
        });
        let mut m = meta(
            KONSEP_STATUS,
            format!(
                "(Jumlah desa berstatus {} ÷ jumlah desa yang memiliki status) × 100, \
                 pada tahun t.",
                s.name
            ),
            "persentase",
        );
        if s.code == "mandiri" {
            m.legal_basis = Some(format!(
                "{DASAR_HUKUM}; indikator RPJMD {daerah}"
            ));
        }
        hasil.push(IndikatorBawaan {
            input: IndicatorInput {
                code: format!("indeks_desa_persen_{}", s.code),
                name: format!("Persentase Desa {}", s.name),
                definition: Some(format!(
                    "Perbandingan antara banyaknya desa berstatus {} dan banyaknya desa yang \
                     memiliki status kemajuan dan kemandirian desa pada tahun tersebut, \
                     dinyatakan dalam persen.",
                    s.name
                )),
                interpretation: Some(format!(
                    "Makin tinggi nilainya, makin besar proporsi desa berstatus {}. Desa tanpa \
                     status tidak dihitung sebagai penyebut.",
                    s.name
                )),
                unit: Some("persen".into()),
                formula: "n / total * 100".into(),
                aggregation_rule: None,
                unit_counts: vec![], variables: vec![
                    var_hitung(&vars, KODE_STATUS, "n", "count_text", Some(&s.name), 0)?,
                    var_hitung(&vars, KODE_STATUS, "total", "count", None, 0)?,
                ],
            },
            metadata: m,
        });
    }

    hasil.push(IndikatorBawaan {
        input: IndicatorInput {
            code: "indeks_desa_rata_rata_nilai".into(),
            name: "Rata-rata Nilai Indeks Desa".into(),
            definition: Some(
                "Jumlah Nilai Indeks Desa seluruh desa di wilayah dibagi banyaknya desa yang \
                 memiliki nilai, pada tahun tersebut."
                    .into(),
            ),
            interpretation: Some(
                "Makin tinggi nilainya (0 sampai 100), makin maju dan mandiri desa-desa di \
                 wilayah secara rata-rata. Rata-rata 79,63 atau lebih setara rentang Mandiri."
                    .into(),
            ),
            unit: Some("nilai indeks (0-100)".into()),
            formula: "s / n".into(),
            aggregation_rule: None,
            unit_counts: vec![], variables: vec![
                var_hitung(&vars, KODE_SKOR, "s", "sum", None, 0)?,
                var_hitung(&vars, KODE_SKOR, "n", "count", None, 0)?,
            ],
        },
        metadata: meta(
            KONSEP_INDEKS,
            "Σ Nilai Indeks Desa ÷ banyaknya desa yang memiliki nilai, pada tahun t.".into(),
            "rata_rata",
        ),
    });

    for (kode, nama, _, _, _) in VARIABEL.iter().filter(|v| v.0.starts_with("dimensi_")) {
        let dimensi = nama.trim_start_matches("Dimensi ");
        hasil.push(IndikatorBawaan {
            input: IndicatorInput {
                code: format!("indeks_desa_rata_rata_{kode}"),
                name: format!("Rata-rata Skor Dimensi {dimensi} Indeks Desa"),
                definition: Some(format!(
                    "Jumlah skor dimensi {} Indeks Desa seluruh desa di wilayah dibagi \
                     banyaknya desa yang memiliki skor, pada tahun tersebut.",
                    dimensi.to_lowercase()
                )),
                interpretation: Some(
                    "Makin tinggi nilainya, makin baik kondisi desa pada dimensi ini secara \
                     rata-rata. Bandingkan antardimensi untuk melihat titik lemah wilayah."
                        .into(),
                ),
                unit: Some("skor".into()),
                formula: "s / n".into(),
                aggregation_rule: None,
                unit_counts: vec![], variables: vec![
                    var_hitung(&vars, kode, "s", "sum", None, 0)?,
                    var_hitung(&vars, kode, "n", "count", None, 0)?,
                ],
            },
            metadata: meta(
                KONSEP_INDEKS,
                format!(
                    "Σ skor dimensi {} ÷ banyaknya desa yang memiliki skor, pada tahun t.",
                    dimensi.to_lowercase()
                ),
                "rata_rata",
            ),
        });
    }

    let mut m = meta(
        KONSEP_INDEKS,
        "Rata-rata Nilai Indeks Desa tahun t dikurangi Rata-rata Nilai Indeks Desa tahun t-1."
            .into(),
        "selisih",
    );
    m.is_composite = true;
    m.builder_indicators = Some("Rata-rata Nilai Indeks Desa".into());
    hasil.push(IndikatorBawaan {
        input: IndicatorInput {
            code: "indeks_desa_selisih_rata_rata_nilai".into(),
            name: "Selisih Rata-rata Nilai Indeks Desa terhadap Tahun Sebelumnya".into(),
            definition: Some(
                "Rata-rata Nilai Indeks Desa pada tahun tersebut dikurangi rata-rata pada tahun \
                 sebelumnya."
                    .into(),
            ),
            interpretation: Some(
                "Nilai positif berarti desa-desa di wilayah rata-rata membaik; negatif berarti \
                 menurun. Kosong bila data tahun sebelumnya belum ada."
                    .into(),
            ),
            unit: Some("poin".into()),
            formula: "s / n - s0 / n0".into(),
            aggregation_rule: None,
            unit_counts: vec![], variables: vec![
                var_hitung(&vars, KODE_SKOR, "s", "sum", None, 0)?,
                var_hitung(&vars, KODE_SKOR, "n", "count", None, 0)?,
                var_hitung(&vars, KODE_SKOR, "s0", "sum", None, -1)?,
                var_hitung(&vars, KODE_SKOR, "n0", "count", None, -1)?,
            ],
        },
        metadata: m,
    });
    Ok(hasil)
}

/// Daftarkan indikator bawaan yang belum ada (menurut kode). Indikator yang sudah ada,
/// termasuk yang diubah pengguna, tidak disentuh. Mengembalikan banyaknya yang dibuat.
pub fn pastikan_indikator(conn: &Connection, dataset_id: i64) -> Result<usize, String> {
    let mut dibuat = 0;
    for b in daftar_indikator_bawaan(conn, dataset_id)? {
        let ada = conn
            .query_row(
                "SELECT 1 FROM indicator WHERE code = ?1",
                [&b.input.code],
                |_| Ok(()),
            )
            .optional()
            .map_err(err)?
            .is_some();
        if ada {
            continue;
        }
        let id = indicator_service::buat(conn, &b.input)?;
        indicator_service::simpan_metadata(conn, id, &b.metadata)?;
        dibuat += 1;
    }
    Ok(dibuat)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::migrations;

    #[test]
    fn metadata_bawaan_lengkap_dan_tidak_menimpa() {
        let mut c = db();
        let ds = pastikan_dataset(&mut c, "uji").unwrap();
        pastikan_indikator(&c, ds).unwrap();
        assert!(pastikan_metadata(&mut c, ds, "uji").unwrap());
        let k = metadata_service::kelengkapan(&c, ds).unwrap();
        assert!(k.lengkap, "{:?}", k.kekurangan);
        assert!(k.saran.is_empty(), "{:?}", k.saran);
        c.execute("UPDATE dataset_metadata SET cluster = 'ekonomi'", []).unwrap();
        assert!(!pastikan_metadata(&mut c, ds, "uji").unwrap());
        assert_eq!(metadata_service::ambil_dataset(&c, ds).unwrap().cluster.as_deref(), Some("ekonomi"));
    }

    // Data sintetis: nama desa dan skor fiktif.
    fn db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        migrations::configure(&c).unwrap();
        migrations::run_migrations(&mut c).unwrap();
        c.execute_batch(
            "INSERT INTO ref_unit (id, code, name, level, parent_id, village_type) VALUES
                 (1, '99',         'Provinsi Uji',  'provinsi',  NULL, NULL),
                 (2, '9901',       'Kabupaten Uji', 'kabupaten', 1,    NULL),
                 (3, '990101',     'Kecamatan A',   'kecamatan', 2,    NULL),
                 (4, '990102',     'Kecamatan B',   'kecamatan', 2,    NULL),
                 (10, '9901012001', 'Desa Satu',    'desa', 3, 'desa'),
                 (11, '9901012002', 'Desa Dua',     'desa', 3, 'desa'),
                 (12, '9901011003', 'Kelurahan Uji','desa', 3, 'kelurahan'),
                 (13, '9901022001', 'Desa Tiga',    'desa', 4, 'desa'),
                 (14, '9901022002', 'Desa Empat',   'desa', 4, 'desa');",
        )
        .unwrap();
        c
    }

    fn var(c: &Connection, ds: i64, kode: &str) -> i64 {
        c.query_row(
            "SELECT id FROM variable WHERE dataset_id = ?1 AND code = ?2",
            params![ds, kode],
            |r| r.get(0),
        )
        .unwrap()
    }

    fn isi(
        c: &Connection,
        ds: i64,
        unit: i64,
        period: &str,
        skor: Option<f64>,
        status: Option<&str>,
    ) {
        if let Some(s) = skor {
            c.execute(
                "INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_num)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![ds, var(c, ds, KODE_SKOR), unit, period, s],
            )
            .unwrap();
        }
        if let Some(t) = status {
            c.execute(
                "INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_text)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![ds, var(c, ds, KODE_STATUS), unit, period, t],
            )
            .unwrap();
        }
    }

    fn hasil(c: &Connection, kode: &str, region: i64, period: &str) -> (Option<f64>, String, bool) {
        let id: i64 = c
            .query_row("SELECT id FROM indicator WHERE code = ?1", [kode], |r| {
                r.get(0)
            })
            .unwrap();
        indicator_service::hitung(c, id, period).unwrap();
        c.query_row(
            "SELECT value_num, value_status, is_stale FROM indicator_result
             WHERE indicator_id = ?1 AND region_id = ?2 AND period_value = ?3",
            params![id, region, period],
            |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? != 0)),
        )
        .unwrap()
    }

    fn dekat(a: Option<f64>, b: f64) -> bool {
        a.is_some_and(|x| (x - b).abs() < 1e-9)
    }

    #[test]
    fn indikator_bawaan_terdaftar_sekali_dengan_ms_ind() {
        let mut c = db();
        let ds = pastikan_dataset(&mut c, "uji").unwrap();
        assert_eq!(pastikan_indikator(&c, ds).unwrap(), 18);
        assert_eq!(pastikan_indikator(&c, ds).unwrap(), 0);
        let semua = indicator_service::daftar(&c).unwrap();
        assert_eq!(semua.len(), 18);
        for ind in &semua {
            let m = indicator_service::ambil_metadata(&c, ind.id)
                .unwrap()
                .expect("MS-Ind ada");
            assert!(m.concept.is_some() && m.method_text.is_some() && m.measure.is_some());
            assert!(ind.definition.is_some() && ind.interpretation.is_some() && ind.unit.is_some());
            // Kaidah nama: diawali ukuran.
            let awal = ["Jumlah ", "Persentase ", "Rata-rata ", "Selisih "];
            assert!(awal.iter().any(|a| ind.name.starts_with(a)), "{}", ind.name);
        }
        let mandiri = semua
            .iter()
            .find(|i| i.code == "indeks_desa_persen_mandiri")
            .unwrap();
        assert_eq!(mandiri.name, "Persentase Desa Mandiri");
        let m = indicator_service::ambil_metadata(&c, mandiri.id)
            .unwrap()
            .unwrap();
        assert!(m.legal_basis.unwrap().contains("RPJMD"));
    }

    #[test]
    fn indikator_dihitung_per_kecamatan_dan_kabupaten() {
        let mut c = db();
        let ds = pastikan_dataset(&mut c, "uji").unwrap();
        pastikan_indikator(&c, ds).unwrap();
        // 2025: hanya Kecamatan A berdata. 2026: semua desa.
        isi(&c, ds, 10, "2025", Some(78.0), Some("Maju"));
        isi(&c, ds, 11, "2025", Some(70.0), Some("Maju"));
        isi(&c, ds, 10, "2026", Some(81.0), Some("MANDIRI"));
        isi(&c, ds, 11, "2026", Some(75.0), Some("Maju"));
        isi(&c, ds, 13, "2026", Some(80.0), Some("Desa Mandiri"));
        isi(&c, ds, 14, "2026", Some(56.0), Some("Tertinggal"));

        // Kabupaten (id 2) dan kecamatan (3 = A, 4 = B).
        assert!(dekat(
            hasil(&c, "indeks_desa_persen_mandiri", 2, "2026").0,
            50.0
        ));
        assert!(dekat(
            hasil(&c, "indeks_desa_persen_mandiri", 3, "2026").0,
            50.0
        ));
        assert!(dekat(
            hasil(&c, "indeks_desa_persen_mandiri", 4, "2026").0,
            50.0
        ));
        assert!(dekat(
            hasil(&c, "indeks_desa_jumlah_mandiri", 2, "2026").0,
            2.0
        ));
        assert!(dekat(
            hasil(&c, "indeks_desa_jumlah_tertinggal", 2, "2026").0,
            1.0
        ));
        assert!(dekat(
            hasil(&c, "indeks_desa_persen_maju", 2, "2026").0,
            25.0
        ));
        // Nol sebenarnya: ada data tetapi tidak ada desa berstatus itu.
        assert!(dekat(
            hasil(&c, "indeks_desa_jumlah_sangat_tertinggal", 2, "2026").0,
            0.0
        ));
        assert!(dekat(
            hasil(&c, "indeks_desa_rata_rata_nilai", 2, "2026").0,
            73.0
        ));
        assert!(dekat(
            hasil(&c, "indeks_desa_rata_rata_nilai", 3, "2026").0,
            78.0
        ));

        // Selisih terhadap tahun sebelumnya: Kec. A 78 - 74 = 4; Kec. B belum ada 2025.
        assert!(dekat(
            hasil(&c, "indeks_desa_selisih_rata_rata_nilai", 3, "2026").0,
            4.0
        ));
        let (v, st, _) = hasil(&c, "indeks_desa_selisih_rata_rata_nilai", 4, "2026");
        assert_eq!((v, st.as_str()), (None, "kosong"));

        // Wilayah tanpa data sama sekali: kosong, bukan nol.
        let (v, st, _) = hasil(&c, "indeks_desa_jumlah_mandiri", 4, "2025");
        assert_eq!((v, st.as_str()), (None, "kosong"));
    }

    #[test]
    fn data_tahun_lalu_berubah_menandai_selisih_usang() {
        let mut c = db();
        let ds = pastikan_dataset(&mut c, "uji").unwrap();
        pastikan_indikator(&c, ds).unwrap();
        isi(&c, ds, 10, "2025", Some(70.0), None);
        isi(&c, ds, 10, "2026", Some(80.0), None);
        let (v, _, usang) = hasil(&c, "indeks_desa_selisih_rata_rata_nilai", 3, "2026");
        assert!(dekat(v, 10.0) && !usang);
        c.execute(
            "UPDATE observation SET value_num = 72 WHERE period_value = '2025' AND unit_id = 10",
            [],
        )
        .unwrap();
        let id: i64 = c
            .query_row(
                "SELECT id FROM indicator WHERE code = 'indeks_desa_selisih_rata_rata_nilai'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let usang: i64 = c
            .query_row(
                "SELECT is_stale FROM indicator_result
                 WHERE indicator_id = ?1 AND region_id = 3 AND period_value = '2026'",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(usang, 1);
        assert!(dekat(
            hasil(&c, "indeks_desa_selisih_rata_rata_nilai", 3, "2026").0,
            8.0
        ));
    }

    #[test]
    fn ambang_sesuai_pasal_26() {
        let c = db();
        let d = daftar_status(&c).unwrap();
        let kode = |s: f64| klasifikasi(&d, s).map(|x| x.code.as_str());
        assert_eq!(d.len(), 5);
        assert_eq!(kode(0.0), Some("sangat_tertinggal"));
        assert_eq!(kode(49.48), Some("sangat_tertinggal"));
        assert_eq!(kode(49.49), Some("tertinggal"));
        assert_eq!(kode(57.38), Some("tertinggal"));
        assert_eq!(kode(57.39), Some("berkembang"));
        assert_eq!(kode(69.34), Some("berkembang"));
        assert_eq!(kode(69.35), Some("maju"));
        assert_eq!(kode(79.62), Some("maju"));
        assert_eq!(kode(79.63), Some("mandiri"));
        assert_eq!(kode(100.0), Some("mandiri"));
        // Pembulatan dua desimal: 79.625 menjadi 79.63.
        assert_eq!(kode(79.625), Some("mandiri"));
        assert_eq!(kode(79.6249), Some("maju"));
        assert_eq!(kode(-0.01), None);
        assert_eq!(kode(100.01), None);
        assert_eq!(kode(f64::NAN), None);
    }

    #[test]
    fn setiap_skor_dua_desimal_punya_tepat_satu_status() {
        let c = db();
        let d = daftar_status(&c).unwrap();
        let mut sebelumnya = 0;
        for h in 0..=10_000 {
            let s = h as f64 / 100.0;
            let cocok = d
                .iter()
                .filter(|x| ratusan(x.min_score) <= h && h <= ratusan(x.max_score))
                .count();
            assert_eq!(cocok, 1, "skor {s}");
            let urutan = klasifikasi(&d, s).unwrap().sort_order;
            assert!(urutan >= sebelumnya, "status turun pada skor {s}");
            sebelumnya = urutan;
        }
    }

    #[test]
    fn ambang_tidak_bisa_diubah_di_luar_migrasi() {
        let c = db();
        assert!(c
            .execute(
                "UPDATE ref_village_status SET min_score = 70 WHERE code = 'mandiri'",
                []
            )
            .is_err());
        assert!(c.execute("DELETE FROM ref_village_status", []).is_err());
    }

    #[test]
    fn kenali_teks_status() {
        let c = db();
        let d = daftar_status(&c).unwrap();
        let kode = |t: &str| kenali_status(&d, t).map(|x| x.code.as_str());
        assert_eq!(kode("MANDIRI"), Some("mandiri"));
        assert_eq!(kode("Sangat Tertinggal"), Some("sangat_tertinggal"));
        assert_eq!(kode("  sangat   tertinggal "), Some("sangat_tertinggal"));
        assert_eq!(kode("Desa Maju"), Some("maju"));
        assert_eq!(kode("\"Berkembang\""), Some("berkembang"));
        assert_eq!(kode("maju"), Some("maju"));
        assert_eq!(kode("Swadaya"), None);
    }

    #[test]
    fn dataset_bawaan_dibuat_sekali_dengan_audit() {
        let mut c = db();
        let id = pastikan_dataset(&mut c, "uji").unwrap();
        assert_eq!(pastikan_dataset(&mut c, "uji").unwrap(), id);
        let n_var: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM variable WHERE dataset_id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n_var, VARIABEL.len() as i64);
        let n_audit: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM audit_log WHERE dataset_id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n_audit, 1 + VARIABEL.len() as i64);
        let n_batch: i64 = c
            .query_row("SELECT COUNT(DISTINCT batch_id) FROM audit_log", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            n_batch, 1,
            "pemanggilan kedua tidak boleh membuat batch baru"
        );
        let tipe: String = c
            .query_row(
                "SELECT data_type FROM variable WHERE dataset_id = ?1 AND code = ?2",
                params![id, KODE_STATUS],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tipe, "category");
    }

    #[test]
    fn variabel_yang_hilang_ditambahkan_ulang() {
        let mut c = db();
        let id = pastikan_dataset(&mut c, "uji").unwrap();
        c.execute(
            "DELETE FROM variable WHERE dataset_id = ?1 AND code = 'dimensi_sosial'",
            [id],
        )
        .unwrap();
        pastikan_dataset(&mut c, "uji").unwrap();
        let n_var: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM variable WHERE dataset_id = ?1",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n_var, VARIABEL.len() as i64);
    }

    #[test]
    fn dataset_pengguna_bernama_sama_tidak_disentuh() {
        let mut c = db();
        c.execute(
            "INSERT INTO dataset (name, period_type) VALUES ('Indeks Desa', 'tahunan')",
            [],
        )
        .unwrap();
        let e = pastikan_dataset(&mut c, "uji").unwrap_err();
        assert!(e.contains("Ganti nama"), "{e}");
        let n_var: i64 = c
            .query_row("SELECT COUNT(*) FROM variable", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n_var, 0);
    }

    #[test]
    fn persentase_desa_mandiri_per_wilayah() {
        let mut c = db();
        let ds = pastikan_dataset(&mut c, "uji").unwrap();
        isi(&c, ds, 10, "2026", Some(81.0), Some("MANDIRI"));
        isi(&c, ds, 11, "2026", Some(75.0), Some("Maju"));
        isi(&c, ds, 13, "2026", Some(80.0), Some("Mandiri"));
        // Desa Empat (14) belum ada data; kelurahan tidak dihitung.
        let r = ringkasan_status(&c, ds, "2026", 2).unwrap();
        assert_eq!(r.jumlah_desa, 4);
        assert_eq!(r.jumlah_berstatus, 3);
        assert_eq!(r.tanpa_status, 1);
        assert_eq!(r.status_tidak_dikenal, 0);
        let mandiri = r.per_status.iter().find(|s| s.code == "mandiri").unwrap();
        assert_eq!(mandiri.jumlah, 2);
        assert!((mandiri.persen.unwrap() - 200.0 / 3.0).abs() < 1e-9);

        let a = ringkasan_status(&c, ds, "2026", 3).unwrap();
        assert_eq!((a.jumlah_desa, a.jumlah_berstatus), (2, 2));
        let mandiri = a.per_status.iter().find(|s| s.code == "mandiri").unwrap();
        assert_eq!(mandiri.persen, Some(50.0));

        // Periode tanpa data: persen kosong, bukan nol.
        let kosong = ringkasan_status(&c, ds, "2025", 2).unwrap();
        assert_eq!(kosong.jumlah_berstatus, 0);
        assert!(kosong.per_status.iter().all(|s| s.persen.is_none()));
    }

    #[test]
    fn periksa_status_terhadap_skor() {
        let mut c = db();
        let ds = pastikan_dataset(&mut c, "uji").unwrap();
        isi(&c, ds, 10, "2026", Some(79.63), Some("Mandiri")); // sesuai
        isi(&c, ds, 11, "2026", Some(79.62), Some("Mandiri")); // seharusnya Maju
        isi(&c, ds, 13, "2026", Some(60.0), None); // status kosong
        isi(&c, ds, 14, "2026", None, Some("Swadaya")); // skor kosong
        let h = periksa_status(&c, ds, "2026", 2).unwrap();
        assert_eq!(h.len(), 3);
        assert_eq!(h[0].unit_id, 11);
        assert_eq!(h[0].status_menurut_skor.as_deref(), Some("maju"));
        assert_eq!(h[1].unit_id, 13);
        assert_eq!(h[1].keterangan, "Status kosong, skor terisi.");
        assert_eq!(h[2].unit_id, 14);
        assert_eq!(h[2].keterangan, "Skor kosong, status terisi.");
    }
}
