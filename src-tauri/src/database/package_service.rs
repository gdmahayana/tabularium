// SPDX-License-Identifier: AGPL-3.0-only
//! Paket serah data satu dataset-periode (PRD KF-05, KF-15).
//! Spesifikasi: `docs/spec/paket-serah-data.md`. Area berisiko: menulis berkas dan audit.
use crate::database::audit::{catat_audit, EntriAudit};
use crate::database::dataset_period_service::{self as dps, DatasetPeriod};
use crate::database::metadata_service::{self as ms, Pilihan};
use crate::database::{
    correction_service, dashboard_service, indicator_service, personal_service, quality_service, record_column_service, record_service,
    ref_list_service, sdi_service,
};
use crate::pdf::Pdf;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::Path;

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

#[derive(Debug, Clone, Serialize)]
pub struct BerkasPaket {
    pub nama: String,
    pub sha256: String,
    pub ukuran: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct HasilPaket {
    pub folder: String,
    pub berkas: Vec<BerkasPaket>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PaketTercatat {
    pub folder: String,
    pub data_version: i64,
    pub created_at: String,
}

/// Satu dataset-periode di halaman Paket serah data.
#[derive(Debug, Clone, Serialize)]
pub struct PeriodePaket {
    pub dataset_name: String,
    pub periode: DatasetPeriod,
    /// Bagian metadata yang belum lengkap; paket tidak bisa dibuat selama masih ada.
    pub metadata_kurang: usize,
    /// Klasifikasi terbatas atau tertutup: paket dibuat tanpa lembar input portal.
    pub dibatasi: bool,
    /// Kelompok rekap yang terlalu kecil pada data pribadi; operator diingatkan sebelum membuat paket.
    pub rekap_kecil: Vec<String>,
    /// Paket yang cocok dengan persetujuan terakhir.
    pub paket: Option<PaketTercatat>,
}

const DARI_PAKET: &str = "SELECT folder, data_version, created_at FROM data_package
    WHERE dataset_period_id = ?1 AND approval_transition_id =
        (SELECT max(id) FROM dataset_period_transition WHERE dataset_period_id = ?1 AND to_status = 'disetujui')
    ORDER BY id DESC LIMIT 1";

/// Paket yang dibuat setelah persetujuan terakhir. Paket dari persetujuan sebelumnya tidak berlaku
/// karena datanya bisa sudah berubah.
pub fn paket_berlaku(conn: &Connection, dataset_period_id: i64) -> Result<Option<PaketTercatat>, String> {
    conn.query_row(DARI_PAKET, [dataset_period_id], |r| {
        Ok(PaketTercatat { folder: r.get(0)?, data_version: r.get(1)?, created_at: r.get(2)? })
    })
    .optional()
    .map_err(err)
}

/// Dataset-periode yang sudah disetujui atau lebih, terbaru dulu.
pub fn daftar(conn: &Connection) -> Result<Vec<PeriodePaket>, String> {
    let mut hasil = Vec::new();
    for dp in dps::semua(conn)?.into_iter().filter(|p| dps::boleh_dipublikasikan(&p.status)) {
        hasil.push(PeriodePaket {
            dataset_name: nama_dataset(conn, dp.dataset_id)?.0,
            metadata_kurang: ms::kelengkapan(conn, dp.dataset_id)?.kekurangan.len(),
            dibatasi: ms::dibatasi(conn, &[dp.dataset_id])?,
            rekap_kecil: personal_service::rekap_kecil(conn, dp.dataset_id, &dp.period_value)?,
            paket: paket_berlaku(conn, dp.id)?,
            periode: dp,
        });
    }
    hasil.sort_by(|a, b| {
        b.periode.period_value.cmp(&a.periode.period_value).then(a.dataset_name.cmp(&b.dataset_name))
    });
    Ok(hasil)
}

fn nama_dataset(conn: &Connection, id: i64) -> Result<(String, String), String> {
    conn.query_row("SELECT name, COALESCE(domain, '') FROM dataset WHERE id = ?1", [id], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })
    .map_err(err)
}

fn sha256(isi: &[u8]) -> String {
    Sha256::digest(isi).iter().map(|b| format!("{b:02x}")).collect()
}

/// Nama aman untuk folder: huruf kecil, angka, dan tanda hubung.
fn slug(t: &str) -> String {
    let mut s = String::new();
    for c in t.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') {
            s.push('-');
        }
    }
    let s: String = s.trim_matches('-').chars().take(60).collect();
    if s.is_empty() { "dataset".into() } else { s }
}

fn csv(kepala: &[String], baris: &[Vec<Value>]) -> Vec<u8> {
    let sel = |t: &str| {
        if t.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", t.replace('"', "\"\""))
        } else {
            t.to_string()
        }
    };
    let mut keluar = kepala.iter().map(|k| sel(k)).collect::<Vec<_>>().join(",") + "\n";
    for b in baris {
        let isi: Vec<String> = b.iter().map(|v| sel(&teks(v))).collect();
        keluar.push_str(&(isi.join(",") + "\n"));
    }
    keluar.into_bytes()
}

fn teks(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        lain => lain.to_string(),
    }
}

