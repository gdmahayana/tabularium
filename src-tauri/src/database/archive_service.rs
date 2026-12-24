// SPDX-License-Identifier: AGPL-3.0-only
//! Mengarsipkan dan memulihkan dataset serta indikator (`docs/spec/arsip.md`).
//! Tidak ada nilai yang dihapus: yang diarsipkan hanya berhenti tampil dan dihitung.

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;

use crate::database::{
    audit::{buat_batch, catat_audit, EntriAudit},
    dataset_service, indicator_service,
};

/// Kolom audit untuk pemulihan; `audit_log.action` tidak mengenal "restore".
pub const KOLOM_ARSIP: &str = "archived_at";

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ItemArsip {
    pub id: i64,
    pub name: String,
    pub archived_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Arsip {
    pub dataset: Vec<ItemArsip>,
    pub indikator: Vec<ItemArsip>,
}

/// Akibat pengarsipan, untuk ditunjukkan sebelum operator menyetujuinya.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DampakArsip {
    /// Indikator yang ikut diarsipkan bersama datasetnya.
    pub indikator: Vec<String>,
    /// Kolom Lembar SDI yang sumbernya hilang.
    pub kolom_sdi: Vec<String>,
}

pub fn daftar(conn: &Connection) -> Result<Arsip, String> {
    let baca = |tabel: &str| -> Result<Vec<ItemArsip>, String> {
        conn.prepare(&format!(
            "SELECT id, name, archived_at FROM {tabel} WHERE archived_at IS NOT NULL ORDER BY archived_at DESC, name"
        ))
        .map_err(err)?
        .query_map([], |r| Ok(ItemArsip { id: r.get(0)?, name: r.get(1)?, archived_at: r.get(2)? }))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)
    };
    Ok(Arsip { dataset: baca("dataset")?, indikator: baca("indicator")? })
}

fn sekarang(conn: &Connection) -> Result<String, String> {
    conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| r.get(0)).map_err(err)
}

