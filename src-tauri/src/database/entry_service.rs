// SPDX-License-Identifier: AGPL-3.0-only
//! Isi langsung: mengetik nilai baru tanpa berkas Excel. Spesifikasi: `docs/spec/dataset-umum.md`.
//! Hanya menambah nilai yang belum ada; mengubah nilai tersimpan tetap lewat perbaikan data yang
//! beralasan (`correction_service`).
//!
//! AREA BERISIKO: menulis ke data pengguna dan audit. Butuh tinjauan manusia.
use crate::database::audit::{buat_batch, catat_audit, EntriAudit};
use crate::database::correction_service::{rapikan, ItemPerbaikan};
use crate::database::dataset_period_service;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct IsiInput {
    pub dataset_id: i64,
    pub period_value: String,
    pub items: Vec<ItemPerbaikan>,
}

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

/// Simpan semua nilai dalam satu transaksi. Mengembalikan banyaknya nilai yang ditambahkan.
pub fn simpan(conn: &mut Connection, input: &IsiInput, oleh: &str) -> Result<usize, String> {
    if input.items.is_empty() {
        return Err("Belum ada nilai yang diisi.".into());
    }
    crate::database::record_column_service::tolak_bebas(conn, input.dataset_id)?;
    let period = input.period_value.trim();
    let tx = conn.transaction().map_err(err)?;
    let batch = buat_batch(&tx, "manual", Some("Isi langsung"), oleh)?;
    dataset_period_service::pastikan(&tx, input.dataset_id, period, oleh)?;
    for i in &input.items {
        let (nama, tipe): (String, String) = tx
            .query_row(
                "SELECT name, data_type FROM variable WHERE id = ?1 AND dataset_id = ?2 AND archived_at IS NULL",
                params![i.variable_id, input.dataset_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(err)?
            .ok_or("Variabel yang diisi tidak ada di dataset ini.")?;
        let (num, teks) = rapikan(&tx, i, &nama, &tipe)?;
        tx.execute(
            "INSERT INTO observation (dataset_id, variable_id, unit_id, period_value,
                 value_status, value_num, value_text, batch_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![input.dataset_id, i.variable_id, i.unit_id, period, i.value_status, num, teks, batch],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                format!("{nama} sudah punya nilai untuk periode ini. Ubah lewat Kualitas Data, tab Perbaiki data.")
            } else {
                format!("Gagal menyimpan {nama}: {e}")
            }
        })?;
        let tampil = num.map(|n| n.to_string()).or(teks);
        catat_audit(
            &tx,
            &EntriAudit {
                entity_type: "observation",
                entity_id: tx.last_insert_rowid(),
                dataset_id: Some(input.dataset_id),
                action: "create",
                field: None,
                old_value: None,
                new_value: tampil.as_deref().or(Some(&i.value_status)),
                reason: None,
                batch_id: Some(batch),
                changed_by: oleh,
            },
        )?;
    }
    dataset_period_service::kembalikan_ke_draf(&tx, input.dataset_id, period, "Ada nilai baru yang diisi langsung.", oleh)?;
    tx.commit().map_err(err)?;
    Ok(input.items.len())
}