/// Bilangan bulat tanpa ".0"; pecahan apa adanya.
fn angka(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9e15 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

// ── Tabel data ───────────────────────────────────────────────────────────────

struct Tabel {
    kepala: Vec<String>,
    baris: Vec<Vec<Value>>,
    /// Nilai wajib yang seharusnya ada (tanpa "tidak berlaku") dan yang terisi.
    wajib: usize,
    terisi: usize,
}

const STATUS_NILAI: [(&str, &str); 4] = [
    ("kosong", "Pemberi data tidak mengisi nilai."),
    ("tidak_berlaku", "Variabel ini tidak berlaku untuk baris tersebut."),
    ("tidak_diketahui", "Nilainya ada tetapi tidak diketahui."),
    ("belum_ada", "Belum ada catatan nilai untuk baris tersebut."),
];

fn tabel_data(conn: &Connection, dp: &DatasetPeriod) -> Result<Tabel, String> {
    let variabel: Vec<(i64, String, bool)> = conn
        .prepare(
            "SELECT id, code, is_required FROM variable
             WHERE dataset_id = ?1 AND archived_at IS NULL ORDER BY sort_order, id",
        )
        .map_err(err)?
        .query_map([dp.dataset_id], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)? != 0)))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let mut nilai: HashMap<(i64, i64), (String, Option<f64>, Option<String>)> = conn
        .prepare(
            "SELECT unit_id, variable_id, value_status, value_num, COALESCE(value_text, value_date)
             FROM observation WHERE dataset_id = ?1 AND period_value = ?2 AND dimension_value_id = 0",
        )
        .map_err(err)?
        .query_map(params![dp.dataset_id, dp.period_value], |r| {
            Ok(((r.get(0)?, r.get(1)?), (r.get(2)?, r.get(3)?, r.get(4)?)))
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let berdata: std::collections::HashSet<i64> = nilai.keys().map(|k| k.0).collect();
    let cakupan = quality_service::cakupan_dataset(conn, dp.dataset_id)?.unwrap_or_default();

    let list = ref_list_service::acuan(conn, dp.dataset_id)?.0;
    let mut st = conn
        .prepare(
            "SELECT u.id, COALESCE(u.code, ''), u.name, COALESCE(u.village_type, u.level),
                    COALESCE(CASE WHEN u.level = 'desa' THEN p.name END, ''),
                    u.valid_to IS NULL AND CASE ?1
                        WHEN 'desa_kelurahan' THEN u.level = 'desa'
                        WHEN 'desa' THEN u.level = 'desa' AND COALESCE(u.village_type, 'desa') <> 'kelurahan'
                        ELSE u.level = ?1 END
             FROM ref_unit u LEFT JOIN ref_unit p ON p.id = u.parent_id
             WHERE u.list_id = ?2
             ORDER BY COALESCE(u.code, ''), u.name, u.id",
        )
        .map_err(err)?;
    let units: Vec<(i64, [String; 4], bool)> = st
        .query_map(params![cakupan, list], |r| {
            Ok((r.get(0)?, [r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?], r.get(5)?))
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;

    // Kolom pengenal baris: lengkap untuk wilayah, kode dan nama untuk daftar lain, tidak ada
    // untuk dataset tanpa acuan.
    let pengenal: &[&str] = match ref_list_service::jenis(conn, list)?.as_str() {
        "wilayah" => &["kode_wilayah", "nama_wilayah", "jenis_wilayah", "kecamatan"],
        "tunggal" => &[],
        _ => &["kode", "nama"],
    };
    let mut kepala: Vec<String> = pengenal.iter().map(|k| k.to_string()).collect();
    kepala.push("periode".into());
    kepala.extend(variabel.iter().map(|v| v.1.clone()));
    let ada_wajib = variabel.iter().any(|v| v.2);
    let (mut wajib, mut terisi) = (0, 0);
    let mut baris = Vec::new();
    for (id, info, masuk) in units {
        if !masuk && !berdata.contains(&id) {
            continue;
        }
        let mut b: Vec<Value> = info.into_iter().take(pengenal.len()).map(Value::from).collect();
        b.push(json!(dp.period_value));
        for (vid, _, perlu) in &variabel {
            let (status, sel) = match nilai.remove(&(id, *vid)) {
                None => ("belum_ada".to_string(), json!("belum_ada")),
                Some((s, Some(n), _)) if s == "terisi" => (s, angka(n)),
                Some((s, _, Some(t))) if s == "terisi" => (s, json!(t)),
                Some((s, ..)) => (s.clone(), json!(s)),
            };
            if masuk && (*perlu || !ada_wajib) && status != "tidak_berlaku" {
                wajib += 1;
                terisi += (status == "terisi") as usize;
            }
            b.push(sel);
        }
        baris.push(b);
    }
    Ok(Tabel { kepala, baris, wajib, terisi })
}

/// Baris bebas satu periode, untuk paket yang klasifikasinya terbuka: (judul, isi, keterangan kolom).
type TabelBaris = (Vec<String>, Vec<Vec<Value>>, Vec<Value>);

fn tabel_baris(conn: &Connection, dp: &DatasetPeriod) -> Result<Option<TabelBaris>, String> {
    if !record_column_service::bebas(conn, dp.dataset_id)? {
        return Ok(None);
    }
    let h = record_service::halaman(conn, dp.dataset_id, &dp.period_value, "", 0, 0)?;
    let mut kepala = vec!["periode".to_string()];
    kepala.extend(h.kolom.iter().map(|k| k.code.clone()));
    let baris = h
        .baris
        .into_iter()
        .map(|b| std::iter::once(json!(dp.period_value)).chain(b.sel).collect())
        .collect();
    let keterangan = h
        .kolom
        .iter()
        .map(|k| {
            let tipe = match k.data_type.as_str() {
                "integer" => "Bilangan bulat",
                "decimal" => "Bilangan desimal",
                "date" => "Tanggal",
                "boolean" => "Ya/Tidak",
                "list" => "Pilihan dari daftar acuan",
                _ => "Teks",
            };
            json!([k.code, k.name, k.definition, tipe, k.unit])
        })
        .collect();
    Ok(Some((kepala, baris, keterangan)))
}

// ── Hasil pemeriksaan ────────────────────────────────────────────────────────

struct Pemeriksaan {
    ran_at: String,
    /// (aturan, wilayah, pesan, catatan)
    peringatan: Vec<Vec<String>>,
}

/// Hasil validasi yang diarsipkan saat data ini terakhir ditandai diperiksa.
fn pemeriksaan(conn: &Connection, dp: &DatasetPeriod) -> Result<Option<Pemeriksaan>, String> {
    let run: Option<(i64, String)> = conn
        .query_row(
            "SELECT id, ran_at FROM validation_run WHERE dataset_period_id = ?1 AND data_version = ?2
             ORDER BY id DESC LIMIT 1",
            params![dp.id, dp.version],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(err)?;
    let Some((run, ran_at)) = run else { return Ok(None) };
    let peringatan = conn
        .prepare(
            "SELECT COALESCE(u.name, 'Semua baris'), i.message, COALESCE(i.note, '')
             FROM validation_issue i LEFT JOIN ref_unit u ON u.id = i.unit_id
             WHERE i.run_id = ?1 ORDER BY i.id",
        )
        .map_err(err)?
        .query_map([run], |r| Ok(vec![r.get(0)?, r.get(1)?, r.get(2)?]))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    Ok(Some(Pemeriksaan { ran_at, peringatan }))
}

fn aturan_validasi(conn: &Connection, dataset_id: i64) -> Result<Vec<quality_service::Aturan>, String> {
    Ok(quality_service::daftar_aturan(conn, dataset_id)?.into_iter().filter(|a| a.active).collect())
}

fn tingkat_kualitas(t: &Tabel, p: &Option<Pemeriksaan>) -> String {
    let persen = if t.wajib == 0 { 0.0 } else { t.terisi as f64 * 100.0 / t.wajib as f64 };
    let mut s = format!(
        "Kelengkapan {}% ({} dari {} nilai wajib terisi)",
        quality_service::angka(persen),
        t.terisi,
        t.wajib
    );
    if let Some(p) = p {
        s.push_str(&format!(
            "; tanpa galat, {} peringatan bercatatan; diperiksa {}",
            p.peringatan.len(),
            &p.ran_at[..10.min(p.ran_at.len())]
        ));
    }
    s
}

// ── Metadata ─────────────────────────────────────────────────────────────────

/// (kunci JSON, judul kolom, nilai)
type Isian = Vec<(&'static str, &'static str, Value)>;

struct Metadata {
    kegiatan: Isian,
    dataset: Isian,
    variabel: Vec<Isian>,
    indikator: Vec<Isian>,
    /// (versi, tanggal, keterangan, oleh)
    riwayat: Vec<Vec<Value>>,
}

fn metadata(
    conn: &Connection,
    dp: &DatasetPeriod,
    mutu: &str,
    pilihan: &[Pilihan],
) -> Result<Metadata, String> {
    let ya = |b: bool| json!(if b { "Ya" } else { "Tidak" });
    let nama = |kind: &str, code: &Option<String>| -> Value {
        let Some(code) = code else { return Value::Null };
        json!(pilihan.iter().find(|p| p.kind == kind && p.code == *code).map_or(code, |p| &p.name))
    };
    let m = ms::ambil_dataset(conn, dp.dataset_id)?;
    let k = ms::daftar_kegiatan(conn)?
        .into_iter()
        .find(|k| k.id == m.activity_id)
        .ok_or("Kegiatan statistik dataset ini tidak ditemukan. Pilih lagi di Katalog, tab Metadata.")?;
    let tahun = dp.period_value.get(..4).unwrap_or(&dp.period_value).to_string();
    let vars = ms::daftar_variabel(conn, dp.dataset_id)?;
    let kegiatan: Isian = vec![
        ("judul", "Judul kegiatan", json!(k.title)),
        ("tahun", "Tahun kegiatan", json!(k.activity_year.clone().unwrap_or(tahun))),
        ("cara_pengumpulan", "Cara pengumpulan data", nama("cara_pengumpulan", &k.collection_way)),
        ("sektor", "Sektor kegiatan", json!(k.sector)),
        ("nomor_rekomendasi", "Nomor rekomendasi BPS", json!(k.recommendation_no)),
        ("penyelenggara", "Instansi penyelenggara", json!(k.organizer)),
        ("alamat", "Alamat penyelenggara", json!(k.organizer_address)),
        ("unit_penanggung_jawab", "Unit penanggung jawab", json!(k.responsible_unit)),
        ("penanggung_jawab_teknis", "Penanggung jawab teknis", json!(k.responsible_person)),
        ("latar_belakang", "Latar belakang", json!(k.background)),
        ("tujuan", "Tujuan", json!(k.objective)),
        ("jadwal", "Jadwal", json!(k.schedule)),
        ("frekuensi", "Frekuensi penyelenggaraan", json!(k.frequency)),
        ("cakupan_wilayah", "Cakupan wilayah", json!(k.coverage_area)),
        ("metode_pengumpulan", "Metode pengumpulan data", json!(k.collection_method)),
        ("sarana_pengumpulan", "Sarana pengumpulan data", json!(k.collection_tool)),
        ("unit_observasi", "Unit observasi", json!(k.observation_unit)),
        ("pemeriksaan_kualitas", "Metode pemeriksaan kualitas", json!(k.quality_control)),
        ("tingkat_penyajian", "Tingkat penyajian hasil", json!(k.presentation_level)),
        ("rencana_rilis", "Rencana rilis", json!(k.release_plan)),
        ("variabel", "Variabel yang dikumpulkan",
            json!(vars.iter().map(|v| v.name.as_str()).collect::<Vec<_>>().join("; "))),
    ];
    let dataset: Isian = vec![
        ("nama", "Nama dataset", json!(nama_dataset(conn, dp.dataset_id)?.0)),
        ("periode", "Periode data", json!(dp.period_value)),
        ("versi", "Versi data", json!(dp.version)),
        ("klaster", "Klaster (UU 28/2026 Pasal 23)", nama("klaster", &m.cluster)),
        ("klasifikasi", "Klasifikasi (Pasal 24)", nama("klasifikasi", &m.access_class)),
        ("jenis_data", "Jenis data (Pasal 25)", nama("jenis_data", &m.data_kind)),
        ("sumber", "Sumber data", json!(m.source)),
        ("waktu_pengumpulan", "Waktu pengumpulan", json!(m.collection_time)),
        ("metode_pengumpulan", "Metode pengumpulan", json!(k.collection_method)),
        ("cakupan_wilayah", "Cakupan wilayah", json!(k.coverage_area)),
        ("tingkat_kualitas", "Tingkat kualitas data", json!(mutu)),
        ("produsen", "Produsen data primer", json!(m.primary_producer)),
        ("pengompilasi", "Pengompilasi", json!(m.compiler)),
        ("jadwal_pemutakhiran", "Jadwal pemutakhiran", json!(m.update_schedule)),
        ("tahun_daftar_data", "Tahun Daftar Data", json!(m.data_list_year)),
        ("berita_acara", "Nomor berita acara Forum SDD", json!(m.data_list_ba_number)),
        ("tanggal_berita_acara", "Tanggal berita acara", json!(m.data_list_ba_date)),
    ];

    let aturan = aturan_validasi(conn, dp.dataset_id)?;
    let variabel = vars
        .iter()
        .map(|v| {
            let aturan_var: Vec<&str> = aturan
                .iter()
                .filter(|a| a.variable_id == Some(v.variable_id))
                .map(|a| a.judul.as_str())
                .collect();
            vec![
                ("nama", "Nama variabel", json!(v.name)),
                ("alias", "Alias", json!(v.alias.as_ref().unwrap_or(&v.code))),
                ("kode", "Kode kolom di data.csv", json!(v.code)),
                ("konsep", "Konsep", json!(v.concept)),
                ("definisi", "Definisi", json!(v.definition)),
                ("satuan", "Satuan", json!(v.unit)),
                ("referensi_pemilihan", "Referensi pemilihan", json!(v.selection_ref.as_ref().or(m.source.as_ref()))),
                ("referensi_waktu", "Referensi waktu",
                    json!(v.time_ref.clone().unwrap_or_else(|| format!("Periode {}", dp.period_value)))),
                ("tipe_data", "Tipe data", json!(match v.data_type.as_str() {
                    "integer" => "Integer",
                    "decimal" => "Float",
                    _ => "String",
                })),
                ("klasifikasi_isian", "Klasifikasi isian", json!(v.value_domain)),
                ("aturan_validasi", "Aturan validasi", json!(aturan_var.join("; "))),
                ("kalimat_pertanyaan", "Kalimat pertanyaan", json!(v.question_text)),
                ("akses_umum", "Dapat diakses umum", ya(v.is_public)),
            ]
        })
        .collect();

    let mut indikator = Vec::new();
    for id in ms::indikator_dataset(conn, dp.dataset_id)? {
        let i = indicator_service::ambil(conn, id)?;
        let mi = indicator_service::ambil_metadata(conn, id)?.unwrap_or_default();
        let mut pembangun = Vec::new();
        for v in &i.variables {
            let n: String = conn
                .query_row("SELECT name FROM variable WHERE id = ?1", [v.variable_id], |r| r.get(0))
                .map_err(err)?;
            if !pembangun.contains(&n) {
                pembangun.push(n);
            }
        }
        for h in &i.unit_counts {
            pembangun.push(ref_list_service::sebutan_hitungan(conn, h.list_id, &h.unit_kind)?);
        }
        indikator.push(vec![
            ("nama", "Nama indikator", json!(i.name)),
            ("konsep", "Konsep", json!(mi.concept)),
            ("definisi", "Definisi", json!(i.definition)),
            ("interpretasi", "Interpretasi", json!(i.interpretation)),
            ("metode", "Metode penghitungan", json!(mi.method_text.as_ref().unwrap_or(&i.formula))),
            ("ukuran", "Ukuran", nama("ukuran", &mi.measure)),
            ("satuan", "Satuan", json!(i.unit)),
            ("klasifikasi_penyajian", "Klasifikasi penyajian", json!(mi.presentation_classification)),
            ("komposit", "Indikator komposit", ya(mi.is_composite)),
            ("indikator_pembangun", "Indikator pembangun", json!(mi.builder_indicators)),
            ("variabel_pembangun", "Variabel pembangun", json!(pembangun.join("; "))),
            ("kegiatan_penghasil", "Kegiatan penghasil", json!(k.title)),
            ("level_estimasi", "Level estimasi", json!(mi.estimation_level)),
            ("akses_umum", "Dapat diakses umum", ya(mi.is_public)),
            ("dasar_hukum", "Dasar hukum", json!(mi.legal_basis)),
        ]);
    }

    let mut riwayat: Vec<Vec<Value>> = dps::riwayat(conn, dp.id)?
        .into_iter()
        .map(|t| vec![json!(t.version), json!(t.recorded_at), json!(format!("Status {}: {}", t.to_status, t.reason)), json!(t.actor_name)])
        .collect();
    for p in correction_service::riwayat(conn, dp.dataset_id, &dp.period_value)? {
        riwayat.push(vec![
            json!(p.data_version),
            json!(p.corrected_at),
            json!(format!("Perbaikan {} nilai: {}", p.items.len(), p.reason)),
            json!(p.corrected_by),
        ]);
    }
    riwayat.sort_by_key(|r| teks(&r[1]));
    Ok(Metadata { kegiatan, dataset, variabel, indikator, riwayat })
}

const KEPALA_RIWAYAT: [&str; 4] = ["Versi", "Waktu (UTC)", "Keterangan", "Oleh"];

fn metadata_json(m: &Metadata) -> Value {
    let objek = |i: &Isian| Value::Object(i.iter().map(|(k, _, v)| (k.to_string(), v.clone())).collect::<Map<_, _>>());
    json!({
        "format": "tabularium-metadata/1",
        "kegiatan": objek(&m.kegiatan),
        "dataset": objek(&m.dataset),
        "variabel": m.variabel.iter().map(objek).collect::<Vec<_>>(),
        "indikator": m.indikator.iter().map(objek).collect::<Vec<_>>(),
        "riwayat_perubahan": m.riwayat.iter().map(|r| json!({
            "versi": r[0], "waktu": r[1], "keterangan": r[2], "oleh": r[3],
        })).collect::<Vec<_>>(),
    })
}

fn metadata_lembar(m: &Metadata) -> Vec<Value> {
    let tegak = |nama: &str, i: &Isian| {
        json!({ "name": nama, "columns": ["Isian", "Nilai"],
                "rows": i.iter().map(|(_, l, v)| json!([l, v])).collect::<Vec<_>>() })
    };
    let datar = |nama: &str, d: &[Isian]| {
        json!({ "name": nama,
                "columns": d.first().map(|i| i.iter().map(|x| x.1).collect::<Vec<_>>()).unwrap_or_default(),
                "rows": d.iter().map(|i| i.iter().map(|x| x.2.clone()).collect::<Vec<_>>()).collect::<Vec<_>>() })
    };
    let mut l = vec![tegak("Dataset", &m.dataset), tegak("MS-Keg", &m.kegiatan), datar("MS-Var", &m.variabel)];
    if !m.indikator.is_empty() {
        l.push(datar("MS-Ind", &m.indikator));
    }
    l.push(json!({ "name": "Riwayat", "columns": KEPALA_RIWAYAT, "rows": m.riwayat }));
    l
}

// ── Lembar input portal ──────────────────────────────────────────────────────

/// Nilai agregat untuk diketik ke portal: tiap indikator untuk kabupaten dan kecamatan, dan
/// variabel yang dipetakan di Lembar Input SDI. Mengembalikan juga indikator yang ditahan karena
/// memakai dataset lain yang belum disetujui atau dibatasi.
fn lembar_portal(conn: &Connection, dp: &DatasetPeriod, m: &Metadata) -> Result<(Vec<u8>, Vec<String>), String> {
    let kepala = [
        "bidang", "sub_bidang", "kategori", "judul_kolom", "satuan", "periode", "kode_wilayah", "wilayah",
        "nilai", "status_nilai", "klaster", "klasifikasi", "jenis_data", "produsen", "sumber",
    ]
    .map(String::from);
    let ambil = |kunci: &str| m.dataset.iter().find(|i| i.0 == kunci).map_or(Value::Null, |i| i.2.clone());
    let ekor = [ambil("klaster"), ambil("klasifikasi"), ambil("jenis_data"), ambil("produsen"), ambil("sumber")];
    let (nama_ds, domain) = nama_dataset(conn, dp.dataset_id)?;
    // Pembulatan enam desimal menghilangkan sisa biner tanpa mengubah angka yang diketik.
    let bulat = |n: f64| angka((n * 1e6).round() / 1e6);

    type Peta = (String, String, String, String, String, f64);
    let peta = |jenis: &str, kode: &str| -> Result<Option<Peta>, String> {
        conn.query_row(
            "SELECT bidang, sub_bidang, kategori, judul_kolom, satuan_unit, unit_factor FROM portal_mapping
             WHERE source_type = ?1 AND source_ref = ?2 ORDER BY id LIMIT 1",
            [jenis, kode],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()
        .map_err(err)
    };
    let mut baris: Vec<Vec<Value>> = Vec::new();
    let mut tulis = |p: &Peta, kode: String, wilayah: String, nilai: Option<f64>, status: &str| {
        let mut b = vec![
            json!(p.0), json!(p.1), json!(p.2), json!(p.3), json!(p.4), json!(dp.period_value),
            json!(kode), json!(wilayah), nilai.map_or(Value::Null, |n| bulat(n * p.5)), json!(status),
        ];
        b.extend(ekor.iter().cloned());
        baris.push(b);
    };

    let mut ditahan = Vec::new();
    for id in ms::indikator_dataset(conn, dp.dataset_id)? {
        let i = indicator_service::ambil(conn, id)?;
        if indicator_service::ambil_metadata(conn, id)?.is_some_and(|x| !x.is_public) {
            continue;
        }
        let datasets = dashboard_service::dataset_indikator(conn, id)?;
        let mut boleh = !ms::dibatasi(conn, &datasets)?;
        for d in &datasets {
            boleh &= dps::ambil(conn, *d, &dp.period_value)?.is_some_and(|x| dps::boleh_dipublikasikan(&x.status));
        }
        if !boleh {
            ditahan.push(i.name);
            continue;
        }
        let p = peta("indicator", &i.code)?.unwrap_or_else(|| {
            (domain.clone(), String::new(), nama_ds.clone(), i.name.clone(), i.unit.clone().unwrap_or_default(), 1.0)
        });
        let hasil: Vec<(String, String, Option<f64>, String)> = conn
            .prepare(
                "SELECT COALESCE(u.code, ''), u.name, r.value_num, r.value_status
                 FROM indicator_result r JOIN ref_unit u ON u.id = r.region_id
                 WHERE r.indicator_id = ?1 AND r.period_value = ?2 AND u.level IN ('kabupaten','kecamatan','total','item')
                 ORDER BY u.level IN ('kecamatan','item'), COALESCE(u.code, ''), u.name",
            )
            .map_err(err)?
            .query_map(params![id, dp.period_value], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .map_err(err)?
            .collect::<Result<_, _>>()
            .map_err(err)?;
        for (kode, wilayah, n, status) in hasil {
            tulis(&p, kode, wilayah, n, &status);
        }
    }
    if let Some((kab, nama_kab)) = ref_list_service::total(conn, ref_list_service::acuan(conn, dp.dataset_id)?.0)? {
        let kode_kab: String = conn
            .query_row("SELECT COALESCE(code, '') FROM ref_unit WHERE id = ?1", [kab], |r| r.get(0))
            .map_err(err)?;
        for v in ms::daftar_variabel(conn, dp.dataset_id)?.iter().filter(|v| v.is_public) {
            if let Some(p) = peta("variable", &v.code)? {
                let (n, status, _) = sdi_service::nilai_variabel(conn, &v.code, &dp.period_value, kab)?;
                tulis(&p, kode_kab.clone(), nama_kab.clone(), n, &status);
            }
        }
    }
    Ok((csv(&kepala, &baris), ditahan))
}

// ── Laporan pemeriksaan ──────────────────────────────────────────────────────

/// Disusun menurut lima pokok pengawasan internal UU 28/2026 Pasal 102 ayat 4.
fn laporan(
    conn: &Connection,
    dp: &DatasetPeriod,
    m: &Metadata,
    mutu: &str,
    periksa: &Option<Pemeriksaan>,
    ditahan: &[String],
    hash_data: &str,
) -> Result<Vec<u8>, String> {
    let ds = |kunci: &str| m.dataset.iter().find(|i| i.0 == kunci).map(|i| teks(&i.2)).unwrap_or_default();
    let keg = |kunci: &str| m.kegiatan.iter().find(|i| i.0 == kunci).map(|i| teks(&i.2)).unwrap_or_default();
    let nama = ds("nama");
    let mut p = Pdf::baru(&format!("{nama}, periode {}, versi {}", dp.period_value, dp.version));
    p.judul("Laporan Hasil Pemeriksaan Data");
    p.pasangan(&[
        ("Dataset", nama),
        ("Periode dan versi", format!("{}, versi {}", dp.period_value, dp.version)),
        ("Kegiatan statistik", keg("judul")),
        ("Penyelenggara", keg("penyelenggara")),
        ("Produsen data primer", ds("produsen")),
        ("Klasifikasi", ds("klasifikasi")),
    ]);

    p.subjudul("1. Kualitas data");
    p.paragraf(&format!("{mutu}."));
    match periksa {
        None => p.paragraf(
            "Hasil pemeriksaan otomatis untuk versi ini tidak tersimpan karena data ditandai diperiksa \
             sebelum fitur pemeriksaan tersedia.",
        ),
        Some(x) if x.peringatan.is_empty() => p.paragraf("Tidak ada peringatan."),
        Some(x) => {
            p.paragraf("Peringatan dan catatan tindak lanjutnya:");
            p.tabel(&[0.22, 0.44, 0.34], &["Wilayah", "Temuan", "Catatan"], &x.peringatan);
        }
    }

    p.subjudul("2. Kesesuaian metodologi");
    p.pasangan(&[
        ("Cara pengumpulan", keg("cara_pengumpulan")),
        ("Metode", keg("metode_pengumpulan")),
        ("Sarana", keg("sarana_pengumpulan")),
        ("Cakupan wilayah", keg("cakupan_wilayah")),
    ]);
    let aturan: Vec<Vec<String>> = aturan_validasi(conn, dp.dataset_id)?
        .into_iter()
        .map(|a| vec![a.judul, if a.severity == "fail" { "Galat" } else { "Peringatan" }.into(), a.version.to_string()])
        .collect();
    p.paragraf("Aturan pemeriksaan yang berlaku:");
    p.tabel(&[0.7, 0.18, 0.12], &["Aturan", "Bila dilanggar", "Versi"], &aturan);

    p.subjudul("3. Keakuratan dan kemutakhiran");
    p.pasangan(&[
        ("Sumber", ds("sumber")),
        ("Waktu pengumpulan", ds("waktu_pengumpulan")),
        ("Jadwal pemutakhiran", ds("jadwal_pemutakhiran")),
    ]);
    p.paragraf("Riwayat status dan perbaikan:");
    let riwayat: Vec<Vec<String>> = m
        .riwayat
        .iter()
        .map(|r| {
            let waktu = teks(&r[1]);
            vec![teks(&r[0]), waktu.get(..10).unwrap_or(&waktu).to_string(), teks(&r[2]), teks(&r[3])]
        })
        .collect();
    p.tabel(&[0.08, 0.14, 0.56, 0.22], &["Versi", "Tanggal", "Keterangan", "Oleh"], &riwayat);

    p.subjudul("4. Kepatuhan Standar Data");
    p.paragraf(&format!(
        "Metadata wajib terisi untuk kegiatan, dataset, {} variabel, dan {} indikator. Klaster: {}. Jenis data: {}.{}",
        m.variabel.len(),
        m.indikator.len(),
        ds("klaster"),
        ds("jenis_data"),
        if ref_list_service::jenis(conn, ref_list_service::acuan(conn, dp.dataset_id)?.0)? == "wilayah" {
            " Kode wilayah mengikuti kode Kementerian Dalam Negeri."
        } else {
            ""
        }
    ));
    let saran = ms::kelengkapan(conn, dp.dataset_id)?.saran;
    if !saran.is_empty() {
        p.paragraf("Catatan kaidah nama indikator:");
        for s in saran {
            p.paragraf(&format!("• {s}"));
        }
    }
    if !ditahan.is_empty() {
        p.paragraf(&format!(
            "Tidak dimasukkan ke lembar input portal karena memakai dataset lain yang belum disetujui atau \
             dibatasi: {}.",
            ditahan.join("; ")
        ));
    }

    p.subjudul("5. Penerapan Standar Keamanan Data");
    p.paragraf(&format!(
        "Klasifikasi akses: {}. Keutuhan berkas dapat dicek dengan SHA-256 di manifest.json. SHA-256 data.csv: {hash_data}",
        ds("klasifikasi")
    ));

    p.subjudul("Persetujuan Walidata Pendukung");
    match dps::riwayat(conn, dp.id)?.into_iter().find(|t| t.to_status == "disetujui") {
        Some(t) => p.pasangan(&[
            ("Nama", t.actor_name),
            ("Jabatan", t.actor_position.unwrap_or_default()),
            ("Tanggal", t.decided_at.get(..10).unwrap_or(&t.decided_at).to_string()),
            ("Rujukan bukti", t.evidence_ref.unwrap_or_default()),
            ("Catatan", t.reason),
        ]),
        None => p.paragraf("Belum tercatat."),
    }
    Ok(p.selesai())
}

// ── Pembuatan ────────────────────────────────────────────────────────────────

/// Buat paket di subfolder baru dalam `induk`. `xlsx(berkas, lembar)` menulis satu buku kerja.
/// Isi ditulis ke folder sementara lalu diganti nama, sehingga paket tidak pernah setengah jadi.
pub fn buat(
    conn: &mut Connection,
    dataset_id: i64,
    period: &str,
    induk: &Path,
    oleh: &str,
    xlsx: impl Fn(&Path, &[Value]) -> Result<(), String>,
) -> Result<HasilPaket, String> {
    let dp = dps::ambil(conn, dataset_id, period)?.ok_or("Periode ini belum punya data.")?;
    if !dps::boleh_dipublikasikan(&dp.status) {
        return Err("Paket hanya bisa dibuat setelah data disetujui Walidata Pendukung. Catat persetujuannya di menu Persetujuan.".into());
    }
    ms::wajib_lengkap(conn, dataset_id)?;
    if !induk.is_dir() {
        return Err(format!("Folder tujuan tidak ditemukan: {}", induk.display()));
    }
    let persetujuan: i64 = conn
        .query_row(
            "SELECT max(id) FROM dataset_period_transition WHERE dataset_period_id = ?1 AND to_status = 'disetujui'",
            [dp.id],
            |r| r.get::<_, Option<i64>>(0),
        )
        .map_err(err)?
        .ok_or("Catatan persetujuan tidak ditemukan. Kembalikan ke draf lalu catat persetujuannya lagi.")?;
    // Angka di lembar input portal harus sesuai data yang disetujui.
    indicator_service::hitung_untuk_dataset(conn, dataset_id, period)?;

    let tabel = tabel_data(conn, &dp)?;
    let periksa = pemeriksaan(conn, &dp)?;
    let mutu = tingkat_kualitas(&tabel, &periksa);
    let meta = metadata(conn, &dp, &mutu, &ms::daftar_pilihan(conn)?)?;
    let data_csv = csv(&tabel.kepala, &tabel.baris);
    let hash_data = sha256(&data_csv);
    // Daftar barisnya hanya ikut bila datanya terbuka; selain itu cukup rekapnya.
    let dibatasi = ms::dibatasi(conn, &[dataset_id])?;
    let rincian = if dibatasi { None } else { tabel_baris(conn, &dp)? };
    let (portal, ditahan) = if dibatasi {
        (None, Vec::new())
    } else {
        let (isi, ditahan) = lembar_portal(conn, &dp, &meta)?;
        (Some(isi), ditahan)
    };
    let pdf = laporan(conn, &dp, &meta, &mutu, &periksa, &ditahan, &hash_data)?;
    let json_meta = serde_json::to_vec_pretty(&metadata_json(&meta)).map_err(|e| e.to_string())?;

    let (nama_ds, _) = nama_dataset(conn, dataset_id)?;
    let periode_slug = if period.is_empty() { "tanpa-periode".into() } else { slug(period) };
    let dasar = format!("{}_{periode_slug}_v{}", slug(&nama_ds), dp.version);
    let mut tujuan = induk.join(&dasar);
    let mut k = 2;
    while tujuan.exists() {
        tujuan = induk.join(format!("{dasar}-{k}"));
        k += 1;
    }
    let sementara = tempat_sementara(induk, &dasar)?;
    let hasil = (|| {
        let mut berkas = vec![("data.csv", data_csv), ("metadata.json", json_meta), ("laporan-pemeriksaan.pdf", pdf)];
        if let Some(isi) = portal {
            berkas.push(("lembar-input-portal.csv", isi));
        }
        if let Some((kepala, baris, _)) = &rincian {
            berkas.push(("daftar-baris.csv", csv(kepala, baris)));
        }
        for (nama, isi) in &berkas {
            std::fs::write(sementara.join(nama), isi).map_err(|e| format!("Gagal menulis {nama}: {e}"))?;
        }
        let mut lembar = vec![json!({ "name": "Data", "columns": tabel.kepala, "rows": tabel.baris })];
        if let Some((kepala, baris, kolom)) = &rincian {
            lembar.push(json!({ "name": "Daftar baris", "columns": kepala, "rows": baris }));
            lembar.push(json!({ "name": "Kolom daftar baris",
                                "columns": ["Kode", "Nama", "Definisi", "Tipe", "Satuan"], "rows": kolom }));
        }
        lembar.push(json!({ "name": "Keterangan", "columns": ["Kode", "Arti"],
                            "rows": STATUS_NILAI.map(|(k, a)| json!([k, a])) }));
        xlsx(&sementara.join("data.xlsx"), &lembar)?;
        xlsx(&sementara.join("metadata.xlsx"), &metadata_lembar(&meta))?;

        let mut daftar_berkas = Vec::new();
        for nama in ["data.csv", "data.xlsx", "metadata.xlsx", "metadata.json", "laporan-pemeriksaan.pdf", "lembar-input-portal.csv", "daftar-baris.csv"] {
            let lokasi = sementara.join(nama);
            if !lokasi.exists() {
                continue;
            }
            let isi = std::fs::read(&lokasi).map_err(|e| format!("Gagal membaca {nama}: {e}"))?;
            daftar_berkas.push(BerkasPaket { nama: nama.into(), sha256: sha256(&isi), ukuran: isi.len() });
        }
        let dibuat: String = conn
            .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| r.get(0))
            .map_err(err)?;
        let manifest = json!({
            "format": "tabularium-paket/1",
            "dataset": nama_ds, "periode": period, "versi_data": dp.version,
            "dibuat_pada": dibuat, "dibuat_oleh": oleh,
            "aturan_validasi": aturan_validasi(conn, dataset_id)?.iter()
                .map(|a| json!({ "id": a.id, "versi": a.version, "judul": a.judul })).collect::<Vec<_>>(),
            "berkas": daftar_berkas,
        });
        let manifest = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
        std::fs::write(sementara.join("manifest.json"), &manifest)
            .map_err(|e| format!("Gagal menulis manifest.json: {e}"))?;

        // Catat dulu di dalam transaksi; simpan hanya bila folder berhasil dipindah.
        let folder = tujuan.to_string_lossy().to_string();
        let tx = conn.transaction().map_err(err)?;
        tx.execute(
            "INSERT INTO data_package (dataset_period_id, approval_transition_id, data_version, folder,
                 data_hash, manifest_json, created_by, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![dp.id, persetujuan, dp.version, folder, hash_data, manifest, oleh, dibuat],
        )
        .map_err(err)?;
        let id = tx.last_insert_rowid();
        catat_audit(
            &tx,
            &EntriAudit {
                entity_type: "data_package",
                entity_id: id,
                dataset_id: Some(dataset_id),
                action: "create",
                field: None,
                old_value: None,
                new_value: Some(&folder),
                reason: Some(period),
                batch_id: None,
                changed_by: oleh,
            },
        )?;
        std::fs::rename(&sementara, &tujuan).map_err(|e| format!("Gagal menyelesaikan folder paket: {e}"))?;
        if let Err(e) = tx.commit() {
            let _ = std::fs::rename(&tujuan, &sementara);
            return Err(err(e));
        }
        Ok(HasilPaket { folder, berkas: daftar_berkas })
    })();
    if hasil.is_err() {
        let _ = std::fs::remove_dir_all(&sementara);
    }
    hasil
}

/// Folder kerja baru di sebelah tujuan, supaya penggantian nama tidak lintas disk.
fn tempat_sementara(induk: &Path, dasar: &str) -> Result<std::path::PathBuf, String> {
    for k in 0..100 {
        let p = induk.join(format!(".{dasar}.sementara-{k}"));
        match std::fs::create_dir(&p) {
            Ok(()) => return Ok(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Tidak bisa menulis di folder tujuan: {e}")),
        }
    }
    Err("Folder tujuan berisi terlalu banyak sisa pembuatan paket. Pilih folder lain.".into())
}

/// Catat paket tanpa menulis berkas, untuk tes status.
#[cfg(test)]
pub(crate) fn catat_uji(c: &mut Connection, dataset_id: i64, period: &str) {
    let dp = dps::ambil(c, dataset_id, period).unwrap().unwrap();
    c.execute(
        "INSERT INTO data_package (dataset_period_id, approval_transition_id, data_version, folder,
             data_hash, manifest_json, created_by, created_at)
         SELECT ?1, max(id), ?2, 'x', 'x', '{}', 'uji', 'x' FROM dataset_period_transition
         WHERE dataset_period_id = ?1 AND to_status = 'disetujui'",
        params![dp.id, dp.version],
    )
    .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::dataset_period_service::PindahStatusInput;
    use crate::database::indicator_service::{IndicatorInput, IndicatorVariabel};
    use crate::database::migrations;

    /// Data sintetis: 1 kabupaten, 1 kecamatan, 2 desa, 1 kelurahan.
    fn db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        migrations::configure(&c).unwrap();
        migrations::run_migrations(&mut c).unwrap();
        c.execute_batch(
            "INSERT INTO ref_unit (id, code, name, level, parent_id, village_type) VALUES
                 (1, '99.01', 'Kab Uji', 'kabupaten', NULL, NULL),
                 (2, '99.01.01', 'Satu', 'kecamatan', 1, NULL),
                 (4, '99.01.01.2002', 'Desa, Dua', 'desa', 2, 'desa'),
                 (3, '99.01.01.2001', 'Desa Satu', 'desa', 2, 'desa'),
                 (5, '99.01.01.1003', 'Lurah', 'desa', 2, 'kelurahan');
             INSERT INTO dataset (id, name, period_type, domain) VALUES (1, 'Kelompok Uji', 'tahunan', 'Pemberdayaan');
             INSERT INTO variable (id, dataset_id, name, code, data_type, is_required, sort_order, unit) VALUES
                 (1, 1, 'Jumlah', 'jumlah', 'integer', 1, 1, 'kelompok'),
                 (2, 1, 'Catatan', 'catatan', 'text', 0, 2, NULL);",
        )
        .unwrap();
        indicator_service::buat(&c, &IndicatorInput {
            code: "jumlah_kelompok".into(), name: "Jumlah Kelompok".into(), definition: None,
            interpretation: None, unit: Some("kelompok".into()), formula: "n".into(),
            aggregation_rule: None, unit_counts: vec![], variables: vec![IndicatorVariabel::jumlah(1, "n")],
        }).unwrap();
        let tx = c.transaction().unwrap();
        dps::pastikan(&tx, 1, "2026", "uji").unwrap();
        tx.execute_batch(
            "INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_num) VALUES
                 (1, 1, 3, '2026', 0), (1, 1, 4, '2026', 7);
             INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_status) VALUES
                 (1, 1, 5, '2026', 'tidak_berlaku');",
        )
        .unwrap();
        tx.commit().unwrap();
        ms::lengkapi_uji(&mut c, 1);
        c
    }

    fn pindah(c: &mut Connection, ke: &str) -> Result<DatasetPeriod, String> {
        dps::pindah(c, &PindahStatusInput {
            dataset_id: 1, period_value: "2026".into(), to_status: ke.into(), reason: "uji".into(),
            actor_name: Some("Peninjau".into()), actor_position: Some("Sekretaris".into()),
            decided_at: Some("2026-12-21".into()), evidence_ref: Some("ND/1".into()),
        }, "uji")
    }

    fn setujui(c: &mut Connection) {
        let h = quality_service::periksa(c, 1, "2026", "uji").unwrap();
        let keys: Vec<String> = h.temuan.into_iter().map(|t| t.key).collect();
        if !keys.is_empty() {
            quality_service::simpan_catatan(c, 1, "2026", &keys, "Sudah dicek", "uji").unwrap();
        }
        pindah(c, "diperiksa").unwrap();
        pindah(c, "disetujui").unwrap();
    }

    fn tulis_xlsx(p: &Path, l: &[Value]) -> Result<(), String> {
        std::fs::write(p, serde_json::to_vec(l).unwrap()).map_err(|e| e.to_string())
    }

    fn baca(h: &HasilPaket, nama: &str) -> String {
        String::from_utf8_lossy(&std::fs::read(Path::new(&h.folder).join(nama)).unwrap()).into_owned()
    }

    #[test]
    fn hanya_untuk_data_disetujui() {
        let mut c = db();
        let d = tempfile::tempdir().unwrap();
        assert!(buat(&mut c, 1, "2026", d.path(), "uji", tulis_xlsx).unwrap_err().contains("disetujui"));
        assert!(daftar(&c).unwrap().is_empty());
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0);
    }

    #[test]
    fn isi_paket_lengkap_dan_kosong_bukan_nol() {
        let mut c = db();
        setujui(&mut c);
        let d = tempfile::tempdir().unwrap();
        let h = buat(&mut c, 1, "2026", d.path(), "uji", tulis_xlsx).unwrap();
        assert!(h.folder.ends_with("kelompok-uji_2026_v1"), "{}", h.folder);
        assert_eq!(h.berkas.len(), 6);
        assert_eq!(
            baca(&h, "data.csv"),
            "kode_wilayah,nama_wilayah,jenis_wilayah,kecamatan,periode,jumlah,catatan\n\
             99.01.01.1003,Lurah,kelurahan,Satu,2026,tidak_berlaku,belum_ada\n\
             99.01.01.2001,Desa Satu,desa,Satu,2026,0,belum_ada\n\
             99.01.01.2002,\"Desa, Dua\",desa,Satu,2026,7,belum_ada\n"
        );
        let m: Value = serde_json::from_str(&baca(&h, "metadata.json")).unwrap();
        assert_eq!(m["dataset"]["klaster"], "Sosial");
        assert_eq!(m["dataset"]["tingkat_kualitas"].as_str().unwrap().split(';').next(),
            Some("Kelengkapan 100% (2 dari 2 nilai wajib terisi)"));
        assert_eq!(m["kegiatan"]["tahun"], "2026", "tahun kegiatan mengikuti periode data");
        assert_eq!(m["variabel"][0]["alias"], "jumlah");
        assert!(!m["riwayat_perubahan"].as_array().unwrap().is_empty());
        let portal = baca(&h, "lembar-input-portal.csv");
        assert!(portal.contains("Pemberdayaan,,Kelompok Uji,Jumlah Kelompok,kelompok,2026,99.01,Kab Uji,7,terisi,Sosial,Terbuka,"), "{portal}");
        assert_eq!(portal.lines().count(), 3, "kabupaten dan kecamatan saja");
        assert!(baca(&h, "laporan-pemeriksaan.pdf").starts_with("%PDF-1.4"));
        let manifest: Value = serde_json::from_str(&baca(&h, "manifest.json")).unwrap();
        assert_eq!(manifest["berkas"][0]["sha256"], sha256(baca(&h, "data.csv").as_bytes()));
        assert!(daftar(&c).unwrap()[0].paket.is_some());
    }

    #[test]
    fn dua_kali_dibuat_hash_sama_dan_paket_lama_tidak_ditimpa() {
        let mut c = db();
        setujui(&mut c);
        let d = tempfile::tempdir().unwrap();
        let a = buat(&mut c, 1, "2026", d.path(), "uji", tulis_xlsx).unwrap();
        let b = buat(&mut c, 1, "2026", d.path(), "uji", tulis_xlsx).unwrap();
        assert_ne!(a.folder, b.folder);
        for (x, y) in a.berkas.iter().zip(&b.berkas) {
            assert_eq!((&x.nama, &x.sha256), (&y.nama, &y.sha256));
        }
    }

    #[test]
    fn gagal_menulis_excel_tidak_meninggalkan_jejak() {
        let mut c = db();
        setujui(&mut c);
        let d = tempfile::tempdir().unwrap();
        assert!(buat(&mut c, 1, "2026", d.path(), "uji", |_, _| Err("rusak".into())).is_err());
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0);
        assert!(daftar(&c).unwrap()[0].paket.is_none());
    }

    #[test]
    fn paket_dari_persetujuan_lama_tidak_berlaku() {
        let mut c = db();
        setujui(&mut c);
        let d = tempfile::tempdir().unwrap();
        buat(&mut c, 1, "2026", d.path(), "uji", tulis_xlsx).unwrap();
        pindah(&mut c, "draf").unwrap();
        c.execute("UPDATE observation SET value_num = 8 WHERE unit_id = 4", []).unwrap();
        setujui(&mut c);
        assert!(daftar(&c).unwrap()[0].paket.is_none(), "versi sama, data berbeda");
        assert!(pindah(&mut c, "diserahkan").unwrap_err().contains("paket"));
        buat(&mut c, 1, "2026", d.path(), "uji", tulis_xlsx).unwrap();
        pindah(&mut c, "diserahkan").unwrap();
    }

    #[test]
    fn data_terbatas_tanpa_lembar_portal() {
        let mut c = db();
        c.execute("UPDATE dataset_metadata SET access_class = 'terbatas'", []).unwrap();
        setujui(&mut c);
        let d = tempfile::tempdir().unwrap();
        let h = buat(&mut c, 1, "2026", d.path(), "uji", tulis_xlsx).unwrap();
        assert!(!h.berkas.iter().any(|b| b.nama == "lembar-input-portal.csv"));
        assert!(daftar(&c).unwrap()[0].dibatasi);
    }

    #[test]
    fn indikator_lintas_dataset_yang_belum_disetujui_ditahan() {
        let mut c = db();
        c.execute_batch(
            "INSERT INTO dataset (id, name, period_type) VALUES (2, 'Lain', 'tahunan');
             INSERT INTO variable (id, dataset_id, name, code, data_type) VALUES (9, 2, 'X', 'x', 'integer');",
        )
        .unwrap();
        indicator_service::buat(&c, &IndicatorInput {
            code: "rasio".into(), name: "Rasio Campuran".into(), definition: None, interpretation: None,
            unit: Some("kali".into()), formula: "a / b".into(), aggregation_rule: None,
            unit_counts: vec![], variables: vec![IndicatorVariabel::jumlah(1, "a"), IndicatorVariabel::jumlah(9, "b")],
        }).unwrap();
        ms::lengkapi_uji(&mut c, 1);
        setujui(&mut c);
        let d = tempfile::tempdir().unwrap();
        let h = buat(&mut c, 1, "2026", d.path(), "uji", tulis_xlsx).unwrap();
        assert!(!baca(&h, "lembar-input-portal.csv").contains("Rasio Campuran"));
    }
}
