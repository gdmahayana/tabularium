// SPDX-License-Identifier: AGPL-3.0-only
//! Uji menyeluruh dataset selain wilayah: rekap per OPD, satu nilai keseluruhan, dan gabungannya
//! dengan data wilayah. Spesifikasi: `docs/spec/dataset-umum.md`. Data sintetis saja.
use super::correction_service::ItemPerbaikan;
use super::entry_service::{simpan, IsiInput};
use super::import_service::{self, KomitHasil, KomitImporInput};
use super::indicator_service::{self, IndicatorInput, IndicatorVariabel};
use super::models::{BuatDatasetInput, BuatVariableInput};
use super::{
    dashboard_service, dataset_period_service, dataset_service, metadata_service, migrations,
    package_service, quality_service, ref_list_service,
    validation_service, variable_service,
};
use rusqlite::Connection;
use serde_json::{json, Value};

fn db() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    migrations::configure(&c).unwrap();
    migrations::run_migrations(&mut c).unwrap();
    c.execute_batch(
        "INSERT INTO ref_unit (id, code, name, level, parent_id) VALUES
             (1, '99.01', 'Contoh', 'kabupaten', NULL),
             (2, '99.01.01', 'Satu', 'kecamatan', 1),
             (3, '99.01.01.2001', 'Desa Satu', 'desa', 2),
             (4, '99.01.01.2002', 'Desa Dua', 'desa', 2);",
    )
    .unwrap();
    c
}

fn dataset(c: &mut Connection, nama: &str, list: Option<i64>) -> i64 {
    dataset_service::buat_dataset(
        c,
        BuatDatasetInput { name: nama.into(), period_type: "tahunan".into(), list_id: list, ..Default::default() },
        "uji",
    )
    .unwrap()
    .id
}

fn variabel(c: &mut Connection, ds: i64, kode: &str, tipe: &str) -> i64 {
    variable_service::buat_variable(
        c,
        BuatVariableInput {
            dataset_id: ds,
            name: kode.into(),
            code: kode.into(),
            concept: None,
            definition: None,
            data_type: tipe.into(),
            unit: None,
            is_required: None,
        },
        "uji",
    )
    .unwrap()
    .id
}

fn indikator(c: &Connection, kode: &str, rumus: &str, vars: &[(i64, &str)]) -> i64 {
    indicator_service::buat(
        c,
        &IndicatorInput {
            code: kode.into(),
            name: kode.into(),
            definition: None,
            interpretation: None,
            unit: None,
            formula: rumus.into(),
            aggregation_rule: None,
            unit_counts: vec![], variables: vars.iter().map(|(v, a)| IndicatorVariabel::jumlah(*v, a)).collect(),
        },
    )
    .unwrap()
}

fn opd(c: &mut Connection) -> i64 {
    ref_list_service::buat(c, "OPD", &["Dinas A".into(), "Dinas B".into(), "Dinas C".into()], "uji").unwrap()
}

/// Jalur impor yang sama dengan antarmuka: sesi, staging, pencocokan, validasi, komit.
fn impor(c: &mut Connection, ds: i64, rows: Vec<Value>, vars: &[(&str, i64, &str)], kolom: &str) -> Result<KomitHasil, String> {
    let nama: Vec<String> = rows.iter().map(|r| import_service::nama_baris(r, kolom)).collect();
    let cocok: Vec<Value> = ref_list_service::cocokkan(c, ds, &nama)?
        .into_iter()
        .map(|m| serde_json::to_value(m).unwrap())
        .collect();
    let sesi = import_service::buat_sesi_impor(c, ds, "uji.xlsx", None, "2026", "uji")?;
    import_service::simpan_staging_rows(c, sesi, &rows)?;
    import_service::simpan_unit_match(c, sesi, &cocok)?;
    let peta: Vec<_> = vars.iter().map(|(k, v, t)| (k.to_string(), *v, t.to_string())).collect();
    let h = validation_service::jalankan_validasi(c, sesi, ds, &peta, kolom, "2026")?;
    if h.result == "gagal" {
        return Err(h.issues.into_iter().map(|i| i.message).collect::<Vec<_>>().join(" | "));
    }
    import_service::komit_impor(
        c,
        KomitImporInput {
            session_id: sesi,
            dataset_id: ds,
            period_value: "2026".into(),
            rows,
            col_variable_map: vars.iter().map(|(k, v, _)| (k.to_string(), *v, 0)).collect(),
            col_unit_wilayah: kolom.into(),
        },
        "uji",
    )
}

