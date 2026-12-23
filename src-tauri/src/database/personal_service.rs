// SPDX-License-Identifier: AGPL-3.0-only
//! Pelindungan data pribadi pada baris bebas. Spesifikasi: `docs/spec/data-pribadi.md`.
//!
//! AREA BERISIKO: menghapus data pengguna dan menyamarkan isi audit lama. Butuh tinjauan manusia.
use crate::database::audit::{buat_batch, catat_audit, EntriAudit};
use crate::database::record_column_service::{self as kolom_service, Isi};
use crate::database::{metadata_service, recap_service, record_service};
use rusqlite::{params, Connection, Transaction};
use serde::Serialize;
use serde_json::json;
use std::collections::HashSet;

/// Kelompok dengan orang lebih sedikit dari ini mudah ditebak siapa isinya.
pub const BATAS_KECIL: usize = 5;
const SAMARAN: &str = "(pribadi)";

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

/// Id kolom pribadi, termasuk yang diarsipkan karena isinya masih tersimpan.
pub(crate) fn kolom_pribadi(conn: &Connection, ds: i64) -> Result<HashSet<String>, String> {
    conn.prepare("SELECT CAST(id AS TEXT) FROM record_column WHERE dataset_id = ?1 AND is_personal = 1")
        .map_err(err)?
        .query_map([ds], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)
}

pub fn pribadi(conn: &Connection, ds: i64) -> Result<bool, String> {
    Ok(!kolom_pribadi(conn, ds)?.is_empty())
}

/// Isi untuk audit: kolom pribadi hanya disebut ada dan apakah berubah.
pub(crate) fn samarkan(isi: &Isi, pembanding: Option<&Isi>, rahasia: &HashSet<String>) -> Isi {
    isi.iter()
        .map(|(k, v)| {
            let v = if !rahasia.contains(k) {
                v.clone()
            } else if pembanding.is_some_and(|p| p.get(k) != Some(v)) {
                json!("(pribadi, diubah)")
            } else {
                json!(SAMARAN)
            };
            (k.clone(), v)
        })
        .collect()
}

/// Buang bekal pembatalan satu periode, atau semua periode bila `period` kosong.
pub(crate) fn buang_bekal(tx: &Transaction, ds: i64, period: Option<&str>) -> Result<(), String> {
    tx.execute(
        "DELETE FROM record_undo WHERE dataset_id = ?1 AND (?2 IS NULL OR period_value = ?2)",
        params![ds, period],
    )
    .map_err(err)?;
    Ok(())
}

/// Dijalankan saat aplikasi dibuka: pembatalan hanya ditawarkan di layar impor yang masih terbuka.
pub fn buang_semua_bekal(conn: &Connection) -> Result<(), String> {
    conn.execute("DELETE FROM record_undo", []).map_err(err)?;
    Ok(())
}

