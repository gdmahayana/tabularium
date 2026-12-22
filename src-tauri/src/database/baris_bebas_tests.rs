// SPDX-License-Identifier: AGPL-3.0-only
//! Uji baris bebas dari impor sampai rekap, pemeriksaan, dan paket. Data sintetis.
//! Spesifikasi: `docs/spec/baris-bebas.md`.
use super::dataset_period_service::{self as dps, PindahStatusInput};
use super::models::{BuatDatasetInput, BuatVariableInput};
use super::record_column_service::{self as kolom, KolomInput};
use super::record_service::{self as rs, BarisInput, BerkasInput, PilihanImpor};
use super::recap_service::{self as rekap, RekapInput};
use super::{
    dashboard_service, dataset_service, indicator_service, metadata_service, migrations, package_service, quality_service,
    ref_list_edit_service, ref_list_service as rls, variable_service,
};
use rusqlite::{params, Connection};
use serde_json::{json, Value};

struct Uji {
    c: Connection,
    ds: i64,
    list: i64,
    /// register, jenis, opd, kondisi, nilai
    k: [i64; 5],
}

fn db() -> Connection {
    let mut c = Connection::open_in_memory().unwrap();
    migrations::configure(&c).unwrap();
    migrations::run_migrations(&mut c).unwrap();
    c
}

fn dataset(c: &mut Connection, nama: &str, list: i64) -> i64 {
    let i = BuatDatasetInput {
        name: nama.into(),
        period_type: "tahunan".into(),
        list_id: Some(list),
        row_kind: Some("bebas".into()),
        row_noun: Some("barang".into()),
        ..Default::default()
    };
    dataset_service::buat_dataset(c, i, "uji").unwrap().id
}

fn buat_kolom(c: &mut Connection, ds: i64, nama: &str, tipe: &str) -> i64 {
    kolom::simpan(c, &KolomInput { dataset_id: ds, name: nama.into(), data_type: tipe.into(), ..Default::default() }, "uji").unwrap()
}

fn uji() -> Uji {
    let mut c = db();
    let list = rls::buat(&mut c, "OPD", &["Dinas A".into(), "Dinas B".into(), "Dinas C".into()], "uji").unwrap();
    let ds = dataset(&mut c, "Aset", list);
    let opd = kolom::daftar(&c, ds).unwrap()[0].id;
    let reg = buat_kolom(&mut c, ds, "Register", "text");
    let jenis = buat_kolom(&mut c, ds, "Jenis", "text");
    let kondisi = buat_kolom(&mut c, ds, "Kondisi", "text");
    let nilai = buat_kolom(&mut c, ds, "Nilai", "decimal");
    pengenal(&mut c, ds, reg, true).unwrap();
    Uji { c, ds, list, k: [reg, jenis, opd, kondisi, nilai] }
}

fn pengenal(c: &mut Connection, ds: i64, id: i64, jadi: bool) -> Result<i64, String> {
    let i = KolomInput { id: Some(id), dataset_id: ds, name: "Register".into(), data_type: "text".into(), is_key: jadi, ..Default::default() };
    kolom::simpan(c, &i, "uji")
}

fn b(reg: &str, jenis: &str, opd: &str, kondisi: &str, nilai: Value) -> Value {
    json!({ "register": reg, "jenis": jenis, "pemilik": opd, "kondisi": kondisi, "nilai_rp": nilai })
}

