// SPDX-License-Identifier: AGPL-3.0-only
//! Uji riwayat perubahan. Semua data rekaan. Spesifikasi: `docs/spec/riwayat-perubahan.md`.
use super::correction_service::{self, ItemPerbaikan, PerbaikanInput};
use super::history_service::{cetak, daftar, rincian, Peristiwa, Rincian, SaringanRiwayat, ZonaWaktu};
use super::import_service::{self, KomitImporInput};
use super::models::{BuatDatasetInput, BuatVariableInput};
use super::record_column_service as kolom;
use super::record_service::{self as rs, BarisInput, BerkasInput, PilihanImpor};
use super::{dataset_service, migrations, personal_service, ref_list_service as rls, variable_service};
use rusqlite::{params, Connection};
use serde_json::json;

fn db() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    migrations::configure(&c).unwrap();
    migrations::run_migrations(&mut c).unwrap();
    c
}

fn semua(c: &Connection, s: SaringanRiwayat) -> Vec<Peristiwa> {
    daftar(c, &s, None, 200).unwrap().peristiwa
}

fn judul(c: &Connection) -> Vec<String> {
    semua(c, SaringanRiwayat::default()).into_iter().map(|p| p.judul).collect()
}

fn isi(c: &Connection, p: &Peristiwa) -> Rincian {
    rincian(c, p.id_awal, p.id, &p.kunci).unwrap()
}

fn untuk(ds: i64) -> SaringanRiwayat {
    SaringanRiwayat { dataset_id: Some(ds), ..Default::default() }
}

/// Dataset per OPD dengan satu variabel.
fn umum(c: &mut Connection, nama: &str) -> (i64, i64) {
    let list = match c.query_row("SELECT id FROM ref_list WHERE name = 'OPD'", [], |r| r.get(0)) {
        Ok(id) => id,
        Err(_) => rls::buat(c, "OPD", &["Dinas A".into(), "Dinas B".into()], "uji").unwrap(),
    };
    let i = BuatDatasetInput { name: nama.into(), period_type: "tahunan".into(), list_id: Some(list), ..Default::default() };
    let ds = dataset_service::buat_dataset(c, i, "uji").unwrap().id;
    let v = BuatVariableInput {
        dataset_id: ds, name: "Jumlah aset".into(), code: "aset".into(), concept: None, definition: None,
        data_type: "integer".into(), unit: None, is_required: None,
    };
    (ds, variable_service::buat_variable(c, v, "uji").unwrap().id)
}

fn impor(c: &mut Connection, ds: i64, var: i64, a: i64, b: i64) -> i64 {
    let rows = vec![json!({ "OPD": "Dinas A", "aset": a }), json!({ "OPD": "Dinas B", "aset": b })];
    let cocok: Vec<_> = rls::cocokkan(c, ds, &["Dinas A".into(), "Dinas B".into()])
        .unwrap()
        .into_iter()
        .map(|m| serde_json::to_value(m).unwrap())
        .collect();
    let sesi = import_service::buat_sesi_impor(c, ds, "uji.xlsx", None, "2026", "uji").unwrap();
    import_service::simpan_unit_match(c, sesi, &cocok).unwrap();
    let i = KomitImporInput {
        session_id: sesi,
        dataset_id: ds,
        period_value: "2026".into(),
        rows,
        col_variable_map: vec![("aset".into(), var, 0)],
        col_unit_wilayah: "OPD".into(),
    };
    import_service::komit_impor(c, i, "uji").unwrap().batch_id
}

#[test]
fn satu_impor_menjadi_satu_peristiwa() {
    let mut c = db();
    let (ds, v) = umum(&mut c, "Aset");
    impor(&mut c, ds, v, 10, 20);
    let p = &semua(&c, SaringanRiwayat { jenis: Some("data".into()), ..untuk(ds) })[0];
    assert_eq!((p.judul.as_str(), p.objek.as_deref(), p.periode.as_deref()), ("Data diimpor", Some("Aset"), Some("2026")));
    assert_eq!(p.jumlah.as_deref(), Some("2 nilai"));
    let r = isi(&c, p);
    assert_eq!((r.baris.len(), r.sisa, r.isi_ditutup), (2, 0, false));
    assert_eq!((r.baris[1].objek.as_str(), r.baris[1].baru.as_deref()), ("Dinas B, Jumlah aset", Some("20")));
    assert!(judul(&c).contains(&"Variabel ditambahkan: Jumlah aset".to_string()), "{:?}", judul(&c));
    assert!(judul(&c).contains(&"Dataset dibuat".to_string()));
    assert!(judul(&c).contains(&"Daftar acuan dibuat".to_string()));
}

