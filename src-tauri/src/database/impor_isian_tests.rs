// SPDX-License-Identifier: AGPL-3.0-only
//! Uji impor isian formulir. Data sintetis. Spesifikasi: `docs/spec/impor-isian.md`.
use super::form_import_service::{periksa, susun, templat, terapkan, Berkas, Item, LembarBaca, LEMBAR};
use super::history_service::{self, SaringanRiwayat};
use super::{
    dashboard_service, dataset_service, indicator_service, mapping_service, metadata_service, migrations,
    quality_service, recap_service, record_column_service, ref_list_service, variable_service,
};
use rusqlite::{params, Connection};
use serde_json::{json, Value};

fn db() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    migrations::configure(&c).unwrap();
    migrations::run_migrations(&mut c).unwrap();
    c.execute_batch(
        "INSERT INTO ref_unit (id, code, name, level, parent_id) VALUES
             (1, '9901', 'Contoh', 'kabupaten', NULL), (2, '990101', 'Utara', 'kecamatan', 1);
         INSERT INTO ref_unit (id, code, name, level, parent_id, village_type) VALUES
             (4, '9901012001', 'Satu', 'desa', 2, 'desa'), (5, '9901012002', 'Dua', 'desa', 2, 'desa'),
             (6, '9901011001', 'Tiga', 'desa', 2, 'kelurahan');",
    )
    .unwrap();
    c
}

/// Lembar seperti hasil sidecar: judul kolom huruf kecil bergaris bawah.
fn lembar(nama: &str, kolom: &[&str], baris: &[&[Value]]) -> LembarBaca {
    let kolom: Vec<String> = kolom.iter().map(|k| k.to_lowercase().replace(' ', "_").replace('/', "")).collect();
    LembarBaca {
        nama: nama.into(),
        baris: baris.iter().map(|b| kolom.iter().cloned().zip(b.iter().cloned()).collect::<serde_json::Map<_, _>>().into()).collect(),
        nomor: (0..baris.len() as i64).map(|i| i + 2).collect(),
        kolom,
    }
}

fn j(t: &str) -> Value {
    if t.is_empty() { Value::Null } else { json!(t) }
}

/// Satu berkas lengkap: kegiatan, dataset, variabel, indikator, aturan, widget, dan pemetaan.
fn lengkap() -> Berkas {
    let v = |a: &str, b: &str, c: &str, d: &str| vec![j(a), j(b), j(c), j(d)];
    let ind: Vec<Vec<Value>> = [
        // Dimulai dengan "Jumlah": tidak boleh dianggap baris total.
        ["Jumlah usaha maju", "usaha_maju", "unit", "cocok", "cocok", "status", "Hitung baris dengan teks", "Maju"],
        ["Persentase usaha maju", "usaha_persen", "persen", "ratio(cocok, semua) * 100", "cocok", "status", "", "Maju"],
        ["", "", "", "", "semua", "Status Usaha", "Hitung baris yang berisi", ""],
        ["Rasio skor per desa", "usaha_per_desa", "skor", "ratio(skor, desa)", "skor", "skor", "", ""],
        ["", "usaha_per_desa", "", "", "desa", "Desa saja", "Jumlah baris daftar acuan", ""],
    ]
    .iter()
    .map(|b| b.iter().map(|t| j(t)).collect())
    .collect();
    let mut indikator = lembar(
        "Indikator",
        &["Nama", "Kode", "Satuan", "Formula", "Alias", "Variabel", "Cara Hitung", "Teks yang Dihitung"],
        &ind.iter().map(Vec::as_slice).collect::<Vec<_>>(),
    );
    indikator.kolom.push("dataset".into());
    indikator.baris[4]["dataset"] = json!("Wilayah");
    susun(vec![
        lembar("Widget", &["Bentuk", "Indikator"], &[&[j("Tabel"), j("usaha_maju; Persentase usaha maju")], &[j("Kartu"), j("usaha_maju")]]),
        lembar("Aturan", &["Jenis Aturan", "Cakupan", "Data", "Batas Atas"], &[
            &v("Cakupan data", "Semua desa (tanpa kelurahan)", "", ""),
            &[j("Rentang nilai"), Value::Null, j("skor"), json!(100)],
        ]),
        indikator,
        lembar("Variabel", &["Nama", "Kode", "Tipe Data", "Satuan"], &[
            &v("Skor", "skor", "Bilangan bulat", "skor"),
            &v("Status Usaha", "status", "Kategori", ""),
        ]),
        lembar("Dataset", &["Nama", "Satu Baris Mewakili", "Klaster", "Kegiatan Statistik"], &[&v("Usaha Desa", "Desa", "Ekonomi", "Pendataan usaha")]),
        lembar("Kegiatan", &["Judul Kegiatan", "Cara Pengumpulan Data"], &[&[j("Pendataan usaha"), j("Survei")]]),
        lembar("Pemetaan Portal", &["Bidang", "Judul Kolom", "Sumber"], &[&[j("Ekonomi"), j("Usaha maju"), j("usaha_maju")]]),
        lembar("Data 2026", &["Desa", "Nilai"], &[&[j("Satu"), json!(1)]]),
    ])
    .unwrap()
}

