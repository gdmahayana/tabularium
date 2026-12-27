// SPDX-License-Identifier: AGPL-3.0-only
//! Tauri Commands — jembatan antara frontend Svelte dan database Rust.
//!
//! Aturan:
//!   * Semua fungsi bertipe `#[tauri::command]` dan mengembalikan `Result<T, String>`.
//!   * Pesan error dalam bahasa Indonesia, siap ditampilkan langsung di UI.
//!   * State koneksi database dikelola lewat `tauri::State<DbState>`.
//!   * Frontend tidak pernah mengakses database langsung.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use rusqlite::Connection;
use tauri::State;

use crate::sidecar::Sidecar;
use serde_json::{json, Value};
use crate::database::import_service::{self, KomitImporInput};
use crate::database::{
    archive_service::{self, Arsip, DampakArsip},
    backup,
    dataset_service,
    migrations,
    models::{
        BuatDatasetInput, Dataset, Label,
        RefUnit, UbahDatasetInput, BuatVariableInput, Variable, UbahVariableInput,
    },
    unit_service,
    variable_service,
    indicator_service::{self, DampakIndikator, Indicator, IndicatorInput, IndicatorMetadata, HasilIndikator},
    label_service::{self, Label as LabelItem, EntitasSektoral},
    mapping_service::{self, Mapping, MappingInput},
    sdi_service::{self, SelLembar, TandaiSelInput, SubmissionInput, Submission, RingkasanLembar},
    export_service,
    institution_service::{self, ProfilInstansi, ProfilTersimpan},
    indeks_desa::{self, RingkasanStatus, StatusDesa, StatusTidakSesuai},
    dataset_period_service::{self, DatasetPeriod, PindahStatusInput, Transisi},
    dashboard_service::{self, DataBeranda, Widget, WidgetInput},
    quality_service::{self, Aturan, AturanInput, HasilPeriksa},
    metadata_service::{self, Kegiatan, Kelengkapan, MetadataDataset, MetadataVariabel, Pilihan},
    package_service::{self, HasilPaket, PeriodePaket},
    readiness_service::{self, SyaratPeriode},
    entry_service::{self, IsiInput},
    ref_list_service,
    ref_list_edit_service::{self, BarisInput, BarisKelola, Beda},
    region_reference,
    personal_service::{self, HasilHapusOrang},
    history_service::{self, HalamanRiwayat, Rincian, SaringanRiwayat, ZonaWaktu},
    recap_service::{self, Rekap, RekapInput},
    record_column_service::{self, Kolom, KolomInput},
    record_service::{self, BerkasInput, HalamanBaris, HasilBanding, HasilImpor, PilihanImpor},
    form_import_service::{self, Berkas, HasilIsian, LembarBaca},
    correction_service::{self, HasilPerbaikan, Perbaikan, PerbaikanInput},
    wilayah_seed,
};

// ============================================================
// STATE
// ============================================================

pub struct DbState {
    pub conn: Mutex<Connection>,
    pub db_path: PathBuf,
    pub backup_dir: PathBuf,
    pub sidecar: Option<Sidecar>,
}

impl DbState {
    pub fn buka(db_path: PathBuf, backup_dir: PathBuf, program_sidecar: &Path) -> Result<Self, String> {
        let mut conn = migrations::buka_dengan_cadangan(&db_path, &backup_dir)?;
        let sidecar = Sidecar::spawn(program_sidecar).ok();
        // Versi awal menanam wilayah Karangasem dengan kode yang salah (5108). Database yang masih
        // memuatnya diperbaiki; selain itu daftar wilayah sepenuhnya milik pengguna.
        match wilayah_seed::perbaiki_bila_perlu(&mut conn) {
            Ok(l) if l != wilayah_seed::LaporanWilayah::default() => eprintln!("Wilayah Karangasem: {l:?}"),
            Ok(_) => {}
            Err(e) => eprintln!("Data wilayah lama tidak dapat diperbaiki: {e}"),
        }
        // Dataset Indeks Desa dipasang atas permintaan pengguna. Bila sudah ada, variabel dan
        // indikator baru dari versi aplikasi ini ditambahkan.
        if let Err(e) = indeks_desa::perbarui(&mut conn, "sistem") {
            eprintln!("Dataset Indeks Desa tidak dapat diperbarui: {e}");
        }
        // Isi awal dasbor Beranda (sekali saja).
        if let Err(e) = dashboard_service::pastikan_bawaan(&conn) {
            eprintln!("Widget bawaan Beranda tidak dapat disiapkan: {e}");
        }
        Ok(Self { conn: Mutex::new(conn), db_path, backup_dir, sidecar })
    }
}

// ============================================================
// HELPER
// ============================================================

/// Nama sesi pengguna untuk audit. Tahap awal: single-user, nama tetap.
/// Tahap multi-user (Tahap 8): diganti dengan identitas dari sesi login.
const PENGGUNA: &str = "pengguna";

macro_rules! kunci {
    ($state:expr) => {
        $state.conn.lock()
            .map_err(|_| "Database sedang digunakan, coba beberapa saat lagi.".to_string())?
    };
}

// ============================================================
// DATASET
// ============================================================

#[tauri::command]
pub fn cmd_buat_dataset(
    state: State<DbState>,
    input: BuatDatasetInput,
) -> Result<Dataset, String> {
    let mut conn = kunci!(state);
    dataset_service::buat_dataset(&mut conn, input, PENGGUNA)
}

#[tauri::command]
pub fn cmd_ambil_dataset(
    state: State<DbState>,
    id: i64,
) -> Result<Dataset, String> {
    let conn = kunci!(state);
    dataset_service::ambil_dataset(&conn, id)
}

#[tauri::command]
pub fn cmd_daftar_dataset(state: State<DbState>) -> Result<Vec<Dataset>, String> {
    let conn = kunci!(state);
    dataset_service::daftar_dataset(&conn)
}

#[tauri::command]
pub fn cmd_ubah_dataset(
    state: State<DbState>,
    id: i64,
    input: UbahDatasetInput,
) -> Result<Dataset, String> {
    let mut conn = kunci!(state);
    dataset_service::ubah_dataset(&mut conn, id, input, PENGGUNA)
}

#[tauri::command]
pub fn cmd_hapus_dataset(
    state: State<DbState>,
    id: i64,
) -> Result<(), String> {
    let mut conn = kunci!(state);
    dataset_service::hapus_dataset(&mut conn, id, PENGGUNA)
}

// ============================================================
// VARIABLE
// ============================================================

#[tauri::command]
pub fn cmd_buat_variable(
    state: State<DbState>,
    input: BuatVariableInput,
) -> Result<Variable, String> {
    let mut conn = kunci!(state);
    variable_service::buat_variable(&mut conn, input, PENGGUNA)
}

#[tauri::command]
pub fn cmd_daftar_variable(
    state: State<DbState>,
    dataset_id: i64,
) -> Result<Vec<Variable>, String> {
    let conn = kunci!(state);
    variable_service::daftar_variable(&conn, dataset_id)
}

#[tauri::command]
pub fn cmd_ubah_variable(
    state: State<DbState>,
    id: i64,
    input: UbahVariableInput,
) -> Result<Variable, String> {
    let mut conn = kunci!(state);
    variable_service::ubah_variable(&mut conn, id, input, PENGGUNA)
}

#[tauri::command]
pub fn cmd_arsipkan_variable(
    state: State<DbState>,
    id: i64,
) -> Result<(), String> {
    let mut conn = kunci!(state);
    variable_service::arsipkan_variable(&mut conn, id, PENGGUNA)
}

#[tauri::command]
pub fn cmd_atur_urutan_variable(
    state: State<DbState>,
    dataset_id: i64,
    urutan_id: Vec<i64>,
) -> Result<(), String> {
    let mut conn = kunci!(state);
    variable_service::atur_urutan_variable(&mut conn, dataset_id, urutan_id, PENGGUNA)
}

// ============================================================
// WILAYAH
// ============================================================

#[tauri::command]
pub fn cmd_daftar_unit(
    state: State<DbState>,
    level: String,
) -> Result<Vec<RefUnit>, String> {
    let conn = kunci!(state);
    unit_service::daftar_unit(&conn, &level)
}

#[tauri::command]
pub fn cmd_daftar_anak_unit(
    state: State<DbState>,
    parent_id: i64,
) -> Result<Vec<RefUnit>, String> {
    let conn = kunci!(state);
    unit_service::daftar_anak(&conn, parent_id)
}

#[tauri::command]
pub fn cmd_impor_wilayah_csv(
    state: State<DbState>,
    isi_csv: String,
) -> Result<usize, String> {
    let baris = unit_service::parse_csv_wilayah(&isi_csv)?;
    let jumlah = baris.len();
    let mut conn = kunci!(state);
    unit_service::impor_wilayah(&mut conn, baris, PENGGUNA)?;
    hitung_ulang(&conn);
    Ok(jumlah)
}

// ============================================================
// AUDIT
// ============================================================

/// Riwayat perubahan per peristiwa, terbaru dulu. `sebelum` untuk memuat halaman berikutnya.
#[tauri::command]
pub fn cmd_riwayat_perubahan(
    state: State<DbState>,
    saringan: SaringanRiwayat,
    sebelum: Option<i64>,
) -> Result<HalamanRiwayat, String> {
    let conn = kunci!(state);
    history_service::daftar(&conn, &saringan, sebelum, 50)
}