#[test]
fn perbaikan_menyebut_nilai_lama_baru_dan_alasan() {
    let mut c = db();
    let (ds, v) = umum(&mut c, "Aset");
    impor(&mut c, ds, v, 10, 20);
    let unit: i64 = c.query_row("SELECT id FROM ref_unit WHERE name = 'Dinas A'", [], |r| r.get(0)).unwrap();
    let i = PerbaikanInput {
        dataset_id: ds,
        period_value: "2026".into(),
        reason: "Salah ketik".into(),
        evidence_ref: None,
        items: vec![ItemPerbaikan { variable_id: v, unit_id: unit, value_status: "terisi".into(), value_num: Some(11.0), value_text: None }],
        buka_revisi: false,
    };
    correction_service::simpan(&mut c, &i, "uji").unwrap();
    let p = &semua(&c, SaringanRiwayat { jenis: Some("data".into()), ..Default::default() })[0];
    assert_eq!((p.judul.as_str(), p.alasan.as_deref()), ("Nilai diperbaiki", Some("Salah ketik")));
    let b = &isi(&c, p).baris[0];
    assert_eq!((b.lama.as_deref(), b.baru.as_deref()), (Some("10"), Some("11")));
}

#[test]
fn id_yang_dipakai_lagi_tidak_tertukar() {
    let mut c = db();
    let (ds, v) = umum(&mut c, "Aset");
    let satu = impor(&mut c, ds, v, 10, 20);
    import_service::undo_batch(&mut c, satu, "uji").unwrap();
    impor(&mut c, ds, v, 30, 40); // memakai id nilai yang sama dengan impor pertama
    let p = semua(&c, SaringanRiwayat { jenis: Some("data".into()), ..untuk(ds) });
    let j: Vec<_> = p.iter().map(|p| (p.judul.as_str(), p.dibatalkan)).collect();
    assert_eq!(j, [("Data diimpor", false), ("Impor dibatalkan", false), ("Data diimpor", true)]);
    assert_eq!(p[1].alasan, None, "penanda teknis bukan alasan");
    assert_eq!(isi(&c, &p[0]).baris[0].objek, "Dinas A, Jumlah aset");
    for lama in &p[1..] {
        let r = isi(&c, lama);
        assert!(r.baris.is_empty() && r.ada_terhapus, "{r:?}");
    }

    // Dataset terhapus, lalu id-nya dipakai dataset lain.
    let kosong = |c: &mut Connection, nama: &str| {
        let i = BuatDatasetInput { name: nama.into(), period_type: "tahunan".into(), ..Default::default() };
        dataset_service::buat_dataset(c, i, "uji").unwrap().id
    };
    let lama = kosong(&mut c, "Sementara");
    dataset_service::hapus_dataset(&mut c, lama, "uji").unwrap();
    let baru = kosong(&mut c, "Pengganti");
    assert_eq!(lama, baru, "SQLite memakai ulang id terakhir");
    assert_eq!(semua(&c, untuk(baru)).len(), 1);
    let objek: Vec<_> = semua(&c, SaringanRiwayat::default()).into_iter().filter_map(|p| p.objek).collect();
    assert_eq!(objek.iter().filter(|o| *o == "Sementara (sudah dihapus)").count(), 2, "{objek:?}");
}

#[test]
fn pembatalan_lama_tanpa_dataset_tetap_dikenali() {
    let mut c = db();
    let (ds, v) = umum(&mut c, "Aset");
    let b = impor(&mut c, ds, v, 10, 20);
    // Bentuk catatan sebelum versi ini: dataset_id kosong.
    c.execute("INSERT INTO batch (id, source, created_by) VALUES (900, 'koreksi', 'uji')", []).unwrap();
    c.execute(
        "INSERT INTO audit_log (entity_type, entity_id, action, reason, batch_id, changed_by)
         VALUES ('observation', 1, 'delete', ?1, 900, 'uji')",
        [format!("undo batch {b}")],
    )
    .unwrap();
    let p = &semua(&c, untuk(ds))[0];
    assert_eq!((p.judul.as_str(), p.objek.as_deref()), ("Impor dibatalkan", Some("Aset")));
}