fn status(items: &[Item]) -> Vec<(&str, &str, &str)> {
    items.iter().map(|i| (i.lembar.as_str(), i.nama.as_str(), i.status.as_str())).collect()
}

fn galat(items: &[Item]) -> Vec<String> {
    items.iter().filter(|i| i.status == "galat").map(|i| i.pesan.clone().unwrap_or_default()).collect()
}

fn hitung_tabel(c: &Connection) -> Vec<i64> {
    ["dataset", "variable", "indicator", "audit_log", "batch", "statistical_activity", "validation_rule", "dashboard_widget", "portal_mapping", "ref_list"]
        .iter()
        .map(|t| c.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0)).unwrap())
        .collect()
}

#[test]
fn pratinjau_tidak_menyimpan_apa_pun() {
    let mut c = db();
    let sebelum = hitung_tabel(&c);
    let h = periksa(&mut c, &lengkap(), None, "uji").unwrap();
    assert!(h.items.iter().all(|i| i.status == "baru"), "{:?}", h.items);
    assert_eq!(h.items.len(), 12);
    assert_eq!(h.catatan, ["Lembar yang tidak dibaca: Data 2026."]);
    assert_eq!(hitung_tabel(&c), sebelum);
}

#[test]
fn satu_berkas_mengisi_semua_formulir() {
    let mut c = db();
    let (_, baru) = terapkan(&mut c, &lengkap(), None, "usaha.xlsx", "uji").unwrap();
    assert_eq!(baru.len(), 3);
    let d = &dataset_service::daftar_dataset(&c).unwrap()[0];
    assert_eq!((d.name.as_str(), d.row_level.as_str(), d.period_type.as_str()), ("Usaha Desa", "desa", "tahunan"));
    let m = metadata_service::ambil_dataset(&c, d.id).unwrap();
    assert_eq!(m.cluster.as_deref(), Some("ekonomi"));
    let k = &metadata_service::daftar_kegiatan(&c).unwrap()[0];
    assert_eq!((k.id, k.collection_way.as_deref()), (m.activity_id, Some("survei")));

    let v = variable_service::daftar_variable(&c, d.id).unwrap();
    assert_eq!(v.iter().map(|v| v.data_type.as_str()).collect::<Vec<_>>(), ["integer", "category"]);
    for (unit, skor, st) in [(4, 80.0, "Maju"), (5, 60.0, "Pemula")] {
        c.execute("INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_num) VALUES (?1, ?2, ?3, '2026', ?4)", params![d.id, v[0].id, unit, skor]).unwrap();
        c.execute("INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_text) VALUES (?1, ?2, ?3, '2026', ?4)", params![d.id, v[1].id, unit, st]).unwrap();
    }
    let nilai = |id: i64| {
        indicator_service::hitung(&c, id, "2026").unwrap();
        indicator_service::hasil(&c, id, "2026").unwrap().into_iter().find(|h| h.region_id == 1).unwrap().value_num
    };
    assert_eq!(baru.iter().map(|i| nilai(*i)).collect::<Vec<_>>(), [Some(1.0), Some(50.0), Some(70.0)]);

    let w = dashboard_service::daftar(&c).unwrap();
    assert_eq!(w.iter().map(|w| (w.kind.as_str(), w.size.as_str(), w.indicator_ids.len())).collect::<Vec<_>>(), [("tabel", "lebar", 2), ("kartu", "kecil", 1)]);
    assert_eq!(mapping_service::daftar_profil(&c, "karangasem-sdi-sektoral").unwrap()[0].source_ref, "usaha_maju");
}