#[tauri::command]
pub fn cmd_rincian_perubahan(state: State<DbState>, id_awal: i64, id: i64, kunci: String) -> Result<Rincian, String> {
    let conn = kunci!(state);
    history_service::rincian(&conn, id_awal, id, &kunci)
}

/// Mengembalikan jumlah perubahan yang tercetak.
#[tauri::command]
pub fn cmd_cetak_riwayat(
    state: State<DbState>,
    saringan: SaringanRiwayat,
    keterangan: Vec<(String, String)>,
    zona: ZonaWaktu,
    path: String,
) -> Result<usize, String> {
    let (isi, n) = {
        let conn = kunci!(state);
        history_service::cetak(&conn, &saringan, &keterangan, &zona)?
    };
    std::fs::write(&path, isi)
        .map_err(|e| format!("PDF tidak dapat disimpan: {e}. Tutup berkasnya bila sedang dibuka, atau pilih folder lain."))?;
    Ok(n)
}

// ============================================================
// LABEL
// ============================================================

#[tauri::command]
pub fn cmd_daftar_label(state: State<DbState>) -> Result<Vec<Label>, String> {
    let conn = kunci!(state);
    let mut stmt = conn.prepare(
        "SELECT id,name,description FROM label ORDER BY name",
    ).map_err(|e| format!("Gagal membaca daftar label: {e}"))?;
    let rows = stmt.query_map([], |r| Ok(Label {
        id: r.get(0)?, name: r.get(1)?, description: r.get(2)?,
    })).map_err(|e| format!("Gagal membaca label: {e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Gagal membaca label: {e}"))
}

