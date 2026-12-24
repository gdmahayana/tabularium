// SPDX-License-Identifier: AGPL-3.0-only
//! Status pemeriksaan per dataset-periode (PRD KF-01 sampai KF-03).
//! Spesifikasi: `docs/spec/status-dataset-periode.md`. Area berisiko: menulis audit.
use crate::database::audit::{buat_batch, catat_audit, EntriAudit};
use crate::database::{package_service, personal_service, quality_service, recap_service, record_column_service};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};

/// Urutan status dari yang paling awal. Dipakai untuk status gabungan (yang paling awal menang).
pub const URUTAN_STATUS: [&str; 5] = ["draf", "diperiksa", "disetujui", "diserahkan", "diterima"];

/// Status yang boleh dipublikasikan atau diekspor ke luar (KF-05).
pub fn boleh_dipublikasikan(status: &str) -> bool {
    matches!(status, "disetujui" | "diserahkan" | "diterima")
}

pub fn peringkat(status: &str) -> usize {
    URUTAN_STATUS.iter().position(|s| *s == status).unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DatasetPeriod {
    pub id: i64,
    pub dataset_id: i64,
    pub period_value: String,
    pub version: i64,
    pub status: String,
    pub locked: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transisi {
    pub id: i64,
    pub version: i64,
    pub from_status: Option<String>,
    pub to_status: String,
    pub reason: String,
    pub actor_name: String,
    pub actor_role: String,
    pub actor_position: Option<String>,
    pub decided_at: String,
    pub evidence_ref: Option<String>,
    pub recorded_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PindahStatusInput {
    pub dataset_id: i64,
    pub period_value: String,
    pub to_status: String,
    pub reason: String,
    /// Nama yang memutuskan. Untuk disetujui: peninjau (Walidata Pendukung).
    pub actor_name: Option<String>,
    pub actor_position: Option<String>,
    /// Tanggal keputusan (YYYY-MM-DD). Kosong = hari ini.
    pub decided_at: Option<String>,
    pub evidence_ref: Option<String>,
}

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

fn isi(t: &Option<String>) -> Option<&str> {
    t.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

/// Langkah yang sah dari satu status, dengan pelaku yang dicatat.
fn aturan(dari: &str, ke: &str) -> Option<&'static str> {
    match (dari, ke) {
        ("draf", "diperiksa") => Some("operator"),
        ("diperiksa", "draf") => Some("operator"),
        ("diperiksa", "disetujui") => Some("walidata_pendukung"),
        ("disetujui", "draf") => Some("operator"),
        ("disetujui", "diserahkan") => Some("operator"),
        ("diserahkan", "diterima") => Some("walidata"),
        ("diserahkan", "draf") => Some("operator"),
        ("diterima", "draf") => Some("operator"),
        _ => None,
    }
}

fn pesan_ditolak(dari: &str, ke: &str) -> String {
    let langkah = match ke {
        "diperiksa" => "Hanya data berstatus Draf yang bisa ditandai Diperiksa.",
        "disetujui" => "Tandai Diperiksa dulu sebelum mencatat persetujuan Walidata Pendukung.",
        "diserahkan" => "Catat persetujuan Walidata Pendukung dulu sebelum menandai Diserahkan.",
        "diterima" => "Tandai Diserahkan dulu sebelum mencatat Diterima Walidata.",
        "draf" => "Data ini sudah berstatus Draf.",
        _ => "Status tujuan tidak dikenal.",
    };
    format!("Status tidak bisa dipindah dari {dari} ke {ke}. {langkah}")
}

fn baca(r: &rusqlite::Row) -> rusqlite::Result<DatasetPeriod> {
    Ok(DatasetPeriod {
        id: r.get(0)?,
        dataset_id: r.get(1)?,
        period_value: r.get(2)?,
        version: r.get(3)?,
        status: r.get(4)?,
        locked: r.get::<_, i64>(5)? != 0,
        updated_at: r.get(6)?,
    })
}

const KOLOM: &str = "id, dataset_id, period_value, version, status, locked, updated_at";

pub fn ambil(conn: &Connection, dataset_id: i64, period: &str) -> Result<Option<DatasetPeriod>, String> {
    conn.query_row(
        &format!("SELECT {KOLOM} FROM dataset_period WHERE dataset_id = ?1 AND period_value = ?2"),
        params![dataset_id, period],
        baca,
    )
    .optional()
    .map_err(err)
}

/// Semua periode satu dataset, terbaru dulu.
pub fn daftar(conn: &Connection, dataset_id: i64) -> Result<Vec<DatasetPeriod>, String> {
    let mut st = conn
        .prepare(&format!(
            "SELECT {KOLOM} FROM dataset_period WHERE dataset_id = ?1 ORDER BY period_value DESC"
        ))
        .map_err(err)?;
    let rows = st.query_map([dataset_id], baca).map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}

/// Semua pasangan dataset-periode, kecuali milik dataset yang diarsipkan.
pub fn semua(conn: &Connection) -> Result<Vec<DatasetPeriod>, String> {
    let mut st = conn
        .prepare(&format!("SELECT {KOLOM} FROM dataset_period
             WHERE dataset_id IN (SELECT id FROM dataset WHERE archived_at IS NULL) ORDER BY dataset_id, period_value"))
        .map_err(err)?;
    let rows = st.query_map([], baca).map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}

pub fn riwayat(conn: &Connection, dataset_period_id: i64) -> Result<Vec<Transisi>, String> {
    let mut st = conn
        .prepare(
            "SELECT id, version, from_status, to_status, reason, actor_name, actor_role,
                    actor_position, decided_at, evidence_ref, recorded_at
             FROM dataset_period_transition WHERE dataset_period_id = ?1 ORDER BY id DESC",
        )
        .map_err(err)?;
    let rows = st
        .query_map([dataset_period_id], |r| {
            Ok(Transisi {
                id: r.get(0)?,
                version: r.get(1)?,
                from_status: r.get(2)?,
                to_status: r.get(3)?,
                reason: r.get(4)?,
                actor_name: r.get(5)?,
                actor_role: r.get(6)?,
                actor_position: r.get(7)?,
                decided_at: r.get(8)?,
                evidence_ref: r.get(9)?,
                recorded_at: r.get(10)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}

/// Pastikan pasangan dataset-periode ada (status draf). Dipanggil di dalam transaksi
/// impor atau input manual, sebelum observasi ditulis. Mengembalikan id.
pub fn pastikan(tx: &Transaction, dataset_id: i64, period: &str, oleh: &str) -> Result<i64, String> {
    if let Some(dp) = ambil(tx, dataset_id, period)? {
        return Ok(dp.id);
    }
    tx.execute(
        "INSERT INTO dataset_period (dataset_id, period_value) VALUES (?1, ?2)",
        params![dataset_id, period],
    )
    .map_err(err)?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO dataset_period_transition
             (dataset_period_id, version, from_status, to_status, reason, actor_name,
              actor_role, decided_at)
         VALUES (?1, 1, NULL, 'draf', 'Data periode ini pertama kali disimpan.', ?2, 'operator',
                 strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        params![id, oleh],
    )
    .map_err(err)?;
    catat_audit(
        tx,
        &EntriAudit {
            entity_type: "dataset_period",
            entity_id: id,
            dataset_id: Some(dataset_id),
            action: "create",
            field: Some("status"),
            old_value: None,
            new_value: Some("draf"),
            reason: Some(period),
            batch_id: None,
            changed_by: oleh,
        },
    )?;
    Ok(id)
}

fn tanggal_sah(t: &str) -> bool {
    let b = t.as_bytes();
    t.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && t.chars().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// Pindahkan status sesuai aturan, catat riwayat dan audit. Mengembalikan status baru.
pub fn pindah(conn: &mut Connection, input: &PindahStatusInput, oleh: &str) -> Result<DatasetPeriod, String> {
    let tx = conn.transaction().map_err(err)?;
    let baru = pindah_tx(&tx, input, oleh)?;
    tx.commit().map_err(err)?;
    Ok(baru)
}

/// Kembalikan periode ke draf karena datanya berubah. Tanpa efek bila sudah draf.
/// Periode yang sudah diserahkan naik versi (sama dengan "buka revisi").
pub fn kembalikan_ke_draf(
    tx: &Transaction,
    dataset_id: i64,
    period: &str,
    alasan: &str,
    oleh: &str,
) -> Result<(), String> {
    match ambil(tx, dataset_id, period)? {
        Some(dp) if dp.status != "draf" => pindah_tx(
            tx,
            &PindahStatusInput {
                dataset_id,
                period_value: period.to_string(),
                to_status: "draf".into(),
                reason: alasan.to_string(),
                actor_name: None,
                actor_position: None,
                decided_at: None,
                evidence_ref: None,
            },
            oleh,
        )
        .map(|_| ()),
        _ => Ok(()),
    }
}

/// Seperti [pindah], di dalam transaksi pemanggil.
pub fn pindah_tx(tx: &Transaction, input: &PindahStatusInput, oleh: &str) -> Result<DatasetPeriod, String> {
    let ke = input.to_status.trim();
    if !URUTAN_STATUS.contains(&ke) {
        return Err(format!("Status '{ke}' tidak dikenal."));
    }
    let alasan = input.reason.trim();
    if alasan.is_empty() {
        return Err("Alasan atau catatan wajib diisi.".into());
    }
    let dp = ambil(tx, input.dataset_id, &input.period_value)?.ok_or_else(|| {
        format!(
            "Periode {} belum punya data di dataset ini. Impor datanya dulu.",
            input.period_value
        )
    })?;
    let peran = aturan(&dp.status, ke).ok_or_else(|| pesan_ditolak(&dp.status, ke))?;

    let nama = isi(&input.actor_name);
    let jabatan = isi(&input.actor_position);
    let bukti = isi(&input.evidence_ref);
    let tanggal = isi(&input.decided_at);
    if let Some(t) = tanggal {
        if !tanggal_sah(t) {
            return Err("Tanggal keputusan harus berformat TTTT-BB-HH, misalnya 2026-12-21.".into());
        }
    }
    match ke {
        // Gerbang validasi: tanpa galat, dan setiap peringatan sudah bercatatan (KF-10).
        "diperiksa" => quality_service::gerbang(tx, &dp, oleh)?,
        "disetujui" => {
            if nama.is_none() || jabatan.is_none() || tanggal.is_none() {
                return Err("Isi nama, jabatan, dan tanggal persetujuan Walidata Pendukung.".into());
            }
            if bukti.is_none() {
                return Err("Isi rujukan bukti persetujuan (nomor nota dinas, disposisi, atau surat).".into());
            }
        }
        "diserahkan" if bukti.is_none() => {
            return Err("Isi bukti input ke portal (nomor laporan portal atau nama berkas tangkapan layar).".into());
        }
        // Yang diinput ke portal harus sama dengan isi paket yang disetujui (KF-15).
        "diserahkan" if package_service::paket_berlaku(tx, dp.id)?.is_none() => {
            return Err("Buat paket serah data dulu di menu Paket serah data.".into());
        }
        "diterima" if tanggal.is_none() || bukti.is_none() => {
            return Err("Isi tanggal dan rujukan penerimaan dari Walidata (tautan portal atau surat).".into());
        }
        _ => {}
    }

    let versi = if ke == "draf" && matches!(dp.status.as_str(), "diserahkan" | "diterima") {
        dp.version + 1
    } else {
        dp.version
    };
    let terkunci = matches!(ke, "diserahkan" | "diterima");
    tx.execute(
        "UPDATE dataset_period SET status = ?1, locked = ?2, version = ?3,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
         WHERE id = ?4",
        params![ke, terkunci as i64, versi, dp.id],
    )
    .map_err(err)?;
    tx.execute(
        "INSERT INTO dataset_period_transition
             (dataset_period_id, version, from_status, to_status, reason, actor_name, actor_role,
              actor_position, decided_at, evidence_ref)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                 COALESCE(?9, strftime('%Y-%m-%d','now')), ?10)",
        params![
            dp.id,
            versi,
            dp.status,
            ke,
            alasan,
            nama.unwrap_or(oleh),
            peran,
            jabatan,
            tanggal,
            bukti,
        ],
    )
    .map_err(err)?;
    catat_audit(
        tx,
        &EntriAudit {
            entity_type: "dataset_period",
            entity_id: dp.id,
            dataset_id: Some(dp.dataset_id),
            action: "update",
            field: Some("status"),
            old_value: Some(&dp.status),
            new_value: Some(ke),
            reason: Some(alasan),
            batch_id: None,
            changed_by: oleh,
        },
    )?;
    // Bekal pembatalan yang memuat data pribadi tidak dibawa melewati Draf.
    if ke != "draf" {
        personal_service::buang_bekal(tx, dp.dataset_id, Some(&dp.period_value))?;
    }
    // Rekap yang dibuat selagi periode ini terkunci belum dihitung di sini.
    if ke == "draf" && record_column_service::bebas(tx, dp.dataset_id)? {
        let batch = buat_batch(tx, "sistem", Some("Hitung rekap sesudah kembali ke draf"), oleh)?;
        recap_service::hitung(tx, dp.dataset_id, &dp.period_value, batch, oleh)?;
    }
    ambil(tx, input.dataset_id, &input.period_value)?
        .ok_or_else(|| "Periode hilang setelah diubah.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::migrations;

    fn db() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        migrations::run_migrations(&mut conn).unwrap();
        conn.execute_batch(
            "INSERT INTO dataset (id, name, period_type) VALUES (1, 'Data Uji', 'tahunan');
             INSERT INTO ref_unit (id, name, level) VALUES (900, 'Desa Uji', 'desa');
             INSERT INTO variable (id, dataset_id, name, code, data_type)
                 VALUES (1, 1, 'Jumlah', 'jumlah', 'integer');",
        )
        .unwrap();
        crate::database::metadata_service::lengkapi_uji(&mut conn, 1);
        conn
    }

    fn mulai(conn: &mut Connection, period: &str) {
        let tx = conn.transaction().unwrap();
        pastikan(&tx, 1, period, "uji").unwrap();
        tx.execute(
            "INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_num)
             VALUES (1, 1, 900, ?1, 5)",
            [period],
        )
        .unwrap();
        tx.commit().unwrap();
    }

    fn masukan(ke: &str) -> PindahStatusInput {
        PindahStatusInput {
            dataset_id: 1,
            period_value: "2026".into(),
            to_status: ke.into(),
            reason: "uji".into(),
            actor_name: Some("Peninjau".into()),
            actor_position: Some("Sekretaris DPMD".into()),
            decided_at: Some("2026-12-21".into()),
            evidence_ref: Some("ND/001".into()),
        }
    }

    #[test]
    fn hanya_perpindahan_pada_tabel_yang_berhasil() {
        for dari in URUTAN_STATUS {
            for ke in URUTAN_STATUS {
                let sah = aturan(dari, ke).is_some();
                let tabel = matches!(
                    (dari, ke),
                    ("draf", "diperiksa")
                        | ("diperiksa", "draf")
                        | ("diperiksa", "disetujui")
                        | ("disetujui", "draf")
                        | ("disetujui", "diserahkan")
                        | ("diserahkan", "diterima")
                        | ("diserahkan", "draf")
                        | ("diterima", "draf")
                );
                assert_eq!(sah, tabel, "{dari} -> {ke}");
            }
        }
    }

    #[test]
    fn dataset_sama_beda_status_per_periode() {
        let mut c = db();
        mulai(&mut c, "2025");
        mulai(&mut c, "2026");
        let mut m = masukan("diperiksa");
        m.period_value = "2025".into();
        pindah(&mut c, &m, "uji").unwrap();
        m.to_status = "disetujui".into();
        pindah(&mut c, &m, "uji").unwrap();
        assert_eq!(ambil(&c, 1, "2025").unwrap().unwrap().status, "disetujui");
        assert_eq!(ambil(&c, 1, "2026").unwrap().unwrap().status, "draf");
    }

    #[test]
    fn draf_langsung_disetujui_ditolak_dengan_langkah() {
        let mut c = db();
        mulai(&mut c, "2026");
        let e = pindah(&mut c, &masukan("disetujui"), "uji").unwrap_err();
        assert!(e.contains("Tandai Diperiksa dulu"), "{e}");
    }

    #[test]
    fn persetujuan_tanpa_peninjau_ditolak() {
        let mut c = db();
        mulai(&mut c, "2026");
        pindah(&mut c, &masukan("diperiksa"), "uji").unwrap();
        let mut m = masukan("disetujui");
        m.actor_name = None;
        assert!(pindah(&mut c, &m, "uji").is_err());
        m = masukan("disetujui");
        m.reason = "  ".into();
        assert!(pindah(&mut c, &m, "uji").is_err());
    }

    #[test]
    fn diserahkan_mengunci_dan_buka_revisi_menaikkan_versi() {
        let mut c = db();
        mulai(&mut c, "2026");
        for ke in ["diperiksa", "disetujui"] {
            pindah(&mut c, &masukan(ke), "uji").unwrap();
        }
        let e = pindah(&mut c, &masukan("diserahkan"), "uji").unwrap_err();
        assert!(e.contains("paket serah data"), "{e}");
        package_service::catat_uji(&mut c, 1, "2026");
        pindah(&mut c, &masukan("diserahkan"), "uji").unwrap();
        let dp = ambil(&c, 1, "2026").unwrap().unwrap();
        assert!(dp.locked);
        let e = c
            .execute("UPDATE observation SET value_num = 6 WHERE period_value = '2026'", [])
            .unwrap_err();
        assert!(e.to_string().contains("terkunci"));
        assert!(c
            .execute("DELETE FROM observation WHERE period_value = '2026'", [])
            .is_err());
        let baru = pindah(&mut c, &masukan("draf"), "uji").unwrap();
        assert_eq!((baru.status.as_str(), baru.version, baru.locked), ("draf", 2, false));
        c.execute("UPDATE observation SET value_num = 6 WHERE period_value = '2026'", [])
            .unwrap();
        assert_eq!(riwayat(&c, dp.id).unwrap().len(), 5);
    }

    #[test]
    fn metadata_belum_lengkap_menghalangi_diperiksa() {
        let mut c = db();
        mulai(&mut c, "2026");
        c.execute("UPDATE dataset_metadata SET cluster = NULL", []).unwrap();
        let e = pindah(&mut c, &masukan("diperiksa"), "uji").unwrap_err();
        assert!(e.contains("klaster"), "{e}");
    }

    #[test]
    fn riwayat_tidak_bisa_diubah() {
        let mut c = db();
        mulai(&mut c, "2026");
        assert!(c
            .execute("UPDATE dataset_period_transition SET reason = 'x'", [])
            .is_err());
        assert!(c.execute("DELETE FROM dataset_period_transition", []).is_err());
    }

    #[test]
    fn migrasi_membuat_periode_dari_observasi_lama() {
        let mut conn = Connection::open_in_memory().unwrap();
        migrations::run_migrations_sampai(&mut conn, 9).unwrap();
        conn.execute_batch(
            "INSERT INTO dataset (id, name, period_type) VALUES (1, 'Lama', 'tahunan');
             INSERT INTO ref_unit (id, name, level) VALUES (900, 'Desa', 'desa');
             INSERT INTO variable (id, dataset_id, name, code, data_type)
                 VALUES (1, 1, 'A', 'a', 'integer'), (2, 1, 'B', 'b', 'integer');
             INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_num)
                 VALUES (1, 1, 900, '2025', 1), (1, 2, 900, '2025', 2), (1, 1, 900, '2026', 3);",
        )
        .unwrap();
        migrations::run_migrations(&mut conn).unwrap();
        let ps = daftar(&conn, 1).unwrap();
        assert_eq!(ps.len(), 2);
        assert!(ps.iter().all(|p| p.status == "draf"));
    }
}