/// Cakupan dipasang sebelum ada data. Pemeriksaan pertama tidak boleh menambah aturan cakupan
/// kedua yang masih menghitung kelurahan.
#[test]
fn cakupan_dari_berkas_tidak_menjadi_ganda() {
    let mut c = db();
    terapkan(&mut c, &lengkap(), None, "a.xlsx", "uji").unwrap();
    let d = dataset_service::daftar_dataset(&c).unwrap()[0].id;
    let v = variable_service::daftar_variable(&c, d).unwrap()[0].id;
    c.execute("INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_num) VALUES (?1, ?2, 4, '2026', 1)", params![d, v]).unwrap();
    let tx = c.transaction().unwrap();
    quality_service::pastikan_aturan_standar(&tx, d, "uji").unwrap();
    tx.commit().unwrap();
    let a = quality_service::daftar_aturan(&c, d).unwrap();
    let cakupan: Vec<_> = a.iter().filter(|a| a.kind == "coverage").map(|a| a.params["units"].clone()).collect();
    assert_eq!(cakupan, ["desa"]);
    let rentang: Vec<_> = a.iter().filter(|a| a.kind == "validity").map(|a| a.params["max"].as_f64()).collect();
    assert_eq!(rentang, [Some(100.0)]);
}

fn cakupan(isi: &str) -> Berkas {
    susun(vec![lembar("Aturan", &["Dataset", "Jenis Aturan", "Cakupan"], &[&[j("Usaha Desa"), j("Cakupan data"), j(isi)]])]).unwrap()
}

#[test]
fn aturan_bawaan_disesuaikan_tetapi_ubahan_operator_tidak() {
    let mut c = db();
    terapkan(&mut c, &lengkap(), None, "a.xlsx", "uji").unwrap();
    let item = |c: &mut Connection, isi: &str| terapkan(c, &cakupan(isi), None, "b.xlsx", "uji").unwrap().0.items[0].status.clone();
    assert_eq!(item(&mut c, "Semua desa (tanpa kelurahan)"), "ada");
    assert_eq!(item(&mut c, "Semua desa dan kelurahan"), "dilengkapi");
    // Versi aturan sudah 2, jadi dianggap pilihan operator.
    assert_eq!(item(&mut c, "Semua kecamatan"), "ada");
    let d = dataset_service::daftar_dataset(&c).unwrap()[0].id;
    let a = quality_service::daftar_aturan(&c, d).unwrap();
    assert_eq!(a.iter().find(|a| a.kind == "coverage").unwrap().params["units"], "desa_kelurahan");
}

#[test]
fn impor_ulang_tidak_mengubah_apa_pun() {
    let mut c = db();
    terapkan(&mut c, &lengkap(), None, "a.xlsx", "uji").unwrap();
    let sebelum = hitung_tabel(&c);
    let (h, baru) = terapkan(&mut c, &lengkap(), None, "a.xlsx", "uji").unwrap();
    assert!(h.items.iter().all(|i| i.status == "ada" && i.pesan.is_none()), "{:?}", h.items);
    assert!(baru.is_empty());
    assert_eq!(hitung_tabel(&c), sebelum);
}

#[test]
fn isian_kosong_dilengkapi_dan_yang_berisi_tidak_ditimpa() {
    let mut c = db();
    terapkan(&mut c, &lengkap(), None, "a.xlsx", "uji").unwrap();
    let b = susun(vec![
        lembar("Variabel", &["Dataset", "Nama", "Kode", "Tipe Data", "Satuan", "Definisi"], &[&[j("usaha desa"), j("Skor"), j("SKOR"), j("Bilangan desimal"), j("poin"), j("Skor total.")]]),
        lembar("Indikator", &["Nama", "Kode", "Formula", "Alias", "Dataset", "Variabel", "Teks yang Dihitung", "Konsep"], &[&[j("Jumlah usaha maju"), j("usaha_maju"), j("cocok * 2"), j("cocok"), j("Usaha Desa"), j("status"), j("Maju"), j("Usaha")]]),
    ])
    .unwrap();
    let (h, _) = terapkan(&mut c, &b, None, "b.xlsx", "uji").unwrap();
    assert_eq!(h.items[0].status, "dilengkapi");
    assert_eq!(h.items[0].pesan.as_deref(), Some("Diisi: Definisi. Berbeda dari berkas dan tidak diubah: Tipe Data, Satuan."));
    assert_eq!(h.items[1].pesan.as_deref(), Some("Diisi: Konsep. Berbeda dari berkas dan tidak diubah: Formula."));
    let d = dataset_service::daftar_dataset(&c).unwrap()[0].id;
    let v = &variable_service::daftar_variable(&c, d).unwrap()[0];
    assert_eq!((v.data_type.as_str(), v.unit.as_deref(), v.definition.as_deref()), ("integer", Some("skor"), Some("Skor total.")));
    let i = indicator_service::daftar(&c).unwrap().into_iter().find(|i| i.code == "usaha_maju").unwrap();
    assert_eq!((i.formula.as_str(), i.method_version), ("cocok", 1));
}