#[tauri::command]
pub fn cmd_tambah_label_dataset(
    state: State<DbState>,
    dataset_id: i64,
    label_id: i64,
) -> Result<(), String> {
    let conn = kunci!(state);
    conn.execute(
        "INSERT OR IGNORE INTO dataset_label (dataset_id,label_id) VALUES (?1,?2)",
        rusqlite::params![dataset_id, label_id],
    ).map_err(|e| format!("Gagal menambah label dataset: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn cmd_hapus_label_dataset(
    state: State<DbState>,
    dataset_id: i64,
    label_id: i64,
) -> Result<(), String> {
    let conn = kunci!(state);
    conn.execute(
        "DELETE FROM dataset_label WHERE dataset_id=?1 AND label_id=?2",
        rusqlite::params![dataset_id, label_id],
    ).map_err(|e| format!("Gagal menghapus label dataset: {e}"))?;
    Ok(())
}

#[tauri::command]
pub fn cmd_label_dataset(
    state: State<DbState>,
    dataset_id: i64,
) -> Result<Vec<Label>, String> {
    let conn = kunci!(state);
    let mut stmt = conn.prepare(
        "SELECT l.id,l.name,l.description FROM label l
         JOIN dataset_label dl ON dl.label_id=l.id
         WHERE dl.dataset_id=?1 ORDER BY l.name",
    ).map_err(|e| format!("Gagal membaca label dataset: {e}"))?;
    let rows = stmt.query_map([dataset_id], |r| Ok(Label {
        id: r.get(0)?, name: r.get(1)?, description: r.get(2)?,
    })).map_err(|e| format!("Gagal membaca label dataset: {e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Gagal membaca label dataset: {e}"))
}

// ============================================================
// BACKUP & RESTORE
// ============================================================

#[tauri::command]
pub fn cmd_buat_backup(state: State<DbState>) -> Result<String, String> {
    let conn = kunci!(state);
    let path = backup::buat_backup(&conn, &state.backup_dir)?;
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn cmd_daftar_backup(state: State<DbState>) -> Result<Vec<String>, String> {
    let list = backup::daftar_backup(&state.backup_dir)?;
    Ok(list.iter().map(|p| p.to_string_lossy().to_string()).collect())
}

#[tauri::command]
pub fn cmd_restore_backup(
    state: State<DbState>,
    backup_path: String,
) -> Result<(), String> {
    // Koneksi harus dilepas sementara — kunci mutex, lakukan restore,
    // lalu buka koneksi baru dan ganti isi Mutex.
    let backup_path = PathBuf::from(backup_path);
    if !backup_path.exists() {
        return Err(format!("Berkas cadangan tidak ditemukan: {}", backup_path.display()));
    }
    let mut conn = kunci!(state);
    // Jalankan restore ke db_path; conn masih terbuka tapi backup API
    // membuka koneksi src/dst sendiri — aman karena WAL aktif.
    backup::restore_dari_backup(&backup_path, &state.db_path, &state.backup_dir)?;
    // Reload koneksi agar cache query Rust mengacu ke data yang baru.
    *conn = migrations::open_and_migrate(&state.db_path)?;
    Ok(())
}

// ============================================================
// DAFTARKAN SEMUA COMMANDS KE TAURI BUILDER
// ============================================================

/// Panggil fungsi ini di `lib.rs` untuk mendaftarkan semua commands.
pub fn daftarkan(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder.invoke_handler(tauri::generate_handler![
        cmd_buat_dataset,
        cmd_ambil_dataset,
        cmd_daftar_dataset,
        cmd_ubah_dataset,
        cmd_hapus_dataset,
        cmd_buat_variable,
        cmd_daftar_variable,
        cmd_ubah_variable,
        cmd_arsipkan_variable,
        cmd_atur_urutan_variable,
        cmd_daftar_unit,
        cmd_daftar_anak_unit,
        cmd_impor_wilayah_csv,
        cmd_riwayat_perubahan,
        cmd_rincian_perubahan,
        cmd_cetak_riwayat,
        cmd_daftar_label,
        cmd_tambah_label_dataset,
        cmd_hapus_label_dataset,
        cmd_label_dataset,
        cmd_buat_backup,
        cmd_daftar_backup,
        cmd_restore_backup,
    ])
}
// ============================================================
// SIDECAR — IMPOR FILE
// ============================================================

#[tauri::command]
pub fn cmd_inspeksi_file(state: State<DbState>, path: String) -> Result<Value, String> {
    match &state.sidecar {
        None => Err("Sidecar tidak tersedia. Impor Excel tidak dapat dijalankan.".to_string()),
        Some(sc) => sc.call("inspect_file", json!({"path": path})),
    }
}

#[tauri::command]
pub fn cmd_baca_tabel(
    state: State<DbState>,
    path: String,
    sheet: String,
    out_dir: Option<String>,
    semua_baris: Option<bool>,
) -> Result<Value, String> {
    match &state.sidecar {
        None => Err("Sidecar tidak tersedia. Impor Excel tidak dapat dijalankan.".to_string()),
        Some(sc) => sc.call("read_table", json!({
            "path": path,
            "sheet": sheet,
            "out_dir": out_dir,
            "keep_skipped": semua_baris.unwrap_or(false),
        })),
    }
}

// ============================================================
// IMPOR — COMMIT DAN UNDO
// ============================================================

#[tauri::command]
pub fn cmd_buat_sesi_impor(
    state: State<DbState>,
    dataset_id: i64,
    source_name: String,
    source_sheet: Option<String>,
    period_value: String,
) -> Result<i64, String> {
    let conn = kunci!(state);
    import_service::buat_sesi_impor(
        &conn, dataset_id, &source_name,
        source_sheet.as_deref(), &period_value, PENGGUNA,
    )
}

#[tauri::command]
pub fn cmd_simpan_staging(
    state: State<DbState>,
    session_id: i64,
    rows: Vec<serde_json::Value>,
) -> Result<usize, String> {
    let conn = kunci!(state);
    import_service::simpan_staging_rows(&conn, session_id, &rows)
}

#[tauri::command]
pub fn cmd_simpan_unit_match(
    state: State<DbState>,
    session_id: i64,
    matches: Vec<serde_json::Value>,
) -> Result<(), String> {
    let conn = kunci!(state);
    import_service::simpan_unit_match(&conn, session_id, &matches)
}

#[tauri::command]
pub fn cmd_komit_impor(
    state: State<DbState>,
    session_id: i64,
    dataset_id: i64,
    period_value: String,
    rows: Vec<serde_json::Value>,
    col_variable_map: Vec<(String, i64, i64)>,
    col_unit_wilayah: String,
) -> Result<serde_json::Value, String> {
    let mut conn = kunci!(state);
    let periode = period_value.clone();
    let hasil = import_service::komit_impor(&mut conn, KomitImporInput {
        session_id, dataset_id, period_value, rows,
        col_variable_map, col_unit_wilayah,
    }, PENGGUNA)?;
    // Indikator dihitung otomatis setiap impor selesai. Gagal hitung tidak membatalkan impor;
    // hasilnya tetap bertanda usang dan bisa dihitung ulang dari Beranda.
    let dihitung = match indicator_service::hitung_untuk_dataset(&conn, dataset_id, &periode) {
        Ok(n) => n,
        Err(e) => { eprintln!("Indikator belum terhitung setelah impor: {e}"); 0 }
    };
    Ok(serde_json::json!({
        "batch_id": hasil.batch_id,
        "inserted": hasil.inserted,
        "skipped":  hasil.skipped,
        "berbeda":  hasil.berbeda,
        "indikator_dihitung": dihitung,
    }))
}

#[tauri::command]
pub fn cmd_undo_batch(
    state: State<DbState>,
    batch_id: i64,
) -> Result<i64, String> {
    let mut conn = kunci!(state);
    import_service::undo_batch(&mut conn, batch_id, PENGGUNA)
}

#[tauri::command]
pub fn cmd_validasi_impor(
    state: State<DbState>,
    session_id: i64,
    dataset_id: i64,
    col_variable_map: Vec<(String, i64, String)>,
    col_unit_wilayah: String,
    period_value: String,
) -> Result<serde_json::Value, String> {
    let conn = kunci!(state);
    use crate::database::validation_service;
    let hasil = validation_service::jalankan_validasi(
        &conn, session_id, dataset_id,
        &col_variable_map, &col_unit_wilayah, &period_value,
    )?;
    let issues: Vec<_> = hasil.issues.iter().map(|x| serde_json::json!({
        "row_no":   x.row_no,
        "unit_ref": x.unit_ref,
        "severity": x.severity,
        "message":  x.message,
    })).collect();
    Ok(serde_json::json!({
        "result":  hasil.result,
        "run_id":  hasil.run_id,
        "issues":  issues,
    }))
}

// ============================================================
// KUALITAS DATA (KF-07 sampai KF-10) DAN PERBAIKAN DATA
// ============================================================

#[tauri::command]
pub fn cmd_periksa_kualitas(
    state: State<DbState>,
    dataset_id: i64,
    period_value: String,
) -> Result<HasilPeriksa, String> {
    let mut conn = kunci!(state);
    quality_service::periksa(&mut conn, dataset_id, &period_value, PENGGUNA)
}

#[tauri::command]
pub fn cmd_simpan_catatan_temuan(
    state: State<DbState>,
    dataset_id: i64,
    period_value: String,
    keys: Vec<String>,
    note: String,
) -> Result<(), String> {
    let mut conn = kunci!(state);
    quality_service::simpan_catatan(&mut conn, dataset_id, &period_value, &keys, &note, PENGGUNA)
}

#[tauri::command]
pub fn cmd_daftar_aturan(state: State<DbState>, dataset_id: i64) -> Result<Vec<Aturan>, String> {
    let conn = kunci!(state);
    quality_service::daftar_aturan(&conn, dataset_id)
}

#[tauri::command]
pub fn cmd_simpan_aturan(state: State<DbState>, input: AturanInput) -> Result<i64, String> {
    let mut conn = kunci!(state);
    quality_service::simpan_aturan(&mut conn, &input, PENGGUNA)
}

#[tauri::command]
pub fn cmd_atur_aturan_aktif(
    state: State<DbState>,
    id: i64,
    active: bool,
    reason: String,
) -> Result<(), String> {
    let mut conn = kunci!(state);
    quality_service::atur_aktif(&mut conn, id, active, &reason, PENGGUNA)
}

#[tauri::command]
pub fn cmd_hapus_aturan(state: State<DbState>, id: i64, reason: String) -> Result<(), String> {
    let mut conn = kunci!(state);
    quality_service::hapus_aturan(&mut conn, id, &reason, PENGGUNA)
}

#[tauri::command]
pub fn cmd_tabel_perbaikan(
    state: State<DbState>,
    dataset_id: i64,
    period_value: String,
) -> Result<serde_json::Value, String> {
    let conn = kunci!(state);
    correction_service::tabel(&conn, dataset_id, &period_value)
}

#[tauri::command]
pub fn cmd_simpan_perbaikan(
    state: State<DbState>,
    input: PerbaikanInput,
) -> Result<HasilPerbaikan, String> {
    let mut conn = kunci!(state);
    let hasil = correction_service::simpan(&mut conn, &input, PENGGUNA)?;
    // Sama seperti impor: gagal hitung tidak membatalkan perbaikan, hasil lama tetap bertanda usang.
    if let Err(e) = indicator_service::hitung_untuk_dataset(&conn, input.dataset_id, &input.period_value) {
        eprintln!("Indikator belum terhitung setelah perbaikan: {e}");
    }
    Ok(hasil)
}

#[tauri::command]
pub fn cmd_riwayat_perbaikan(
    state: State<DbState>,
    dataset_id: i64,
    period_value: String,
) -> Result<Vec<Perbaikan>, String> {
    let conn = kunci!(state);
    correction_service::riwayat(&conn, dataset_id, &period_value)
}

// ============================================================
// INDICATOR
// ============================================================

#[tauri::command]
pub fn cmd_buat_indicator(
    state: State<DbState>,
    input: IndicatorInput,
) -> Result<i64, String> {
    let conn = kunci!(state);
    let id = indicator_service::buat(&conn, &input)?;
    hitung_tersedia(&conn, id);
    Ok(id)
}

/// Indikator baru langsung dihitung. Gagal hitung tidak
/// membatalkan penyimpanannya.
fn hitung_tersedia(conn: &rusqlite::Connection, id: i64) {
    if let Err(e) = indicator_service::hitung_periode_tersedia(conn, id) {
        eprintln!("Indikator belum terhitung setelah disimpan: {e}");
    }
}

#[tauri::command]
pub fn cmd_ambil_indicator(
    state: State<DbState>,
    id: i64,
) -> Result<Indicator, String> {
    let conn = kunci!(state);
    indicator_service::ambil(&conn, id)
}

#[tauri::command]
pub fn cmd_daftar_indicator(state: State<DbState>) -> Result<Vec<Indicator>, String> {
    let conn = kunci!(state);
    indicator_service::daftar(&conn)
}

#[tauri::command]
pub fn cmd_ubah_indicator(
    state: State<DbState>,
    id: i64,
    input: IndicatorInput,
    alasan: Option<String>,
) -> Result<(), String> {
    let mut conn = kunci!(state);
    indicator_service::ubah(&mut conn, id, &input, alasan.as_deref(), PENGGUNA)
}

/// Periode yang hasilnya akan berubah bila indikator disimpan seperti ini; tidak ada yang tersimpan.
#[tauri::command]
pub fn cmd_dampak_indicator(state: State<DbState>, id: i64, input: IndicatorInput) -> Result<DampakIndikator, String> {
    let mut conn = kunci!(state);
    indicator_service::dampak(&mut conn, id, &input)
}

#[tauri::command]
pub fn cmd_arsipkan_indicator(
    state: State<DbState>,
    id: i64,
) -> Result<(), String> {
    let mut conn = kunci!(state);
    archive_service::arsipkan_indikator(&mut conn, id, PENGGUNA)
}

// ============================================================
// ARSIP
// ============================================================

#[tauri::command]
pub fn cmd_daftar_arsip(state: State<DbState>) -> Result<Arsip, String> {
    let conn = kunci!(state);
    archive_service::daftar(&conn)
}

#[tauri::command]
pub fn cmd_dampak_arsip_dataset(state: State<DbState>, id: i64) -> Result<DampakArsip, String> {
    let conn = kunci!(state);
    archive_service::dampak_dataset(&conn, id)
}

#[tauri::command]
pub fn cmd_dampak_arsip_indikator(state: State<DbState>, id: i64) -> Result<DampakArsip, String> {
    let conn = kunci!(state);
    archive_service::dampak_indikator(&conn, id)
}

#[tauri::command]
pub fn cmd_arsipkan_dataset(state: State<DbState>, id: i64) -> Result<(), String> {
    let mut conn = kunci!(state);
    archive_service::arsipkan_dataset(&mut conn, id, PENGGUNA)
}

#[tauri::command]
pub fn cmd_pulihkan_dataset(state: State<DbState>, id: i64) -> Result<(), String> {
    let mut conn = kunci!(state);
    archive_service::pulihkan_dataset(&mut conn, id, PENGGUNA)
}

/// Pulihkan indikator, lalu hitung periode yang datanya masuk selama indikator diarsipkan.
#[tauri::command]
pub fn cmd_pulihkan_indikator(state: State<DbState>, id: i64) -> Result<(), String> {
    let mut conn = kunci!(state);
    archive_service::pulihkan_indikator(&mut conn, id, PENGGUNA)?;
    hitung_tersedia(&conn, id);
    Ok(())
}

#[tauri::command]
pub fn cmd_hitung_indicator(
    state: State<DbState>,
    indicator_id: i64,
    period: String,
) -> Result<usize, String> {
    let conn = kunci!(state);
    indicator_service::hitung(&conn, indicator_id, &period)
}

#[tauri::command]
pub fn cmd_hasil_indicator(
    state: State<DbState>,
    indicator_id: i64,
    period: String,
) -> Result<Vec<HasilIndikator>, String> {
    let conn = kunci!(state);
    indicator_service::hasil(&conn, indicator_id, &period)
}

#[tauri::command]
pub fn cmd_jumlah_usang(state: State<DbState>) -> Result<i64, String> {
    let conn = kunci!(state);
    indicator_service::jumlah_usang(&conn)
}

#[tauri::command]
pub fn cmd_hitung_ulang_usang(state: State<DbState>) -> Result<usize, String> {
    let conn = kunci!(state);
    indicator_service::hitung_ulang_usang(&conn)
}

// ============================================================
// INDEKS DESA (status kemajuan dan kemandirian desa)
// ============================================================

/// Ambang status desa menurut Permendesa PDTT 9/2024 Pasal 26.
#[tauri::command]
pub fn cmd_daftar_status_desa(state: State<DbState>) -> Result<Vec<StatusDesa>, String> {
    let conn = kunci!(state);
    indeks_desa::daftar_status(&conn)
}

/// Id dataset bawaan Indeks Desa; dataset dan indikator bawaannya dibuat bila belum ada.
#[tauri::command]
pub fn cmd_siapkan_dataset_indeks_desa(state: State<DbState>) -> Result<i64, String> {
    let mut conn = kunci!(state);
    let id = indeks_desa::pastikan_dataset(&mut conn, PENGGUNA)?;
    indeks_desa::pastikan_indikator(&conn, id)?;
    Ok(id)
}

/// MS-Ind (Peraturan BPS 5/2020) satu indikator; `null` bila belum diisi.
#[tauri::command]
pub fn cmd_ambil_metadata_indicator(
    state: State<DbState>,
    indicator_id: i64,
) -> Result<Option<IndicatorMetadata>, String> {
    let conn = kunci!(state);
    indicator_service::ambil_metadata(&conn, indicator_id)
}

/// Jumlah dan persen desa per status (termasuk Persentase Desa Mandiri).
#[tauri::command]
pub fn cmd_ringkasan_status_desa(
    state: State<DbState>,
    dataset_id: i64,
    period: String,
    region_id: i64,
) -> Result<RingkasanStatus, String> {
    let conn = kunci!(state);
    indeks_desa::ringkasan_status(&conn, dataset_id, &period, region_id)
}

/// Desa yang status tercatatnya tidak sesuai skor dan ambang Pasal 26.
#[tauri::command]
pub fn cmd_periksa_status_desa(
    state: State<DbState>,
    dataset_id: i64,
    period: String,
    region_id: i64,
) -> Result<Vec<StatusTidakSesuai>, String> {
    let conn = kunci!(state);
    indeks_desa::periksa_status(&conn, dataset_id, &period, region_id)
}

// ============================================================
// LABEL (TAHAP 3: variabel dan indikator)
// ============================================================

#[tauri::command]
pub fn cmd_daftar_semua_label(state: State<DbState>) -> Result<Vec<LabelItem>, String> {
    let conn = kunci!(state);
    label_service::daftar_semua(&conn)
}

#[tauri::command]
pub fn cmd_beri_label_variabel(
    state: State<DbState>,
    variable_id: i64,
    label_name: String,
) -> Result<(), String> {
    let conn = kunci!(state);
    label_service::beri_label_variabel(&conn, variable_id, &label_name)
}

#[tauri::command]
pub fn cmd_cabut_label_variabel(
    state: State<DbState>,
    variable_id: i64,
    label_name: String,
) -> Result<(), String> {
    let conn = kunci!(state);
    label_service::cabut_label_variabel(&conn, variable_id, &label_name)
}

#[tauri::command]
pub fn cmd_label_variabel(
    state: State<DbState>,
    variable_id: i64,
) -> Result<Vec<LabelItem>, String> {
    let conn = kunci!(state);
    label_service::label_variabel(&conn, variable_id)
}

#[tauri::command]
pub fn cmd_beri_label_indikator(
    state: State<DbState>,
    indicator_id: i64,
    label_name: String,
) -> Result<(), String> {
    let conn = kunci!(state);
    label_service::beri_label_indikator(&conn, indicator_id, &label_name)
}

#[tauri::command]
pub fn cmd_cabut_label_indikator(
    state: State<DbState>,
    indicator_id: i64,
    label_name: String,
) -> Result<(), String> {
    let conn = kunci!(state);
    label_service::cabut_label_indikator(&conn, indicator_id, &label_name)
}

#[tauri::command]
pub fn cmd_label_indikator(
    state: State<DbState>,
    indicator_id: i64,
) -> Result<Vec<LabelItem>, String> {
    let conn = kunci!(state);
    label_service::label_indikator(&conn, indicator_id)
}

#[tauri::command]
pub fn cmd_entitas_sektoral(state: State<DbState>) -> Result<EntitasSektoral, String> {
    let conn = kunci!(state);
    label_service::entitas_sektoral(&conn)
}

// ============================================================
// PORTAL MAPPING
// ============================================================

#[tauri::command]
pub fn cmd_buat_mapping(
    state: State<DbState>,
    input: MappingInput,
) -> Result<i64, String> {
    let conn = kunci!(state);
    mapping_service::buat(&conn, &input)
}

#[tauri::command]
pub fn cmd_ubah_mapping(
    state: State<DbState>,
    id: i64,
    input: MappingInput,
) -> Result<(), String> {
    let conn = kunci!(state);
    mapping_service::ubah(&conn, id, &input)
}

#[tauri::command]
pub fn cmd_hapus_mapping(
    state: State<DbState>,
    id: i64,
) -> Result<(), String> {
    let conn = kunci!(state);
    mapping_service::hapus(&conn, id)
}

#[tauri::command]
pub fn cmd_daftar_mapping(
    state: State<DbState>,
    profile_id: String,
) -> Result<Vec<Mapping>, String> {
    let conn = kunci!(state);
    mapping_service::daftar_profil(&conn, &profile_id)
}

// ============================================================
// SDI WORKBENCH
// ============================================================

#[tauri::command]
pub fn cmd_susun_lembar(
    state: State<DbState>,
    profile_id: String,
    period_value: String,
    region_id: i64,
) -> Result<Vec<SelLembar>, String> {
    let conn = kunci!(state);
    sdi_service::susun_lembar(&conn, &profile_id, &period_value, region_id)
}

#[tauri::command]
pub fn cmd_tandai_sel(
    state: State<DbState>,
    input: TandaiSelInput,
) -> Result<(), String> {
    let conn = kunci!(state);
    sdi_service::tandai_sel(&conn, &input)
}

#[tauri::command]
pub fn cmd_batal_tandai_sel(
    state: State<DbState>,
    profile_id: String,
    period_value: String,
    bidang: String,
    sub_bidang: String,
    kategori: String,
    judul_kolom: String,
) -> Result<(), String> {
    let conn = kunci!(state);
    sdi_service::batal_tandai_sel(
        &conn, &profile_id, &period_value,
        &bidang, &sub_bidang, &kategori, &judul_kolom,
    )
}

#[tauri::command]
pub fn cmd_tandai_perlu_diperbarui(
    state: State<DbState>,
    profile_id: String,
    period_value: String,
    source_type: String,
    source_ref: String,
) -> Result<usize, String> {
    let conn = kunci!(state);
    sdi_service::tandai_perlu_diperbarui(
        &conn, &profile_id, &period_value, &source_type, &source_ref,
    )
}

#[tauri::command]
pub fn cmd_ringkasan_lembar(
    state: State<DbState>,
    profile_id: String,
    period_value: String,
    region_id: i64,
) -> Result<RingkasanLembar, String> {
    let conn = kunci!(state);
    let lembar = sdi_service::susun_lembar(&conn, &profile_id, &period_value, region_id)?;
    Ok(sdi_service::ringkasan(&lembar))
}

#[tauri::command]
pub fn cmd_catat_submission(
    state: State<DbState>,
    input: SubmissionInput,
) -> Result<i64, String> {
    let conn = kunci!(state);
    sdi_service::catat_submission(&conn, &input)
}

#[tauri::command]
pub fn cmd_daftar_submission(
    state: State<DbState>,
    profile_id: String,
    period_value: String,
) -> Result<Vec<Submission>, String> {
    let conn = kunci!(state);
    sdi_service::daftar_submission(&conn, &profile_id, &period_value)
}

// ============================================================
// EKSPOR
// ============================================================

/// Menyimpan Lembar Input sebagai CSV dan mengembalikan jumlah kolom portal yang tertulis.
#[tauri::command]
pub fn cmd_ekspor_csv(
    state: State<DbState>,
    profile_id: String,
    period_value: String,
    region_id: i64,
    path: String,
) -> Result<usize, String> {
    let lembar = {
        let conn = kunci!(state);
        sdi_service::susun_lembar(&conn, &profile_id, &period_value, region_id)?
    };
    // Penanda UTF-8 di awal berkas supaya Excel membaca hurufnya dengan benar.
    std::fs::write(&path, format!("\u{feff}{}", export_service::ke_csv(&lembar)))
        .map_err(|e| format!("CSV tidak dapat disimpan: {e}. Tutup berkasnya bila sedang dibuka, atau pilih folder lain."))?;
    Ok(lembar.len())
}

#[tauri::command]
pub fn cmd_ekspor_json(
    state: State<DbState>,
    profile_id: String,
    period_value: String,
    region_id: i64,
) -> Result<serde_json::Value, String> {
    let conn = kunci!(state);
    let lembar = sdi_service::susun_lembar(&conn, &profile_id, &period_value, region_id)?;
    Ok(export_service::ke_json(&lembar))
}

// ============================================================
// UTILITAS IMPOR
// ============================================================

/// Salinan isi berkas impor dari sidecar dihapus begitu dibaca, karena bisa memuat data pribadi.
fn buang_salinan(path: &std::path::Path) {
    let milik_sidecar = path.parent() == Some(std::env::temp_dir().as_path())
        && path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("import_") && n.ends_with(".jsonl"));
    if milik_sidecar {
        if let Err(e) = std::fs::remove_file(path) {
            eprintln!("Salinan impor {} belum terhapus: {e}", path.display());
        }
    }
}

#[tauri::command]
pub fn cmd_baca_jsonl(path: String) -> Result<Vec<serde_json::Value>, String> {
    use std::io::BufRead;
    let file = std::fs::File::open(&path)
        .map_err(|e| format!("Gagal membuka file {path}: {e}"))?;
    let reader = std::io::BufReader::new(file);
    let mut rows = vec![];
    for line in reader.lines() {
        let line = line.map_err(|e| format!("Gagal membaca baris: {e}"))?;
        let line = line.trim().to_string();
        if line.is_empty() { continue; }
        let val: serde_json::Value = serde_json::from_str(&line)
            .map_err(|e| format!("Baris JSONL tidak valid: {e}"))?;
        rows.push(val);
    }
    buang_salinan(std::path::Path::new(&path));
    Ok(rows)
}

/// Cocokkan nama di berkas ke daftar acuan dataset. Yang hanya mirip tidak dipilihkan.
#[tauri::command]
pub fn cmd_match_units(
    state: State<DbState>,
    dataset_id: i64,
    names: Vec<String>,
) -> Result<Vec<ref_list_service::Cocok>, String> {
    let conn = kunci!(state);
    ref_list_service::cocokkan(&conn, dataset_id, &names)
}

// ============================================================
// DAFTAR ACUAN DAN ISI LANGSUNG
// ============================================================

#[tauri::command]
pub fn cmd_daftar_acuan(state: State<DbState>) -> Result<Vec<ref_list_service::DaftarAcuan>, String> {
    let conn = kunci!(state);
    ref_list_service::daftar(&conn)
}

#[tauri::command]
pub fn cmd_buat_acuan(state: State<DbState>, name: String, items: Vec<String>) -> Result<i64, String> {
    let mut conn = kunci!(state);
    ref_list_service::buat(&mut conn, &name, &items, PENGGUNA)
}

#[tauri::command]
pub fn cmd_tambah_baris_acuan(state: State<DbState>, list_id: i64, items: Vec<String>) -> Result<usize, String> {
    let mut conn = kunci!(state);
    let n = ref_list_service::tambah_baris(&mut conn, list_id, &items, PENGGUNA)?;
    hitung_ulang(&conn);
    Ok(n)
}

/// Jumlah baris daftar acuan yang bisa dipakai di rumus indikator.
#[tauri::command]
pub fn cmd_pilihan_hitung_acuan(state: State<DbState>) -> Result<Vec<ref_list_service::PilihanHitung>, String> {
    let conn = kunci!(state);
    ref_list_service::pilihan_hitung(&conn)
}

#[tauri::command]
pub fn cmd_isi_acuan(state: State<DbState>, list_id: i64) -> Result<Vec<BarisKelola>, String> {
    let conn = kunci!(state);
    ref_list_edit_service::isi(&conn, list_id)
}

/// Baris yang bisa dipilih sebagai tujuan hubungan daftar ini.
#[tauri::command]
pub fn cmd_pilihan_hubungan(state: State<DbState>, list_id: i64) -> Result<Vec<ref_list_service::BarisAcuan>, String> {
    let conn = kunci!(state);
    ref_list_edit_service::pilihan_hubungan(&conn, list_id)
}

/// Susunan daftar berubah: rekap indikator dihitung ulang supaya dasbor langsung benar.
fn hitung_ulang(conn: &rusqlite::Connection) {
    if let Err(e) = indicator_service::hitung_ulang_usang(conn) {
        eprintln!("Indikator belum terhitung ulang setelah daftar acuan berubah: {e}");
    }
}

#[tauri::command]
pub fn cmd_simpan_baris_acuan(state: State<DbState>, input: BarisInput) -> Result<(), String> {
    let mut conn = kunci!(state);
    ref_list_edit_service::simpan(&mut conn, &input, PENGGUNA)?;
    hitung_ulang(&conn);
    Ok(())
}

#[tauri::command]
pub fn cmd_atur_baris_acuan_aktif(state: State<DbState>, id: i64, aktif: bool, alasan: String) -> Result<(), String> {
    let mut conn = kunci!(state);
    ref_list_edit_service::atur_aktif(&mut conn, id, aktif, &alasan, PENGGUNA)?;
    hitung_ulang(&conn);
    Ok(())
}

#[tauri::command]
pub fn cmd_ganti_nama_acuan(state: State<DbState>, list_id: i64, name: String) -> Result<(), String> {
    let mut conn = kunci!(state);
    ref_list_edit_service::ganti_nama(&mut conn, list_id, &name, PENGGUNA)
}

#[tauri::command]
pub fn cmd_hapus_acuan(state: State<DbState>, list_id: i64) -> Result<(), String> {
    let mut conn = kunci!(state);
    ref_list_edit_service::hapus(&mut conn, list_id, PENGGUNA)
}

/// Hubungkan daftar ke satu tingkat di daftar lain; kosong untuk melepas.
#[tauri::command]
pub fn cmd_atur_tujuan_acuan(
    state: State<DbState>,
    list_id: i64,
    tujuan_id: Option<i64>,
    tingkat: Option<String>,
) -> Result<(), String> {
    let mut conn = kunci!(state);
    ref_list_edit_service::atur_tujuan(&mut conn, list_id, tujuan_id.zip(tingkat), PENGGUNA)?;
    hitung_ulang(&conn);
    Ok(())
}

/// Isi daftar pembanding: berkas Excel/CSV, atau rujukan nasional bila `berkas` kosong.
fn baca_pembanding(
    state: &DbState,
    list_id: i64,
    berkas: Option<&str>,
) -> Result<Vec<ref_list_edit_service::Baris>, String> {
    let Some(path) = berkas else {
        let conn = kunci!(state);
        let baris = region_reference::baris(&ref_list_edit_service::kode_kabupaten(&conn, list_id)?, &[4, 6, 10]);
        return if baris.is_empty() { Err("Daerah ini tidak ada di rujukan nasional.".into()) } else { Ok(baris) };
    };
    let sc = state.sidecar.as_ref().ok_or("Sidecar tidak tersedia. Berkas tidak dapat dibaca.")?;
    let lembar = sc.call("inspect_file", json!({ "path": path }))?;
    let mut sheet = None;
    {
        let conn = kunci!(state);
        for (nama, l) in lembar.as_object().into_iter().flatten() {
            let kolom: Vec<&str> = l["columns"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            if ref_list_edit_service::kolom_cocok(&conn, list_id, &kolom)? {
                sheet = Some(nama.clone());
                break;
            }
        }
    }
    let sheet = sheet.ok_or("Tidak ada lembar dengan kolom Nama di berkas ini.")?;
    let hasil = sc.call("read_table", json!({ "path": path, "sheet": sheet, "out_dir": null }))?;
    let tabel = cmd_baca_jsonl(hasil["out_path"].as_str().unwrap_or("").to_string())?;
    let conn = kunci!(state);
    ref_list_edit_service::baris_dari_tabel(&conn, list_id, &tabel)
}

#[tauri::command]
pub fn cmd_banding_acuan(state: State<DbState>, list_id: i64, berkas: Option<String>) -> Result<Vec<Beda>, String> {
    let baris = baca_pembanding(&state, list_id, berkas.as_deref())?;
    let conn = kunci!(state);
    ref_list_edit_service::banding(&conn, list_id, &baris)
}

#[tauri::command]
pub fn cmd_terapkan_acuan(
    state: State<DbState>,
    list_id: i64,
    berkas: Option<String>,
    pilihan: Vec<String>,
    alasan: String,
) -> Result<usize, String> {
    let baris = baca_pembanding(&state, list_id, berkas.as_deref())?;
    let mut conn = kunci!(state);
    let n = ref_list_edit_service::terapkan(&mut conn, list_id, &baris, &pilihan, &alasan, PENGGUNA)?;
    hitung_ulang(&conn);
    Ok(n)
}

/// Simpan isi daftar ke Excel. Berkasnya bisa disunting lalu dipakai lagi untuk memperbarui.
#[tauri::command]
pub fn cmd_ekspor_acuan(state: State<DbState>, list_id: i64, path: String) -> Result<(), String> {
    let (isi, daftar) = {
        let conn = kunci!(state);
        (ref_list_edit_service::isi(&conn, list_id)?, ref_list_service::daftar(&conn)?)
    };
    let l = daftar.iter().find(|l| l.id == list_id).ok_or("Daftar acuan tidak ditemukan.")?;
    let mut kolom = vec!["Kode", "Nama"];
    if l.kind == "wilayah" {
        kolom.extend(["Tingkat", "Kecamatan"]);
    } else if l.link_list_id.is_some() {
        kolom.push("Terhubung ke");
    }
    let rows: Vec<Value> = isi
        .iter()
        .filter(|b| b.valid_to.is_none())
        .map(|b| {
            let mut r = vec![json!(b.kode), json!(b.nama)];
            if l.kind == "wilayah" {
                r.extend([json!(b.jenis), json!(b.kecamatan)]);
            } else if l.link_list_id.is_some() {
                r.push(json!(b.hubungan));
            }
            json!(r)
        })
        .collect();
    let sc = state.sidecar.as_ref().ok_or("Sidecar tidak tersedia. Ekspor Excel tidak dapat dijalankan.")?;
    sc.call("write_xlsx", json!({
        "out_path": path,
        "sheets": [{ "name": "Daftar", "columns": kolom, "rows": rows }],
    }))?;
    Ok(())
}

/// Provinsi (`induk` kosong) atau kabupaten/kota di rujukan nasional.
#[tauri::command]
pub fn cmd_pilihan_rujukan(induk: Option<String>) -> Vec<region_reference::Pilihan> {
    region_reference::pilihan(induk.as_deref())
}

#[tauri::command]
pub fn cmd_pasang_rujukan(state: State<DbState>, kode: String) -> Result<i64, String> {
    let mut conn = kunci!(state);
    ref_list_edit_service::pasang_rujukan(&mut conn, &kode, PENGGUNA)
}

#[tauri::command]
pub fn cmd_indeks_desa_terpasang(state: State<DbState>) -> Result<bool, String> {
    let conn = kunci!(state);
    indeks_desa::terpasang(&conn)
}

#[tauri::command]
pub fn cmd_pasang_indeks_desa(state: State<DbState>, list_id: i64) -> Result<i64, String> {
    let mut conn = kunci!(state);
    indeks_desa::pasang(&mut conn, list_id, PENGGUNA)
}

/// Nilai baru yang diketik langsung. Indikatornya dihitung sesudahnya, sama seperti impor.
#[tauri::command]
pub fn cmd_isi_langsung(state: State<DbState>, input: IsiInput) -> Result<usize, String> {
    let mut conn = kunci!(state);
    let n = entry_service::simpan(&mut conn, &input, PENGGUNA)?;
    if let Err(e) = indicator_service::hitung_untuk_dataset(&conn, input.dataset_id, input.period_value.trim()) {
        eprintln!("Indikator belum terhitung setelah pengisian: {e}");
    }
    Ok(n)
}

// ============================================================
// OBSERVASI
// ============================================================

#[tauri::command]
pub fn cmd_daftar_observasi(
    state: State<DbState>,
    dataset_id: i64,
    period_value: Option<String>,
    limit: Option<i64>,
) -> Result<serde_json::Value, String> {
    let conn = kunci!(state);
    dataset_service::daftar_observasi(&conn, dataset_id, period_value, limit)
}

/// Templat baris bebas: judul kolomnya saja, karena barisnya belum diketahui.
fn templat_baris(state: &DbState, conn: &Connection, dataset_id: i64, path: &str) -> Result<(), String> {
    let kolom = record_column_service::daftar(conn, dataset_id)?;
    if kolom.is_empty() {
        return Err("Dataset ini belum punya kolom. Impor berkas yang sudah ada, atau tambahkan kolom di Katalog.".into());
    }
    let nama = dataset_service::ambil_dataset(conn, dataset_id)?.name;
    tulis_xlsx(state, path, &nama, kolom.iter().map(|k| k.name.clone()).collect(), Vec::new())
}

fn tulis_xlsx(state: &DbState, path: &str, lembar: &str, kolom: Vec<String>, rows: Vec<Vec<Value>>) -> Result<(), String> {
    let sc = state.sidecar.as_ref().ok_or("Sidecar tidak tersedia. Berkas Excel tidak dapat dibuat.")?;
    sc.call("write_xlsx", json!({
        "out_path": path,
        "sheets": [{ "name": lembar, "columns": kolom, "rows": rows }],
    }))?;
    Ok(())
}

// ============================================================
// IMPOR ISIAN FORMULIR
// ============================================================

fn baca_isian(state: &State<DbState>, path: &str) -> Result<Berkas, String> {
    let sc = state.sidecar.as_ref().ok_or("Sidecar tidak tersedia. Impor Excel tidak dapat dijalankan.")?;
    let daftar = sc.call("inspect_file", json!({ "path": path }))?;
    let mut lembar = Vec::new();
    for nama in daftar.as_object().into_iter().flatten().map(|(nama, _)| nama) {
        // Nama seperti "Jumlah BUM Desa" bukan baris total, jadi tidak ada baris yang dilewati.
        let isi = sc.call("read_table", json!({ "path": path, "sheet": nama, "out_dir": null, "keep_skipped": true }))?;
        lembar.push(LembarBaca {
            nama: nama.clone(),
            kolom: isi["columns"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect(),
            baris: cmd_baca_jsonl(isi["out_path"].as_str().unwrap_or("").to_string())?,
            nomor: isi["row_numbers"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect(),
        });
    }
    form_import_service::susun(lembar)
}

/// Pratinjau impor isian; tidak ada yang tersimpan.
#[tauri::command]
pub fn cmd_periksa_isian(state: State<DbState>, path: String, dataset_id: Option<i64>) -> Result<HasilIsian, String> {
    let berkas = baca_isian(&state, &path)?;
    let mut conn = kunci!(state);
    form_import_service::periksa(&mut conn, &berkas, dataset_id, PENGGUNA)
}

#[tauri::command]
pub fn cmd_impor_isian(state: State<DbState>, path: String, dataset_id: Option<i64>) -> Result<HasilIsian, String> {
    let berkas = baca_isian(&state, &path)?;
    let nama = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut conn = kunci!(state);
    let (hasil, indikator) = form_import_service::terapkan(&mut conn, &berkas, dataset_id, &nama, PENGGUNA)?;
    hitung_ulang(&conn);
    for id in indikator {
        hitung_tersedia(&conn, id);
    }
    Ok(hasil)
}

/// Tulis templat kosong. `lembar` kosong berarti semua lembar.
#[tauri::command]
pub fn cmd_templat_isian(state: State<DbState>, path: String, lembar: Vec<String>) -> Result<(), String> {
    let sc = state.sidecar.as_ref().ok_or("Sidecar tidak tersedia. Berkas Excel tidak dapat dibuat.")?;
    sc.call("write_xlsx", json!({ "out_path": path, "sheets": form_import_service::templat(&lembar) }))?;
    Ok(())
}

// ============================================================
// BARIS BEBAS
// ============================================================

/// Indikator menyusul rekap. Gagal hitung tidak membatalkan data yang sudah tersimpan.
fn hitung_sesudah_baris(conn: &Connection, dataset_id: i64, period: &str) {
    if let Err(e) = indicator_service::hitung_untuk_dataset(conn, dataset_id, period.trim()) {
        eprintln!("Indikator belum terhitung setelah baris berubah: {e}");
    }
}

#[tauri::command]
pub fn cmd_daftar_kolom(state: State<DbState>, dataset_id: i64) -> Result<Vec<Kolom>, String> {
    let conn = kunci!(state);
    record_column_service::daftar(&conn, dataset_id)
}

#[tauri::command]
pub fn cmd_simpan_kolom(state: State<DbState>, input: Vec<KolomInput>) -> Result<Vec<i64>, String> {
    let mut conn = kunci!(state);
    record_column_service::simpan_banyak(&mut conn, &input, PENGGUNA)
}

#[tauri::command]
pub fn cmd_arsipkan_kolom(state: State<DbState>, id: i64) -> Result<(), String> {
    let mut conn = kunci!(state);
    record_column_service::arsipkan(&mut conn, id, PENGGUNA)
}

/// Tipe yang paling pas untuk setiap kolom berkas, sebagai usulan yang bisa diganti operator.
#[tauri::command]
pub fn cmd_tebak_tipe(rows: Vec<Value>, columns: Vec<String>) -> Vec<&'static str> {
    columns
        .iter()
        .map(|c| record_column_service::tebak_tipe(&rows.iter().filter_map(|r| r.get(c)).collect::<Vec<_>>()))
        .collect()
}

#[tauri::command]
pub fn cmd_banding_baris(state: State<DbState>, input: BerkasInput) -> Result<HasilBanding, String> {
    let conn = kunci!(state);
    record_service::banding(&conn, &input)
}

#[tauri::command]
pub fn cmd_impor_baris(state: State<DbState>, input: BerkasInput, pilihan: PilihanImpor) -> Result<HasilImpor, String> {
    let mut conn = kunci!(state);
    let hasil = record_service::impor(&mut conn, &input, &pilihan, PENGGUNA)?;
    hitung_sesudah_baris(&conn, input.dataset_id, &input.period_value);
    Ok(hasil)
}

#[tauri::command]
pub fn cmd_batalkan_baris(state: State<DbState>, batch_id: i64) -> Result<usize, String> {
    let mut conn = kunci!(state);
    let n = record_service::batalkan(&mut conn, batch_id, PENGGUNA)?;
    hitung_ulang(&conn);
    Ok(n)
}

#[tauri::command]
pub fn cmd_simpan_baris(state: State<DbState>, input: record_service::BarisInput) -> Result<i64, String> {
    let mut conn = kunci!(state);
    let id = record_service::simpan(&mut conn, &input, PENGGUNA)?;
    hitung_sesudah_baris(&conn, input.dataset_id, &input.period_value);
    Ok(id)
}

#[tauri::command]
pub fn cmd_hapus_baris(
    state: State<DbState>,
    dataset_id: i64,
    period_value: String,
    id: i64,
    alasan: String,
    buka_revisi: bool,
) -> Result<(), String> {
    let mut conn = kunci!(state);
    record_service::hapus(&mut conn, dataset_id, &period_value, id, &alasan, buka_revisi, PENGGUNA)?;
    hitung_sesudah_baris(&conn, dataset_id, &period_value);
    Ok(())
}

#[tauri::command]
pub fn cmd_halaman_baris(
    state: State<DbState>,
    dataset_id: i64,
    period_value: String,
    cari: String,
    offset: usize,
    limit: usize,
) -> Result<HalamanBaris, String> {
    let conn = kunci!(state);
    record_service::halaman(&conn, dataset_id, &period_value, &cari, offset, limit)
}

/// Hapus data pribadi seseorang dari semua periode tanpa mengubah rekapnya.
#[tauri::command]
pub fn cmd_hapus_orang(state: State<DbState>, dataset_id: i64, id: i64, alasan: String) -> Result<HasilHapusOrang, String> {
    let mut conn = kunci!(state);
    personal_service::hapus_orang(&mut conn, dataset_id, id, &alasan, PENGGUNA)
}

/// Simpan semua baris satu periode ke Excel. Kolom pribadi tidak ikut keluar aplikasi. Tanpa kolom
/// pribadi, berkasnya bisa disunting lalu diimpor lagi.
#[tauri::command]
pub fn cmd_ekspor_baris(state: State<DbState>, dataset_id: i64, period_value: String, path: String) -> Result<usize, String> {
    let (nama, h) = {
        let conn = kunci!(state);
        (dataset_service::ambil_dataset(&conn, dataset_id)?.name, record_service::halaman(&conn, dataset_id, &period_value, "", 0, 0)?)
    };
    let keluar: Vec<bool> = h.kolom.iter().map(|k| !k.is_personal).collect();
    let kolom = h.kolom.iter().filter(|k| !k.is_personal).map(|k| k.name.clone()).collect();
    let baris = h
        .baris
        .into_iter()
        .map(|b| b.sel.into_iter().zip(&keluar).filter(|(_, ya)| **ya).map(|(v, _)| v).collect())
        .collect();
    tulis_xlsx(&state, &path, &nama, kolom, baris)?;
    Ok(h.total)
}

#[tauri::command]
pub fn cmd_daftar_rekap(state: State<DbState>, dataset_id: i64) -> Result<Vec<Rekap>, String> {
    let conn = kunci!(state);
    recap_service::daftar(&conn, dataset_id)
}

/// Mengembalikan periode yang tidak dihitung karena datanya sudah melewati pemeriksaan.
#[tauri::command]
pub fn cmd_buat_rekap(state: State<DbState>, input: RekapInput) -> Result<Vec<String>, String> {
    let mut conn = kunci!(state);
    let dilewati = recap_service::buat(&mut conn, &input, PENGGUNA)?;
    // Indikator baru belum punya hasil, jadi dihitung untuk setiap periode.
    for p in dataset_period_service::daftar(&conn, input.dataset_id)? {
        hitung_sesudah_baris(&conn, input.dataset_id, &p.period_value);
    }
    Ok(dilewati)
}

#[tauri::command]
pub fn cmd_arsipkan_rekap(state: State<DbState>, variable_id: i64) -> Result<(), String> {
    let mut conn = kunci!(state);
    recap_service::arsipkan(&mut conn, variable_id, PENGGUNA)
}

/// Isi berbeda di satu kolom beserta banyaknya, untuk memilih saringan rekap.
#[tauri::command]
pub fn cmd_isi_kolom(state: State<DbState>, dataset_id: i64, column_id: i64) -> Result<Vec<(String, usize)>, String> {
    let conn = kunci!(state);
    recap_service::isi_kolom(&conn, dataset_id, column_id)
}

#[tauri::command]
pub fn cmd_generate_template(
    state: State<DbState>,
    dataset_id: i64,
    period_value: Option<String>,
    path: String,
) -> Result<(), String> {
    let conn = kunci!(state);
    if record_column_service::bebas(&conn, dataset_id)? {
        return templat_baris(&state, &conn, dataset_id, &path);
    }

    let dataset: (String,) = conn
        .query_row("SELECT name FROM dataset WHERE id=?1", rusqlite::params![dataset_id], |r| Ok((r.get(0)?,)))
        .map_err(|_| "Dataset tidak ditemukan.".to_string())?;

    let variabel: Vec<serde_json::Value> = {
        let rows: Vec<(String, String, Option<String>)> = conn
            .prepare(
                "SELECT name, code, unit FROM variable
                 WHERE dataset_id=?1 AND archived_at IS NULL ORDER BY sort_order",
            )
            .map_err(|e| format!("Kesalahan database: {e}"))?
            .query_map(rusqlite::params![dataset_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .map_err(|e| format!("Kesalahan database: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("Kesalahan database: {e}"))?;
        rows.into_iter()
            .map(|(name, code, unit)| serde_json::json!({
                "name": name,
                "code": code,
                "unit": unit.unwrap_or_default(),
            }))
            .collect()
    };

    let acuan = ref_list_service::acuan(&conn, dataset_id)?.0;
    let baris: Vec<String> = ref_list_service::baris_dataset(&conn, dataset_id)?
        .into_iter()
        .map(|b| b.label)
        .collect();
    let sidecar = state.sidecar.as_ref()
        .ok_or_else(|| "Sidecar tidak tersedia. Templat Excel membutuhkan sidecar.".to_string())?;

    sidecar.call("generate_template", serde_json::json!({
        "dataset_name": dataset.0,
        "period_value": period_value.unwrap_or_default(),
        "columns": variabel,
        "units": baris,
        "with_unit": acuan != ref_list_service::TUNGGAL,
        "out_path": path,
    })).map_err(|e| format!("Gagal membuat templat: {e}"))?;

    Ok(())
}

#[tauri::command]
pub fn cmd_buka_file(path: String) -> Result<(), String> {
    // Buka folder yang berisi file di file manager sistem
    let folder = std::path::Path::new(&path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or(path.clone());
    if !std::path::Path::new(&folder).is_dir() {
        return Err(format!("Folder {folder} tidak ditemukan. Mungkin sudah dipindah atau dihapus."));
    }
    #[cfg(target_os = "linux")]
    std::process::Command::new("xdg-open").arg(&folder).spawn().ok();
    #[cfg(target_os = "windows")]
    std::process::Command::new("explorer").arg(&folder).spawn().ok();
    #[cfg(target_os = "macos")]
    std::process::Command::new("open").arg(&folder).spawn().ok();
    Ok(())
}

// ============================================================
// STATUS PER DATASET-PERIODE (KF-01 sampai KF-03)
// ============================================================

#[tauri::command]
pub fn cmd_daftar_periode_dataset(
    state: State<DbState>,
    dataset_id: i64,
) -> Result<Vec<DatasetPeriod>, String> {
    let conn = kunci!(state);
    dataset_period_service::daftar(&conn, dataset_id)
}

/// Syarat langkah berikutnya: semua dataset-periode, atau milik satu dataset.
#[tauri::command]
pub fn cmd_syarat_periode(state: State<DbState>, dataset_id: Option<i64>) -> Result<Vec<SyaratPeriode>, String> {
    let mut conn = kunci!(state);
    readiness_service::daftar(&mut conn, dataset_id, PENGGUNA)
}

#[tauri::command]
pub fn cmd_riwayat_status_periode(
    state: State<DbState>,
    dataset_period_id: i64,
) -> Result<Vec<Transisi>, String> {
    let conn = kunci!(state);
    dataset_period_service::riwayat(&conn, dataset_period_id)
}

#[tauri::command]
pub fn cmd_pindah_status_periode(
    state: State<DbState>,
    input: PindahStatusInput,
) -> Result<DatasetPeriod, String> {
    let mut conn = kunci!(state);
    let hasil = dataset_period_service::pindah(&mut conn, &input, PENGGUNA)?;
    // Kembali ke draf bisa mengisi rekap yang dibuat selagi periode ini terkunci.
    if input.to_status == "draf" && record_column_service::bebas(&conn, input.dataset_id)? {
        hitung_sesudah_baris(&conn, input.dataset_id, &input.period_value);
    }
    Ok(hasil)
}

// ============================================================
// BERANDA: DASBOR WIDGET
// ============================================================

#[tauri::command]
pub fn cmd_data_beranda(state: State<DbState>, period: Option<String>) -> Result<DataBeranda, String> {
    let conn = kunci!(state);
    dashboard_service::data(&conn, period.as_deref())
}

#[tauri::command]
pub fn cmd_daftar_widget(state: State<DbState>) -> Result<Vec<Widget>, String> {
    let conn = kunci!(state);
    dashboard_service::daftar(&conn)
}

#[tauri::command]
pub fn cmd_tambah_widget(state: State<DbState>, input: WidgetInput) -> Result<i64, String> {
    let conn = kunci!(state);
    dashboard_service::tambah(&conn, &input)
}

#[tauri::command]
pub fn cmd_ubah_widget(state: State<DbState>, id: i64, input: WidgetInput) -> Result<(), String> {
    let conn = kunci!(state);
    dashboard_service::ubah(&conn, id, &input)
}

#[tauri::command]
pub fn cmd_hapus_widget(state: State<DbState>, id: i64) -> Result<(), String> {
    let conn = kunci!(state);
    dashboard_service::hapus(&conn, id)
}

#[tauri::command]
pub fn cmd_urutkan_widget(state: State<DbState>, ids: Vec<i64>) -> Result<(), String> {
    let conn = kunci!(state);
    dashboard_service::urutkan(&conn, &ids)
}

/// Hitung semua indikator untuk semua periode yang punya data.
#[tauri::command]
pub fn cmd_hitung_semua_indikator(state: State<DbState>) -> Result<usize, String> {
    let conn = kunci!(state);
    indicator_service::hitung_semua(&conn)
}

/// Simpan MS-Ind satu indikator (bisa diubah operator di menu Indikator).
#[tauri::command]
pub fn cmd_simpan_metadata_indicator(
    state: State<DbState>,
    indicator_id: i64,
    metadata: IndicatorMetadata,
) -> Result<(), String> {
    let conn = kunci!(state);
    indicator_service::ambil(&conn, indicator_id)?;
    indicator_service::simpan_metadata(&conn, indicator_id, &metadata)
}

// ============================================================
// PUBLIKASI WEBSITE (PDF dicetak dari jendela aplikasi; berkas pendamping ditulis di sini)
// ============================================================

#[derive(serde::Deserialize)]
pub struct BerkasPublikasi {
    pub nama: String,
    pub teks: Option<String>,
    pub bytes: Option<Vec<u8>>,
}

#[derive(serde::Deserialize, serde::Serialize)]
pub struct TabelXlsx {
    pub nama: String,
    pub lembar: Vec<serde_json::Value>,
}

/// Tulis berkas publikasi (CSV, HTML, PNG, XLSX) ke subfolder baru di `folder`. Hanya widget
/// yang datanya berstatus disetujui, diserahkan, atau diterima yang boleh diekspor (KF-05).
#[tauri::command]
pub fn cmd_tulis_publikasi(
    state: State<DbState>,
    folder: String,
    nama_folder: String,
    period: String,
    widget_ids: Vec<i64>,
    berkas: Vec<BerkasPublikasi>,
    xlsx: Option<TabelXlsx>,
) -> Result<String, String> {
    {
        let conn = kunci!(state);
        let data = dashboard_service::data(&conn, Some(&period))?;
        for id in &widget_ids {
            let w = data.widgets.iter().find(|w| w.widget.id == *id)
                .ok_or_else(|| format!("Widget {id} tidak ditemukan."))?;
            if w.dibatasi {
                return Err(format!(
                    "Widget \"{}\" memakai data berklasifikasi terbatas atau tertutup, jadi tidak boleh dipublikasikan.",
                    w.indikator.first().map(|i| i.name.as_str()).unwrap_or("tanpa nama")
                ));
            }
            if !w.boleh_publikasi {
                return Err(format!(
                    "Data widget \"{}\" tahun {period} belum disetujui Walidata Pendukung, jadi belum boleh dipublikasikan.",
                    w.indikator.first().map(|i| i.name.as_str()).unwrap_or("tanpa nama")
                ));
            }
        }
    }
    let sah = |n: &str| !n.is_empty() && !n.starts_with('.') && n.len() <= 120
        && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if !sah(&nama_folder) {
        return Err("Nama folder hanya boleh huruf, angka, titik, garis bawah, dan tanda hubung.".into());
    }
    let induk = PathBuf::from(&folder);
    if !induk.is_dir() {
        return Err(format!("Folder tujuan tidak ditemukan: {folder}"));
    }
    let mut tujuan = induk.join(&nama_folder);
    let mut k = 2;
    while tujuan.exists() {
        tujuan = induk.join(format!("{nama_folder}-{k}"));
        k += 1;
    }
    std::fs::create_dir(&tujuan).map_err(|e| format!("Gagal membuat folder publikasi: {e}"))?;
    for b in &berkas {
        if !sah(&b.nama) {
            return Err(format!("Nama berkas tidak sah: {}", b.nama));
        }
        let isi: &[u8] = match (&b.teks, &b.bytes) {
            (Some(t), _) => t.as_bytes(),
            (None, Some(v)) => v,
            _ => return Err(format!("Berkas {} kosong.", b.nama)),
        };
        std::fs::write(tujuan.join(&b.nama), isi)
            .map_err(|e| format!("Gagal menulis {}: {e}", b.nama))?;
    }
    if let Some(x) = xlsx {
        if !sah(&x.nama) || !x.nama.ends_with(".xlsx") {
            return Err(format!("Nama berkas Excel tidak sah: {}", x.nama));
        }
        let sidecar = state.sidecar.as_ref()
            .ok_or("Pembantu impor/ekspor Excel belum berjalan. Berkas lain sudah ditulis; coba lagi setelah aplikasi dibuka ulang.")?;
        sidecar.call("write_xlsx", json!({
            "out_path": tujuan.join(&x.nama).to_string_lossy(),
            "sheets": x.lembar,
        }))?;
    }
    Ok(tujuan.to_string_lossy().to_string())
}

// ============================================================
// METADATA (KF-11 sampai KF-14)
// ============================================================

#[tauri::command]
pub fn cmd_pilihan_metadata(state: State<DbState>) -> Result<Vec<Pilihan>, String> {
    let conn = kunci!(state);
    metadata_service::daftar_pilihan(&conn)
}

#[tauri::command]
pub fn cmd_daftar_kegiatan(state: State<DbState>) -> Result<Vec<Kegiatan>, String> {
    let conn = kunci!(state);
    metadata_service::daftar_kegiatan(&conn)
}

#[tauri::command]
pub fn cmd_simpan_kegiatan(state: State<DbState>, input: Kegiatan) -> Result<i64, String> {
    let mut conn = kunci!(state);
    metadata_service::simpan_kegiatan(&mut conn, &input, PENGGUNA)
}

#[tauri::command]
pub fn cmd_arsipkan_kegiatan(state: State<DbState>, id: i64) -> Result<(), String> {
    let mut conn = kunci!(state);
    metadata_service::arsipkan_kegiatan(&mut conn, id, PENGGUNA)
}

#[tauri::command]
pub fn cmd_ambil_metadata_dataset(state: State<DbState>, dataset_id: i64) -> Result<MetadataDataset, String> {
    let conn = kunci!(state);
    metadata_service::ambil_dataset(&conn, dataset_id)
}

#[tauri::command]
pub fn cmd_simpan_metadata_dataset(state: State<DbState>, input: MetadataDataset) -> Result<(), String> {
    let mut conn = kunci!(state);
    metadata_service::simpan_dataset(&mut conn, &input, PENGGUNA)
}

#[tauri::command]
pub fn cmd_metadata_variabel(state: State<DbState>, dataset_id: i64) -> Result<Vec<MetadataVariabel>, String> {
    let conn = kunci!(state);
    metadata_service::daftar_variabel(&conn, dataset_id)
}

#[tauri::command]
pub fn cmd_simpan_metadata_variabel(state: State<DbState>, input: MetadataVariabel) -> Result<(), String> {
    let mut conn = kunci!(state);
    metadata_service::simpan_variabel(&mut conn, &input, PENGGUNA)
}

#[tauri::command]
pub fn cmd_kelengkapan_metadata(state: State<DbState>, dataset_id: i64) -> Result<Kelengkapan, String> {
    let conn = kunci!(state);
    metadata_service::kelengkapan(&conn, dataset_id)
}

// ============================================================
// PAKET SERAH DATA (KF-15)
// ============================================================

#[tauri::command]
pub fn cmd_daftar_paket(state: State<DbState>) -> Result<Vec<PeriodePaket>, String> {
    let conn = kunci!(state);
    package_service::daftar(&conn)
}

/// Buat paket di subfolder baru dalam `folder`. Bila gagal, tidak ada berkas yang tertinggal.
#[tauri::command]
pub fn cmd_buat_paket(
    state: State<DbState>,
    dataset_id: i64,
    period_value: String,
    folder: String,
) -> Result<HasilPaket, String> {
    let mut conn = kunci!(state);
    let sidecar = state.sidecar.as_ref()
        .ok_or("Pembantu Excel belum berjalan, jadi paket belum dibuat. Buka ulang aplikasi lalu coba lagi.")?;
    package_service::buat(&mut conn, dataset_id, &period_value, &PathBuf::from(folder), PENGGUNA, |tujuan, lembar| {
        sidecar
            .call("write_xlsx", json!({
                "out_path": tujuan.to_string_lossy(), "sheets": lembar, "deterministic": true,
            }))
            .map(|_| ())
    })
}

// ============================================================
// PROFIL INSTANSI
// ============================================================

#[tauri::command]
pub fn cmd_profil_instansi(state: State<DbState>) -> Result<ProfilTersimpan, String> {
    let conn = kunci!(state);
    institution_service::ambil(&conn)
}

#[tauri::command]
pub fn cmd_simpan_profil_instansi(state: State<DbState>, input: ProfilInstansi) -> Result<(), String> {
    let mut conn = kunci!(state);
    institution_service::simpan(&mut conn, input, PENGGUNA)
}
