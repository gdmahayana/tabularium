// SPDX-License-Identifier: AGPL-3.0-only
//! Uji indikator dengan variabel dari beberapa dataset dan jumlah baris daftar acuan. Data
//! sintetis. Spesifikasi: `docs/spec/indikator-lintas-dataset.md`.
use super::entry_service::{simpan as isi_nilai, IsiInput};
use super::indicator_service::{self as ind, HitungAcuan, IndicatorInput, IndicatorVariabel};
use super::history_service::{self as riwayat, SaringanRiwayat};
use super::models::{BuatDatasetInput, BuatVariableInput};
use super::{
    correction_service::ItemPerbaikan, dataset_service, migrations, ref_list_edit_service as edit,
    ref_list_service as rls, variable_service,
};
use rusqlite::Connection;

const KAB: i64 = 1;
const UTARA: i64 = 2;
const SELATAN: i64 = 3;

/// Utara: dua desa dan satu kelurahan. Selatan: dua desa.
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
             (6, '9901011001', 'Tiga', 'desa', 2, 'kelurahan'),
             (7, '9901022001', 'Empat', 'desa', 3, 'desa'),
             (8, '9901022002', 'Lima', 'desa', 3, 'desa');",
    )
    .unwrap();
    c
}

fn dataset(c: &mut Connection, nama: &str, list: i64, level: Option<&str>) -> (i64, i64) {
    let ds = dataset_service::buat_dataset(
        c,
        BuatDatasetInput {
            name: nama.into(),
            period_type: "tahunan".into(),
            list_id: Some(list),
            row_level: level.map(String::from),
            ..Default::default()
        },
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
    isi_nilai(c, &IsiInput { dataset_id: ds, period_value: "2025".into(), items }, "uji").unwrap();
}

fn input(rumus: &str, vars: &[(i64, &str)], hitung: &[(i64, &str, &str)]) -> IndicatorInput {
    IndicatorInput {
        code: "uji".into(),
        name: "Uji".into(),
        definition: None,
        interpretation: None,
        unit: None,
        formula: rumus.into(),
        aggregation_rule: None,
        variables: vars.iter().map(|(v, a)| IndicatorVariabel::jumlah(*v, a)).collect(),
        unit_counts: hitung
            .iter()
            .map(|(l, k, a)| HitungAcuan { alias: a.to_string(), list_id: *l, unit_kind: k.to_string() })
            .collect(),
    }
}

fn tersimpan(c: &Connection, id: i64, unit: i64) -> Option<f64> {
    ind::hasil(c, id, "2025").unwrap().into_iter().find(|h| h.region_id == unit).and_then(|h| h.value_num)
}

#[test]
fn rumus_memakai_dua_dataset_dan_langsung_terhitung() {
    let mut c = db();
    let pkk = dataset(&mut c, "pkk", 1, None);
    let posyandu = dataset(&mut c, "posyandu", 1, Some("kecamatan"));
    nilai(&mut c, pkk, &[(4, 10.0), (5, 20.0), (6, 30.0), (7, 8.0)]);
    let id = ind::buat(&c, &input("ratio(k, p)", &[(pkk.1, "k"), (posyandu.1, "p")], &[])).unwrap();
    assert_eq!(ind::hitung_periode_tersedia(&c, id).unwrap(), 1);
    assert_eq!(tersimpan(&c, id, KAB), None, "posyandu belum diimpor");

    nilai(&mut c, posyandu, &[(UTARA, 6.0), (SELATAN, 4.0)]);
    // Impor di dataset mana pun menghitung ulang indikator bersama.
    ind::hitung_untuk_dataset(&c, posyandu.0, "2025").unwrap();
    assert_eq!(tersimpan(&c, id, UTARA), Some(10.0));
    assert_eq!(tersimpan(&c, id, SELATAN), Some(2.0));
    assert_eq!(tersimpan(&c, id, KAB), Some(6.8));
}

#[test]
fn pembagi_dihitung_dari_daftar_wilayah() {
    let mut c = db();
    let pkk = dataset(&mut c, "pkk", 1, Some("kecamatan"));
    nilai(&mut c, pkk, &[(UTARA, 60.0), (SELATAN, 40.0)]);
    let id = ind::buat(&c, &input("ratio(k, n)", &[(pkk.1, "k")], &[(1, "desa_kelurahan", "n")])).unwrap();
    ind::hitung_periode_tersedia(&c, id).unwrap();
    assert_eq!([UTARA, SELATAN, KAB].map(|u| tersimpan(&c, id, u)), [Some(20.0), Some(20.0), Some(20.0)]);

    // Desa saja: kelurahan tidak ikut, dan versi metode naik karena cara hitungnya berubah.
    ind::ubah(&mut c, id, &input("ratio(k, n)", &[(pkk.1, "k")], &[(1, "desa", "n")]), Some("uji"), "uji").unwrap();
    let i = ind::ambil(&c, id).unwrap();
    assert_eq!((i.method_version, i.unit_counts[0].unit_kind.as_str()), (2, "desa"));
    ind::hitung_periode_tersedia(&c, id).unwrap();
    assert_eq!([UTARA, SELATAN, KAB].map(|u| tersimpan(&c, id, u)), [Some(30.0), Some(20.0), Some(25.0)]);
    ind::ubah(&mut c, id, &input("ratio(k, n)", &[(pkk.1, "k")], &[(1, "desa", "n")]), Some("uji"), "uji").unwrap();
    assert_eq!(ind::ambil(&c, id).unwrap().method_version, 2, "tidak ada yang berubah");
}

#[test]
fn nol_kosong_dan_tidak_sepadan_dibedakan() {
    let mut c = db();
    let n = |c: &Connection, unit, list, jenis| rls::banyak_baris(c, unit, list, jenis).unwrap();
    assert_eq!(n(&c, KAB, 1, "kelurahan"), Some(1));
    assert_eq!(n(&c, SELATAN, 1, "kelurahan"), Some(0), "nol sebenarnya");
    assert_eq!(n(&c, KAB, 1, "kecamatan"), Some(2));
    assert_eq!(n(&c, 4, 1, "kecamatan"), None);
    assert_eq!(n(&c, 4, 1, "desa"), Some(1));

    let sekolah = rls::buat(&mut c, "Sekolah", &["SD A".into(), "SD B".into(), "SD C".into()], "uji").unwrap();
    assert_eq!(n(&c, KAB, sekolah, "item"), Some(3));
    assert_eq!(n(&c, UTARA, sekolah, "item"), None, "belum dihubungkan ke kecamatan");
    edit::atur_tujuan(&mut c, sekolah, Some((1, "kecamatan".into())), "uji").unwrap();
    c.execute("UPDATE ref_unit SET link_unit_id = 2 WHERE name IN ('SD A', 'SD B')", []).unwrap();
    assert_eq!(n(&c, UTARA, sekolah, "item"), Some(2));

    let kosong = migrasi_kosong();
    kosong.execute("INSERT INTO ref_unit (id, name, level) VALUES (1, 'Contoh', 'kabupaten')", []).unwrap();
    assert_eq!(n(&kosong, 1, 1, "desa"), None, "daftar belum berisi");
}

fn migrasi_kosong() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    migrations::run_migrations(&mut c).unwrap();
    c
}

