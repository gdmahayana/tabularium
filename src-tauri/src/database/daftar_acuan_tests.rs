// SPDX-License-Identifier: AGPL-3.0-only
//! Uji mengelola daftar acuan dan rekap menurut hubungan. Data sintetis, kecuali rujukan kode
//! wilayah nasional yang memang data publik. Spesifikasi: `docs/spec/daftar-acuan.md`.
use super::entry_service::{simpan as isi_nilai, IsiInput};
use super::indicator_service::{self, IndicatorInput, IndicatorVariabel};
use super::models::{BuatDatasetInput, BuatVariableInput};
use super::ref_list_edit_service::{self as edit, Baris, BarisInput, Beda};
use super::{
    correction_service::ItemPerbaikan, dashboard_service, dataset_service, indeks_desa, migrations,
    ref_list_service as rls, variable_service,
};
use rusqlite::Connection;
use serde_json::json;

fn db() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    migrations::configure(&c).unwrap();
    migrations::run_migrations(&mut c).unwrap();
    c.execute_batch(
        "INSERT INTO ref_unit (id, code, name, level, parent_id) VALUES
             (1, '9901', 'Contoh', 'kabupaten', NULL),
             (2, '990101', 'Utara', 'kecamatan', 1),
             (3, '990102', 'Selatan', 'kecamatan', 1);
         INSERT INTO ref_unit (id, code, name, level, parent_id, village_type) VALUES
             (4, '9901012001', 'Satu', 'desa', 2, 'desa'),
             (5, '9901012002', 'Dua', 'desa', 2, 'desa'),
             (6, '9901022001', 'Tiga', 'desa', 3, 'desa');",
    )
    .unwrap();
    c
}

fn daftar(c: &mut Connection, nama: &str, isi: &[&str]) -> i64 {
    rls::buat(c, nama, &isi.iter().map(|s| s.to_string()).collect::<Vec<_>>(), "uji").unwrap()
}

fn b(kode: &str, nama: &str) -> Baris {
    Baris { kode: Some(kode.to_string()).filter(|k| !k.is_empty()), nama: nama.into(), hubungan: None }
}

fn id(c: &Connection, list: i64, nama: &str) -> i64 {
    c.query_row("SELECT id FROM ref_unit WHERE list_id = ?1 AND name = ?2 AND level <> 'total'", rusqlite::params![list, nama], |r| r.get(0))
        .unwrap()
}

fn terap(c: &mut Connection, list: i64, baris: &[Baris], beda: &[Beda]) -> Result<usize, String> {
    let kunci: Vec<String> = beda.iter().map(|b| b.kunci.clone()).collect();
    edit::terapkan(c, list, baris, &kunci, "uji", "uji")
}

fn input(list: i64, id: Option<i64>, kode: &str, nama: &str) -> BarisInput {
    BarisInput { list_id: list, id, kode: kode.into(), nama: nama.into(), hubungan_id: None, alasan: "uji".into() }
}

fn dataset(c: &mut Connection, nama: &str, list: i64) -> (i64, i64) {
    let ds = dataset_service::buat_dataset(
        c,
        BuatDatasetInput { name: nama.into(), period_type: "tahunan".into(), list_id: Some(list), ..Default::default() },
        "uji",
    )
    .unwrap()
    .id;
    let v = variable_service::buat_variable(
        c,
        BuatVariableInput {
            dataset_id: ds,
            name: nama.into(),
            code: format!("v{ds}"),
            concept: None,
            definition: None,
            data_type: "integer".into(),
            unit: None,
            is_required: None,
        },
        "uji",
    )
    .unwrap()
    .id;
    (ds, v)
}

