// SPDX-License-Identifier: AGPL-3.0-only
//! Uji arsip dataset dan indikator, ganti nama, dan urutan variabel. Data rekaan.
//! Spesifikasi: `docs/spec/arsip.md`.
use super::archive_service as arsip;
use super::dashboard_service::{self as dasbor, WidgetInput};
use super::entry_service::{simpan as isi_nilai, IsiInput};
use super::history_service::{self as riwayat, SaringanRiwayat};
use super::indicator_service::{self as ind, IndicatorInput, IndicatorVariabel};
use super::models::{BuatDatasetInput, BuatVariableInput, UbahDatasetInput};
use super::{correction_service::ItemPerbaikan, dataset_period_service, dataset_service, migrations, sdi_service, variable_service};
use rusqlite::{params, Connection};

fn db() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    migrations::configure(&c).unwrap();
    migrations::run_migrations(&mut c).unwrap();
    c.execute_batch(
        "INSERT INTO ref_unit (id, code, name, level, parent_id) VALUES
             (1, '9901', 'Contoh', 'kabupaten', NULL), (2, '990101', 'Utara', 'kecamatan', 1),
             (3, '9901012001', 'Satu', 'desa', 2);",
    )
    .unwrap();
    c
}

fn variabel(c: &mut Connection, ds: i64, nama: &str, code: &str) -> i64 {
    let v = BuatVariableInput {
        dataset_id: ds, name: nama.into(), code: code.into(), concept: None, definition: None,
        data_type: "integer".into(), unit: None, is_required: None,
    };
    variable_service::buat_variable(c, v, "uji").unwrap().id
}

fn dataset(c: &mut Connection, nama: &str, code: &str) -> (i64, i64) {
    let i = BuatDatasetInput { name: nama.into(), period_type: "tahunan".into(), ..Default::default() };
    let ds = dataset_service::buat_dataset(c, i, "uji").unwrap().id;
    let v = variabel(c, ds, nama, code);
    isi(c, ds, v, "2025", "10");
    (ds, v)
}

fn isi(c: &mut Connection, ds: i64, v: i64, period: &str, nilai: &str) {
    isi_nilai(c, &IsiInput {
        dataset_id: ds, period_value: period.into(),
        items: vec![ItemPerbaikan { variable_id: v, unit_id: 3, value_status: "terisi".into(), value_num: nilai.parse().ok(), value_text: None }],
    }, "uji").unwrap();
}

fn indikator(c: &Connection, code: &str, v: &[i64]) -> i64 {
    let id = ind::buat(c, &IndicatorInput {
        code: code.into(), name: format!("Indikator {code}"),
        formula: (0..v.len()).map(|i| format!("a{i}")).collect::<Vec<_>>().join(" + "),
        definition: None, interpretation: None, unit: None, aggregation_rule: None,
        variables: v.iter().enumerate().map(|(i, v)| IndicatorVariabel {
            variable_id: *v, alias: format!("a{i}"), aggregate: "sum".into(), filter_text: None, period_offset: 0,
        }).collect(),
        unit_counts: vec![],
    }).unwrap();
    ind::hitung_periode_tersedia(c, id).unwrap();
    id
}

fn widget(c: &Connection, kind: &str, ids: &[i64]) {
    dasbor::tambah(c, &WidgetInput { kind: kind.into(), title: None, indicator_ids: ids.to_vec(), size: "kecil".into() }).unwrap();
}

fn terbaru(c: &Connection) -> riwayat::Peristiwa {
    riwayat::daftar(c, &SaringanRiwayat::default(), None, 1).unwrap().peristiwa.remove(0)
}

fn rincian(c: &Connection, p: &riwayat::Peristiwa) -> Vec<(String, String, Option<String>, Option<String>)> {
    riwayat::rincian(c, p.id_awal, p.id, &p.kunci).unwrap().baris.into_iter().map(|b| (b.objek, b.aksi, b.lama, b.baru)).collect()
}