impl Uji {
    fn berkas(&self, periode: &str, rows: Vec<Value>) -> BerkasInput {
        BerkasInput {
            dataset_id: self.ds,
            period_value: periode.into(),
            peta: ["register", "jenis", "pemilik", "kondisi", "nilai_rp"].iter().map(|s| s.to_string()).zip(self.k).collect(),
            nomor: (1..=rows.len()).collect(),
            rows,
        }
    }
    fn impor(&mut self, periode: &str, rows: Vec<Value>) -> Result<rs::HasilImpor, String> {
        let b = self.berkas(periode, rows);
        rs::impor(&mut self.c, &b, &PilihanImpor::default(), "uji")
    }
    fn awal(&mut self) -> rs::HasilImpor {
        self.impor("2025", vec![
            b("A001", "Kendaraan", "Dinas A", "Baik", json!("171.000.000")),
            b("A002", "Gedung", "Dinas A", "Rusak berat", json!(723_000_000)),
            b("A003", "Komputer", "dinas b", "Baik", Value::Null),
        ])
        .unwrap()
    }
    fn rekap(&mut self, nama: &str, kolom: Option<i64>, saring: Option<(i64, &str)>) -> Result<Vec<String>, String> {
        rekap::buat(
            &mut self.c,
            &RekapInput {
                dataset_id: self.ds,
                name: nama.into(),
                measure: if kolom.is_some() { "sum" } else { "count" }.into(),
                column_id: kolom,
                filter_column_id: saring.map(|s| s.0),
                filter_value: saring.map(|s| s.1.into()),
                ..Default::default()
            },
            "uji",
        )
    }
    /// Nilai rekap per OPD: A, B, C.
    fn nilai(&self, nama: &str, periode: &str) -> [Option<f64>; 3] {
        ["Dinas A", "Dinas B", "Dinas C"].map(|o| {
            self.c
                .query_row(
                    "SELECT o.value_num FROM observation o JOIN variable v ON v.id = o.variable_id JOIN ref_unit u ON u.id = o.unit_id
                     WHERE v.dataset_id = ?1 AND v.name = ?2 AND o.period_value = ?3 AND u.name = ?4",
                    params![self.ds, nama, periode, o],
                    |r| r.get(0),
                )
                .ok()
        })
    }
    fn isi(&self) -> Vec<String> {
        self.c
            .prepare("SELECT id || period_value || COALESCE(record_key, '') || unit_id || data_json FROM record ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }
    fn id(&self, key: &str) -> i64 {
        self.c.query_row("SELECT id FROM record WHERE record_key = ?1", [key], |r| r.get(0)).unwrap()
    }
    fn ubah(&mut self, key: &str, kolom: i64, v: Value, buka: bool) -> Result<i64, String> {
        let i = BarisInput {
            dataset_id: self.ds,
            period_value: "2025".into(),
            id: Some(self.id(key)),
            nilai: [(kolom.to_string(), v)].into(),
            alasan: "uji".into(),
            buka_revisi: buka,
        };
        rs::simpan(&mut self.c, &i, "uji")
    }
    fn temuan(&mut self, periode: &str) -> Vec<(String, String)> {
        quality_service::periksa(&mut self.c, self.ds, periode, "uji")
            .unwrap()
            .temuan
            .into_iter()
            .map(|t| (t.severity, t.message))
            .collect()
    }
    fn pindah(&mut self, ke: &str) -> Result<(), String> {
        let i = PindahStatusInput {
            dataset_id: self.ds,
            period_value: "2025".into(),
            to_status: ke.into(),
            reason: "uji".into(),
            actor_name: Some("Peninjau".into()),
            actor_position: Some("Sekretaris".into()),
            decided_at: Some("2026-01-02".into()),
            evidence_ref: Some("ND/1".into()),
        };
        dps::pindah(&mut self.c, &i, "uji").map(|_| ())
    }
    fn lengkapi(&mut self) {
        metadata_service::lengkapi_uji(&mut self.c, self.ds);
    }
}

#[test]
fn rekap_membedakan_nol_dari_belum_ada() {
    let mut u = uji();
    let k = u.k;
    assert_eq!(u.awal().baru, 3);
    u.rekap("Rusak berat", None, Some((k[3], "rusak berat"))).unwrap();
    u.rekap("Total nilai", Some(k[4]), None).unwrap();
    u.rekap("Nilai rusak", Some(k[4]), Some((k[3], "Rusak berat"))).unwrap();
    assert_eq!(u.nilai("Jumlah barang", "2025"), [Some(2.0), Some(1.0), None]);
    // Dinas B punya barang dan tidak ada yang rusak: nol. Dinas C belum punya baris: tidak ada nilai.
    assert_eq!(u.nilai("Rusak berat", "2025"), [Some(1.0), Some(0.0), None]);
    // Nilai barang Dinas B kosong, jadi jumlahnya tidak diketahui, bukan nol.
    assert_eq!(u.nilai("Total nilai", "2025"), [Some(894_000_000.0), None, None]);
    assert_eq!(u.nilai("Nilai rusak", "2025"), [Some(723_000_000.0), Some(0.0), None]);
}

#[test]
fn rekap_sampai_indikator_dan_dasbor() {
    let mut u = uji();
    u.awal();
    indicator_service::hitung_untuk_dataset(&u.c, u.ds, "2025").unwrap();
    let ind = indicator_service::daftar(&u.c).unwrap();
    assert_eq!(ind.len(), 1);
    assert_eq!((ind[0].name.as_str(), ind[0].unit.as_deref()), ("Jumlah barang", Some("barang")));
    let total = rls::total(&u.c, u.list).unwrap().unwrap().0;
    let h = indicator_service::hasil(&u.c, ind[0].id, "2025").unwrap();
    assert_eq!(h.iter().find(|h| h.region_id == total).unwrap().value_num, Some(3.0));
    dashboard_service::data(&u.c, Some("2025")).unwrap();
}

#[test]
fn impor_ulang_hanya_mengubah_yang_dipilih() {
    let mut u = uji();
    u.awal();
    let baru = vec![
        b("a001", "Kendaraan", "Dinas A", "Rusak ringan", Value::Null), // nilai kosong: tidak disebut
        b("A003", "Komputer", "Dinas B", "Baik", Value::Null),
        b("A004", "Meja", "Dinas C", "Baik", json!(100)),
    ];
    let berkas = u.berkas("2025", baru);
    let h = rs::banding(&u.c, &berkas).unwrap();
    assert_eq!((h.baru, h.sama, h.jumlah_berubah, h.hilang.clone()), (1, 1, 1, vec!["A002".to_string()]));
    let beda: Vec<&str> = h.berubah[0].beda.iter().map(|b| b.kolom.as_str()).collect();
    assert_eq!(beda, ["Register", "Kondisi"]);

    let h = rs::impor(&mut u.c, &berkas, &PilihanImpor::default(), "uji").unwrap();
    assert_eq!((h.baru, h.berubah, h.dihapus), (1, 0, 0));
    let mut p = PilihanImpor { perbarui: true, hapus_hilang: true, ..Default::default() };
    assert!(rs::impor(&mut u.c, &berkas, &p, "uji").unwrap_err().contains("Alasan"));
    p.alasan = "Hasil opname".into();
    let sebelum = u.isi();
    let h = rs::impor(&mut u.c, &berkas, &p, "uji").unwrap();
    assert_eq!((h.baru, h.berubah, h.dihapus), (0, 1, 1));
    assert_eq!(u.nilai("Jumlah barang", "2025"), [Some(1.0), Some(1.0), Some(1.0)]);
    let nilai: f64 = u.c.query_row(
        "SELECT json_extract(data_json, '$.\"' || ?1 || '\"') FROM record WHERE record_key = 'a001'", [u.k[4]], |r| r.get(0),
    ).unwrap();
    assert_eq!(nilai, 171_000_000.0, "sel kosong tidak menghapus nilai lama");

    assert_eq!(rs::batalkan(&mut u.c, h.batch_id, "uji").unwrap(), 2);
    assert_eq!(u.isi(), sebelum);
    assert_eq!(u.nilai("Jumlah barang", "2025"), [Some(2.0), Some(1.0), Some(1.0)]);
    assert!(rs::batalkan(&mut u.c, h.batch_id, "uji").unwrap_err().contains("sudah dibatalkan"));
}

#[test]
fn pembatalan_ditolak_bila_barisnya_sudah_berubah() {
    let mut u = uji();
    let h = u.awal();
    let sebelum = u.k[3];
    u.ubah("A001", sebelum, json!("Hilang"), false).unwrap();
    let isi = u.isi();
    assert!(rs::batalkan(&mut u.c, h.batch_id, "uji").unwrap_err().contains("sudah diubah lagi"));
    assert_eq!(u.isi(), isi);
}

#[test]
fn berkas_bermasalah_ditolak_utuh() {
    let mut u = uji();
    let berkas = u.berkas("2025", vec![
        b("A001", "x", "Dinas A", "Baik", json!("dua juta")),
        b("A002", "x", "Dinas Z", "Baik", json!(1)),
        b("A003", "x", "Dinas A", "Baik", json!(1)),
        b("a003", "x", "Dinas A", "Baik", json!(1)),
        b("", "x", "Dinas A", "Baik", json!(1)),
        json!({ "register": null }),
    ]);
    let h = rs::banding(&u.c, &berkas).unwrap();
    assert_eq!(h.jumlah_galat, 3, "{:?}", h.galat);
    assert!(h.galat[0].starts_with("Baris 1: Nilai berisi"));
    assert!(h.galat[1].contains("sudah ada di baris 3"));
    assert!(h.galat[2].starts_with("Baris 5: Register wajib"));
    assert_eq!(h.nama_baru[0].nama, ["Dinas Z"]);
    assert!(rs::impor(&mut u.c, &berkas, &PilihanImpor::default(), "uji").is_err());
    assert!(u.isi().is_empty());
}

#[test]
fn tanpa_pengenal_dan_tanpa_rincian() {
    let mut c = db();
    let ds = dataset(&mut c, "Kegiatan", rls::TUNGGAL);
    let nama = buat_kolom(&mut c, ds, "Nama", "text");
    let berkas = |rows: Vec<Value>| BerkasInput {
        dataset_id: ds,
        period_value: "2025".into(),
        peta: vec![("nama".into(), nama)],
        nomor: (1..=rows.len()).collect(),
        rows,
    };
    let satu = berkas(vec![json!({"nama": "Rapat"}), json!({"nama": "Rapat"}), json!({"nama": "Pelatihan"})]);
    rs::impor(&mut c, &satu, &PilihanImpor::default(), "uji").unwrap();
    let n: f64 = c.query_row("SELECT value_num FROM observation WHERE unit_id = 0", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 3.0);
    // Berkas yang sama diimpor lagi: tidak ada yang tercatat dua kali.
    assert_eq!(rs::banding(&c, &satu).unwrap().sama, 3);
    assert!(rs::impor(&mut c, &satu, &PilihanImpor::default(), "uji").unwrap_err().contains("sudah sama"));
    let h = quality_service::periksa(&mut c, ds, "2025", "uji").unwrap();
    assert!(h.temuan.iter().any(|t| t.message.contains("Rapat (2 kali)")), "{:?}", h.temuan);
    // Kolom yang isinya kembar tidak bisa menjadi pengenal.
    let i = KolomInput { id: Some(nama), dataset_id: ds, name: "Nama".into(), data_type: "text".into(), is_key: true, ..Default::default() };
    assert!(kolom::simpan(&mut c, &i, "uji").unwrap_err().contains("lebih dari satu baris"));
}

#[test]
fn kolom_yang_diarsipkan_tidak_membuat_baris_ganda() {
    let mut u = uji();
    u.awal();
    let (ds, reg) = (u.ds, u.k[0]);
    assert!(kolom::arsipkan(&mut u.c, reg, "uji").unwrap_err().contains("pengenal"));
    pengenal(&mut u.c, ds, reg, false).unwrap();
    kolom::arsipkan(&mut u.c, reg, "uji").unwrap();
    let mut b = u.berkas("2025", vec![b("", "Gedung", "Dinas A", "Rusak berat", json!(723_000_000))]);
    b.peta.remove(0);
    let h = rs::banding(&u.c, &b).unwrap();
    assert_eq!((h.baru, h.sama, h.jumlah_hilang), (0, 1, 2));
}

#[test]
fn pemeriksaan_merangkum_per_kolom() {
    let mut u = uji();
    u.awal();
    let k = u.k;
    u.rekap("Total nilai", Some(k[4]), None).unwrap();
    u.impor("2026", vec![
        b("A001", "Kendaraan", "Dinas A", "Rusak Berat", json!(-5)),
        b("A003", "Komputer", "Dinas B", "rusak-berat", Value::Null),
    ])
    .unwrap();
    let dinas_b: i64 = u.c.query_row("SELECT id FROM ref_unit WHERE name = 'Dinas B'", [], |r| r.get(0)).unwrap();
    ref_list_edit_service::atur_aktif(&mut u.c, dinas_b, false, "uji", "uji").unwrap();
    let t = u.temuan("2026");
    for (tingkat, isi) in [
        ("warning", "Nilai kosong di 1 baris sehingga tidak ikut dijumlahkan: A003."),
        ("warning", "Kondisi ditulis berbeda-beda: “Rusak Berat” (1), “rusak-berat” (1)."),
        ("warning", "Nilai bernilai negatif di 1 baris: A001."),
        ("warning", "OPD sudah tidak berlaku di 1 baris: A003."),
        ("warning", "1 baris di 2025 tidak ada lagi di 2026: A002."),
    ] {
        assert!(t.contains(&(tingkat.into(), isi.into())), "{isi}\n{t:#?}");
    }
    let mut i = KolomInput { id: Some(k[1]), dataset_id: u.ds, name: "Jenis".into(), data_type: "text".into(), is_required: true, ..Default::default() };
    kolom::simpan(&mut u.c, &i, "uji").unwrap();
    let id = u.id_periode("A001", "2026");
    let s = BarisInput {
        dataset_id: u.ds, period_value: "2026".into(), id: Some(id), nilai: [(k[1].to_string(), json!(""))].into(),
        alasan: "uji".into(), buka_revisi: false,
    };
    rs::simpan(&mut u.c, &s, "uji").unwrap();
    assert!(u.temuan("2026").contains(&("fail".into(), "Jenis kosong di 1 baris: A001.".into())));
    // Tipe kolom yang sudah berisi tidak bisa diganti.
    i.data_type = "integer".into();
    assert!(kolom::simpan(&mut u.c, &i, "uji").unwrap_err().contains("sudah berisi"));
}

impl Uji {
    fn id_periode(&self, key: &str, periode: &str) -> i64 {
        self.c.query_row("SELECT id FROM record WHERE record_key = ?1 AND period_value = ?2", [key, periode], |r| r.get(0)).unwrap()
    }
    /// Beri catatan semua peringatan lalu pindahkan sampai `ke`.
    fn sampai(&mut self, ke: &str) {
        self.lengkapi();
        let kunci: Vec<String> =
            quality_service::periksa(&mut self.c, self.ds, "2025", "uji").unwrap().temuan.into_iter().map(|t| t.key).collect();
        quality_service::simpan_catatan(&mut self.c, self.ds, "2025", &kunci, "sudah dicek", "uji").unwrap();
        for s in ["diperiksa", "disetujui"] {
            self.pindah(s).unwrap();
            if s == ke {
                return;
            }
        }
    }
}

#[test]
fn data_yang_disetujui_tidak_berubah_diam_diam() {
    let mut u = uji();
    u.awal();
    u.sampai("disetujui");
    let k = u.k;
    assert!(u.ubah("A001", k[3], json!("Rusak"), false).unwrap_err().contains("revisi"));
    assert!(u.impor("2025", vec![b("A009", "x", "Dinas A", "Baik", json!(1))]).unwrap_err().contains("revisi"));
    // Rekap baru tidak menambah angka ke data yang sudah disetujui.
    assert_eq!(u.rekap("Baik", None, Some((k[3], "Baik"))).unwrap(), ["2025"]);
    assert_eq!(u.nilai("Baik", "2025"), [None, None, None]);
    u.ubah("A001", k[3], json!("Rusak"), true).unwrap();
    assert_eq!(u.nilai("Baik", "2025"), [Some(0.0), Some(1.0), None]);
    assert_eq!(dps::ambil(&u.c, u.ds, "2025").unwrap().unwrap().status, "draf");
}

#[test]
fn periode_terkunci_menolak_tulis_langsung() {
    let mut u = uji();
    u.awal();
    u.c.execute("UPDATE dataset_period SET status = 'diserahkan', locked = 1", []).unwrap();
    for sql in [
        "DELETE FROM record",
        "UPDATE record SET data_json = '{}'",
        "INSERT INTO record (dataset_id, period_value, unit_id, data_json) SELECT dataset_id, period_value, unit_id, '{}' FROM record LIMIT 1",
    ] {
        assert!(u.c.execute(sql, []).unwrap_err().to_string().contains("terkunci"), "{sql}");
    }
}

#[test]
fn paket_memuat_daftar_hanya_bila_terbuka() {
    let mut u = uji();
    u.awal();
    u.sampai("disetujui");
    let dir = std::env::temp_dir().join(format!("tabularium-bebas-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let buat = |u: &mut Uji| {
        let h = package_service::buat(&mut u.c, u.ds, "2025", &dir, "uji", |p, _| std::fs::write(p, "x").map_err(|e| e.to_string())).unwrap();
        std::fs::read_to_string(std::path::Path::new(&h.folder).join("daftar-baris.csv")).ok()
    };
    let isi = buat(&mut u).expect("daftar baris ada");
    assert!(isi.starts_with("periode,register,opd,jenis,kondisi,nilai\n") && isi.contains("2025,A003,Dinas B,Komputer,Baik,\n"), "{isi}");
    u.c.execute("UPDATE dataset_metadata SET access_class = 'terbatas'", []).unwrap();
    assert!(buat(&mut u).is_none());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn jalur_lain_menolak_dataset_baris_bebas() {
    let mut u = uji();
    let k = u.k;
    let v = variable_service::buat_variable(
        &mut u.c,
        BuatVariableInput {
            dataset_id: u.ds, name: "x".into(), code: "x".into(), concept: None, definition: None,
            data_type: "integer".into(), unit: None, is_required: None,
        },
        "uji",
    );
    assert!(v.unwrap_err().contains("direkap"));
    u.rekap("Total nilai", Some(k[4]), None).unwrap();
    assert!(kolom::arsipkan(&mut u.c, k[4], "uji").unwrap_err().contains("Total nilai"));
    assert!(kolom::arsipkan(&mut u.c, k[2], "uji").is_err(), "kolom rincian");
    assert!(ref_list_edit_service::hapus(&mut u.c, u.list, "uji").is_err());
    let id = rekap::daftar(&u.c, u.ds).unwrap().iter().find(|r| r.name == "Total nilai").unwrap().variable_id;
    rekap::arsipkan(&mut u.c, id, "uji").unwrap();
    assert_eq!(indicator_service::daftar(&u.c).unwrap().len(), 1);
    kolom::arsipkan(&mut u.c, k[4], "uji").unwrap();
}