#[test]
fn daftar_berubah_membuat_hasil_usang() {
    let mut c = db();
    let pkk = dataset(&mut c, "pkk", 1, Some("kecamatan"));
    nilai(&mut c, pkk, &[(UTARA, 60.0), (SELATAN, 40.0)]);
    let id = ind::buat(&c, &input("k / n", &[(pkk.1, "k")], &[(1, "desa_kelurahan", "n")])).unwrap();
    ind::hitung_periode_tersedia(&c, id).unwrap();
    assert_eq!(ind::jumlah_usang(&c).unwrap(), 0);
    c.execute("UPDATE ref_unit SET name = 'Lima Baru' WHERE id = 8", []).unwrap();
    assert_eq!(ind::jumlah_usang(&c).unwrap(), 0, "ganti nama tidak mengubah jumlah");
    edit::atur_aktif(&mut c, 8, false, "digabung", "uji").unwrap();
    assert!(ind::jumlah_usang(&c).unwrap() > 0);
    ind::hitung_ulang_usang(&c).unwrap();
    assert_eq!(tersimpan(&c, id, SELATAN), Some(40.0));
    assert_eq!(tersimpan(&c, id, KAB), Some(25.0));
}

#[test]
fn sumber_yang_tidak_sah_ditolak() {
    let mut c = db();
    let pkk = dataset(&mut c, "pkk", 1, None);
    let opd = rls::buat(&mut c, "OPD", &["Dinas A".into()], "uji").unwrap();
    let galat = |c: &Connection, rumus: &str, vars: &[(i64, &str)], h: &[(i64, &str, &str)]| {
        ind::buat(c, &input(rumus, vars, h)).unwrap_err()
    };
    assert!(galat(&c, "n", &[], &[(1, "desa", "n")]).contains("minimal satu variabel"));
    assert!(galat(&c, "k", &[(pkk.1, "k")], &[(1, "desa", "k")]).contains("lebih dari sekali"));
    assert!(galat(&c, "k / n", &[(pkk.1, "k")], &[(opd, "kecamatan", "n")]).contains("tidak bisa dihitung"));
    assert!(galat(&c, "k / n", &[(pkk.1, "k")], &[(0, "item", "n")]).contains("tidak bisa dihitung"));
    assert!(galat(&c, "k / n", &[(pkk.1, "k")], &[(1, "dusun", "n")]).contains("tidak dikenal"));

    ind::buat(&c, &input("k / n", &[(pkk.1, "k")], &[(opd, "item", "n")])).unwrap();
    assert!(edit::hapus(&mut c, opd, "uji").unwrap_err().contains("masih dipakai"));
    let pilihan = rls::pilihan_hitung(&c).unwrap();
    let ringkas: Vec<_> = pilihan.iter().map(|p| (p.unit_kind.as_str(), p.jumlah)).collect();
    assert_eq!(ringkas, [("desa_kelurahan", 5), ("desa", 4), ("kelurahan", 1), ("kecamatan", 2), ("item", 1)]);
}

