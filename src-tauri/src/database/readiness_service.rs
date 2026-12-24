// SPDX-License-Identifier: AGPL-3.0-only
//! Syarat langkah berikutnya setiap dataset-periode, untuk daftar "Perlu dikerjakan" di Beranda
//! dan tabel Persetujuan. Spesifikasi: `docs/spec/status-dataset-periode.md`.
//! Hanya melaporkan. Yang menolak perpindahan status tetap `dataset_period_service::pindah_tx`.
use crate::database::dataset_period_service::{self as dps, DatasetPeriod};
use crate::database::metadata_service::{self, Kekurangan};
use crate::database::{package_service, quality_service};
use rusqlite::Connection;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct SyaratPeriode {
    pub periode: DatasetPeriod,
    pub dataset_name: String,
    /// Hanya diperiksa selama draf; status lain dianggap sudah lolos gerbangnya.
    pub ada_data: bool,
    pub galat: usize,
    pub tanpa_catatan: usize,
    pub metadata: Vec<Kekurangan>,
    /// Paket serah data untuk persetujuan terakhir sudah dibuat.
    pub paket_ada: bool,
}

/// Semua dataset-periode, atau milik satu dataset. Urut nama dataset, lalu periode terbaru.
pub fn daftar(conn: &mut Connection, dataset_id: Option<i64>, oleh: &str) -> Result<Vec<SyaratPeriode>, String> {
    let e = |e: rusqlite::Error| format!("Kesalahan database: {e}");
    let tx = conn.transaction().map_err(e)?;
    let datasets: Vec<(i64, String)> = {
        let mut st = tx
            .prepare("SELECT id, name FROM dataset WHERE id = ?1 OR (?1 IS NULL AND archived_at IS NULL) ORDER BY name")
            .map_err(e)?;
        let rows = st.query_map([dataset_id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(e)?;
        rows.collect::<Result<_, _>>().map_err(e)?
    };
    let mut hasil = Vec::new();
    for (id, dataset_name) in datasets {
        let periode = dps::daftar(&tx, id)?;
        // Metadata milik dataset, jadi cukup dibaca sekali untuk semua periodenya.
        let metadata = match periode.iter().any(|p| p.status == "draf") {
            true => metadata_service::kelengkapan(&tx, id)?.kekurangan,
            false => Vec::new(),
        };
        for dp in periode {
            let mut s = SyaratPeriode {
                dataset_name: dataset_name.clone(),
                ada_data: true,
                galat: 0,
                tanpa_catatan: 0,
                metadata: Vec::new(),
                paket_ada: false,
                periode: dp,
            };
            if s.periode.status == "draf" {
                let h = quality_service::periksa_tx(&tx, &s.periode, oleh)?;
                (s.ada_data, s.galat, s.tanpa_catatan) = (h.ada_data, h.galat, h.tanpa_catatan);
                s.metadata = metadata.clone();
            } else {
                s.paket_ada = package_service::paket_berlaku(&tx, s.periode.id)?.is_some();
            }
            hasil.push(s);
        }
    }
    tx.commit().map_err(e)?; // aturan standar yang baru dibuat
    Ok(hasil)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::dashboard_service::tests::db;
    use crate::database::dataset_period_service::PindahStatusInput;

    fn pindah(c: &mut Connection, ke: &str) -> Result<DatasetPeriod, String> {
        let s = |t: &str| Some(t.to_string());
        dps::pindah(
            c,
            &PindahStatusInput {
                dataset_id: 1, period_value: "2026".into(), to_status: ke.into(), reason: "uji".into(),
                actor_name: s("A"), actor_position: s("B"), decided_at: s("2026-12-21"), evidence_ref: s("C"),
            },
            "uji",
        )
    }

    #[test]
    fn syarat_sama_dengan_gerbang_status() {
        let (mut c, _) = db();
        c.execute("INSERT INTO dataset (id, name, period_type) VALUES (2, 'Belum Berdata', 'tahunan')", []).unwrap();
        let semua = daftar(&mut c, None, "uji").unwrap();
        assert_eq!(semua.iter().map(|s| s.periode.period_value.as_str()).collect::<Vec<_>>(), vec!["2026", "2025"]);
        let s = &semua[0];
        assert_eq!((s.ada_data, s.galat), (true, 0));
        assert!(s.tanpa_catatan > 0 && s.metadata.iter().any(|k| k.bagian == "dataset"));
        assert!(pindah(&mut c, "diperiksa").is_err());

        let keys: Vec<String> = quality_service::periksa(&mut c, 1, "2026", "uji")
            .unwrap().temuan.into_iter().map(|t| t.key).collect();
        quality_service::simpan_catatan(&mut c, 1, "2026", &keys, "uji", "uji").unwrap();
        metadata_service::lengkapi_uji(&mut c, 1);
        let s = daftar(&mut c, Some(1), "uji").unwrap().remove(0);
        assert_eq!((s.galat, s.tanpa_catatan, s.metadata.len()), (0, 0, 0));
        pindah(&mut c, "diperiksa").unwrap();
        pindah(&mut c, "disetujui").unwrap();

        assert!(!daftar(&mut c, Some(1), "uji").unwrap()[0].paket_ada);
        assert!(pindah(&mut c, "diserahkan").is_err());
        package_service::catat_uji(&mut c, 1, "2026");
        assert!(daftar(&mut c, Some(1), "uji").unwrap()[0].paket_ada);
        pindah(&mut c, "diserahkan").unwrap();
        assert!(daftar(&mut c, Some(2), "uji").unwrap().is_empty());
    }
}
