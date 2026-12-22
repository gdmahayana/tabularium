// SPDX-License-Identifier: AGPL-3.0-only
//! Uji pelindungan data pribadi. Semua nama dan nomor rekaan. Spesifikasi: `docs/spec/data-pribadi.md`.
use super::dataset_period_service as dps;
use super::models::{BuatDatasetInput, Dataset};
use super::record_column_service::{self as kolom, KolomInput};
use super::record_service::{self as rs, BarisInput, BerkasInput, PilihanImpor};
use super::recap_service::{self as rekap, RekapInput};
use super::{dataset_service, metadata_service as ms, migrations, package_service, personal_service as ps, quality_service, ref_list_service as rls};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::path::Path;

const NIP: &str = "RAHASIA-001";
const NAMA: &str = "Pegawai Rekaan Satu";

fn buka(path: Option<&Path>) -> Connection {
    let mut c = path.map_or_else(|| Connection::open_in_memory().unwrap(), |p| Connection::open(p).unwrap());
    migrations::configure(&c).unwrap();
    migrations::run_migrations(&mut c).unwrap();
    c
}

fn pegawai(c: &mut Connection, preset: bool) -> Dataset {
    let list = rls::buat(c, "OPD", &["Dinas A".into(), "Dinas B".into()], "uji").unwrap();
    let i = BuatDatasetInput {
        name: "Pegawai".into(),
        period_type: "tahunan".into(),
        list_id: Some(list),
        row_kind: Some("bebas".into()),
        row_noun: Some("pegawai".into()),
        row_preset: preset.then(|| "pegawai".into()),
        ..Default::default()
    };
    dataset_service::buat_dataset(c, i, "uji").unwrap()
}

fn id(c: &Connection, ds: i64, nama: &str) -> i64 {
    kolom::daftar(c, ds).unwrap().iter().find(|k| k.name == nama).unwrap().id
}

fn berkas(c: &Connection, ds: i64, periode: &str, rows: &[(&str, &str, &str, &str)]) -> BerkasInput {
    BerkasInput {
        dataset_id: ds,
        period_value: periode.into(),
        peta: [("nip", "NIP"), ("nama", "Nama"), ("opd", "OPD"), ("status", "Status kepegawaian")]
            .map(|(b, k)| (b.to_string(), id(c, ds, k)))
            .to_vec(),
        rows: rows.iter().map(|(a, b, o, s)| json!({ "nip": a, "nama": b, "opd": o, "status": s })).collect(),
        nomor: (1..=rows.len()).collect(),
    }
}

fn impor(c: &mut Connection, ds: i64, periode: &str, rows: &[(&str, &str, &str, &str)]) -> i64 {
    let b = berkas(c, ds, periode, rows);
    let p = PilihanImpor { perbarui: true, hapus_hilang: true, alasan: "uji".into(), buka_revisi: false };
    rs::impor(c, &b, &p, "uji").unwrap().batch_id
}

const AWAL: [(&str, &str, &str, &str); 3] = [
    (NIP, NAMA, "Dinas A", "PNS"),
    ("RAHASIA-002", "Pegawai Rekaan Dua", "Dinas A", "PPPK"),
    ("RAHASIA-003", "Pegawai Rekaan Tiga", "Dinas B", "PNS"),
];

/// Semua teks di semua tabel, kecuali yang dikecualikan.
fn tabel_memuat(c: &Connection, cari: &str) -> Vec<String> {
    let tabel: Vec<String> = c
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    tabel
        .into_iter()
        .filter(|t| {
            let mut s = c.prepare(&format!("SELECT * FROM \"{t}\"")).unwrap();
            let n = s.column_count();
            let mut r = s.query([]).unwrap();
            while let Some(b) = r.next().unwrap() {
                if (0..n).any(|i| matches!(b.get_ref(i).unwrap(), rusqlite::types::ValueRef::Text(t)
                    if String::from_utf8_lossy(t).contains(cari)))
                {
                    return true;
                }
            }
            false
        })
        .collect()
}

