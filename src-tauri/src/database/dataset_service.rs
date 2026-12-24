// SPDX-License-Identifier: AGPL-3.0-only
//! Service dataset — semua operasi tulis dataset lewat fungsi ini.
//! Rust satu-satunya penulis database (K-02); setiap perubahan dicatat audit.

use rusqlite::{params, Connection, Transaction};
use crate::database::{
    audit::{buat_batch, catat_audit, EntriAudit},
    models::{BuatDatasetInput, Dataset, UbahDatasetInput},
    recap_service::{self, RekapInput},
    record_column_service::{self, KolomInput}, ref_list_service,
};

macro_rules! kolom_dataset {
    () => {
        "SELECT d.id,d.name,d.description,d.domain,d.grain_desc,d.period_type,d.owner,d.source,d.status,
                d.created_at,d.updated_at,d.list_id,l.name,l.kind,d.row_level,d.row_kind,d.archived_at
         FROM dataset d JOIN ref_list l ON l.id = d.list_id"
    };
}
const KUERI_SATU: &str = concat!(kolom_dataset!(), " WHERE d.id=?1");

fn baris_ke_dataset(r: &rusqlite::Row) -> rusqlite::Result<Dataset> {
    Ok(Dataset {
        id:          r.get(0)?,
        name:        r.get(1)?,
        description: r.get(2)?,
        domain:      r.get(3)?,
        grain_desc:  r.get(4)?,
        period_type: r.get(5)?,
        owner:       r.get(6)?,
        source:      r.get(7)?,
        status:      r.get(8)?,
        created_at:  r.get(9)?,
        updated_at:  r.get(10)?,
        list_id:     r.get(11)?,
        list_name:   r.get(12)?,
        list_kind:   r.get(13)?,
        row_level:   r.get(14)?,
        row_kind:    r.get(15)?,
        archived_at: r.get(16)?,
    })
}

/// Pesan bila nama dataset sudah dipakai; nama dataset terarsip tetap terpakai.
fn galat_nama(e: rusqlite::Error, nama: &str) -> String {
    if e.to_string().contains("UNIQUE") {
        format!("Nama \"{nama}\" sudah dipakai dataset lain, mungkin yang sudah diarsipkan. Pakai nama lain, atau pulihkan datasetnya di Katalog Data.")
    } else {
        format!("Gagal menyimpan dataset: {e}")
    }
}

pub fn buat_dataset(conn: &mut Connection, input: BuatDatasetInput, oleh: &str) -> Result<Dataset, String> {
    let tx = conn.transaction().map_err(|e| format!("Gagal memulai transaksi: {e}"))?;
    let batch_id = buat_batch(&tx, "manual", Some("Buat dataset baru"), oleh)?;
    let dataset = buat_tx(&tx, input, batch_id, oleh)?;
    tx.commit().map_err(|e| format!("Gagal menyelesaikan transaksi: {e}"))?;
    Ok(dataset)
}

/// Seperti [buat_dataset], di dalam transaksi dan batch pemanggil.
pub(crate) fn buat_tx(tx: &Transaction, input: BuatDatasetInput, batch_id: i64, oleh: &str) -> Result<Dataset, String> {
    let (list_id, row_level) =
        ref_list_service::acuan_dataset(tx, input.list_id, input.row_level.as_deref())?;
    let row_kind = input.row_kind.as_deref().unwrap_or("acuan");
    tx.execute(
        "INSERT INTO dataset (name, description, domain, grain_desc, period_type, owner, source, list_id, row_level, row_kind)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![input.name, input.description, input.domain, input.grain_desc,
                input.period_type, input.owner, input.source, list_id, row_level, row_kind],
    ).map_err(|e| galat_nama(e, &input.name))?;
    let id = tx.last_insert_rowid();
    catat_audit(tx, &EntriAudit {
        entity_type: "dataset", entity_id: id, dataset_id: Some(id),
        action: "create", field: None, old_value: None,
        new_value: Some(&input.name), reason: None,
        batch_id: Some(batch_id), changed_by: oleh,
    })?;
    if row_kind == "bebas" {
        if list_id != ref_list_service::TUNGGAL {
            record_column_service::buat_perinci(tx, id, list_id, &row_level, batch_id, oleh)?;
        }
        // Rekap pertama: banyaknya baris, supaya dasbor langsung berisi.
        let sebutan = input.row_noun.as_deref().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("baris");
        recap_service::buat_tx(tx, &RekapInput {
            dataset_id: id,
            name: format!("Jumlah {sebutan}"),
            unit: Some(sebutan.into()),
            measure: "count".into(),
            ..Default::default()
        }, batch_id, oleh)?;
        match input.row_preset.as_deref() {
            None => {}
            Some("pegawai") => kolom_pegawai(tx, id, batch_id, oleh)?,
            Some(p) => return Err(format!("Susunan kolom {p} tidak dikenal.")),
        }
    }
    tx.query_row(KUERI_SATU, [id], baris_ke_dataset)
        .map_err(|e| format!("Gagal membaca dataset setelah dibuat: {e}"))
}