fn isi(var: i64, unit: i64, n: f64) -> ItemPerbaikan {
    ItemPerbaikan { variable_id: var, unit_id: unit, value_status: "terisi".into(), value_num: Some(n), value_text: None }
}

fn isi_langsung(c: &mut Connection, ds: i64, items: Vec<ItemPerbaikan>) -> Result<usize, String> {
    simpan(c, &IsiInput { dataset_id: ds, period_value: "2026".into(), items }, "uji")
}

fn nilai(c: &Connection, ind: i64) -> Vec<(String, Option<f64>)> {
    indicator_service::hitung(c, ind, "2026").unwrap();
    indicator_service::hasil(c, ind, "2026")
        .unwrap()
        .into_iter()
        .map(|h| (h.region_name, h.value_num))
        .collect()
}

#[test]
fn rekap_opd_dari_impor_sampai_dasbor() {
    let mut c = db();
    let list = opd(&mut c);
    let ds = dataset(&mut c, "Rekap pegawai", Some(list));
    let (pns, gol) = (variabel(&mut c, ds, "pns", "integer"), variabel(&mut c, ds, "golongan", "text"));
    let vars = [("pns", pns, "integer"), ("golongan", gol, "text")];

    let salah = impor(&mut c, ds, vec![json!({"opd": "Dinas Z", "pns": 1})], &vars, "opd").err().unwrap();
    assert!(salah.contains("Dinas Z"), "{salah}");

    let rows = vec![
        json!({"opd": " dinas a ", "pns": 12, "golongan": 3}),
        json!({"opd": "Dinas B", "pns": 0, "golongan": "III"}),
        json!({"opd": "Dinas C", "pns": null, "golongan": ""}),
    ];
    assert_eq!(impor(&mut c, ds, rows, &vars, "opd").unwrap().inserted, 4, "sel kosong bukan nol");
    let teks: String = c
        .query_row("SELECT value_text FROM observation WHERE variable_id = ?1 ORDER BY id LIMIT 1", [gol], |r| r.get(0))
        .unwrap();
    assert_eq!(teks, "3", "angka di kolom teks tetap teks");

    let ind = indikator(&c, "jumlah_pns", "n", &[(pns, "n")]);
    assert_eq!(
        nilai(&c, ind),
        [
            ("Semua OPD".to_string(), Some(12.0)),
            ("Dinas A".to_string(), Some(12.0)),
            ("Dinas B".to_string(), Some(0.0)),
            ("Dinas C".to_string(), None),
        ]
    );

    dashboard_service::tambah(
        &c,
        &dashboard_service::WidgetInput { kind: "tabel".into(), title: None, indicator_ids: vec![ind], size: "lebar".into() },
    )
    .unwrap();
    let b = dashboard_service::data(&c, Some("2026")).unwrap();
    let w = b.widgets.iter().find(|w| w.widget.indicator_ids == [ind]).unwrap();
    assert_eq!(w.rincian_label.as_deref(), Some("OPD"));
    assert_eq!(w.total.as_ref().unwrap().name, "Semua OPD");
    assert_eq!(w.rincian.len(), 3);

    let h = quality_service::periksa(&mut c, ds, "2026", "uji").unwrap();
    assert!(!h.temuan.iter().any(|t| t.message.contains("Desa")), "wilayah tidak ikut diperiksa");
}

#[test]
fn satu_nilai_keseluruhan() {
    let mut c = db();
    let ds = dataset(&mut c, "Anggaran", Some(ref_list_service::TUNGGAL));
    let v = variabel(&mut c, ds, "pagu", "decimal");
    let vars = [("pagu", v, "decimal")];
    let dua = vec![json!({"pagu": 1}), json!({"pagu": 2})];
    assert!(impor(&mut c, ds, dua, &vars, "").is_err(), "dua baris untuk satu periode ditolak");
    assert_eq!(impor(&mut c, ds, vec![json!({"pagu": 2.5})], &vars, "").unwrap().inserted, 1);
    let ind = indikator(&c, "pagu", "p", &[(v, "p")]);
    assert_eq!(nilai(&c, ind), [("Keseluruhan".to_string(), Some(2.5))]);
}