#[test]
fn halaman_dan_rentang_waktu() {
    let mut c = db();
    for n in 0..4 {
        umum(&mut c, &format!("Dataset {n}"));
    }
    let utuh = semua(&c, SaringanRiwayat::default());
    let satu = daftar(&c, &SaringanRiwayat::default(), None, 4).unwrap();
    let dua = daftar(&c, &SaringanRiwayat::default(), Some(satu.peristiwa[3].id), 200).unwrap();
    assert!(satu.masih_ada && !dua.masih_ada);
    let id: Vec<i64> = satu.peristiwa.iter().chain(&dua.peristiwa).map(|p| p.id).collect();
    assert_eq!(id, utuh.iter().map(|p| p.id).collect::<Vec<_>>());
    let kosong = SaringanRiwayat { sampai: Some("2020-01-01T00:00:00.000Z".into()), ..Default::default() };
    assert!(semua(&c, kosong).is_empty());
    assert!(daftar(&c, &SaringanRiwayat { jenis: Some("x".into()), ..Default::default() }, None, 5).is_err());
}

const NIP: &str = "RAHASIA-001";
const NAMA: &str = "Pegawai Rekaan Satu";

fn pegawai(c: &mut Connection) -> (i64, i64) {
    let list = rls::buat(c, "OPD", &["Dinas A".into()], "uji").unwrap();
    let i = BuatDatasetInput {
        name: "Pegawai".into(),
        period_type: "tahunan".into(),
        list_id: Some(list),
        row_kind: Some("bebas".into()),
        row_noun: Some("pegawai".into()),
        row_preset: Some("pegawai".into()),
        ..Default::default()
    };
    let ds = dataset_service::buat_dataset(c, i, "uji").unwrap().id;
    let id = |n: &str| kolom::daftar(c, ds).unwrap().into_iter().find(|k| k.name == n).unwrap().id;
    let b = BerkasInput {
        dataset_id: ds,
        period_value: "2025".into(),
        peta: vec![("nip".into(), id("NIP")), ("nama".into(), id("Nama")), ("opd".into(), id("OPD")), ("jab".into(), id("Jabatan"))],
        rows: vec![json!({ "nip": NIP, "nama": NAMA, "opd": "Dinas A", "jab": "Kepala Dinas Rekaan" })],
        nomor: vec![1],
    };
    let p = PilihanImpor { perbarui: true, hapus_hilang: true, alasan: String::new(), buka_revisi: false };
    rs::impor(c, &b, &p, "uji").unwrap();
    let r: i64 = c.query_row("SELECT id FROM record WHERE dataset_id = ?1", [ds], |r| r.get(0)).unwrap();
    (ds, r)
}

/// Semua yang bisa dilihat pengguna, termasuk PDF, sebagai satu teks.
fn semua_teks(c: &Connection) -> String {
    let p = semua(c, SaringanRiwayat::default());
    let mut t = serde_json::to_string(&p).unwrap();
    for p in &p {
        t += &serde_json::to_string(&isi(c, p)).unwrap();
    }
    t + &teks_pdf(&cetak(c, &SaringanRiwayat::default(), &[], &wita()).unwrap().0)
}

fn wita() -> ZonaWaktu {
    ZonaWaktu { menit: 480, nama: "WITA".into() }
}