/// Kolom daftar pegawai yang secukupnya untuk rekap. NIK, alamat, nomor telepon, dan gaji sengaja
/// tidak disediakan (`docs/spec/data-pribadi.md`).
fn kolom_pegawai(tx: &rusqlite::Transaction, dataset_id: i64, batch: i64, oleh: &str) -> Result<(), String> {
    let mut status = None;
    for (name, is_personal, is_key) in [
        ("NIP", true, true),
        ("Nama", true, false),
        ("Status kepegawaian", false, false),
        ("Golongan", false, false),
        ("Jabatan", false, false),
        ("Jenis kelamin", false, false),
    ] {
        let id = record_column_service::simpan_tx(tx, &KolomInput {
            dataset_id,
            name: name.into(),
            data_type: "text".into(),
            is_personal,
            is_key,
            is_required: is_personal,
            ..Default::default()
        }, batch, oleh)?;
        if name == "Status kepegawaian" {
            status = Some(id);
        }
    }
    for isi in ["PNS", "PPPK"] {
        recap_service::buat_tx(tx, &RekapInput {
            dataset_id,
            name: format!("Jumlah pegawai {isi}"),
            unit: Some("pegawai".into()),
            measure: "count".into(),
            filter_column_id: status,
            filter_value: Some(isi.into()),
            ..Default::default()
        }, batch, oleh)?;
    }
    Ok(())
}

pub fn ambil_dataset(conn: &Connection, id: i64) -> Result<Dataset, String> {
    conn.query_row(
        KUERI_SATU,
        [id], baris_ke_dataset,
    ).map_err(|e| format!("Dataset dengan id {id} tidak ditemukan: {e}"))
}

/// Dataset yang aktif. Yang diarsipkan ada di [`crate::database::archive_service::daftar`].
pub fn daftar_dataset(conn: &Connection) -> Result<Vec<Dataset>, String> {
    let mut stmt = conn.prepare(
        concat!(kolom_dataset!(), " WHERE d.archived_at IS NULL ORDER BY d.name"),
    ).map_err(|e| format!("Gagal menyiapkan kueri dataset: {e}"))?;
    let rows = stmt.query_map([], baris_ke_dataset)
        .map_err(|e| format!("Gagal membaca daftar dataset: {e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Gagal membaca dataset: {e}"))
}

