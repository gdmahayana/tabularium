// SPDX-License-Identifier: AGPL-3.0-only
//! Daftar wilayah yang masih berlaku (ref_unit). Perubahan wilayah ada di `wilayah_service`.

use rusqlite::Connection;
use crate::database::models::RefUnit;

fn baris_ke_unit(r: &rusqlite::Row) -> rusqlite::Result<RefUnit> {
    Ok(RefUnit {
        id:        r.get(0)?,
        code:      r.get(1)?,
        name:      r.get(2)?,
        level:     r.get(3)?,
        parent_id: r.get(4)?,
        village_type: r.get(5)?,
    })
}

pub fn daftar_unit(conn: &Connection, level: &str) -> Result<Vec<RefUnit>, String> {
    let mut stmt = conn.prepare(
        "SELECT id,code,name,level,parent_id,village_type FROM ref_unit WHERE level=?1 AND valid_to IS NULL ORDER BY name",
    ).map_err(|e| format!("Gagal menyiapkan kueri wilayah: {e}"))?;
    let rows = stmt.query_map([level], baris_ke_unit)
        .map_err(|e| format!("Gagal membaca daftar wilayah: {e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Gagal membaca wilayah: {e}"))
}

pub fn daftar_anak(conn: &Connection, parent_id: i64) -> Result<Vec<RefUnit>, String> {
    let mut stmt = conn.prepare(
        "SELECT id,code,name,level,parent_id,village_type FROM ref_unit WHERE parent_id=?1 AND valid_to IS NULL ORDER BY name",
    ).map_err(|e| format!("Gagal menyiapkan kueri anak wilayah: {e}"))?;
    let rows = stmt.query_map([parent_id], baris_ke_unit)
        .map_err(|e| format!("Gagal membaca anak wilayah: {e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Gagal membaca anak wilayah: {e}"))
}