#[test]
fn satu_galat_membatalkan_semuanya_dan_sisanya_tetap_diperiksa() {
    let mut c = db();
    let b = susun(vec![
        lembar("Dataset", &["Nama", "Satu Baris Mewakili"], &[&[j("A"), j("Desa")], &[j("B"), j("Sekolah")], &[j("a"), j("Desa")]]),
        lembar("Variabel", &["Dataset", "Nama", "Tipe Data"], &[&[j("A"), j("Jumlah KK (miskin)"), j("Bilangan bulat")], &[j("B"), j("X"), j("Teks")], &[j("A"), j("Y"), j("angka")], &[Value::Null, j("Z"), j("Teks")]]),
        lembar("Indikator", &["Nama", "Formula", "Dataset", "Variabel"], &[&[j("I"), j("lain"), j("A"), j("jumlah_kk_miskin")]]),
    ])
    .unwrap();
    let sebelum = hitung_tabel(&c);
    let h = periksa(&mut c, &b, None, "uji").unwrap();
    assert_eq!(
        status(&h.items),
        [("Dataset", "A", "baru"), ("Dataset", "B", "galat"), ("Dataset", "a", "galat"), ("Variabel", "Jumlah KK (miskin)", "baru"),
         ("Variabel", "X", "galat"), ("Variabel", "Y", "galat"), ("Variabel", "Z", "galat"), ("Indikator", "I", "galat")]
    );
    let g = galat(&h.items);
    assert!(g[0].contains("Sekolah") && g[1].contains("lebih dari sekali") && g[2].contains("\"B\" belum ada"), "{g:?}");
    assert!(g[3].contains("angka") && g[4].contains("Dataset wajib") && g[5].contains("'lain'"), "{g:?}");
    let e = terapkan(&mut c, &b, None, "a.xlsx", "uji").unwrap_err();
    assert!(e.starts_with("Belum ada yang disimpan. Dataset baris 3:"), "{e}");
    assert_eq!(hitung_tabel(&c), sebelum);
}

#[test]
fn daftar_acuan_dan_daftar_rincian() {
    let mut c = db();
    let b = susun(vec![
        lembar("Daftar Acuan", &["Daftar", "Nama Baris"], &[&[j("OPD"), j("Dinas A")], &[Value::Null, j("Dinas B")], &[j("Pasar"), j("Pasar 1")], &[j("opd"), j("Dinas C")]]),
        lembar("Dataset", &["Nama", "Satu Baris Mewakili", "Bentuk Data", "Satu Baris Adalah Satu"], &[&[j("Aset"), j("OPD"), j("Daftar rincian"), j("barang")]]),
        lembar("Kolom", &["Nama", "Tipe Data", "Daftar Acuan", "Pengenal"], &[&[j("Register"), j("Teks"), Value::Null, json!(true)], &[j("Lokasi"), j("Pilihan dari daftar"), j("Desa"), Value::Null], &[j("Harga"), j("Bilangan desimal"), Value::Null, Value::Null]]),
        lembar("Rekap", &["Nama Rekap", "Kolom Dijumlahkan"], &[&[j("Total harga"), j("Harga")]]),
    ])
    .unwrap();
    let (h, _) = terapkan(&mut c, &b, None, "aset.xlsx", "uji").unwrap();
    assert!(h.items.iter().all(|i| i.status == "baru"), "{:?}", h.items);
    let opd = ref_list_service::daftar(&c).unwrap().into_iter().find(|d| d.name == "OPD").unwrap();
    assert_eq!(opd.jumlah, 3);
    let d = &dataset_service::daftar_dataset(&c).unwrap()[0];
    assert_eq!((d.row_kind.as_str(), d.list_id), ("bebas", opd.id));
    assert_eq!(record_column_service::daftar(&c, d.id).unwrap().iter().filter(|k| k.role.as_deref() == Some("key")).count(), 1);
    assert_eq!(recap_service::daftar(&c, d.id).unwrap().iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["Jumlah barang", "Total harga"]);
}