/// Akibat menandai kolom sebagai pribadi: dataset menjadi terbatas, dan isi yang terlanjur tercatat di
/// audit serta temuan lama disamarkan.
pub(crate) fn terapkan_tanda(tx: &Transaction, ds: i64, kolom_id: i64, oleh: &str) -> Result<(), String> {
    let mut m = metadata_service::ambil_dataset(tx, ds)?;
    if !matches!(m.access_class.as_deref(), Some("terbatas" | "tertutup")) {
        m.access_class = Some("terbatas".into());
        metadata_service::simpan_dataset_tx(tx, &m, None, oleh)?;
    }
    buang_bekal(tx, ds, None)?;
    // Audit bersifat tambah-saja. Pengecualian ini hanya mengganti isi kolom pribadi dengan samaran;
    // siapa, kapan, dan kolom mana tetap. Triggernya dipasang lagi di transaksi yang sama.
    let trigger: String = tx
        .query_row("SELECT sql FROM sqlite_master WHERE type = 'trigger' AND name = 'audit_log_tolak_update'", [], |r| r.get(0))
        .map_err(err)?;
    tx.execute_batch("DROP TRIGGER audit_log_tolak_update").map_err(err)?;
    let jalur = format!("$.\"{kolom_id}\"");
    for sisi in ["old_value", "new_value"] {
        tx.execute(
            &format!(
                "UPDATE audit_log SET {sisi} = json_replace({sisi}, ?1, ?2)
                 WHERE entity_type = 'record' AND dataset_id = ?3 AND json_valid({sisi})
                   AND json_type({sisi}, ?1) IS NOT NULL"
            ),
            params![jalur, SAMARAN, ds],
        )
        .map_err(err)?;
    }
    tx.execute_batch(&trigger).map_err(err)?;
    // Temuan lama menyebut baris dengan pengenalnya.
    tx.execute(
        "DELETE FROM validation_issue WHERE rule_id IN
            (SELECT id FROM validation_rule WHERE dataset_id = ?1 AND json_extract(params_json, '$.baris') IS NOT NULL)",
        [ds],
    )
    .map_err(err)?;
    tx.execute(
        "DELETE FROM validation_note WHERE dataset_period_id IN (SELECT id FROM dataset_period WHERE dataset_id = ?1)
           AND CAST(substr(issue_key, 1, instr(issue_key, '|') - 1) AS INTEGER) IN
            (SELECT id FROM validation_rule WHERE dataset_id = ?1 AND json_extract(params_json, '$.baris') IS NOT NULL)",
        [ds],
    )
    .map_err(err)?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct HasilHapusOrang {
    pub baris: usize,
    pub periode: Vec<String>,
}

/// Hapus data pribadi seseorang dari semua periode. Yang dikenali sama adalah baris berpengenal
/// sama; tanpa pengenal hanya baris yang dipilih. Baris tanpa identitas tetap ada, sehingga rekap yang
/// sudah disetujui tidak berubah, juga bila nanti dihitung ulang.
pub fn hapus_orang(conn: &mut Connection, ds: i64, record_id: i64, alasan: &str, oleh: &str) -> Result<HasilHapusOrang, String> {
    let alasan = alasan.trim();
    if alasan.is_empty() {
        return Err("Alasan menghapus wajib diisi.".into());
    }
    let tx = conn.transaction().map_err(err)?;
    let mut buang = kolom_pribadi(&tx, ds)?;
    if buang.is_empty() {
        return Err("Dataset ini tidak punya kolom pribadi. Hapus barisnya saja.".into());
    }
    // Pengenal selalu ikut dihapus, juga bila tidak ditandai pribadi.
    if let Some(k) = kolom_service::pengenal(&kolom_service::daftar(&tx, ds)?) {
        buang.insert(k.kunci());
    }
    let sasaran: Vec<(i64, String, String)> = tx
        .prepare(
            "SELECT id, period_value, data_json FROM record
             WHERE dataset_id = ?1 AND erased_at IS NULL
               AND (id = ?2 OR record_key = (SELECT record_key FROM record WHERE id = ?2 AND dataset_id = ?1))
             ORDER BY period_value, id",
        )
        .map_err(err)?
        .query_map(params![ds, record_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    if sasaran.is_empty() {
        return Err("Baris tidak ditemukan, atau datanya sudah dihapus.".into());
    }
    buang_bekal(&tx, ds, None)?;
    let batch = buat_batch(&tx, "koreksi", Some("Hapus data pribadi"), oleh)?;
    let mut periode: Vec<String> = Vec::new();
    for (id, p, isi) in &sasaran {
        let mut isi: Isi = serde_json::from_str(isi).map_err(|e| format!("Isi baris {id} rusak: {e}"))?;
        isi.retain(|k, _| !buang.contains(k));
        tx.execute(
            "UPDATE record SET record_key = NULL, data_json = ?1,
                    erased_at = strftime('%Y-%m-%dT%H:%M:%fZ','now'),
                    updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?2",
            params![json!(isi).to_string(), id],
        )
        .map_err(|e| format!("Gagal menghapus data: {e}"))?;
        catat_audit(
            &tx,
            &EntriAudit {
                entity_type: "record",
                entity_id: *id,
                dataset_id: Some(ds),
                action: "update",
                field: Some("erased_at"),
                old_value: None,
                new_value: Some("Data pribadi dihapus"),
                reason: Some(alasan),
                batch_id: Some(batch),
                changed_by: oleh,
            },
        )?;
        if periode.last() != Some(p) {
            periode.push(p.clone());
        }
    }
    tx.commit().map_err(err)?;
    // Isi lama juga dibuang dari berkas catatan sementara SQLite; secure_delete menimpanya di berkas utama.
    if let Err(e) = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())) {
        eprintln!("Catatan sementara database belum dibersihkan: {e}");
    }
    Ok(HasilHapusOrang { baris: sasaran.len(), periode })
}

/// Rekap yang memuat kelompok kecil, sehingga orangnya bisa ditebak. Kosong bila datasetnya tidak
/// memuat data pribadi.
pub fn rekap_kecil(conn: &Connection, ds: i64, period: &str) -> Result<Vec<String>, String> {
    if !pribadi(conn, ds)? {
        return Ok(Vec::new());
    }
    let kolom = kolom_service::daftar(conn, ds)?;
    let baris = record_service::baca(conn, ds, period)?;
    let mut hasil = Vec::new();
    for r in recap_service::daftar(conn, ds)? {
        let mut kecil = Vec::new();
        for (unit, k) in recap_service::per_kelompok(conn, &kolom, &baris, &r)? {
            if (1..BATAS_KECIL).contains(&k.cocok) {
                let nama: String =
                    conn.query_row("SELECT name FROM ref_unit WHERE id = ?1", [unit], |r| r.get(0)).map_err(err)?;
                kecil.push(format!("{nama} ({})", k.cocok));
            }
        }
        if !kecil.is_empty() {
            hasil.push(format!("{}: {}", r.name, kecil.join(", ")));
        }
    }
    Ok(hasil)
}
