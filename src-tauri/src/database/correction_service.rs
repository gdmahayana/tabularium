// SPDX-License-Identifier: AGPL-3.0-only
//! Perbaikan data berjejak: satu-satunya jalur untuk mengubah nilai yang sudah tersimpan.
//! Spesifikasi: `docs/spec/perbaikan-data.md`.
//!
//! Setiap perbaikan wajib beralasan dan menyimpan nilai lama serta baru. Periode yang sudah
//! diperiksa, disetujui, atau diserahkan kembali ke draf dalam transaksi yang sama, sehingga
//! status tidak pernah menerangkan data yang berbeda dari yang diperiksa.
//!
//! AREA BERISIKO: menulis ke data pengguna dan audit. Butuh tinjauan manusia.
use crate::database::audit::{buat_batch, catat_audit, EntriAudit};
use crate::database::{dataset_period_service, quality_service};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemPerbaikan {
    pub variable_id: i64,
    pub unit_id: i64,
    /// terisi | kosong | tidak_berlaku | tidak_diketahui
    pub value_status: String,
    pub value_num: Option<f64>,
    pub value_text: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PerbaikanInput {
    pub dataset_id: i64,
    pub period_value: String,
    pub reason: String,
    pub evidence_ref: Option<String>,
    pub items: Vec<ItemPerbaikan>,
    /// Harus true bila status periode bukan draf: operator setuju statusnya kembali ke draf.
    #[serde(default)]
    pub buka_revisi: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct HasilPerbaikan {
    pub diubah: usize,
    pub status_sebelumnya: String,
    pub version: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RincianPerbaikan {
    pub unit_name: String,
    pub variable_name: String,
    pub old_status: Option<String>,
    pub old_value: Option<String>,
    pub new_status: String,
    pub new_value: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Perbaikan {
    pub id: i64,
    pub data_version: i64,
    pub from_status: String,
    pub reason: String,
    pub evidence_ref: Option<String>,
    pub corrected_by: String,
    pub corrected_at: String,
    pub items: Vec<RincianPerbaikan>,
}

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

fn tanggal_sah(tx: &Transaction, t: &str) -> Result<bool, String> {
    tx.query_row("SELECT date(?1) IS ?1", [t], |r| r.get(0)).map_err(err)
}

/// Periksa dan rapikan satu nilai sesuai tipe variabel. Nilai kosong tidak pernah menjadi nol.
pub(crate) fn rapikan(
    tx: &Transaction,
    i: &ItemPerbaikan,
    nama: &str,
    tipe: &str,
) -> Result<(Option<f64>, Option<String>), String> {
    match i.value_status.as_str() {
        "terisi" => {}
        "kosong" | "tidak_berlaku" | "tidak_diketahui" => return Ok((None, None)),
        lain => return Err(format!("Status nilai '{lain}' tidak dikenal.")),
    }
    let teks = i.value_text.as_deref().map(str::trim).filter(|t| !t.is_empty());
    match (tipe, i.value_num, teks) {
        ("integer" | "decimal", Some(n), _) if n.is_finite() => {
            if tipe == "integer" && n.fract() != 0.0 {
                return Err(format!("{nama} harus bilangan bulat."));
            }
            Ok((Some(n), None))
        }
        ("integer" | "decimal", ..) => Err(format!("{nama} harus berupa angka.")),
        ("date", _, Some(t)) if !tanggal_sah(tx, t)? => {
            Err(format!("{nama} harus berupa tanggal TTTT-BB-HH, misalnya 2026-12-21."))
        }
        (_, _, Some(t)) => Ok((None, Some(t.to_string()))),
        _ => Err(format!("{nama} belum diisi. Pilih Kosong bila memang tidak ada nilainya.")),
    }
}

/// Simpan perbaikan. Nilai yang ternyata sama dilewati; bila semuanya sama, ditolak.
pub fn simpan(conn: &mut Connection, input: &PerbaikanInput, oleh: &str) -> Result<HasilPerbaikan, String> {
    let alasan = input.reason.trim();
    if alasan.is_empty() {
        return Err("Alasan perbaikan wajib diisi.".into());
    }
    crate::database::record_column_service::tolak_bebas(conn, input.dataset_id)?;
    let bukti = input.evidence_ref.as_deref().map(str::trim).filter(|b| !b.is_empty());
    let tx = conn.transaction().map_err(err)?;
    let dp = dataset_period_service::ambil(&tx, input.dataset_id, &input.period_value)?
        .ok_or_else(|| format!("Periode {} belum punya data. Impor datanya dulu.", input.period_value))?;
    if dp.status != "draf" {
        if !input.buka_revisi {
            return Err("Data ini sudah melewati status Draf. Setujui pembukaan revisi dulu sebelum memperbaikinya.".into());
        }
        // Dijalankan sebelum nilai ditulis: periode yang diserahkan terkunci oleh trigger.
        dataset_period_service::kembalikan_ke_draf(
            &tx,
            input.dataset_id,
            &input.period_value,
            &format!("Perbaikan data: {alasan}"),
            oleh,
        )?;
    }
    let version = dataset_period_service::ambil(&tx, input.dataset_id, &input.period_value)?
        .map_or(dp.version, |d| d.version);

    let batch = buat_batch(&tx, "koreksi", Some(alasan), oleh)?;
    tx.execute(
        "INSERT INTO data_correction
             (dataset_period_id, data_version, from_status, reason, evidence_ref, batch_id, corrected_by)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![dp.id, version, dp.status, alasan, bukti, batch, oleh],
    )
    .map_err(err)?;
    let correction = tx.last_insert_rowid();

    let mut diubah = 0;
    for i in &input.items {
        let (nama, tipe): (String, String) = tx
            .query_row(
                "SELECT name, data_type FROM variable
                 WHERE id = ?1 AND dataset_id = ?2 AND archived_at IS NULL",
                params![i.variable_id, input.dataset_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(err)?
            .ok_or("Variabel yang diperbaiki tidak ada di dataset ini.")?;
        let (num, teks) = rapikan(&tx, i, &nama, &tipe)?;
        type Lama = (i64, String, Option<f64>, Option<String>);
        let lama: Option<Lama> = tx
            .query_row(
                "SELECT id, value_status, value_num, COALESCE(value_text, value_date) FROM observation
                 WHERE dataset_id = ?1 AND variable_id = ?2 AND unit_id = ?3 AND period_value = ?4
                   AND dimension_value_id = 0",
                params![input.dataset_id, i.variable_id, i.unit_id, input.period_value],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(err)?;
        let baru_tampil = num.map(|n| n.to_string()).or_else(|| teks.clone());
        let (obs_id, action) = match &lama {
            Some((_, s, n, t)) if *s == i.value_status && *n == num && *t == teks => continue,
            Some((id, ..)) => {
                tx.execute(
                    "UPDATE observation SET value_status = ?1, value_num = ?2, value_text = ?3,
                         value_date = NULL, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                     WHERE id = ?4",
                    params![i.value_status, num, teks, id],
                )
                .map_err(|e| format!("Gagal memperbaiki {nama}: {e}"))?;
                (*id, "update")
            }
            None => {
                tx.execute(
                    "INSERT INTO observation (dataset_id, variable_id, unit_id, period_value,
                         value_status, value_num, value_text, batch_id)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![input.dataset_id, i.variable_id, i.unit_id, input.period_value,
                            i.value_status, num, teks, batch],
                )
                .map_err(|e| format!("Gagal melengkapi {nama}: {e}"))?;
                (tx.last_insert_rowid(), "create")
            }
        };
        let lama_tampil = lama
            .as_ref()
            .and_then(|(_, _, n, t)| n.map(|n| n.to_string()).or_else(|| t.clone()));
        let lama_status = lama.as_ref().map(|l| l.1.as_str());
        tx.execute(
            "INSERT INTO data_correction_item
                 (correction_id, variable_id, unit_id, old_status, old_value, new_status, new_value)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![correction, i.variable_id, i.unit_id, lama_status, lama_tampil, i.value_status, baru_tampil],
        )
        .map_err(err)?;
        catat_audit(
            &tx,
            &EntriAudit {
                entity_type: "observation",
                entity_id: obs_id,
                dataset_id: Some(input.dataset_id),
                action,
                field: Some("value"),
                old_value: lama_tampil.as_deref().or(lama_status),
                new_value: baru_tampil.as_deref().or(Some(&i.value_status)),
                reason: Some(alasan),
                batch_id: Some(batch),
                changed_by: oleh,
            },
        )?;
        diubah += 1;
    }
    if diubah == 0 {
        // Transaksi dibatalkan: status dan riwayat tidak ikut berubah.
        return Err("Tidak ada nilai yang berubah.".into());
    }
    tx.commit().map_err(err)?;
    Ok(HasilPerbaikan { diubah, status_sebelumnya: dp.status, version })
}

/// Riwayat perbaikan satu periode, terbaru dulu.
pub fn riwayat(conn: &Connection, dataset_id: i64, period: &str) -> Result<Vec<Perbaikan>, String> {
    let mut st = conn
        .prepare(
            "SELECT c.id, c.data_version, c.from_status, c.reason, c.evidence_ref, c.corrected_by, c.corrected_at
             FROM data_correction c JOIN dataset_period p ON p.id = c.dataset_period_id
             WHERE p.dataset_id = ?1 AND p.period_value = ?2 ORDER BY c.id DESC",
        )
        .map_err(err)?;
    let mut hasil: Vec<Perbaikan> = st
        .query_map(params![dataset_id, period], |r| {
            Ok(Perbaikan {
                id: r.get(0)?,
                data_version: r.get(1)?,
                from_status: r.get(2)?,
                reason: r.get(3)?,
                evidence_ref: r.get(4)?,
                corrected_by: r.get(5)?,
                corrected_at: r.get(6)?,
                items: vec![],
            })
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let mut st = conn
        .prepare(
            "SELECT u.name, v.name, i.old_status, i.old_value, i.new_status, i.new_value
             FROM data_correction_item i
             JOIN ref_unit u ON u.id = i.unit_id JOIN variable v ON v.id = i.variable_id
             WHERE i.correction_id = ?1 ORDER BY i.id",
        )
        .map_err(err)?;
    for h in &mut hasil {
        h.items = st
            .query_map([h.id], |r| {
                Ok(RincianPerbaikan {
                    unit_name: r.get(0)?,
                    variable_name: r.get(1)?,
                    old_status: r.get(2)?,
                    old_value: r.get(3)?,
                    new_status: r.get(4)?,
                    new_value: r.get(5)?,
                })
            })
            .map_err(err)?
            .collect::<Result<_, _>>()
            .map_err(err)?;
    }
    Ok(hasil)
}

/// Tabel isian perbaikan: wilayah dalam cakupan (termasuk yang belum punya data) ditambah
/// wilayah lain yang sudah punya data. Sel: null = belum ada, atau {status, nilai}.
pub fn tabel(conn: &Connection, dataset_id: i64, period: &str) -> Result<Value, String> {
    let cakupan = quality_service::cakupan_dataset(conn, dataset_id)?;
    let mut st = conn
        .prepare("SELECT id, name, data_type, unit FROM variable WHERE dataset_id = ?1 AND archived_at IS NULL ORDER BY sort_order, id")
        .map_err(err)?;
    let variabel: Vec<Value> = st
        .query_map([dataset_id], |r| {
            Ok(json!({
                "id": r.get::<_, i64>(0)?,
                "name": r.get::<_, String>(1)?,
                "data_type": r.get::<_, String>(2)?,
                "unit": r.get::<_, Option<String>>(3)?,
            }))
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;

    let mut st = conn
        .prepare(
            "SELECT unit_id, variable_id, value_status, value_num, COALESCE(value_text, value_date)
             FROM observation WHERE dataset_id = ?1 AND period_value = ?2 AND dimension_value_id = 0",
        )
        .map_err(err)?;
    let mut nilai: HashMap<i64, serde_json::Map<String, Value>> = HashMap::new();
    let rows = st
        .query_map(params![dataset_id, period], |r| {
            let isi = match r.get::<_, Option<f64>>(3)? {
                Some(n) => json!(n),
                None => json!(r.get::<_, Option<String>>(4)?),
            };
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                json!({ "status": r.get::<_, String>(2)?, "nilai": isi }),
            ))
        })
        .map_err(err)?;
    for row in rows {
        let (unit, var, sel) = row.map_err(err)?;
        nilai.entry(unit).or_default().insert(var.to_string(), sel);
    }

    let mut st = conn
        .prepare(
            "SELECT u.id, u.name, u.level, p.name,
                    u.valid_to IS NULL AND CASE ?1
                        WHEN 'desa_kelurahan' THEN u.level = 'desa'
                        WHEN 'desa' THEN u.level = 'desa' AND COALESCE(u.village_type, 'desa') = 'desa'
                        ELSE u.level = COALESCE(?1, '') END
             FROM ref_unit u LEFT JOIN ref_unit p ON p.id = u.parent_id
             WHERE u.list_id = (SELECT list_id FROM dataset WHERE id = ?2)
             ORDER BY COALESCE(u.code, ''), u.name, u.id",
        )
        .map_err(err)?;
    let mut baris = Vec::new();
    let rows = st
        .query_map(params![cakupan, dataset_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, bool>(4)?,
            ))
        })
        .map_err(err)?;
    for row in rows {
        let (id, name, level, induk, masuk) = row.map_err(err)?;
        let sel = nilai.remove(&id);
        if masuk || sel.is_some() {
            baris.push(json!({
                "unit_id": id, "unit_name": name, "unit_level": level, "induk": induk,
                "nilai": sel.unwrap_or_default(),
            }));
        }
    }
    Ok(json!({ "variabel": variabel, "baris": baris }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::dataset_period_service::{ambil, pastikan};
    use crate::database::migrations;

    fn db(status: &str) -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        migrations::configure(&c).unwrap();
        migrations::run_migrations(&mut c).unwrap();
        c.execute_batch(
            "INSERT INTO ref_unit (id, name, level) VALUES (10, 'Satu', 'kecamatan');
             INSERT INTO ref_unit (id, name, level, parent_id) VALUES (101, 'Desa A', 'desa', 10), (102, 'Desa B', 'desa', 10);
             INSERT INTO dataset (id, name, period_type) VALUES (1, 'Uji', 'tahunan');
             INSERT INTO variable (id, dataset_id, name, code, data_type, sort_order) VALUES
                 (1, 1, 'Jumlah', 'jumlah', 'integer', 1), (2, 1, 'Status', 'status', 'category', 2),
                 (3, 1, 'Tanggal', 'tanggal', 'date', 3);",
        )
        .unwrap();
        let tx = c.transaction().unwrap();
        pastikan(&tx, 1, "2026", "uji").unwrap();
        tx.execute("INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_num) VALUES (1, 1, 101, '2026', 26)", []).unwrap();
        tx.commit().unwrap();
        let kunci = matches!(status, "diserahkan" | "diterima") as i64;
        c.execute("UPDATE dataset_period SET status = ?1, locked = ?2", params![status, kunci]).unwrap();
        c
    }

    fn item(var: i64, unit: i64, num: Option<f64>, teks: Option<&str>) -> ItemPerbaikan {
        ItemPerbaikan {
            variable_id: var,
            unit_id: unit,
            value_status: "terisi".into(),
            value_num: num,
            value_text: teks.map(String::from),
        }
    }

    fn masukan(items: Vec<ItemPerbaikan>) -> PerbaikanInput {
        PerbaikanInput {
            dataset_id: 1,
            period_value: "2026".into(),
            reason: "Salah ketik".into(),
            evidence_ref: Some("Surat 1".into()),
            items,
            buka_revisi: false,
        }
    }

    fn hitung(c: &Connection, sql: &str) -> i64 {
        c.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn nilai_lama_dan_baru_tercatat() {
        let mut c = db("draf");
        let h = simpan(&mut c, &masukan(vec![item(1, 101, Some(24.0), None), item(2, 102, None, Some("Maju"))]), "uji").unwrap();
        assert_eq!((h.diubah, h.version), (2, 1));
        let r = riwayat(&c, 1, "2026").unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].items[0].old_value.as_deref(), r[0].items[0].new_value.as_deref()), (Some("26"), Some("24")));
        assert_eq!(r[0].items[1].old_status, None, "melengkapi nilai yang belum ada");
        assert_eq!(hitung(&c, "SELECT count(*) FROM audit_log WHERE entity_type = 'observation' AND reason = 'Salah ketik'"), 2);
        assert!(c.execute("DELETE FROM data_correction_item", []).is_err());
    }

    #[test]
    fn periode_diserahkan_dibuka_revisi_dan_versi_naik() {
        for (status, versi) in [("diperiksa", 1), ("disetujui", 1), ("diserahkan", 2), ("diterima", 2)] {
            let mut c = db(status);
            let mut m = masukan(vec![item(1, 101, Some(24.0), None)]);
            assert!(simpan(&mut c, &m, "uji").is_err(), "{status}: perlu persetujuan buka revisi");
            m.buka_revisi = true;
            let h = simpan(&mut c, &m, "uji").unwrap();
            assert_eq!((h.status_sebelumnya.as_str(), h.version), (status, versi));
            let dp = ambil(&c, 1, "2026").unwrap().unwrap();
            assert_eq!((dp.status.as_str(), dp.locked, dp.version), ("draf", false, versi));
        }
    }

    #[test]
    fn gagal_berarti_tidak_ada_yang_berubah() {
        let mut c = db("diserahkan");
        for items in [
            vec![item(1, 101, Some(26.0), None)], // sama
            vec![item(1, 101, Some(24.0), None), item(1, 102, Some(1.5), None)],
            vec![item(1, 101, None, Some("x"))],
            vec![item(3, 101, None, Some("2026-02-30"))],
            vec![item(99, 101, Some(1.0), None)],
            vec![],
        ] {
            let mut m = masukan(items);
            m.buka_revisi = true;
            assert!(simpan(&mut c, &m, "uji").is_err());
        }
        let mut m = masukan(vec![item(1, 101, Some(24.0), None)]);
        m.reason = " ".into();
        assert!(simpan(&mut c, &m, "uji").is_err());
        assert_eq!(ambil(&c, 1, "2026").unwrap().unwrap().status, "diserahkan");
        assert_eq!(hitung(&c, "SELECT count(*) FROM data_correction"), 0);
        assert_eq!(hitung(&c, "SELECT CAST(value_num AS INTEGER) FROM observation"), 26);
    }

    #[test]
    fn mengosongkan_bukan_menjadi_nol() {
        let mut c = db("draf");
        let mut i = item(1, 101, Some(0.0), None);
        i.value_status = "tidak_berlaku".into();
        simpan(&mut c, &masukan(vec![i]), "uji").unwrap();
        assert_eq!(hitung(&c, "SELECT value_num IS NULL AND value_status = 'tidak_berlaku' FROM observation"), 1);
        simpan(&mut c, &masukan(vec![item(1, 101, Some(0.0), None)]), "uji").unwrap();
        assert_eq!(hitung(&c, "SELECT value_num = 0 FROM observation"), 1);
    }

    #[test]
    fn tabel_memuat_desa_yang_belum_punya_data() {
        let mut c = db("draf");
        quality_service::periksa(&mut c, 1, "2026", "uji").unwrap();
        let t = tabel(&c, 1, "2026").unwrap();
        assert_eq!(t["baris"].as_array().unwrap().len(), 2);
        assert_eq!(t["baris"][0]["nilai"]["1"]["nilai"], 26.0);
        assert!(t["baris"][1]["nilai"]["1"].is_null());
    }
}