fn nilai(c: &Connection, periode: &str) -> Vec<(String, String, f64)> {
    c.prepare(
        "SELECT v.name, u.name, o.value_num FROM observation o JOIN variable v ON v.id = o.variable_id
         JOIN ref_unit u ON u.id = o.unit_id WHERE o.period_value = ?1 ORDER BY 1, 2",
    )
    .unwrap()
    .query_map([periode], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
    .unwrap()
    .collect::<Result<_, _>>()
    .unwrap()
}

fn baris(c: &Connection, ds: i64, periode: &str, nip: &str) -> i64 {
    c.query_row(
        "SELECT id FROM record WHERE dataset_id = ?1 AND period_value = ?2 AND record_key = ?3",
        params![ds, periode, nip],
        |r| r.get(0),
    )
    .unwrap()
}

#[test]
fn daftar_pegawai_siap_pakai() {
    let mut c = buka(None);
    let ds = pegawai(&mut c, true).id;
    let k: Vec<(String, bool)> = kolom::daftar(&c, ds).unwrap().into_iter().map(|k| (k.name, k.is_personal)).collect();
    assert_eq!(k[0], ("NIP".into(), true));
    assert!(k.contains(&("Nama".into(), true)) && k.contains(&("Golongan".into(), false)));
    assert_eq!(ms::ambil_dataset(&c, ds).unwrap().access_class.as_deref(), Some("terbatas"));
    impor(&mut c, ds, "2025", &AWAL);
    let n = nilai(&c, "2025");
    assert!(n.contains(&("Jumlah pegawai PNS".into(), "Dinas A".into(), 1.0)), "{n:?}");
    assert!(n.contains(&("Jumlah pegawai PPPK".into(), "Dinas B".into(), 0.0)), "{n:?}");
}

#[test]
fn isi_pribadi_hanya_ada_di_tabel_baris() {
    let mut c = buka(None);
    let ds = pegawai(&mut c, true).id;
    impor(&mut c, ds, "2025", &AWAL);
    impor(&mut c, ds, "2026", &AWAL[..1]);
    let ubah = BarisInput {
        dataset_id: ds,
        period_value: "2025".into(),
        id: Some(baris(&c, ds, "2025", NIP)),
        nilai: [(id(&c, ds, "Nama").to_string(), json!("Pegawai Rekaan Baru"))].into(),
        alasan: "salah ketik".into(),
        buka_revisi: false,
    };
    rs::simpan(&mut c, &ubah, "uji").unwrap();
    quality_service::periksa(&mut c, ds, "2025", "uji").unwrap();
    quality_service::periksa(&mut c, ds, "2026", "uji").unwrap();
    assert_eq!(tabel_memuat(&c, "RAHASIA"), ["record", "record_undo"]); // bekal impor 2026
    ps::buang_semua_bekal(&c).unwrap();
    assert_eq!(tabel_memuat(&c, "RAHASIA"), ["record"]);
    let baru: String = c
        .query_row("SELECT new_value FROM audit_log WHERE entity_type = 'record' AND action = 'update'", [], |r| r.get(0))
        .unwrap();
    let baru: Value = serde_json::from_str(&baru).unwrap();
    assert_eq!(baru[id(&c, ds, "Nama").to_string()], "(pribadi, diubah)");
    assert_eq!(baru[id(&c, ds, "NIP").to_string()], "(pribadi)");
    assert_eq!(baru[id(&c, ds, "Status kepegawaian").to_string()], "PNS");
}

#[test]
fn hanya_perubahan_terakhir_yang_bisa_dibatalkan() {
    let mut c = buka(None);
    let ds = pegawai(&mut c, true).id;
    let satu = impor(&mut c, ds, "2025", &AWAL);
    let dua = impor(&mut c, ds, "2025", &[(NIP, NAMA, "Dinas B", "PNS")]);
    assert!(rs::batalkan(&mut c, satu, "uji").unwrap_err().contains("perubahan terakhir"));
    // Impor periode lain, misalnya dari berkas yang sama, tidak menghalangi.
    let lain = impor(&mut c, ds, "2026", &AWAL);
    assert_eq!(rs::batalkan(&mut c, lain, "uji").unwrap(), 3);
    assert_eq!(rs::batalkan(&mut c, dua, "uji").unwrap(), 3);
    assert_eq!(rs::baca(&c, ds, "2025").unwrap().len(), 3);
    assert_eq!(c.query_row("SELECT count(*) FROM record_undo", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

fn setujui(c: &mut Connection, ds: i64, periode: &str) {
    ms::lengkapi_uji(c, ds);
    let kunci: Vec<String> =
        quality_service::periksa(c, ds, periode, "uji").unwrap().temuan.into_iter().map(|t| t.key).collect();
    quality_service::simpan_catatan(c, ds, periode, &kunci, "sudah dicek", "uji").unwrap();
    for ke in ["diperiksa", "disetujui"] {
        let i = dps::PindahStatusInput {
            dataset_id: ds,
            period_value: periode.into(),
            to_status: ke.into(),
            reason: "uji".into(),
            actor_name: Some("Peninjau".into()),
            actor_position: Some("Sekretaris".into()),
            decided_at: Some("2026-01-02".into()),
            evidence_ref: Some("ND/1".into()),
        };
        dps::pindah(c, &i, "uji").unwrap();
    }
}

#[test]
fn menghapus_orang_tidak_mengubah_rekap() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.sqlite");
    let mut c = buka(Some(&path));
    let ds = pegawai(&mut c, true).id;
    impor(&mut c, ds, "2024", &AWAL);
    impor(&mut c, ds, "2025", &AWAL);
    setujui(&mut c, ds, "2024");
    c.execute("UPDATE dataset_period SET status = 'diserahkan', locked = 1 WHERE period_value = '2024'", []).unwrap();
    let sebelum = nilai(&c, "2024");

    let r = baris(&c, ds, "2025", NIP);
    assert!(ps::hapus_orang(&mut c, ds, r, " ", "uji").is_err());
    let h = ps::hapus_orang(&mut c, ds, r, "permintaan yang bersangkutan", "uji").unwrap();
    assert_eq!((h.baris, h.periode), (2, vec!["2024".to_string(), "2025".to_string()]));
    assert!(tabel_memuat(&c, NIP).is_empty() && tabel_memuat(&c, NAMA).is_empty());
    assert_eq!(nilai(&c, "2024"), sebelum);
    // Tidak tersisa di berkas, termasuk catatan WAL.
    for f in std::fs::read_dir(dir.path()).unwrap() {
        let isi = std::fs::read(f.unwrap().path()).unwrap();
        assert!(!isi.windows(NIP.len()).any(|w| w == NIP.as_bytes()));
        assert!(!isi.windows(NAMA.len()).any(|w| w == NAMA.as_bytes()));
    }

    // Dihitung ulang pun rekapnya tetap, karena barisnya masih ada tanpa identitas.
    let lama = nilai(&c, "2025");
    impor(&mut c, ds, "2025", &AWAL[1..2]); // Pegawai 3 hilang dari berkas; yang terhapus tidak dianggap hilang
    let kini = nilai(&c, "2025");
    let cari = |n: &[(String, String, f64)], o: &str| n.iter().find(|x| x.0 == "Jumlah pegawai" && x.1 == o).map(|x| x.2);
    assert_eq!((cari(&lama, "Dinas A"), cari(&kini, "Dinas A"), cari(&kini, "Dinas B")), (Some(2.0), Some(2.0), None));
    let t = quality_service::periksa(&mut c, ds, "2025", "uji").unwrap().temuan;
    assert!(!t.iter().any(|t| t.severity == "fail"), "{t:?}");
    let i = BarisInput { dataset_id: ds, period_value: "2025".into(), id: Some(r), nilai: Default::default(), alasan: "x".into(), buka_revisi: false };
    assert!(rs::simpan(&mut c, &i, "uji").unwrap_err().contains("sudah dihapus"));
}

#[test]
fn pengecualian_kunci_tidak_membuka_jalan_lain() {
    let mut c = buka(None);
    let ds = pegawai(&mut c, true).id;
    impor(&mut c, ds, "2025", &AWAL);
    c.execute("UPDATE dataset_period SET status = 'diserahkan', locked = 1", []).unwrap();
    for sql in [
        "UPDATE record SET data_json = '{}'",
        "UPDATE record SET data_json = '{}', erased_at = 'x', period_value = '2030'",
        "UPDATE record SET erased_at = 'x', data_json = '{}', unit_id = (SELECT max(unit_id) FROM record) WHERE unit_id = (SELECT min(unit_id) FROM record)",
    ] {
        assert!(c.execute(sql, []).unwrap_err().to_string().contains("terkunci"), "{sql}");
    }
}

#[test]
fn menandai_kolom_yang_sudah_berisi() {
    let mut c = buka(None);
    let ds = pegawai(&mut c, false).id;
    for n in ["NIP", "Nama", "Status kepegawaian"] {
        kolom::simpan(&mut c, &KolomInput { dataset_id: ds, name: n.into(), data_type: "text".into(), is_key: n == "NIP", ..Default::default() }, "uji").unwrap();
    }
    let batch = impor(&mut c, ds, "2025", &AWAL);
    impor(&mut c, ds, "2026", &AWAL[..1]);
    quality_service::periksa(&mut c, ds, "2026", "uji").unwrap(); // menyebut pengenal yang hilang
    assert!(tabel_memuat(&c, "RAHASIA").contains(&"audit_log".to_string()));
    let tandai = |c: &mut Connection, n: &str, ya: bool| {
        let i = KolomInput {
            id: Some(id(c, ds, n)), dataset_id: ds, name: n.into(), data_type: "text".into(),
            is_key: n == "NIP", is_personal: ya, ..Default::default()
        };
        kolom::simpan(c, &i, "uji")
    };
    let n: i64 = c.query_row("SELECT count(*) FROM audit_log WHERE entity_type = 'record'", [], |r| r.get(0)).unwrap();
    tandai(&mut c, "NIP", true).unwrap();
    tandai(&mut c, "Nama", true).unwrap();
    assert_eq!(tabel_memuat(&c, "RAHASIA"), ["record"]);
    assert_eq!(tabel_memuat(&c, NAMA), ["record"]);
    assert_eq!(c.query_row("SELECT count(*) FROM audit_log WHERE entity_type = 'record'", [], |r| r.get::<_, i64>(0)).unwrap(), n);
    // Audit kembali tidak bisa diubah.
    assert!(c.execute("UPDATE audit_log SET reason = 'x'", []).is_err());
    assert!(rs::batalkan(&mut c, batch, "uji").is_err());
    assert!(tandai(&mut c, "Nama", false).unwrap_err().contains("tidak bisa dicabut"));
}

#[test]
fn data_pribadi_tidak_keluar() {
    let mut c = buka(None);
    let ds = pegawai(&mut c, true).id;
    impor(&mut c, ds, "2025", &AWAL);
    let mut m = ms::ambil_dataset(&c, ds).unwrap();
    m.access_class = Some("terbuka".into());
    assert!(ms::simpan_dataset(&mut c, &m, "uji").unwrap_err().contains("data pribadi"));
    let r = RekapInput {
        dataset_id: ds, name: "x".into(), measure: "count".into(), filter_column_id: Some(id(&c, ds, "Nama")),
        filter_value: Some(NAMA.into()), ..Default::default()
    };
    assert!(rekap::buat(&mut c, &r, "uji").unwrap_err().contains("ditandai pribadi"));
    let kecil = ps::rekap_kecil(&c, ds, "2025").unwrap();
    assert!(kecil.contains(&"Jumlah pegawai: Dinas A (2), Dinas B (1)".to_string()), "{kecil:?}");
}

#[test]
fn nip_yang_dibulatkan_excel_ditolak() {
    let mut c = buka(None);
    let ds = pegawai(&mut c, true).id;
    let mut b = berkas(&c, ds, "2025", &AWAL[..1]);
    b.rows[0]["nip"] = json!(900000000000000000i64);
    let h = rs::banding(&c, &b).unwrap();
    assert_eq!(h.jumlah_galat, 1);
    assert!(h.galat[0].contains("format kolomnya menjadi Teks"), "{:?}", h.galat);
}

#[test]
fn paket_hanya_memuat_rekap() {
    let mut c = buka(None);
    let ds = pegawai(&mut c, true).id;
    impor(&mut c, ds, "2025", &AWAL);
    setujui(&mut c, ds, "2025");
    assert!(!package_service::daftar(&c).unwrap()[0].rekap_kecil.is_empty());
    let dir = tempfile::tempdir().unwrap();
    let h = package_service::buat(&mut c, ds, "2025", dir.path(), "uji", |p, lembar| {
        std::fs::write(p, format!("{lembar:?}")).map_err(|e| e.to_string())
    })
    .unwrap();
    for f in std::fs::read_dir(h.folder).unwrap() {
        let f = f.unwrap().path();
        let isi = String::from_utf8_lossy(&std::fs::read(&f).unwrap()).into_owned();
        assert!(!isi.contains("RAHASIA") && !isi.contains("Pegawai Rekaan"), "{}", f.display());
    }
}
