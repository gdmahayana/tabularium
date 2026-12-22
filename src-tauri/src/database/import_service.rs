// SPDX-License-Identifier: AGPL-3.0-only
//! Service impor — staging, commit, dan undo batch impor.

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use crate::database::audit::{buat_batch, catat_audit, EntriAudit};

// ============================================================
// STAGING
// ============================================================

pub fn buat_sesi_impor(
    conn: &Connection,
    dataset_id: i64,
    source_name: &str,
    source_sheet: Option<&str>,
    period_value: &str,
    oleh: &str,
) -> Result<i64, String> {
    let now = now_iso();
    conn.execute(
        "INSERT INTO import_session (dataset_id,source_name,source_sheet,period_value,created_by,created_at) VALUES (?1,?2,?3,?4,?5,?6)",
        params![dataset_id, source_name, source_sheet, period_value, oleh, now],
    ).map_err(|e| format!("Gagal membuat sesi impor: {e}"))?;
    Ok(conn.last_insert_rowid())
}

pub fn simpan_staging_rows(
    conn: &Connection,
    session_id: i64,
    rows: &[Value],
) -> Result<usize, String> {
    for (i, row) in rows.iter().enumerate() {
        let raw = serde_json::to_string(row)
            .map_err(|e| format!("Gagal serialisasi baris {i}: {e}"))?;
        conn.execute(
            "INSERT INTO import_staging_row (session_id,row_no,raw_json) VALUES (?1,?2,?3)",
            params![session_id, i as i64, raw],
        ).map_err(|e| format!("Gagal menyimpan baris staging {i}: {e}"))?;
    }
    Ok(rows.len())
}

pub fn simpan_unit_match(
    conn: &Connection,
    session_id: i64,
    matches: &[Value],
) -> Result<(), String> {
    for m in matches {
        let source_name = m["source_name"].as_str().unwrap_or("");
        let unit_id = m["unit_id"].as_i64();
        let match_kind = m["match_kind"].as_str().unwrap_or("tidak_cocok");
        conn.execute(
            "INSERT OR REPLACE INTO import_unit_match (session_id,source_name,unit_id,match_kind) VALUES (?1,?2,?3,?4)",
            params![session_id, source_name, unit_id, match_kind],
        ).map_err(|e| format!("Gagal menyimpan unit match: {e}"))?;
    }
    Ok(())
}

// ============================================================
// COMMIT
// ============================================================

pub struct KomitImporInput {
    pub session_id: i64,
    pub dataset_id: i64,
    pub period_value: String,
    pub rows: Vec<Value>,
    pub col_variable_map: Vec<(String, i64, i64)>, // (kolom, variable_id, unit_id)
    pub col_unit_wilayah: String,
}

