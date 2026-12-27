// SPDX-License-Identifier: AGPL-3.0-only
pub mod commands;
pub mod data_lama;
pub mod database;
pub mod expression;
pub mod pdf;
pub mod sidecar;

use tauri::Manager;
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::cmd_buat_dataset,
            commands::cmd_ambil_dataset,
            commands::cmd_daftar_dataset,
            commands::cmd_ubah_dataset,
            commands::cmd_hapus_dataset,
            commands::cmd_buat_variable,
            commands::cmd_daftar_variable,
            commands::cmd_ubah_variable,
            commands::cmd_arsipkan_variable,
            commands::cmd_atur_urutan_variable,
            commands::cmd_daftar_unit,
            commands::cmd_daftar_anak_unit,
            commands::cmd_impor_wilayah_csv,
            commands::cmd_riwayat_perubahan,
            commands::cmd_rincian_perubahan,
            commands::cmd_cetak_riwayat,
            commands::cmd_daftar_label,
            commands::cmd_tambah_label_dataset,
            commands::cmd_hapus_label_dataset,
            commands::cmd_label_dataset,
            commands::cmd_buat_backup,
            commands::cmd_daftar_backup,
            commands::cmd_restore_backup,
            commands::cmd_inspeksi_file,
            commands::cmd_baca_tabel,
            commands::cmd_buat_sesi_impor,
            commands::cmd_simpan_staging,
            commands::cmd_simpan_unit_match,
            commands::cmd_komit_impor,
            commands::cmd_undo_batch,
            commands::cmd_validasi_impor,
            commands::cmd_periksa_kualitas,
            commands::cmd_simpan_catatan_temuan,
            commands::cmd_daftar_aturan,
            commands::cmd_simpan_aturan,
            commands::cmd_atur_aturan_aktif,
            commands::cmd_hapus_aturan,
            commands::cmd_tabel_perbaikan,
            commands::cmd_simpan_perbaikan,
            commands::cmd_riwayat_perbaikan,
            commands::cmd_buat_indicator,
            commands::cmd_ambil_indicator,
            commands::cmd_daftar_indicator,
            commands::cmd_ubah_indicator,
            commands::cmd_dampak_indicator,
            commands::cmd_arsipkan_indicator,
            commands::cmd_daftar_arsip,
            commands::cmd_dampak_arsip_dataset,
            commands::cmd_dampak_arsip_indikator,
            commands::cmd_arsipkan_dataset,
            commands::cmd_pulihkan_dataset,
            commands::cmd_pulihkan_indikator,
            commands::cmd_hitung_indicator,
            commands::cmd_hasil_indicator,
            commands::cmd_jumlah_usang,
            commands::cmd_hitung_ulang_usang,
            commands::cmd_daftar_periode_dataset,
            commands::cmd_syarat_periode,
            commands::cmd_riwayat_status_periode,
            commands::cmd_pindah_status_periode,
            commands::cmd_data_beranda,
            commands::cmd_daftar_widget,
            commands::cmd_tambah_widget,
            commands::cmd_ubah_widget,
            commands::cmd_hapus_widget,
            commands::cmd_urutkan_widget,
            commands::cmd_hitung_semua_indikator,
            commands::cmd_simpan_metadata_indicator,
            commands::cmd_tulis_publikasi,
            commands::cmd_daftar_status_desa,
            commands::cmd_siapkan_dataset_indeks_desa,
            commands::cmd_ambil_metadata_indicator,
            commands::cmd_ringkasan_status_desa,
            commands::cmd_periksa_status_desa,
            commands::cmd_daftar_semua_label,
            commands::cmd_beri_label_variabel,
            commands::cmd_cabut_label_variabel,
            commands::cmd_label_variabel,
            commands::cmd_beri_label_indikator,
            commands::cmd_cabut_label_indikator,
            commands::cmd_label_indikator,
            commands::cmd_entitas_sektoral,
            commands::cmd_buat_mapping,
            commands::cmd_ubah_mapping,
            commands::cmd_hapus_mapping,
            commands::cmd_daftar_mapping,
            commands::cmd_susun_lembar,
            commands::cmd_tandai_sel,
            commands::cmd_batal_tandai_sel,
            commands::cmd_tandai_perlu_diperbarui,
            commands::cmd_ringkasan_lembar,
            commands::cmd_catat_submission,
            commands::cmd_daftar_submission,
            commands::cmd_ekspor_csv,
            commands::cmd_ekspor_json,
            commands::cmd_baca_jsonl,
            commands::cmd_match_units,
            commands::cmd_daftar_acuan,
            commands::cmd_pilihan_hitung_acuan,
            commands::cmd_isi_acuan,
            commands::cmd_pilihan_hubungan,
            commands::cmd_simpan_baris_acuan,
            commands::cmd_atur_baris_acuan_aktif,
            commands::cmd_ganti_nama_acuan,
            commands::cmd_hapus_acuan,
            commands::cmd_atur_tujuan_acuan,
            commands::cmd_banding_acuan,
            commands::cmd_terapkan_acuan,
            commands::cmd_ekspor_acuan,
            commands::cmd_pilihan_rujukan,
            commands::cmd_pasang_rujukan,
            commands::cmd_indeks_desa_terpasang,
            commands::cmd_pasang_indeks_desa,
            commands::cmd_buat_acuan,
            commands::cmd_tambah_baris_acuan,
            commands::cmd_periksa_isian,
            commands::cmd_impor_isian,
            commands::cmd_templat_isian,
            commands::cmd_daftar_kolom,
            commands::cmd_simpan_kolom,
            commands::cmd_arsipkan_kolom,
            commands::cmd_tebak_tipe,
            commands::cmd_banding_baris,
            commands::cmd_impor_baris,
            commands::cmd_batalkan_baris,
            commands::cmd_simpan_baris,
            commands::cmd_hapus_baris,
            commands::cmd_halaman_baris,
            commands::cmd_ekspor_baris,
            commands::cmd_hapus_orang,
            commands::cmd_daftar_rekap,
            commands::cmd_buat_rekap,
            commands::cmd_arsipkan_rekap,
            commands::cmd_isi_kolom,
            commands::cmd_isi_langsung,
            commands::cmd_daftar_observasi,
            commands::cmd_generate_template,
            commands::cmd_buka_file,
            commands::cmd_pilihan_metadata,
            commands::cmd_daftar_kegiatan,
            commands::cmd_simpan_kegiatan,
            commands::cmd_arsipkan_kegiatan,
            commands::cmd_ambil_metadata_dataset,
            commands::cmd_simpan_metadata_dataset,
            commands::cmd_metadata_variabel,
            commands::cmd_simpan_metadata_variabel,
            commands::cmd_kelengkapan_metadata,
            commands::cmd_daftar_paket,
            commands::cmd_buat_paket,
            commands::cmd_profil_instansi,
            commands::cmd_simpan_profil_instansi,
        ])
        .setup(|app| {
            let data_dir = app.path().app_data_dir()
                .expect("Tidak dapat menentukan folder data aplikasi.");
            // Identifier lama `com.tauri.dev` dipakai bersama proyek Tauri lain.
            // Salin data lama sekali ke folder identifier baru (berkas lama tidak dihapus).
            if let Some(induk) = data_dir.parent() {
                let dir_lama = induk.join(data_lama::IDENTIFIER_LAMA);
                if dir_lama != data_dir {
                    if let Err(e) = data_lama::salin_bila_perlu(&dir_lama, &data_dir) {
                        eprintln!("Peringatan: data lama di {} belum tersalin: {e}", dir_lama.display());
                    }
                }
            }
            std::fs::create_dir_all(&data_dir)
                .expect("Gagal membuat folder data aplikasi.");
            let db_path     = data_dir.join("tabularium.sqlite");
            let backup_dir  = data_dir.join("backups");
            let program_sidecar = sidecar::cari_program(
                app.path().resource_dir().ok().as_deref(),
                std::env::current_exe().ok().as_deref().and_then(|p| p.parent()),
            );
            match commands::DbState::buka(db_path, backup_dir, &program_sidecar) {
                Ok(db_state) => {
                    app.manage(db_state);
                }
                // Aplikasi terpasang tidak punya terminal: tanpa pesan ini ia menutup tanpa sebab.
                Err(e) => {
                    eprintln!("Gagal membuka database: {e}");
                    for (_, jendela) in app.webview_windows() {
                        let _ = jendela.hide();
                    }
                    let app = app.handle().clone();
                    app.clone()
                        .dialog()
                        .message(format!("{e}\n\nData Anda tidak diubah. Lokasi data: {}", data_dir.display()))
                        .title("Tabularium tidak dapat dibuka")
                        .kind(MessageDialogKind::Error)
                        .show(move |_| app.exit(1));
                }
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tabularium");
}