pub fn ubah_dataset(conn: &mut Connection, id: i64, mut input: UbahDatasetInput, oleh: &str) -> Result<Dataset, String> {
    let lama = ambil_dataset(conn, id)?;
    input.name = input.name.map(|n| n.trim().to_string());
    if input.name.as_deref() == Some("") {
        return Err("Nama dataset wajib diisi.".into());
    }
    let tx = conn.transaction().map_err(|e| format!("Gagal memulai transaksi: {e}"))?;
    let batch_id = buat_batch(&tx, "manual", input.reason.as_deref(), oleh)?;

    macro_rules! ubah_field {
        ($field:ident, $col:expr, $lama:expr) => {
            if let Some(ref baru) = input.$field {
                let baru_str = baru.as_str();
                let _lama_owned = $lama;
                let lama_val = _lama_owned.as_deref().unwrap_or("");
                if baru_str != lama_val {
                    tx.execute(
                        concat!("UPDATE dataset SET ", $col, "=NULLIF(?1,''), updated_at=strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id=?2"),
                        params![baru_str, id],
                    ).map_err(|e| galat_nama(e, baru_str))?;
                    catat_audit(&tx, &EntriAudit {
                        entity_type: "dataset", entity_id: id, dataset_id: Some(id),
                        action: "update", field: Some($col),
                        old_value: if lama_val.is_empty() { None } else { Some(lama_val) },
                        new_value: Some(baru_str).filter(|b| !b.is_empty()),
                        reason: input.reason.as_deref(),
                        batch_id: Some(batch_id), changed_by: oleh,
                    })?;
                }
            }
        };
    }

    ubah_field!(name,        "name",        Some(lama.name.clone()));
    ubah_field!(description, "description", lama.description.clone());
    ubah_field!(domain,      "domain",      lama.domain.clone());
    ubah_field!(grain_desc,  "grain_desc",  lama.grain_desc.clone());
    ubah_field!(period_type, "period_type", Some(lama.period_type.clone()));
    ubah_field!(owner,       "owner",       lama.owner.clone());
    ubah_field!(source,      "source",      lama.source.clone());

    let dataset = tx.query_row(
        KUERI_SATU,
        [id], baris_ke_dataset,
    ).map_err(|e| format!("Gagal membaca dataset setelah diubah: {e}"))?;
    tx.commit().map_err(|e| format!("Gagal menyelesaikan transaksi: {e}"))?;
    Ok(dataset)
}

pub fn hapus_dataset(conn: &mut Connection, id: i64, oleh: &str) -> Result<(), String> {
    let lama = ambil_dataset(conn, id)?;
    let tx = conn.transaction().map_err(|e| format!("Gagal memulai transaksi: {e}"))?;
    let batch_id = buat_batch(&tx, "manual", Some("Hapus dataset"), oleh)?;
    tx.execute("DELETE FROM dataset WHERE id=?1", [id])
        .map_err(|e| format!("Gagal menghapus dataset (mungkin masih memiliki data): {e}"))?;
    catat_audit(&tx, &EntriAudit {
        entity_type: "dataset", entity_id: id, dataset_id: Some(id),
        action: "delete", field: None,
        old_value: Some(&lama.name), new_value: None,
        reason: None, batch_id: Some(batch_id), changed_by: oleh,
    })?;
    tx.commit().map_err(|e| format!("Gagal menyelesaikan transaksi: {e}"))?;
    Ok(())
}

/// Bawaan jumlah baris (wilayah) yang ditampilkan di tab Data.
pub const BATAS_BARIS_OBSERVASI: i64 = 1000;