fn hitung(c: &Connection, sql: &str) -> i64 {
    c.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn dataset_diarsipkan_bersama_indikatornya_lalu_dipulihkan() {
    let mut c = db();
    let (a, va) = dataset(&mut c, "Data A", "a");
    let (b, vb) = dataset(&mut c, "Data B", "b");
    let lama = indikator(&c, "lama", &[va]);
    let ia = indikator(&c, "ia", &[va]);
    let ib = indikator(&c, "ib", &[vb]);
    widget(&c, "kartu", &[ia]);
    widget(&c, "tabel", &[ia, ib]);
    arsip::arsipkan_indikator(&mut c, lama, "uji").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    c.execute("INSERT INTO portal_mapping (profile_id, bidang, sub_bidang, kategori, judul_kolom, source_type, source_ref)
               VALUES ('p','b','s','k','Kolom A','indicator','ia'), ('p','b','s','k','Kolom V','variable','a')", []).unwrap();

    let d = arsip::dampak_dataset(&c, a).unwrap();
    assert_eq!(d.indikator, ["Indikator ia"]);
    assert_eq!(d.kolom_sdi, ["Kolom A", "Kolom V"]);

    let nilai = hitung(&c, "SELECT count(*) FROM observation");
    arsip::arsipkan_dataset(&mut c, a, "uji").unwrap();
    assert_eq!(hitung(&c, "SELECT count(*) FROM observation"), nilai, "nilai tidak dihapus");
    assert_eq!(dataset_service::daftar_dataset(&c).unwrap().iter().map(|d| d.id).collect::<Vec<_>>(), [b]);
    assert_eq!(ind::daftar(&c).unwrap().iter().map(|i| i.id).collect::<Vec<_>>(), [ib]);
    assert!(dataset_period_service::semua(&c).unwrap().iter().all(|p| p.dataset_id == b));
    let h = dasbor::data(&c, None).unwrap();
    assert_eq!(h.widgets.len(), 1, "widget yang indikatornya habis tidak tampil");
    assert_eq!(h.widgets[0].widget.indicator_ids, [ib]);
    assert_eq!(h.kesiapan.len(), 1);
    assert!(arsip::arsipkan_dataset(&mut c, a, "uji").unwrap_err().contains("sudah diarsipkan"));
    let p = terbaru(&c);
    assert_eq!((p.judul.as_str(), p.objek.as_deref(), p.jumlah.as_deref()), ("Dataset diarsipkan", Some("Data A"), Some("bersama 1 indikator")));
    assert!(rincian(&c, &p).contains(&("Indikator ia".into(), "archive".into(), None, None)));

    // Nama yang masih dipakai arsip tidak bisa dipakai lagi, dan pesannya menyebut jalan keluarnya.
    let i = BuatDatasetInput { name: "Data A".into(), period_type: "tahunan".into(), ..Default::default() };
    assert!(dataset_service::buat_dataset(&mut c, i, "uji").unwrap_err().contains("diarsipkan"));
    assert!(arsip::pulihkan_indikator(&mut c, ia, "uji").unwrap_err().contains("Data A"));

    arsip::pulihkan_dataset(&mut c, a, "uji").unwrap();
    let p = terbaru(&c);
    assert_eq!((p.judul.as_str(), p.jumlah.as_deref()), ("Dataset dipulihkan", Some("bersama 1 indikator")));
    let s = arsip::daftar(&c).unwrap();
    assert!(s.dataset.is_empty());
    assert_eq!(s.indikator.iter().map(|i| i.id).collect::<Vec<_>>(), [lama], "yang diarsipkan lebih dulu tetap di arsip");
    assert_eq!(dasbor::data(&c, None).unwrap().widgets.len(), 2, "widget muncul lagi");
}

#[test]
fn dataset_yang_dipakai_indikator_lintas_dataset_ditolak() {
    let mut c = db();
    let (a, va) = dataset(&mut c, "Data A", "a");
    let (_, vb) = dataset(&mut c, "Data B", "b");
    let i = indikator(&c, "lintas", &[va, vb]);
    assert!(arsip::dampak_dataset(&c, a).unwrap_err().contains("Indikator lintas"));
    assert!(arsip::arsipkan_dataset(&mut c, a, "uji").unwrap_err().contains("Indikator lintas"));
    assert_eq!(dataset_service::daftar_dataset(&c).unwrap().len(), 2);
    arsip::arsipkan_indikator(&mut c, i, "uji").unwrap();
    arsip::arsipkan_dataset(&mut c, a, "uji").unwrap();
}

#[test]
fn indikator_diarsipkan_lalu_dipulihkan_dan_tercatat() {
    let mut c = db();
    let (ds, v) = dataset(&mut c, "Data A", "a");
    let i = indikator(&c, "ia", &[v]);
    arsip::arsipkan_indikator(&mut c, i, "uji").unwrap();
    let p = terbaru(&c);
    assert_eq!((p.judul.as_str(), p.objek.as_deref()), ("Indikator diarsipkan: Indikator ia", Some("Data A")));
    // Data berubah selama diarsipkan: tidak boleh ada tanda usang yang tidak bisa dihilangkan.
    c.execute("UPDATE indicator_result SET is_stale = 1", []).unwrap();
    assert_eq!(ind::jumlah_usang(&c).unwrap(), 0);
    isi(&mut c, ds, v, "2026", "12");
    assert!(ind::hasil(&c, i, "2026").unwrap().is_empty());

    arsip::pulihkan_indikator(&mut c, i, "uji").unwrap();
    ind::hitung_periode_tersedia(&c, i).unwrap();
    assert_eq!(ind::hasil(&c, i, "2026").unwrap()[0].value_num, Some(12.0));
    let p = terbaru(&c);
    assert_eq!(p.judul, "Indikator dipulihkan: Indikator ia");
    assert_eq!(rincian(&c, &p), [("Indikator ia".into(), "update".into(), Some("Diarsipkan".into()), Some("Aktif".into()))]);

    arsip::arsipkan_indikator(&mut c, i, "uji").unwrap();
    variable_service::arsipkan_variable(&mut c, v, "uji").unwrap();
    assert!(arsip::pulihkan_indikator(&mut c, i, "uji").unwrap_err().contains("Data A"));
}

#[test]
fn variabel_dataset_terarsip_tidak_ikut_dijumlahkan_di_lembar_sdi() {
    let mut c = db();
    let (a, _) = dataset(&mut c, "Data lama", "sama");
    dataset(&mut c, "Data baru", "sama");
    let nilai = |c: &Connection| sdi_service::nilai_variabel(c, "sama", "2025", 1).unwrap().0;
    assert_eq!(nilai(&c), Some(20.0));
    arsip::arsipkan_dataset(&mut c, a, "uji").unwrap();
    assert_eq!(nilai(&c), Some(10.0));
}

#[test]
fn ganti_nama_dataset() {
    let mut c = db();
    let (a, _) = dataset(&mut c, "Data A", "a");
    dataset(&mut c, "Data B", "b");
    let ubah = |c: &mut Connection, nama: &str| {
        dataset_service::ubah_dataset(c, a, UbahDatasetInput {
            name: Some(nama.into()), description: Some("".into()), domain: None, grain_desc: None, period_type: None,
            owner: Some("Dinas".into()), source: None, reason: None,
        }, "uji")
    };
    assert!(ubah(&mut c, "  ").unwrap_err().contains("wajib"));
    assert!(ubah(&mut c, "Data B").unwrap_err().contains("sudah dipakai"));
    let d = ubah(&mut c, " Data A 2025 ").unwrap();
    assert_eq!((d.name.as_str(), d.description, d.owner.as_deref()), ("Data A 2025", None, Some("Dinas")));
    assert_eq!(terbaru(&c).objek.as_deref(), Some("Data A 2025"));
}

#[test]
fn urutan_variabel_harus_lengkap_dan_tercatat() {
    let mut c = db();
    let (ds, x) = dataset(&mut c, "Satu", "x");
    let y = variabel(&mut c, ds, "Dua", "y");
    let z = variabel(&mut c, ds, "Tiga", "z");
    let mut atur = |ids: &[i64]| variable_service::atur_urutan_variable(&mut c, ds, ids.to_vec(), "uji");
    for salah in [vec![z, x], vec![z, x, x], vec![z, x, y, 999]] {
        assert!(atur(&salah).unwrap_err().contains("Muat ulang"));
    }
    atur(&[z, x, y]).unwrap();
    assert_eq!(variable_service::daftar_variable(&c, ds).unwrap().iter().map(|v| v.id).collect::<Vec<_>>(), [z, x, y]);
    let p = terbaru(&c);
    assert_eq!(p.judul, "Urutan variabel diubah");
    assert_eq!(rincian(&c, &p), [("".into(), "update".into(), Some("Satu, Dua, Tiga".into()), Some("Tiga, Satu, Dua".into()))]);
    let n = hitung(&c, "SELECT count(*) FROM audit_log");
    variable_service::atur_urutan_variable(&mut c, ds, vec![z, x, y], "uji").unwrap();
    assert_eq!(hitung(&c, "SELECT count(*) FROM audit_log"), n, "urutan yang sama tidak dicatat");
}

#[test]
fn migrasi_tidak_mengarsipkan_apa_pun() {
    let mut c = Connection::open_in_memory().unwrap();
    migrations::configure(&c).unwrap();
    let (lama, _) = migrations::MIGRATIONS.split_at(18);
    for m in lama {
        c.execute_batch(m.sql).unwrap();
    }
    c.execute("INSERT INTO dataset (name, period_type) VALUES ('Lama', 'tahunan')", params![]).unwrap();
    let tx = c.transaction().unwrap();
    tx.execute_batch(migrations::MIGRATIONS[18].sql).unwrap();
    tx.commit().unwrap();
    let d = dataset_service::daftar_dataset(&c).unwrap();
    assert_eq!((d.len(), d[0].archived_at.as_deref()), (1, None));
}

#[test]
fn dataset_diarsipkan_tidak_menunggu_dikerjakan() {
    let mut c = db();
    let (a, _) = dataset(&mut c, "A", "a");
    dataset(&mut c, "B", "b");
    arsip::arsipkan_dataset(&mut c, a, "uji").unwrap();
    let nama = |c: &mut Connection, id| -> Vec<String> {
        super::readiness_service::daftar(c, id, "uji").unwrap().into_iter().map(|s| s.dataset_name).collect()
    };
    assert_eq!(nama(&mut c, None), ["B"]);
    // Halaman dataset yang diarsipkan masih menampilkan statusnya.
    assert_eq!(nama(&mut c, Some(a)), ["A"]);
}
