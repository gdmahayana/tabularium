// SPDX-License-Identifier: AGPL-3.0-only
//! Tauri Commands — jembatan antara frontend Svelte dan database Rust.
//!
//! Aturan:
//!   * Semua fungsi bertipe `#[tauri::command]` dan mengembalikan `Result<T, String>`.
//!   * Pesan error dalam bahasa Indonesia, siap ditampilkan langsung di UI.
//!   * State koneksi database dikelola lewat `tauri::State<DbState>`.
//!   * Frontend tidak pernah mengakses database langsung.

use std::path::PathBuf;
use std::sync::Mutex;
use rusqlite::Connection;
use tauri::State;

use crate::sidecar::Sidecar;
use serde_json::{json, Value};
use crate::database::import_service::{self, KomitImporInput};
use crate::database::{
    backup,
    dataset_service,
    migrations,
    models::{
        BuatDatasetInput, Dataset, EntriAuditLog, Label,
        RefUnit, UbahDatasetInput, BuatVariableInput, Variable, UbahVariableInput,
    },
    unit_service,
    variable_service,
    indicator_service::{self, Indicator, IndicatorInput, IndicatorMetadata, HasilIndikator},
    label_service::{self, Label as LabelItem, EntitasSektoral},
    mapping_service::{self, Mapping, MappingInput},
    sdi_service::{self, SelLembar, TandaiSelInput, SubmissionInput, Submission, RingkasanLembar},
    export_service,
    indeks_desa::{self, RingkasanStatus, StatusDesa, StatusTidakSesuai},
    dataset_period_service::{self, DatasetPeriod, PindahStatusInput, Transisi},
    dashboard_service::{self, DataBeranda, Widget, WidgetInput},
    quality_service::{self, Aturan, AturanInput, HasilPeriksa},
    metadata_service::{self, Kegiatan, Kelengkapan, MetadataDataset, MetadataVariabel, Pilihan},
    package_service::{self, HasilPaket, PeriodePaket},
    correction_service::{self, HasilPerbaikan, Perbaikan, PerbaikanInput},
    wilayah_lama,
    wilayah_service::{self, Baris, Beda, Cocok, Pilihan as PilihanDaerah, Profil, WilayahInput, WilayahTersimpan},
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
    pub fn buka(db_path: PathBuf, backup_dir: PathBuf) -> Result<Self, String> {
        let mut conn = migrations::open_and_migrate(&db_path)?;
        let sidecar_exe = std::env::current_exe().ok()
            .and_then(|p| Some(p.parent()?.join("tabularium-sidecar")))
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "tabularium-sidecar".to_string());
        let sidecar = Sidecar::spawn(&sidecar_exe).ok();
        // Gagal menyiapkan isian bawaan tidak menghalangi aplikasi dibuka.
        if let Err(e) = siapkan(&mut conn) {
            eprintln!("Isian bawaan tidak dapat disiapkan: {e}");
        }
        Ok(Self { conn: Mutex::new(conn), db_path, backup_dir, sidecar })
    }
}