fn nilai(c: &mut Connection, (ds, v): (i64, i64), isi: &[(i64, f64)]) {
    let items = isi
        .iter()
        .map(|(u, n)| ItemPerbaikan { variable_id: v, unit_id: *u, value_status: "terisi".into(), value_num: Some(*n), value_text: None })
        .collect();
    isi_nilai(c, &IsiInput { dataset_id: ds, period_value: "2026".into(), items }, "uji").unwrap();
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

fn hasil(c: &Connection, ind: i64, unit: i64) -> Option<f64> {
    indicator_service::hitung(c, ind, "2026").unwrap();
    indicator_service::hasil(c, ind, "2026").unwrap().into_iter().find(|h| h.region_id == unit).and_then(|h| h.value_num)
}

#[test]
fn sekolah_direkap_per_kecamatan() {
    let mut c = db();
    let s = daftar(&mut c, "Sekolah", &["SD A", "SD B", "SD C", "SD D"]);
    let (murid, penduduk) = (dataset(&mut c, "murid", s), dataset(&mut c, "penduduk", 1));
    let sd: Vec<i64> = ["SD A", "SD B", "SD C", "SD D"].iter().map(|n| id(&c, s, n)).collect();
    nilai(&mut c, murid, &[(sd[0], 10.0), (sd[1], 20.0), (sd[2], 0.0), (sd[3], 5.0)]);
    nilai(&mut c, penduduk, &[(4, 100.0), (5, 200.0), (6, 50.0)]);
    let jumlah = indikator(&c, "murid", "n", &[(murid.1, "n")]);
    let rasio = indikator(&c, "rasio", "n / p * 100", &[(murid.1, "n"), (penduduk.1, "p")]);
    assert_eq!(hasil(&c, jumlah, 2), None, "belum dihubungkan");

    edit::atur_tujuan(&mut c, s, Some((1, "kecamatan".into())), "uji").unwrap();
    let berkas = [("SD A", "Utara"), ("SD B", "Kec. Utara"), ("SD C", "990102"), ("SD D", "")]
        .map(|(n, h)| Baris { kode: None, nama: n.into(), hubungan: Some(h.to_string()).filter(|h| !h.is_empty()) });
    let beda = edit::banding(&c, s, &berkas).unwrap();
    assert_eq!(beda.len(), 3);
    terap(&mut c, s, &berkas, &beda).unwrap();
    assert_eq!(hasil(&c, jumlah, 2), Some(30.0));
    assert_eq!(hasil(&c, jumlah, 3), Some(0.0), "nol bukan kosong");
    assert_eq!(hasil(&c, jumlah, rls::total(&c, s).unwrap().unwrap().0), Some(35.0), "yang belum terhubung tetap masuk total");
    assert_eq!(hasil(&c, rasio, 2), Some(10.0));
    assert_eq!(hasil(&c, rasio, 1), Some(10.0));

    dashboard_service::tambah(
        &c,
        &dashboard_service::WidgetInput { kind: "tabel".into(), title: None, indicator_ids: vec![jumlah], size: "lebar".into() },
    )
    .unwrap();
    let w = dashboard_service::data(&c, Some("2026")).unwrap().widgets.pop().unwrap();
    assert_eq!(w.rincian_label.as_deref(), Some("kecamatan"));
    assert_eq!(w.total.unwrap().nilai, [Some(35.0)]);
    let rinci: Vec<_> = w.rincian.iter().map(|r| (r.name.as_str(), r.nilai[0])).collect();
    assert_eq!(rinci, [("Utara", Some(30.0)), ("Selatan", Some(0.0))]);
    assert!(w.temuan.iter().any(|t| t.starts_with("1 baris")), "{:?}", w.temuan);

    // Hubungan dilepas: rekap per kecamatan tidak boleh tertinggal.
    edit::atur_tujuan(&mut c, s, None, "uji").unwrap();
    assert_eq!(hasil(&c, jumlah, 2), None);
    assert_eq!(hasil(&c, jumlah, sd[0]), Some(10.0));
}

#[test]
fn hubungan_yang_tidak_dikenal_menghentikan_pembaruan() {
    let mut c = db();
    let s = daftar(&mut c, "Sekolah", &["SD A"]);
    edit::atur_tujuan(&mut c, s, Some((1, "kecamatan".into())), "uji").unwrap();
    let berkas = [Baris { kode: None, nama: "SD A".into(), hubungan: Some("Utar".into()) }];
    assert!(edit::banding(&c, s, &berkas).unwrap_err().contains("Utar"));
    assert!(edit::atur_tujuan(&mut c, s, Some((s, "item".into())), "uji").is_err());
    let p = daftar(&mut c, "Pasar", &["P"]);
    assert!(edit::atur_tujuan(&mut c, p, Some((s, "item".into())), "uji").unwrap_err().contains("berantai"));
}

#[test]
fn memperbarui_daftar_umum_mempertahankan_id() {
    let mut c = db();
    let l = daftar(&mut c, "OPD", &["Dinas A", "Dinas B", "Dinas C"]);
    let (a, bb) = (id(&c, l, "Dinas A"), id(&c, l, "Dinas B"));
    // Kode baru, tanpa memutus baris yang namanya sama.
    let satu = [b("1", "Dinas A"), b("2", "dinas b"), b("4", "Dinas D")];
    let beda = edit::banding(&c, l, &satu).unwrap();
    let jenis: Vec<_> = beda.iter().map(|x| (x.jenis.as_str(), x.nama.as_str())).collect();
    assert_eq!(jenis, [("ubah", "Dinas A"), ("ubah", "dinas b"), ("baru", "Dinas D"), ("hilang", "Dinas C")]);
    assert_eq!(terap(&mut c, l, &satu, &beda).unwrap(), 4);
    assert_eq!(id(&c, l, "dinas b"), bb);
    assert!(edit::banding(&c, l, &satu).unwrap().is_empty());

    // Dua nama bertukar kode, dan yang nonaktif muncul lagi.
    let dua = [b("1", "Dinas Baru"), b("2", "Dinas A"), b("4", "Dinas D"), b("", "Dinas C")];
    let beda = edit::banding(&c, l, &dua).unwrap();
    assert!(beda.iter().any(|x| x.jenis == "aktif" && x.nama == "Dinas C"));
    terap(&mut c, l, &dua, &beda).unwrap();
    assert_eq!((id(&c, l, "Dinas Baru"), id(&c, l, "Dinas A")), (a, bb), "kode yang sama berarti baris yang sama");
    let sisa: i64 = c.query_row("SELECT count(*) FROM ref_unit WHERE name LIKE char(1) || '%'", [], |r| r.get(0)).unwrap();
    assert_eq!(sisa, 0);
    assert!(edit::banding(&c, l, &[b("", "X"), b("", "x ")]).is_err());
    assert!(terap(&mut c, l, &dua, &beda).is_err(), "perbandingan basi ditolak");
}

#[test]
fn memperbarui_wilayah_menurut_kode() {
    let mut c = db();
    let baru = [
        b("99.01", "Kabupaten Contoh"),
        b("99.01.01", "Utara"),
        b("99.01.02", "Selatan"),
        b("99.01.03", "Timur"),
        b("99.01.01.2001", "Satu"),
        b("99.01.03.2001", "Dua"),
        b("99.01.02.1001", "Empat"),
    ];
    let beda = edit::banding(&c, 1, &baru).unwrap();
    let mut jenis: Vec<_> = beda.iter().map(|x| (x.jenis.as_str(), x.nama.as_str())).collect();
    jenis.sort();
    assert_eq!(jenis, [("baru", "Empat"), ("baru", "Timur"), ("hilang", "Tiga"), ("ubah", "Dua")]);
    // Desa pindah ke kecamatan baru yang tidak dipilih: ditolak, tidak ada yang berubah.
    let tanpa_timur: Vec<Beda> = beda.iter().filter(|x| x.nama == "Dua").cloned().collect();
    assert!(terap(&mut c, 1, &baru, &tanpa_timur).unwrap_err().contains("990103"));
    terap(&mut c, 1, &baru, &beda).unwrap();
    let (dua, induk): (i64, String) = c
        .query_row("SELECT u.id, p.name FROM ref_unit u JOIN ref_unit p ON p.id = u.parent_id WHERE u.name = 'Dua'", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!((dua, induk.as_str()), (5, "Timur"), "id tetap, induk pindah");
    assert!(edit::banding(&c, 1, &[b("9902012001", "Lain")]).is_err());
}

#[test]
fn mengubah_satu_baris() {
    let mut c = db();
    let l = daftar(&mut c, "OPD", &["Dinas A", "Dinas B"]);
    let a = id(&c, l, "Dinas A");
    edit::simpan(&mut c, &input(l, Some(a), "01", "Dinas Satu"), "uji").unwrap();
    assert_eq!(id(&c, l, "Dinas Satu"), a);
    assert!(edit::simpan(&mut c, &input(l, None, "", "dinas  b"), "uji").is_err(), "nama ganda");
    assert!(edit::simpan(&mut c, &input(l, None, "01", "Dinas E"), "uji").is_err(), "kode ganda");
    let mut tanpa = input(l, None, "", "Dinas E");
    tanpa.alasan = " ".into();
    assert!(edit::simpan(&mut c, &tanpa, "uji").is_err());

    assert!(edit::atur_aktif(&mut c, 2, false, "uji", "uji").unwrap_err().contains("2 desa"));
    edit::atur_aktif(&mut c, 6, false, "uji", "uji").unwrap();
    edit::atur_aktif(&mut c, 3, false, "uji", "uji").unwrap();
    assert!(edit::atur_aktif(&mut c, 6, true, "uji", "uji").is_err(), "kecamatannya tidak berlaku");
    assert!(edit::simpan(&mut c, &input(1, None, "9901032001", "Lima"), "uji").is_err());
    edit::simpan(&mut c, &input(1, None, "99.01.01.1003", "Lima"), "uji").unwrap();
    let jenis: String = c.query_row("SELECT village_type FROM ref_unit WHERE name = 'Lima'", [], |r| r.get(0)).unwrap();
    assert_eq!(jenis, "kelurahan");
    assert!(edit::simpan(&mut c, &input(1, Some(2), "990109", "Utara"), "uji").unwrap_err().contains("Perbarui"));

    edit::ganti_nama(&mut c, l, "Perangkat Daerah", "uji").unwrap();
    assert_eq!(rls::total(&c, l).unwrap().unwrap().1, "Semua Perangkat Daerah");
    dataset(&mut c, "dipakai", l);
    assert!(edit::hapus(&mut c, l, "uji").is_err());
    let kosong = daftar(&mut c, "Salah", &["x"]);
    edit::hapus(&mut c, kosong, "uji").unwrap();
    assert!(!rls::daftar(&c).unwrap().iter().any(|d| d.id == kosong));
}

#[test]
fn rujukan_nasional_dan_indeks_desa_atas_permintaan() {
    let mut c = Connection::open_in_memory().unwrap();
    migrations::configure(&c).unwrap();
    migrations::run_migrations(&mut c).unwrap();
    indeks_desa::perbarui(&mut c, "uji").unwrap();
    assert!(dataset_service::daftar_dataset(&c).unwrap().is_empty(), "database baru mulai kosong");
    assert!(indeks_desa::pasang(&mut c, 1, "uji").is_err());

    assert_eq!(edit::pasang_rujukan(&mut c, "3271", "uji").unwrap(), 1, "daftar bawaan yang kosong dipakai dulu");
    assert!(edit::pasang_rujukan(&mut c, "3271", "uji").unwrap_err().contains("sudah ada"));
    let dua = edit::pasang_rujukan(&mut c, "5107", "uji").unwrap();
    let l = rls::daftar(&c).unwrap().into_iter().find(|l| l.id == dua).unwrap();
    assert_eq!((l.kind.as_str(), l.kecamatan, l.jumlah), ("wilayah", 8, 78));
    let kode = edit::kode_kabupaten(&c, dua).unwrap();
    assert!(edit::banding(&c, dua, &super::region_reference::baris(&kode, &[4, 6, 10])).unwrap().is_empty());
    let prov = edit::pasang_rujukan(&mut c, "51", "uji").unwrap();
    assert_eq!(rls::daftar(&c).unwrap().into_iter().find(|l| l.id == prov).unwrap().jumlah, 9);

    let ds = indeks_desa::pasang(&mut c, 1, "uji").unwrap();
    assert!(indeks_desa::terpasang(&c).unwrap());
    let area: String = c.query_row("SELECT coverage_area FROM statistical_activity", [], |r| r.get(0)).unwrap();
    assert_eq!(area, "Kota Bogor, seluruh desa");
    assert_eq!(rls::acuan(&c, ds).unwrap().0, 1);
}

#[test]
fn berkas_daftar_dibaca_dari_judul_kolom() {
    let mut c = db();
    let l = daftar(&mut c, "OPD", &["Dinas A"]);
    let baris = edit::baris_dari_tabel(&c, l, &[json!({"no": 1, "nama_opd": "Dinas A", "kode": 101})]).unwrap();
    assert_eq!(baris, [b("101", "Dinas A")]);
    assert_eq!(edit::baris_dari_tabel(&c, l, &[json!({"daftar_dinas": "Dinas A"})]).unwrap(), [b("", "Dinas A")]);
    assert!(edit::baris_dari_tabel(&c, l, &[json!({"no": 1, "keterangan": "x"})]).is_err());
}