/// Dua tahun data; pembaginya baru ada pada 2025.
fn dua_tahun(c: &mut Connection) -> (i64, i64, i64) {
    let a = dataset(c, "Kegiatan", rls::WILAYAH, Some("desa"));
    let b = dataset(c, "Kader", rls::WILAYAH, Some("desa"));
    nilai(c, a, &[(4, 10.0), (7, 20.0)]);
    nilai(c, b, &[(4, 5.0), (7, 5.0)]);
    let items = vec![ItemPerbaikan { variable_id: a.1, unit_id: 4, value_status: "terisi".into(), value_num: Some(8.0), value_text: None }];
    isi_nilai(c, &IsiInput { dataset_id: a.0, period_value: "2024".into(), items }, "uji").unwrap();
    let id = ind::buat(c, &input("a", &[(a.1, "a")], &[])).unwrap();
    ind::hitung_periode_tersedia(c, id).unwrap();
    (id, a.1, b.1)
}

fn isi_tabel(c: &Connection) -> Vec<i64> {
    ["SELECT count(*) FROM audit_log", "SELECT method_version FROM indicator", "SELECT count(*) FROM batch",
     "SELECT CAST(sum(value_num) AS INTEGER) FROM indicator_result"]
        .iter()
        .map(|q| c.query_row(q, [], |r| r.get(0)).unwrap())
        .collect()
}