/// Persiapan setiap kali database dibuka: perbaiki wilayah bawaan versi lama, catat daerahnya,
/// lalu siapkan dataset dan dasbor bawaan bila daerah sudah ada.
fn siapkan(conn: &mut Connection) -> Result<(), String> {
    let l = wilayah_lama::perbaiki(conn)?;
    if l != wilayah_lama::LaporanWilayah::default() {
        eprintln!("Wilayah bawaan lama diperbaiki: {l:?}");
    }
    wilayah_service::catat_daerah_lama(conn)?;
    indeks_desa::siapkan_bawaan(conn, "sistem")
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

/// Daerah yang dikelola; `null` bila belum dipilih.
#[tauri::command]
pub fn cmd_profil_daerah(state: State<DbState>) -> Result<Option<Profil>, String> {
    let conn = kunci!(state);
    wilayah_service::profil(&conn)
}

/// Provinsi (`induk` kosong) atau kabupaten/kota di rujukan nasional.
#[tauri::command]
pub fn cmd_pilihan_daerah(induk: Option<String>) -> Vec<PilihanDaerah> {
    wilayah_service::pilihan_daerah(induk.as_deref())
}

/// Baris wilayah dan nama sumbernya: berkas pengguna, atau rujukan nasional bila tanpa berkas.
fn baca_wilayah(state: &DbState, kode_kab: Option<&str>, berkas: Option<&str>) -> Result<(Vec<Baris>, String), String> {
    let Some(path) = berkas else {
        let baris = wilayah_service::baris_rujukan(kode_kab.unwrap_or(""));
        if baris.is_empty() {
            return Err("Daerah ini tidak ada di rujukan nasional. Pakai berkas Excel atau CSV.".into());
        }
        return Ok((baris, wilayah_service::SUMBER_RUJUKAN.into()));
    };
    let p = std::path::Path::new(path);
    let nama = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let tabel = if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv")) {
        let isi = std::fs::read(p).map_err(|e| format!("Gagal membuka {nama}: {e}"))?;
        wilayah_service::tabel_dari_csv(&String::from_utf8_lossy(&isi))
    } else {
        let sc = state.sidecar.as_ref().ok_or("Sidecar tidak tersedia. Simpan berkas sebagai CSV lalu coba lagi.")?;
        let lembar = sc.call("inspect_file", json!({ "path": path }))?;
        let cocok = lembar.as_object().into_iter().flatten().find(|(_, l)| {
            let kolom: Vec<&str> = l["columns"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            wilayah_service::kolom_cocok(&kolom)
        });
        let (sheet, _) = cocok.ok_or("Tidak ada lembar dengan kolom Kode dan Nama di berkas ini.")?;
        let hasil = sc.call("read_table", json!({ "path": path, "sheet": sheet, "out_dir": null }))?;
        cmd_baca_jsonl(hasil["out_path"].as_str().unwrap_or("").to_string())?
    };
    Ok((wilayah_service::baris_dari_tabel(&tabel)?, format!("Berkas {nama}")))
}

/// Pilih daerah aplikasi (sekali di awal, atau diganti selama belum ada data), lalu siapkan
/// dataset dan dasbor bawaannya.
#[tauri::command]
pub fn cmd_pilih_daerah(
    state: State<DbState>,
    kode: Option<String>,
    berkas: Option<String>,
    instansi: String,
    singkatan: String,
) -> Result<(), String> {
    let (baris, sumber) = baca_wilayah(&state, kode.as_deref(), berkas.as_deref())?;
    let mut conn = kunci!(state);
    wilayah_service::simpan_instansi(&conn, &instansi, &singkatan)?;
    wilayah_service::pilih_daerah(&mut conn, &baris, &sumber, PENGGUNA)?;
    indeks_desa::siapkan_bawaan(&mut conn, "sistem")
}

#[tauri::command]
pub fn cmd_simpan_instansi(state: State<DbState>, instansi: String, singkatan: String) -> Result<(), String> {
    let conn = kunci!(state);
    wilayah_service::simpan_instansi(&conn, &instansi, &singkatan)
}

#[tauri::command]
pub fn cmd_daftar_wilayah(state: State<DbState>) -> Result<Vec<WilayahTersimpan>, String> {
    let conn = kunci!(state);
    wilayah_service::daftar(&conn)
}

fn kode_utama(state: &DbState) -> Result<Option<String>, String> {
    let conn = kunci!(state);
    Ok(wilayah_service::utama(&conn)?.and_then(|u| u.kode))
}

/// Perbedaan wilayah tersimpan dengan berkas, atau dengan rujukan nasional bila tanpa berkas.
#[tauri::command]
pub fn cmd_banding_wilayah(state: State<DbState>, berkas: Option<String>) -> Result<Vec<Beda>, String> {
    let kode = kode_utama(&state)?;
    let (baris, _) = baca_wilayah(&state, kode.as_deref(), berkas.as_deref())?;
    let conn = kunci!(state);
    wilayah_service::banding(&conn, &baris)
}

#[tauri::command]
pub fn cmd_terapkan_wilayah(
    state: State<DbState>,
    berkas: Option<String>,
    pilihan: Vec<String>,
    alasan: String,
) -> Result<usize, String> {
    let kode = kode_utama(&state)?;
    let (baris, sumber) = baca_wilayah(&state, kode.as_deref(), berkas.as_deref())?;
    let mut conn = kunci!(state);
    wilayah_service::terapkan(&mut conn, &baris, &pilihan, &sumber, &alasan, PENGGUNA)
}

#[tauri::command]
pub fn cmd_simpan_wilayah(state: State<DbState>, input: WilayahInput) -> Result<(), String> {
    let mut conn = kunci!(state);
    wilayah_service::simpan(&mut conn, &input, PENGGUNA)
}

#[tauri::command]
pub fn cmd_atur_wilayah_aktif(state: State<DbState>, id: i64, aktif: bool, alasan: String) -> Result<(), String> {
    let mut conn = kunci!(state);
    wilayah_service::atur_aktif(&mut conn, id, aktif, &alasan, PENGGUNA)
}

/// Simpan daftar wilayah ke Excel. Berkasnya bisa disunting lalu dipakai lagi untuk memperbarui.
#[tauri::command]
pub fn cmd_ekspor_wilayah(state: State<DbState>, path: String) -> Result<(), String> {
    let (profil, daftar) = {
        let conn = kunci!(state);
        (wilayah_service::profil(&conn)?.ok_or("Pilih daerah dulu.")?, wilayah_service::daftar(&conn)?)
    };
    let mut rows = vec![json!([profil.kode, profil.nama_lengkap, "kabupaten/kota", ""])];
    rows.extend(
        daftar.iter().filter(|w| w.valid_to.is_none()).map(|w| json!([w.kode, w.nama, w.jenis, w.kecamatan])),
    );
    let sc = state.sidecar.as_ref().ok_or("Sidecar tidak tersedia. Ekspor Excel tidak dapat dijalankan.")?;
    sc.call("write_xlsx", json!({
        "out_path": path,
        "sheets": [{ "name": "Wilayah", "columns": ["Kode", "Nama", "Tingkat", "Kecamatan"], "rows": rows }],
    }))?;
    Ok(())
}

// ============================================================
// AUDIT
// ============================================================

#[tauri::command]
pub fn cmd_audit_log(
    state: State<DbState>,
    entity_type: String,
    entity_id: i64,
    limit: Option<i64>,
) -> Result<Vec<EntriAuditLog>, String> {
    let conn = kunci!(state);
    let limit = limit.unwrap_or(100);
    let mut stmt = conn.prepare(
        "SELECT id,entity_type,entity_id,action,field,old_value,new_value,reason,changed_by,changed_at
         FROM audit_log WHERE entity_type=?1 AND entity_id=?2
         ORDER BY changed_at DESC LIMIT ?3",
    ).map_err(|e| format!("Gagal menyiapkan kueri audit: {e}"))?;
    let rows = stmt.query_map(
        rusqlite::params![entity_type, entity_id, limit],
        |r| Ok(EntriAuditLog {
            id:          r.get(0)?,
            entity_type: r.get(1)?,
            entity_id:   r.get(2)?,
            action:      r.get(3)?,
            field:       r.get(4)?,
            old_value:   r.get(5)?,
            new_value:   r.get(6)?,
            reason:      r.get(7)?,
            changed_by:  r.get(8)?,
            changed_at:  r.get(9)?,
        }),
    ).map_err(|e| format!("Gagal membaca audit log: {e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Gagal membaca audit log: {e}"))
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
        return Err(format!("File backup tidak ditemukan: {}", backup_path.display()));
    }
    let mut conn = kunci!(state);
    // Jalankan restore ke db_path; conn masih terbuka tapi backup API
    // membuka koneksi src/dst sendiri — aman karena WAL aktif.
    backup::restore_dari_backup(&backup_path, &state.db_path, &state.backup_dir)?;
    // Reload koneksi agar cache query Rust mengacu ke data yang baru.
    *conn = migrations::open_and_migrate(&state.db_path)?;
    // Cadangan dari versi lama belum mencatat daerahnya.
    siapkan(&mut conn)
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
        cmd_audit_log,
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
) -> Result<Value, String> {
    match &state.sidecar {
        None => Err("Sidecar tidak tersedia. Impor Excel tidak dapat dijalankan.".to_string()),
        Some(sc) => sc.call("read_table", json!({
            "path": path,
            "sheet": sheet,
            "out_dir": out_dir,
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
    indicator_service::buat(&conn, &input)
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
) -> Result<(), String> {
    let conn = kunci!(state);
    indicator_service::ubah(&conn, id, &input)
}

#[tauri::command]
pub fn cmd_arsipkan_indicator(
    state: State<DbState>,
    id: i64,
) -> Result<(), String> {
    let conn = kunci!(state);
    indicator_service::arsipkan(&conn, id)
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

#[tauri::command]
pub fn cmd_ekspor_csv(
    state: State<DbState>,
    profile_id: String,
    period_value: String,
    region_id: i64,
) -> Result<String, String> {
    let conn = kunci!(state);
    let lembar = sdi_service::susun_lembar(&conn, &profile_id, &period_value, region_id)?;
    Ok(export_service::ke_csv(&lembar))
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
    Ok(rows)
}

/// Cocokkan nama atau kode wilayah dari berkas ke desa dan kelurahan daerah ini.
#[tauri::command]
pub fn cmd_match_units(state: State<DbState>, names: Vec<String>) -> Result<Vec<Cocok>, String> {
    let conn = kunci!(state);
    wilayah_service::cocokkan(&conn, &names)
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

#[tauri::command]
pub fn cmd_generate_template(
    state: State<DbState>,
    dataset_id: i64,
    period_value: Option<String>,
) -> Result<String, String> {
    let conn = kunci!(state);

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

    // Nama wilayah sudah terisi, supaya ejaannya pasti cocok saat diimpor lagi.
    let hanya_desa = quality_service::cakupan_dataset(&conn, dataset_id)?.as_deref() == Some("desa")
        || quality_service::dataset_indeks_desa(&conn, dataset_id)?;
    let wilayah: Vec<String> =
        wilayah_service::nama_unik(&conn, hanya_desa)?.into_iter().map(|(_, n)| n).collect();

    let out_path = std::env::temp_dir()
        .join(format!("template_{}_{}.xlsx", dataset_id,
            period_value.as_deref().unwrap_or("kosong")));

    let sidecar = state.sidecar.as_ref()
        .ok_or_else(|| "Sidecar tidak tersedia. Template Excel membutuhkan sidecar.".to_string())?;

    sidecar.call("generate_template", serde_json::json!({
        "dataset_name": dataset.0,
        "period_value": period_value.unwrap_or_default(),
        "columns": variabel,
        "units": wilayah,
        "out_path": out_path.to_string_lossy(),
    })).map_err(|e| format!("Gagal membuat template: {e}"))?;

    Ok(out_path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn cmd_buka_file(path: String) -> Result<(), String> {
    // Buka folder yang berisi file di file manager sistem
    let folder = std::path::Path::new(&path)
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or(path.clone());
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
    dataset_period_service::pindah(&mut conn, &input, PENGGUNA)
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