/// Data satu periode dalam bentuk lebar: satu baris per baris acuan, satu kolom per variabel.
/// Batas `limit` dihitung per baris wilayah, bukan per nilai, agar baris tidak terpotong
/// di tengah. `total` = semua wilayah berdata; `ditampilkan` = baris yang dikirim.
pub fn daftar_observasi(
    conn: &Connection,
    dataset_id: i64,
    period_value: Option<String>,
    limit: Option<i64>,
) -> Result<serde_json::Value, String> {
    use serde_json::{json, Value};
    let lim = limit.unwrap_or(BATAS_BARIS_OBSERVASI).max(1);
    let err = |e: rusqlite::Error| format!("Kesalahan database: {e}");

    let periods: Vec<String> = conn
        .prepare("SELECT DISTINCT period_value FROM observation WHERE dataset_id=?1 ORDER BY period_value DESC")
        .map_err(err)?
        .query_map(params![dataset_id], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    let period = period_value.unwrap_or_else(|| periods.first().cloned().unwrap_or_default());

    let variabel: Vec<(i64, String, String)> = conn
        .prepare("SELECT id, name, code FROM variable WHERE dataset_id=?1 AND archived_at IS NULL ORDER BY sort_order")
        .map_err(err)?
        .query_map(params![dataset_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;

    let total: i64 = conn
        .query_row(
            "SELECT COUNT(DISTINCT unit_id) FROM observation
             WHERE dataset_id=?1 AND period_value=?2 AND dimension_value_id=0",
            params![dataset_id, period],
            |r| r.get(0),
        )
        .map_err(err)?;

    // Pilih wilayah dulu (urut tingkat, kode resmi, nama), baru ambil semua nilainya.
    let units: Vec<(i64, String, String)> = conn
        .prepare(
            "SELECT u.id, u.name, u.level FROM ref_unit u
             WHERE u.id IN (SELECT unit_id FROM observation
                            WHERE dataset_id=?1 AND period_value=?2 AND dimension_value_id=0)
             ORDER BY CASE u.level WHEN 'provinsi' THEN 0 WHEN 'kabupaten' THEN 1
                                   WHEN 'kecamatan' THEN 2 ELSE 3 END,
                      COALESCE(u.code, ''), u.name, u.id
             LIMIT ?3",
        )
        .map_err(err)?
        .query_map(params![dataset_id, period, lim], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;

    let mut st = conn
        .prepare(
            "SELECT variable_id, value_num, value_text, value_status FROM observation
             WHERE dataset_id=?1 AND period_value=?2 AND dimension_value_id=0 AND unit_id=?3",
        )
        .map_err(err)?;
    let mut baris: Vec<Value> = Vec::with_capacity(units.len());
    for (uid, uname, ulevel) in &units {
        let nilai: Vec<(i64, Option<f64>, Option<String>, String)> = st
            .query_map(params![dataset_id, period, uid], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })
            .map_err(err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(err)?;
        let mut obj = json!({ "unit_id": uid, "unit_name": uname, "unit_level": ulevel });
        for v in &variabel {
            obj[&v.2] = Value::Null;
        }
        for (var_id, num, text, status) in nilai {
            let Some(v) = variabel.iter().find(|v| v.0 == var_id) else { continue };
            obj[&v.2] = if status == "terisi" {
                match (num, text) {
                    (Some(n), _) => json!(n),
                    (None, Some(t)) => json!(t),
                    _ => Value::Null,
                }
            } else {
                json!(status)
            };
        }
        baris.push(obj);
    }

    Ok(json!({
        "periods": periods,
        "period": period,
        "variabel": variabel.iter().map(|v| json!({ "id": v.0, "name": v.1, "code": v.2 })).collect::<Vec<_>>(),
        "ditampilkan": baris.len(),
        "baris": baris,
        "total": total,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::migrations;

    fn baru() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        migrations::configure(&c).unwrap();
        migrations::run_migrations(&mut c).unwrap();
        c
    }

    fn input_pkk() -> BuatDatasetInput {
        BuatDatasetInput {
            name: "Data Pembinaan PKK".into(),
            description: Some("Data pembinaan PKK per desa".into()),
            domain: Some("pemberdayaan".into()),
            grain_desc: Some("Satu desa dalam satu tahun".into()),
            period_type: "tahunan".into(),
            owner: Some("DPMD".into()),
            ..Default::default()
        }
    }

    /// 75 desa sintetis x 8 variabel = 600 nilai. Dulu batas 500 dihitung per nilai,
    /// sehingga hanya 63 baris tampil dan baris ke-63 terpotong di tengah.
    fn isi_75_desa(c: &mut Connection) -> i64 {
        let d = buat_dataset(c, input_pkk(), "uji").unwrap();
        c.execute("INSERT INTO ref_unit (id, code, name, level) VALUES (1, '99', 'Kab Uji', 'kabupaten')", []).unwrap();
        for v in 1..=8 {
            c.execute(
                "INSERT INTO variable (id, dataset_id, name, code, data_type, sort_order) VALUES (?1, ?2, ?3, ?4, 'decimal', ?1)",
                params![v, d.id, format!("Variabel {v}"), format!("v{v}")],
            ).unwrap();
        }
        for u in 1..=75 {
            let id = 100 + u;
            c.execute(
                "INSERT INTO ref_unit (id, code, name, level, parent_id) VALUES (?1, ?2, ?3, 'desa', 1)",
                params![id, format!("99{u:04}"), format!("Desa {u:02}")],
            ).unwrap();
            for v in 1..=8 {
                c.execute(
                    "INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_num) VALUES (?1, ?2, ?3, '2026', ?4)",
                    params![d.id, v, id, (u * 10 + v) as f64],
                ).unwrap();
            }
        }
        d.id
    }

    #[test]
    fn data_lebar_tidak_memotong_baris() {
        let mut c = baru();
        let ds = isi_75_desa(&mut c);
        let h = daftar_observasi(&c, ds, None, None).unwrap();
        assert_eq!(h["total"], 75);
        assert_eq!(h["ditampilkan"], 75);
        let baris = h["baris"].as_array().unwrap();
        assert_eq!(baris.len(), 75);
        for b in baris {
            for v in 1..=8 {
                assert!(b[format!("v{v}")].is_number(), "{} v{v} kosong", b["unit_name"]);
            }
        }
        // Urut kode resmi.
        assert_eq!(baris[0]["unit_name"], "Desa 01");
        assert_eq!(baris[74]["unit_name"], "Desa 75");
    }

    #[test]
    fn batas_dihitung_per_baris() {
        let mut c = baru();
        let ds = isi_75_desa(&mut c);
        let h = daftar_observasi(&c, ds, Some("2026".into()), Some(10)).unwrap();
        assert_eq!(h["total"], 75);
        assert_eq!(h["ditampilkan"], 10);
        let baris = h["baris"].as_array().unwrap();
        assert!(baris.iter().all(|b| (1..=8).all(|v| b[format!("v{v}")].is_number())));
    }

    #[test]
    fn buat_dan_ambil_dataset() {
        let mut c = baru();
        let d = buat_dataset(&mut c, input_pkk(), "uji").unwrap();
        assert_eq!(d.name, "Data Pembinaan PKK");
        assert_eq!(d.status, "draft");
        let d2 = ambil_dataset(&c, d.id).unwrap();
        assert_eq!(d.id, d2.id);
    }

    #[test]
    fn nama_duplikat_ditolak() {
        let mut c = baru();
        buat_dataset(&mut c, input_pkk(), "uji").unwrap();
        assert!(buat_dataset(&mut c, input_pkk(), "uji").is_err());
    }

    #[test]
    fn ubah_dataset_tercatat_di_audit() {
        let mut c = baru();
        let d = buat_dataset(&mut c, input_pkk(), "uji").unwrap();
        ubah_dataset(&mut c, d.id, UbahDatasetInput {
            name: Some("PKK Diubah".into()),
            description: None, domain: None, grain_desc: None,
            period_type: None, owner: None, source: None,
            reason: Some("uji ubah".into()),
        }, "uji").unwrap();
        let n: i64 = c.query_row(
            "SELECT count(*) FROM audit_log WHERE entity_id=?1 AND action='update'",
            [d.id], |r| r.get(0),
        ).unwrap();
        assert!(n > 0);
        let nama: String = c.query_row(
            "SELECT name FROM dataset WHERE id=?1", [d.id], |r| r.get(0),
        ).unwrap();
        assert_eq!(nama, "PKK Diubah");
    }

    #[test]
    fn hapus_dataset_kosong_berhasil() {
        let mut c = baru();
        let d = buat_dataset(&mut c, input_pkk(), "uji").unwrap();
        hapus_dataset(&mut c, d.id, "uji").unwrap();
        assert!(ambil_dataset(&c, d.id).is_err());
    }

    #[test]
    fn daftar_dataset_urut_nama() {
        let mut c = baru();
        buat_dataset(&mut c, BuatDatasetInput { name: "Zebra".into(), period_type: "tahunan".into(),
            ..Default::default() }, "uji").unwrap();
        buat_dataset(&mut c, BuatDatasetInput { name: "Apel".into(), period_type: "tahunan".into(),
            ..Default::default() }, "uji").unwrap();
        let list = daftar_dataset(&c).unwrap();
        assert_eq!(list[0].name, "Apel");
        assert_eq!(list[1].name, "Zebra");
    }
}