/// Teks PDF ditulis sebagai heksadesimal; satu baris per potongan.
fn teks_pdf(b: &[u8]) -> String {
    let t = String::from_utf8_lossy(b);
    t.split("Td <")
        .skip(1)
        .filter_map(|x| x.split('>').next())
        .map(|h| (0..h.len() / 2).map(|i| u8::from_str_radix(&h[i * 2..i * 2 + 2], 16).unwrap() as char).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn data_pribadi_tidak_tampil_di_riwayat() {
    let mut c = db();
    let (ds, r) = pegawai(&mut c);
    let id = |c: &Connection, n: &str| kolom::daftar(c, ds).unwrap().into_iter().find(|k| k.name == n).unwrap().id.to_string();
    let ubah = BarisInput {
        dataset_id: ds,
        period_value: "2025".into(),
        id: Some(r),
        nilai: [(id(&c, "Nama"), json!("Pegawai Rekaan Baru")), (id(&c, "Jabatan"), json!("Sekretaris Rekaan"))].into(),
        alasan: "mutasi".into(),
        buka_revisi: false,
    };
    rs::simpan(&mut c, &ubah, "uji").unwrap();
    let p = semua(&c, SaringanRiwayat { jenis: Some("data".into()), ..untuk(ds) });
    assert_eq!((p[0].judul.as_str(), p[0].isi_ditutup), ("Baris diubah", true));
    let d = isi(&c, &p[0]);
    let kolom: Vec<_> = d.baris.iter().filter_map(|b| b.kolom.clone()).collect();
    assert!(kolom.contains(&"Nama".into()) && kolom.contains(&"Jabatan".into()) && !kolom.contains(&"NIP".into()), "{kolom:?}");
    assert!(d.isi_ditutup && d.baris.iter().all(|b| b.lama.is_none() && b.baru.is_none()));

    // Pengaturan kolom disebut per isian, bukan JSON.
    let k = kolom::KolomInput {
        id: Some(id(&c, "Jabatan").parse().unwrap()), dataset_id: ds, name: "Jabatan".into(), data_type: "text".into(),
        is_required: true, ..Default::default()
    };
    kolom::simpan(&mut c, &k, "uji").unwrap();
    let p = semua(&c, SaringanRiwayat { jenis: Some("struktur".into()), ..untuk(ds) });
    assert_eq!(p[0].judul, "Kolom diubah: Jabatan");
    let b = &isi(&c, &p[0]).baris;
    assert_eq!((b.len(), b[0].kolom.as_deref(), b[0].baru.as_deref()), (1, Some("is_required"), Some("Ya")), "{b:?}");

    // Catatan pemeriksaan adalah teks bebas, jadi isinya ikut ditutup.
    c.execute(
        "INSERT INTO audit_log (entity_type, entity_id, dataset_id, action, field, new_value, reason, changed_by)
         VALUES ('dataset_period', 1, ?1, 'update', 'validation_note', ?2, '1|2', 'uji')",
        params![ds, format!("{NAMA} sudah dicek")],
    )
    .unwrap();
    // Jabatan tidak ditandai pribadi, tetapi bisa menunjuk satu orang.
    for cari in ["RAHASIA", "Pegawai Rekaan", "Kepala Dinas Rekaan", "Sekretaris Rekaan"] {
        assert!(!semua_teks(&c).contains(cari), "{cari}");
    }
    assert!(!teks_pdf(&cetak(&c, &SaringanRiwayat::default(), &[], &wita()).unwrap().0).contains("mutasi"));

    personal_service::hapus_orang(&mut c, ds, r, "permintaan", "uji").unwrap();
    assert_eq!(judul(&c)[0], "Data pribadi dihapus");
    assert!(!semua_teks(&c).contains("RAHASIA"));
}

#[test]
fn isi_baris_tertutup_bila_datasetnya_sudah_tidak_ada() {
    let mut c = db();
    let (ds, _) = pegawai(&mut c);
    // Penanda kolom pribadi ikut hilang bersama datasetnya, jadi tidak boleh dianggap aman.
    c.execute(
        "INSERT INTO audit_log (entity_type, entity_id, dataset_id, action, old_value, changed_by)
         VALUES ('dataset', ?1, ?1, 'delete', 'Pegawai', 'uji')",
        [ds],
    )
    .unwrap();
    c.execute("UPDATE record_column SET is_personal = 0", []).unwrap();
    let p = semua(&c, SaringanRiwayat { jenis: Some("data".into()), ..Default::default() });
    assert!(p[0].isi_ditutup);
    assert!(!semua_teks(&c).contains("Kepala Dinas Rekaan"));
}

#[test]
fn pdf_memakai_waktu_setempat_dan_saringan() {
    let mut c = db();
    let (ds, _) = umum(&mut c, "Aset");
    c.execute(
        "INSERT INTO audit_log (entity_type, entity_id, dataset_id, action, field, old_value, new_value, reason, changed_by, changed_at)
         VALUES ('dataset_period', 1, ?1, 'update', 'status', 'draf', 'diperiksa', 'Sudah lengkap', 'uji', '2031-01-31T20:05:00.000Z')",
        [ds],
    )
    .unwrap();
    let s = SaringanRiwayat { dari: Some("2031-01-01T00:00:00.000Z".into()), ..Default::default() };
    let (b, n) = cetak(&c, &s, &[("Dataset".into(), "Semua".into())], &wita()).unwrap();
    let t = teks_pdf(&b);
    assert_eq!(n, 1);
    assert!(t.contains("1 Feb 2031") && t.contains("04.05") && t.contains("Status menjadi") && t.contains("Sudah lengkap"), "{t}");
    assert!(!t.contains("Dataset dibuat"));
}