#[test]
fn dataset_yang_sedang_dibuka_menjadi_bawaan() {
    let mut c = db();
    terapkan(&mut c, &lengkap(), None, "a.xlsx", "uji").unwrap();
    let d = dataset_service::daftar_dataset(&c).unwrap()[0].id;
    // Tanpa nama lembar yang dikenal, seperti CSV: dikenali dari kolomnya.
    let b = susun(vec![lembar("variabel tambahan", &["Nama", "Tipe Data"], &[&[j("Omzet (Rp)"), j("Bilangan desimal")]])]).unwrap();
    terapkan(&mut c, &b, Some(d), "v.csv", "uji").unwrap();
    assert_eq!(variable_service::daftar_variable(&c, d).unwrap()[2].code, "omzet_rp");
}

#[test]
fn berkas_tanpa_isian_dan_kolom_kurang_dijelaskan() {
    let e = susun(vec![lembar("Data", &["Desa", "Nilai"], &[&[j("Satu"), json!(1)]])]).unwrap_err();
    assert!(e.contains("Tidak ada isian"), "{e}");
    let e = susun(vec![lembar("Variabel", &["Nama", "Tipe Data"], &[])]).unwrap_err();
    assert!(e.contains("lembar Variabel belum diisi"), "{e}");
    let e = susun(vec![lembar("Variabel", &["Nama"], &[&[j("X")]])]).unwrap_err();
    assert_eq!(e, "Lembar Variabel belum punya isi di kolom Tipe Data.");
    let b = susun(vec![lembar("Variabel", &["Nama", "Tipe Data", "Warna"], &[&[j("X"), j("Teks"), j("merah")]])]).unwrap();
    assert_eq!(b.catatan, ["Kolom warna di lembar Variabel tidak dikenal, jadi tidak dibaca."]);
}

#[test]
fn aturan_silang_dan_angka_bergaya_indonesia() {
    let mut c = db();
    terapkan(&mut c, &lengkap(), None, "a.xlsx", "uji").unwrap();
    let b = susun(vec![lembar(
        "Aturan",
        &["Dataset", "Jenis Aturan", "Data", "Pembanding", "Selisih Diterima", "Bila Tidak Terpenuhi"],
        &[
            &[j("Usaha Desa"), j("Dua data harus sama"), j("skor"), j("usaha_maju"), j("1.000,5"), j("Peringatan")],
            &[j("Usaha Desa"), j("Total sama dengan jumlah rincian"), j("skor"), j("skor"), Value::Null, Value::Null],
        ],
    )])
    .unwrap();
    let h = periksa(&mut c, &b, None, "uji").unwrap();
    assert_eq!(h.items[0].status, "baru", "{:?}", h.items);
    assert!(galat(&h.items)[0].contains("rincian yang berbeda"));
}

#[test]
fn riwayat_mencatat_satu_peristiwa() {
    let mut c = db();
    terapkan(&mut c, &lengkap(), None, "usaha.xlsx", "uji").unwrap();
    let h = history_service::daftar(&c, &SaringanRiwayat::default(), None, 50).unwrap().peristiwa;
    assert_eq!(h.len(), 1, "{h:?}");
    assert_eq!((h[0].judul.as_str(), h[0].objek.as_deref()), ("Isian diimpor dari berkas", Some("Usaha Desa")));
    assert_eq!(h[0].jumlah.as_deref(), Some("1 kegiatan, 1 dataset, 2 variabel, 2 aturan baru"));
    assert!(!history_service::rincian(&c, h[0].id_awal, h[0].id, &h[0].kunci).unwrap().baris.is_empty());
}

#[test]
fn templat_memuat_lembar_yang_diminta() {
    let nama = |t: &Value| t.as_array().unwrap().iter().map(|l| l["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(nama(&templat(&["Indikator".into()])), ["Indikator", "Petunjuk"]);
    assert_eq!(nama(&templat(&[])).len(), LEMBAR.len() + 1);
}