#[test]
fn dampak_menyebut_periode_yang_berubah_tanpa_menyimpan() {
    let mut c = db();
    let (id, a, b) = dua_tahun(&mut c);
    c.execute("UPDATE dataset_period SET status = 'disetujui' WHERE period_value = '2025' AND dataset_id = 1", []).unwrap();
    let sebelum = isi_tabel(&c);
    let d = ind::dampak(&mut c, id, &input("a / b", &[(a, "a"), (b, "b")], &[])).unwrap();
    assert!(d.metode_berubah);
    let p: Vec<_> = d.periode.iter().map(|p| (p.period.as_str(), p.lama, p.baru, p.berubah, p.status.as_deref())).collect();
    // Kabupaten, kecamatan, dan desanya sama-sama berubah.
    assert_eq!(p, [("2024", Some(8.0), None, 3, Some("draf")), ("2025", Some(30.0), Some(3.0), 5, Some("disetujui"))]);
    assert_eq!(isi_tabel(&c), sebelum);
    let nama = IndicatorInput { name: "Nama lain".into(), ..input("a", &[(a, "a")], &[]) };
    let d = ind::dampak(&mut c, id, &nama).unwrap();
    assert!(!d.metode_berubah && d.periode.is_empty());
}

#[test]
fn rumus_dan_hasil_lama_tercatat_di_riwayat() {
    let mut c = db();
    let (id, a, b) = dua_tahun(&mut c);
    let baru = input("a / b", &[(a, "a"), (b, "b")], &[]);
    let sebelum = isi_tabel(&c);
    assert!(ind::ubah(&mut c, id, &baru, Some(" "), "uji").unwrap_err().contains("Alasan"));
    assert_eq!(isi_tabel(&c), sebelum);

    ind::ubah(&mut c, id, &baru, Some("Pedoman baru"), "uji").unwrap();
    assert_eq!(tersimpan(&c, id, KAB), Some(3.0));
    assert_eq!(ind::jumlah_usang(&c).unwrap(), 0);
    let saring = SaringanRiwayat { jenis: Some("struktur".into()), ..Default::default() };
    let p = &riwayat::daftar(&c, &saring, None, 1).unwrap().peristiwa[0];
    assert_eq!(
        (p.judul.as_str(), p.jumlah.as_deref(), p.alasan.as_deref()),
        ("Cara hitung indikator diubah: Uji", Some("hasil 2024, 2025 berubah"), Some("Pedoman baru"))
    );
    let r = riwayat::rincian(&c, p.id_awal, p.id, &p.kunci).unwrap().baris;
    let teks: Vec<_> = r.iter().take(4).map(|b| (b.objek.as_str(), b.lama.as_deref(), b.baru.as_deref())).collect();
    assert_eq!(
        teks,
        [("", Some("a"), Some("a / b")), ("", Some("a = jumlah Kegiatan"), Some("a = jumlah Kegiatan; b = jumlah Kader")),
         ("Contoh, 2024", Some("8"), None), ("Contoh, 2025", Some("30"), Some("3"))]
    );
    assert_eq!(r.len(), 10);

    // Keterangan saja: tanpa alasan, tanpa menghitung ulang.
    ind::ubah(&mut c, id, &IndicatorInput { name: "Nama lain".into(), ..baru.clone() }, None, "uji").unwrap();
    let p = &riwayat::daftar(&c, &saring, None, 1).unwrap().peristiwa[0];
    assert_eq!((p.judul.as_str(), p.jumlah.as_deref()), ("Keterangan indikator diubah: Nama lain", None));
    assert_eq!(ind::ambil(&c, id).unwrap().method_version, 2);
    // Menyimpan tanpa perubahan tidak menambah riwayat.
    let n = isi_tabel(&c);
    ind::ubah(&mut c, id, &IndicatorInput { name: "Nama lain".into(), ..baru }, None, "uji").unwrap();
    assert_eq!(isi_tabel(&c), n);
}