/// Indikator aktif (id, kode, nama) yang memakai variabel dataset ini.
fn indikator_dataset(conn: &Connection, dataset_id: i64) -> Result<Vec<(i64, String, String)>, String> {
    conn.prepare(
        "SELECT DISTINCT i.id, i.code, i.name FROM indicator i
         JOIN indicator_variable iv ON iv.indicator_id = i.id JOIN variable v ON v.id = iv.variable_id
         WHERE v.dataset_id = ?1 AND i.archived_at IS NULL ORDER BY i.name",
    )
    .map_err(err)?
    .query_map([dataset_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
    .map_err(err)?
    .collect::<Result<_, _>>()
    .map_err(err)
}

/// Ditolak bila ada indikator yang juga memakai dataset lain: mengarsipkannya ikut mengubah
/// angka dataset lain itu.
fn tolak_lintas(conn: &Connection, dataset_id: i64) -> Result<(), String> {
    let lintas: Option<String> = conn
        .query_row(
            "SELECT i.name FROM indicator i
             WHERE i.archived_at IS NULL
               AND EXISTS (SELECT 1 FROM indicator_variable iv JOIN variable v ON v.id = iv.variable_id
                           WHERE iv.indicator_id = i.id AND v.dataset_id = ?1)
               AND EXISTS (SELECT 1 FROM indicator_variable iv JOIN variable v ON v.id = iv.variable_id
                           WHERE iv.indicator_id = i.id AND v.dataset_id <> ?1)
             ORDER BY i.name LIMIT 1",
            [dataset_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    match lintas {
        Some(i) => Err(format!(
            "Dataset ini dipakai indikator lintas dataset \"{i}\". Ubah cara hitung atau arsipkan indikatornya dulu di halaman Indikator."
        )),
        None => Ok(()),
    }
}

fn dataset_aktif(conn: &Connection, id: i64) -> Result<String, String> {
    let d = dataset_service::ambil_dataset(conn, id)?;
    match d.archived_at {
        Some(_) => Err("Dataset ini sudah diarsipkan.".into()),
        None => Ok(d.name),
    }
}

/// Judul kolom Lembar SDI yang sumbernya salah satu kode ini.
fn kolom_sdi(conn: &Connection, source_type: &str, kode: &[String]) -> Result<Vec<String>, String> {
    let mut hasil = Vec::new();
    let mut st = conn
        .prepare("SELECT judul_kolom FROM portal_mapping WHERE source_type = ?1 AND source_ref = ?2 ORDER BY judul_kolom")
        .map_err(err)?;
    for k in kode {
        for j in st.query_map([source_type, k], |r| r.get(0)).map_err(err)? {
            hasil.push(j.map_err(err)?);
        }
    }
    Ok(hasil)
}

pub fn dampak_dataset(conn: &Connection, id: i64) -> Result<DampakArsip, String> {
    dataset_aktif(conn, id)?;
    tolak_lintas(conn, id)?;
    let indikator = indikator_dataset(conn, id)?;
    let variabel: Vec<String> = conn
        .prepare("SELECT code FROM variable WHERE dataset_id = ?1 AND archived_at IS NULL")
        .map_err(err)?
        .query_map([id], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let kode: Vec<String> = indikator.iter().map(|i| i.1.clone()).collect();
    let mut kolom = kolom_sdi(conn, "indicator", &kode)?;
    kolom.extend(kolom_sdi(conn, "variable", &variabel)?);
    Ok(DampakArsip { indikator: indikator.into_iter().map(|i| i.2).collect(), kolom_sdi: kolom })
}

pub fn dampak_indikator(conn: &Connection, id: i64) -> Result<DampakArsip, String> {
    let i = indicator_service::ambil(conn, id)?;
    Ok(DampakArsip { indikator: vec![], kolom_sdi: kolom_sdi(conn, "indicator", &[i.code])? })
}

fn catat_pulih(
    tx: &Transaction, entity_type: &str, entity_id: i64, dataset_id: Option<i64>, batch: i64, oleh: &str,
) -> Result<(), String> {
    catat_audit(tx, &EntriAudit {
        entity_type, entity_id, dataset_id, action: "update", field: Some(KOLOM_ARSIP),
        old_value: Some("Diarsipkan"), new_value: Some("Aktif"),
        reason: None, batch_id: Some(batch), changed_by: oleh,
    })
}

/// Arsipkan dataset beserta indikator yang hanya memakai dataset itu.
pub fn arsipkan_dataset(conn: &mut Connection, id: i64, oleh: &str) -> Result<(), String> {
    let tx = conn.transaction().map_err(err)?;
    let nama = dataset_aktif(&tx, id)?;
    tolak_lintas(&tx, id)?;
    // Waktu yang sama menandai indikator yang ikut, supaya pemulihannya tepat.
    let saat = sekarang(&tx)?;
    let batch = buat_batch(&tx, "manual", Some("Arsipkan dataset"), oleh)?;
    tx.execute("UPDATE dataset SET archived_at = ?1, updated_at = ?1 WHERE id = ?2", params![saat, id]).map_err(err)?;
    catat_audit(&tx, &EntriAudit {
        entity_type: "dataset", entity_id: id, dataset_id: Some(id), action: "archive", field: None,
        old_value: Some(&nama), new_value: None, reason: None, batch_id: Some(batch), changed_by: oleh,
    })?;
    for (i, ..) in indikator_dataset(&tx, id)? {
        indicator_service::arsipkan_tx(&tx, i, &saat, batch, oleh)?;
    }
    tx.commit().map_err(err)
}

/// Pulihkan dataset beserta indikator yang diarsipkan bersamanya.
pub fn pulihkan_dataset(conn: &mut Connection, id: i64, oleh: &str) -> Result<(), String> {
    let tx = conn.transaction().map_err(err)?;
    let saat = dataset_service::ambil_dataset(&tx, id)?.archived_at.ok_or("Dataset ini tidak diarsipkan.")?;
    let batch = buat_batch(&tx, "manual", Some("Pulihkan dataset"), oleh)?;
    tx.execute(
        "UPDATE dataset SET archived_at = NULL, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1",
        [id],
    )
    .map_err(err)?;
    catat_pulih(&tx, "dataset", id, Some(id), batch, oleh)?;
    let ikut: Vec<i64> = tx
        .prepare(
            "SELECT DISTINCT i.id FROM indicator i
             JOIN indicator_variable iv ON iv.indicator_id = i.id JOIN variable v ON v.id = iv.variable_id
             WHERE v.dataset_id = ?1 AND i.archived_at = ?2",
        )
        .map_err(err)?
        .query_map(params![id, saat], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    for i in ikut {
        aktifkan_indikator(&tx, i, batch, oleh)?;
    }
    tx.commit().map_err(err)
}

fn aktifkan_indikator(tx: &Transaction, id: i64, batch: i64, oleh: &str) -> Result<(), String> {
    tx.execute(
        "UPDATE indicator SET archived_at = NULL, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1",
        [id],
    )
    .map_err(err)?;
    catat_pulih(tx, "indicator", id, indicator_service::dataset_pertama(tx, id)?, batch, oleh)
}

pub fn arsipkan_indikator(conn: &mut Connection, id: i64, oleh: &str) -> Result<(), String> {
    let tx = conn.transaction().map_err(err)?;
    let saat = sekarang(&tx)?;
    let batch = buat_batch(&tx, "manual", Some("Arsipkan indikator"), oleh)?;
    indicator_service::arsipkan_tx(&tx, id, &saat, batch, oleh)?;
    tx.commit().map_err(err)
}

/// Pulihkan indikator. Ditolak selama bahan hitungnya masih diarsipkan.
pub fn pulihkan_indikator(conn: &mut Connection, id: i64, oleh: &str) -> Result<(), String> {
    let tx = conn.transaction().map_err(err)?;
    if indicator_service::ambil(&tx, id)?.archived_at.is_none() {
        return Err("Indikator ini tidak diarsipkan.".into());
    }
    let hilang: Option<(String, Option<String>)> = tx
        .query_row(
            "SELECT v.name, CASE WHEN d.archived_at IS NOT NULL THEN d.name END
             FROM indicator_variable iv JOIN variable v ON v.id = iv.variable_id JOIN dataset d ON d.id = v.dataset_id
             WHERE iv.indicator_id = ?1 AND (v.archived_at IS NOT NULL OR d.archived_at IS NOT NULL)
             ORDER BY d.archived_at IS NULL LIMIT 1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(err)?;
    match hilang {
        Some((_, Some(d))) => {
            return Err(format!("Dataset \"{d}\" masih diarsipkan. Pulihkan datasetnya dulu di Katalog Data."));
        }
        Some((v, None)) => {
            return Err(format!("Indikator ini memakai \"{v}\" yang sudah diarsipkan, jadi tidak bisa dihitung lagi. Buat indikator baru dengan variabel lain."));
        }
        None => {}
    }
    let batch = buat_batch(&tx, "manual", Some("Pulihkan indikator"), oleh)?;
    aktifkan_indikator(&tx, id, batch, oleh)?;
    tx.commit().map_err(err)
}