pub fn komit_impor(
    conn: &mut Connection,
    input: KomitImporInput,
    oleh: &str,
) -> Result<KomitHasil, String> {
    crate::database::record_column_service::tolak_bebas(conn, input.dataset_id)?;
    let tx = conn.transaction()
        .map_err(|e| format!("Gagal memulai transaksi impor: {e}"))?;
    let batch_id = buat_batch(&tx, "impor",
        Some(&format!("Impor sesi {}", input.session_id)), oleh)?;
    // Status per dataset-periode (KF-01): periode baru mulai sebagai draf. Periode yang sudah
    // diserahkan terkunci dan penulisan di bawah ini ditolak trigger.
    crate::database::dataset_period_service::pastikan(&tx, input.dataset_id, &input.period_value, oleh)?;
    let mut inserted = 0i64;
    let mut skipped = 0i64;
    let mut berbeda = Vec::new();
    let now = now_iso();
    let tipe: std::collections::HashMap<i64, String> = tx
        .prepare("SELECT id, data_type FROM variable WHERE dataset_id=?1")
        .and_then(|mut st| {
            let rows = st.query_map([input.dataset_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect()
        })
        .map_err(|e| format!("Gagal membaca variabel: {e}"))?;
    for row in &input.rows {
        let unit_name = &nama_baris(row, &input.col_unit_wilayah);
        let unit_id: i64 = tx.query_row(
            "SELECT unit_id FROM import_unit_match WHERE session_id=?1 AND source_name=?2",
            params![input.session_id, unit_name],
            |r| r.get(0),
        ).map_err(|_| format!("'{unit_name}' belum cocok dengan daftar acuan dataset."))?;
        for (col, variable_id, _uom_id) in &input.col_variable_map {
            let val = &row[col];
            if val.is_null() || val.as_str().is_some_and(|t| t.trim().is_empty()) { continue; }
            // Angka di kolom teks (misalnya golongan atau kode) tetap teks. Teks disimpan apa
            // adanya, tanpa tanda kutip JSON ("Mandiri", bukan "\"Mandiri\"").
            let teks = tipe.get(variable_id).is_some_and(|t| !matches!(t.as_str(), "integer" | "decimal"));
            let (value_status, value_num, value_text): (&str, Option<f64>, Option<String>) = match val {
                Value::Number(n) if !teks => ("terisi", n.as_f64(), None),
                Value::String(t) => ("terisi", None, Some(t.clone())),
                Value::Number(n) => ("terisi", None, Some(angka_teks(n))),
                Value::Bool(b) => ("terisi", None, Some(if *b { "Ya" } else { "Tidak" }.into())),
                lain => ("terisi", None, Some(lain.to_string())),
            };
            let existing: Option<(Option<f64>, Option<String>)> = tx.query_row(
                "SELECT value_num, COALESCE(value_text, value_date) FROM observation WHERE dataset_id=?1 AND variable_id=?2 AND unit_id=?3 AND period_value=?4 AND dimension_value_id=0",
                params![input.dataset_id, variable_id, unit_id, input.period_value],
                |r| Ok((r.get(0)?, r.get(1)?)),
            ).optional().map_err(|e| format!("Gagal membaca observasi: {e}"))?;
            if let Some((num_lama, teks_lama)) = existing {
                skipped += 1;
                // Impor tidak menimpa nilai tersimpan. Yang berbeda ditawarkan sebagai perbaikan.
                if num_lama != value_num || teks_lama != value_text {
                    berbeda.push(NilaiBerbeda {
                        variable_id: *variable_id, unit_id, unit_name: unit_name.to_string(),
                        lama: num_lama.map(|n| n.to_string()).or(teks_lama),
                        value_num, value_text,
                    });
                }
                continue;
            }
            tx.execute(
                "INSERT INTO observation (dataset_id,variable_id,unit_id,period_value,value_status,value_num,value_text,batch_id,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?9)",
                params![input.dataset_id, variable_id, unit_id, input.period_value,
                        value_status, value_num, value_text, batch_id, now],
            ).map_err(|e| format!("Gagal menyimpan observasi: {e}"))?;
            let obs_id = tx.last_insert_rowid();
            catat_audit(&tx, &EntriAudit {
                entity_type: "observation", entity_id: obs_id,
                dataset_id: Some(input.dataset_id),
                action: "create", field: None, old_value: None,
                new_value: value_num.map(|n| n.to_string()).as_deref()
                    .or(value_text.as_deref()),
                reason: None, batch_id: Some(batch_id), changed_by: oleh,
            })?;
            inserted += 1;
        }
    }
    if inserted > 0 {
        // Data bertambah: pemeriksaan atau persetujuan sebelumnya tidak berlaku lagi.
        crate::database::dataset_period_service::kembalikan_ke_draf(
            &tx, input.dataset_id, &input.period_value, "Ada data baru dari impor.", oleh)?;
    }
    tx.execute(
        "UPDATE import_session SET status='committed', batch_id=?1 WHERE id=?2",
        params![batch_id, input.session_id],
    ).map_err(|e| format!("Gagal update status sesi: {e}"))?;
    tx.commit().map_err(|e| format!("Gagal commit impor: {e}"))?;
    Ok(KomitHasil { batch_id, inserted, skipped, berbeda })
}

pub struct KomitHasil {
    pub batch_id: i64,
    pub inserted: i64,
    pub skipped:  i64,
    /// Nilai di berkas yang berbeda dari yang sudah tersimpan (tidak ditimpa).
    pub berbeda:  Vec<NilaiBerbeda>,
}

#[derive(Debug, serde::Serialize)]
pub struct NilaiBerbeda {
    pub variable_id: i64,
    pub unit_id: i64,
    pub unit_name: String,
    pub lama: Option<String>,
    pub value_num: Option<f64>,
    pub value_text: Option<String>,
}

/// 12.0 dari Excel ditulis "12", bukan "12.0".
fn angka_teks(n: &serde_json::Number) -> String {
    match n.as_f64() {
        Some(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{f:.0}"),
        _ => n.to_string(),
    }
}

/// Nama di kolom acuan. Sel berisi angka (misalnya kode) dibaca sebagai teks; kosong untuk
/// dataset tanpa acuan, yang tidak punya kolom nama.
pub(crate) fn nama_baris(row: &Value, kolom: &str) -> String {
    match &row[kolom] {
        Value::String(s) => s.clone(),
        Value::Number(n) => angka_teks(n),
        _ => String::new(),
    }
}

// ============================================================
// UNDO
// ============================================================

pub fn undo_batch(
    conn: &mut Connection,
    batch_id: i64,
    oleh: &str,
) -> Result<i64, String> {
    let tx = conn.transaction()
        .map_err(|e| format!("Gagal memulai transaksi undo: {e}"))?;
    let undo_batch_id = buat_batch(&tx, "koreksi",
        Some(&format!("Undo batch {batch_id}")), oleh)?;
    // Ambil semua observasi yang dibuat oleh batch ini
    let mut stmt = tx.prepare(
        "SELECT entity_id, dataset_id FROM audit_log WHERE batch_id=?1 AND entity_type='observation' AND action='create'"
    ).map_err(|e| format!("Gagal menyiapkan undo: {e}"))?;
    let ids: Vec<(i64, Option<i64>)> = stmt.query_map([batch_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| format!("Gagal membaca audit untuk undo: {e}"))?
        .filter_map(|r| r.ok()).collect();
    drop(stmt);
    let n = ids.len() as i64;
    let mut stmt = tx.prepare(
        "SELECT DISTINCT o.dataset_id, o.period_value FROM observation o
         JOIN audit_log a ON a.entity_id = o.id
         WHERE a.batch_id=?1 AND a.entity_type='observation' AND a.action='create'"
    ).map_err(|e| format!("Gagal menyiapkan undo: {e}"))?;
    let periode: Vec<(i64, String)> = stmt.query_map([batch_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| format!("Gagal membaca periode untuk undo: {e}"))?
        .collect::<Result<_, _>>().map_err(|e| format!("Gagal membaca periode untuk undo: {e}"))?;
    drop(stmt);
    for (dataset_id, period) in &periode {
        use crate::database::dataset_period_service as dps;
        // Periode terkunci tetap ditolak trigger; yang belum diserahkan kembali ke draf.
        if dps::ambil(&tx, *dataset_id, period)?.is_some_and(|d| !d.locked) {
            dps::kembalikan_ke_draf(&tx, *dataset_id, period, "Impor dibatalkan.", oleh)?;
        }
    }
    for (obs_id, dataset_id) in &ids {
        catat_audit(&tx, &EntriAudit {
            entity_type: "observation", entity_id: *obs_id,
            dataset_id: *dataset_id,
            action: "delete", field: None, old_value: None, new_value: None,
            reason: Some(&format!("undo batch {batch_id}")),
            batch_id: Some(undo_batch_id), changed_by: oleh,
        })?;
        tx.execute("DELETE FROM observation WHERE id=?1", [obs_id])
            .map_err(|e| format!("Gagal hapus observasi {obs_id}: {e}"))?;
    }
    tx.execute(
        "UPDATE batch SET undone_at=?1 WHERE id=?2",
        params![now_iso(), batch_id],
    ).map_err(|e| format!("Gagal tandai batch sebagai undo: {e}"))?;
    tx.commit().map_err(|e| format!("Gagal commit undo: {e}"))?;
    Ok(n)
}

pub fn now_iso() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let d = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = d.as_secs();
    let millis = d.subsec_millis();
    let s = secs % 60; let m = (secs / 60) % 60; let h = (secs / 3600) % 24;
    let days = secs / 86400;
    let (y, mo, dy) = days_to_ymd(days);
    format!("{y:04}-{mo:02}-{dy:02}T{h:02}:{m:02}:{s:02}.{millis:03}Z")
}

fn days_to_ymd(mut days: u64) -> (u64, u64, u64) {
    let mut y = 1970u64;
    loop {
        let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        let dy = if leap { 366 } else { 365 };
        if days < dy { break; }
        days -= dy; y += 1;
    }
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let months = [31u64,if leap{29}else{28},31,30,31,30,31,31,30,31,30,31];
    let mut mo = 1u64;
    for &dm in &months {
        if days < dm { break; }
        days -= dm; mo += 1;
    }
    (y, mo, days + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use crate::database::migrations;
    use serde_json::json;

    fn db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        migrations::configure(&c).unwrap();
        migrations::run_migrations(&mut c).unwrap();
        c
    }

    fn seed_master(c: &Connection) {
        c.execute("INSERT INTO ref_unit(id,code,name,level) VALUES(1,'51','Bali','provinsi')", []).unwrap();
        c.execute("INSERT INTO ref_unit(id,code,name,level,parent_id) VALUES(2,'5108','Karangasem','kabupaten',1)", []).unwrap();
        c.execute("INSERT INTO ref_unit(id,code,name,level,parent_id) VALUES(10,'510801','Rendang','kecamatan',2)", []).unwrap();
        c.execute("INSERT INTO ref_unit(id,code,name,level,parent_id) VALUES(100,'5108010001','Rendang','desa',10)", []).unwrap();
        c.execute("INSERT INTO ref_unit(id,code,name,level,parent_id) VALUES(101,'5108010002','Pempatan','desa',10)", []).unwrap();
        c.execute("INSERT INTO ref_unit(id,code,name,level,parent_id) VALUES(102,'5108010003','Nongan','desa',10)", []).unwrap();
    }

    fn seed_dataset(c: &mut Connection) -> (i64, i64, i64) {
        c.execute("INSERT OR IGNORE INTO ref_period_type(code,name,sort_order) VALUES('tahunan','Tahunan',1)", []).unwrap();
        c.execute("INSERT INTO dataset(name,period_type) VALUES('PKK Test','tahunan')", []).unwrap();
        let ds_id = c.last_insert_rowid();
        c.execute("INSERT INTO variable(dataset_id,name,code,data_type,is_required,sort_order) VALUES(?1,'Jumlah Kelompok','jumlah_kelompok_pkk','integer',1,1)", [ds_id]).unwrap();
        let var1 = c.last_insert_rowid();
        c.execute("INSERT INTO variable(dataset_id,name,code,data_type,is_required,sort_order) VALUES(?1,'Jumlah Kader','jumlah_kader_pkk','integer',1,2)", [ds_id]).unwrap();
        let var2 = c.last_insert_rowid();
        (ds_id, var1, var2)
    }

    #[test]
    fn golden_impor_tiga_desa() {
        let mut c = db();
        seed_master(&c);
        let (ds_id, var1, var2) = seed_dataset(&mut c);

        // Staging rows (simulasi hasil sidecar)
        let rows = vec![
            json!({"unit_wilayah": "Rendang",  "jumlah_kelompok_pkk": 10, "jumlah_kader_pkk": 40}),
            json!({"unit_wilayah": "Pempatan", "jumlah_kelompok_pkk": 7,  "jumlah_kader_pkk": 28}),
            json!({"unit_wilayah": "Nongan",   "jumlah_kelompok_pkk": 6,  "jumlah_kader_pkk": 24}),
        ];

        let session_id = buat_sesi_impor(&c, ds_id, "golden.xlsx", Some("Sheet1"), "2024", "uji").unwrap();
        simpan_staging_rows(&c, session_id, &rows).unwrap();

        // Unit match manual
        let matches = vec![
            json!({"source_name": "Rendang",  "unit_id": 100, "match_kind": "persis"}),
            json!({"source_name": "Pempatan", "unit_id": 101, "match_kind": "persis"}),
            json!({"source_name": "Nongan",   "unit_id": 102, "match_kind": "persis"}),
        ];
        simpan_unit_match(&c, session_id, &matches).unwrap();

        // Validasi
        use crate::database::validation_service;
        let col_map = vec![
            ("jumlah_kelompok_pkk".to_string(), var1, "integer".to_string()),
            ("jumlah_kader_pkk".to_string(),    var2, "integer".to_string()),
        ];
        let hasil_val = validation_service::jalankan_validasi(
            &c, session_id, ds_id, &col_map, "unit_wilayah", "2024",
        ).unwrap();
        assert_eq!(hasil_val.result, "lolos", "Validasi harus lolos: {:?}",
            hasil_val.issues.iter().map(|x| &x.message).collect::<Vec<_>>());

        // Komit
        let hasil = komit_impor(&mut c, KomitImporInput {
            session_id,
            dataset_id: ds_id,
            period_value: "2024".to_string(),
            rows: rows.clone(),
            col_variable_map: vec![
                ("jumlah_kelompok_pkk".to_string(), var1, 0),
                ("jumlah_kader_pkk".to_string(),    var2, 0),
            ],
            col_unit_wilayah: "unit_wilayah".to_string(),
        }, "uji").unwrap();

        // Golden assertions
        assert_eq!(hasil.inserted, 6, "Harus 6 observasi (3 desa x 2 variabel)");
        assert_eq!(hasil.skipped, 0);

        let n: i64 = c.query_row(
            "SELECT COUNT(*) FROM observation WHERE dataset_id=?1 AND period_value='2024'",
[ds_id], |r| r.get(0),
).unwrap();
assert_eq!(n, 6);

// Audit harus tercatat
let na: i64 = c.query_row(
"SELECT COUNT(*) FROM audit_log WHERE action='create' AND entity_type='observation'",
            [], |r| r.get(0),
        ).unwrap();
        assert_eq!(na, 6);

        // Undo — semua observasi hilang
        undo_batch(&mut c, hasil.batch_id, "uji").unwrap();
        let n2: i64 = c.query_row(
            "SELECT COUNT(*) FROM observation WHERE dataset_id=?1",
            [ds_id], |r| r.get(0),
        ).unwrap();
        assert_eq!(n2, 0, "Setelah undo semua observasi harus terhapus");

        // Batch ditandai undone
        let undone: Option<String> = c.query_row(
            "SELECT undone_at FROM batch WHERE id=?1",
            [hasil.batch_id], |r| r.get(0),
        ).unwrap();
        assert!(undone.is_some(), "batch.undone_at harus terisi setelah undo");
    }

    #[test]
    fn teks_disimpan_tanpa_tanda_kutip_json() {
        let mut c = db();
        seed_master(&c);
        let (ds_id, _, _) = seed_dataset(&mut c);
        c.execute("INSERT INTO variable(dataset_id,name,code,data_type,sort_order) VALUES(?1,'Status','status','category',3)", [ds_id]).unwrap();
        let var_status = c.last_insert_rowid();
        let rows = vec![json!({"unit_wilayah": "Rendang", "status": "Maju"})];
        let session_id = buat_sesi_impor(&c, ds_id, "status.csv", None, "2026", "uji").unwrap();
        simpan_staging_rows(&c, session_id, &rows).unwrap();
        simpan_unit_match(&c, session_id, &[json!({"source_name": "Rendang", "unit_id": 100, "match_kind": "persis"})]).unwrap();
        komit_impor(&mut c, KomitImporInput {
            session_id,
            dataset_id: ds_id,
            period_value: "2026".to_string(),
            rows,
            col_variable_map: vec![("status".to_string(), var_status, 0)],
            col_unit_wilayah: "unit_wilayah".to_string(),
        }, "uji").unwrap();
        let teks: String = c.query_row(
            "SELECT value_text FROM observation WHERE variable_id=?1", [var_status], |r| r.get(0),
        ).unwrap();
        assert_eq!(teks, "Maju");
    }

    #[test]
    fn komit_duplikat_dilewati() {
        let mut c = db();
        seed_master(&c);
        let (ds_id, var1, _) = seed_dataset(&mut c);
        let rows = vec![
            json!({"unit_wilayah": "Rendang", "jumlah_kelompok_pkk": 10}),
        ];
        let sess1 = buat_sesi_impor(&c, ds_id, "a.xlsx", None, "2024", "uji").unwrap();
        simpan_staging_rows(&c, sess1, &rows).unwrap();
        simpan_unit_match(&c, sess1, &[json!({"source_name":"Rendang","unit_id":100,"match_kind":"persis"})]).unwrap();
        let h1 = komit_impor(&mut c, KomitImporInput {
            session_id: sess1, dataset_id: ds_id, period_value: "2024".to_string(),
            rows: rows.clone(),
            col_variable_map: vec![("jumlah_kelompok_pkk".to_string(), var1, 0)],
            col_unit_wilayah: "unit_wilayah".to_string(),
        }, "uji").unwrap();
        assert_eq!(h1.inserted, 1);

        // Impor kedua dengan data sama — harus skip
        let sess2 = buat_sesi_impor(&c, ds_id, "b.xlsx", None, "2024", "uji").unwrap();
        simpan_staging_rows(&c, sess2, &rows).unwrap();
        simpan_unit_match(&c, sess2, &[json!({"source_name":"Rendang","unit_id":100,"match_kind":"persis"})]).unwrap();
        let h2 = komit_impor(&mut c, KomitImporInput {
            session_id: sess2, dataset_id: ds_id, period_value: "2024".to_string(),
            rows: rows.clone(),
            col_variable_map: vec![("jumlah_kelompok_pkk".to_string(), var1, 0)],
            col_unit_wilayah: "unit_wilayah".to_string(),
        }, "uji").unwrap();
        assert_eq!(h2.inserted, 0);
        assert_eq!(h2.skipped, 1);
        assert!(h2.berbeda.is_empty());

        // Nilai berbeda tidak ditimpa, tetapi dilaporkan.
        let rows = vec![json!({"unit_wilayah": "Rendang", "jumlah_kelompok_pkk": 12})];
        let h3 = komit_impor(&mut c, KomitImporInput {
            session_id: sess2, dataset_id: ds_id, period_value: "2024".to_string(),
            rows,
            col_variable_map: vec![("jumlah_kelompok_pkk".to_string(), var1, 0)],
            col_unit_wilayah: "unit_wilayah".to_string(),
        }, "uji").unwrap();
        assert_eq!((h3.inserted, h3.berbeda.len()), (0, 1));
        assert_eq!((h3.berbeda[0].lama.as_deref(), h3.berbeda[0].value_num), (Some("10"), Some(12.0)));
    }
}