#[test]
fn isi_langsung_hanya_menambah_nilai_baru() {
    let mut c = db();
    let list = opd(&mut c);
    let ds = dataset(&mut c, "Rekap", Some(list));
    let v = variabel(&mut c, ds, "pns", "integer");
    let baris = ref_list_service::baris_dataset(&c, ds).unwrap();
    assert_eq!(isi_langsung(&mut c, ds, vec![isi(v, baris[0].id, 5.0)]).unwrap(), 1);
    let audit: i64 = c
        .query_row("SELECT count(*) FROM audit_log WHERE entity_type='observation' AND new_value='5'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(audit, 1);

    // Satu item gagal: tidak ada yang tersimpan.
    let e = isi_langsung(&mut c, ds, vec![isi(v, baris[1].id, 6.0), isi(v, baris[0].id, 9.0)]).unwrap_err();
    assert!(e.contains("sudah punya nilai"), "{e}");
    let n: i64 = c.query_row("SELECT count(*) FROM observation", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);

    assert!(isi_langsung(&mut c, ds, vec![isi(v, 3, 1.0)]).is_err(), "desa bukan baris daftar OPD");
    assert!(isi_langsung(&mut c, ds, vec![isi(999, baris[1].id, 1.0)]).is_err());
}

#[test]
fn rasio_lintas_daftar_hanya_di_total() {
    let mut c = db();
    let list = opd(&mut c);
    let (peg, pen) = (dataset(&mut c, "Pegawai", Some(list)), dataset(&mut c, "Penduduk", None));
    let (n, p) = (variabel(&mut c, peg, "pns", "integer"), variabel(&mut c, pen, "jiwa", "integer"));
    let baris = ref_list_service::baris_dataset(&c, peg).unwrap();
    let pegawai = baris.iter().map(|b| isi(n, b.id, 10.0)).collect();
    isi_langsung(&mut c, peg, pegawai).unwrap();
    isi_langsung(&mut c, pen, vec![isi(p, 3, 100.0), isi(p, 4, 200.0)]).unwrap();
    let ind = indikator(&c, "rasio", "n / p * 100", &[(n, "n"), (p, "p")]);
    let ada: Vec<_> = nilai(&c, ind).into_iter().filter(|(_, v)| v.is_some()).collect();
    assert_eq!(ada, [("Semua OPD".to_string(), Some(10.0)), ("Contoh".to_string(), Some(10.0))]);
}

#[test]
fn paket_serah_data_memakai_nama_baris_daftarnya() {
    let mut c = db();
    let list = opd(&mut c);
    let ds = dataset(&mut c, "Rekap pegawai", Some(list));
    let v = variabel(&mut c, ds, "pns", "integer");
    let baris = ref_list_service::baris_dataset(&c, ds).unwrap();
    isi_langsung(&mut c, ds, baris.iter().map(|b| isi(v, b.id, 4.0)).collect()).unwrap();
    metadata_service::lengkapi_uji(&mut c, ds);
    let temuan = quality_service::periksa(&mut c, ds, "2026", "uji").unwrap().temuan;
    let kunci: Vec<String> = temuan.into_iter().map(|t| t.key).collect();
    if !kunci.is_empty() {
        quality_service::simpan_catatan(&mut c, ds, "2026", &kunci, "Sudah dicek", "uji").unwrap();
    }
    for ke in ["diperiksa", "disetujui"] {
        dataset_period_service::pindah(
            &mut c,
            &dataset_period_service::PindahStatusInput {
                dataset_id: ds,
                period_value: "2026".into(),
                to_status: ke.into(),
                reason: "uji".into(),
                actor_name: Some("Peninjau".into()),
                actor_position: Some("Sekretaris".into()),
                decided_at: Some("2026-12-21".into()),
                evidence_ref: Some("ND/1".into()),
            },
            "uji",
        )
        .unwrap();
    }
    let tmp = tempfile::tempdir().unwrap();
    let h = package_service::buat(&mut c, ds, "2026", tmp.path(), "uji", |p, _| {
        std::fs::write(p, "x").map_err(|e| e.to_string())
    })
    .unwrap();
    let csv = h
        .berkas
        .iter()
        .filter(|b| b.nama.ends_with(".csv"))
        .map(|b| std::fs::read_to_string(std::path::Path::new(&h.folder).join(&b.nama)).unwrap())
        .find(|t| t.contains("Dinas A"))
        .expect("data berisi nama OPD");
    assert!(csv.contains("Dinas A") && !csv.contains("kecamatan"), "{csv}");
}
