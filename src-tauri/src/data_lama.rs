// SPDX-License-Identifier: AGPL-3.0-only
//! Pemindahan folder data dari identifier lama `com.tauri.dev`.
//!
//! Identifier aplikasi menentukan folder data (mis. `~/.local/share/<identifier>`).
//! Versi awal memakai identifier bawaan Tauri `com.tauri.dev`, yang juga dipakai
//! proyek Tauri lain. Saat identifier diganti, basis data lama harus ikut, atau
//! pengguna akan melihat aplikasi kosong. Berkas lama hanya DISALIN, tidak dihapus,
//! agar selalu ada salinan bila terjadi masalah.

use std::fs;
use std::io;
use std::path::Path;

pub const IDENTIFIER_LAMA: &str = "com.tauri.dev";
const NAMA_DB: &str = "tabularium.sqlite";

/// Menyalin basis data dan folder cadangan dari `dir_lama` ke `dir_baru` bila
/// `dir_baru` belum punya basis data dan `dir_lama` punya.
/// Mengembalikan `true` bila ada yang disalin.
pub fn salin_bila_perlu(dir_lama: &Path, dir_baru: &Path) -> io::Result<bool> {
    let db_lama = dir_lama.join(NAMA_DB);
    let db_baru = dir_baru.join(NAMA_DB);
    if db_baru.exists() || !db_lama.is_file() {
        return Ok(false);
    }
    fs::create_dir_all(dir_baru)?;
    // Berkas WAL/SHM ikut disalin agar transaksi terakhir yang belum di-checkpoint tidak hilang.
    for akhiran in ["-wal", "-shm"] {
        let lama = dir_lama.join(format!("{NAMA_DB}{akhiran}"));
        if lama.is_file() {
            fs::copy(&lama, dir_baru.join(format!("{NAMA_DB}{akhiran}")))?;
        }
    }
    let cadangan_lama = dir_lama.join("backups");
    if cadangan_lama.is_dir() {
        let cadangan_baru = dir_baru.join("backups");
        fs::create_dir_all(&cadangan_baru)?;
        for entri in fs::read_dir(&cadangan_lama)? {
            let entri = entri?;
            if entri.file_type()?.is_file() {
                let tujuan = cadangan_baru.join(entri.file_name());
                if !tujuan.exists() {
                    fs::copy(entri.path(), tujuan)?;
                }
            }
        }
    }
    // Basis data utama disalin terakhir: bila langkah sebelumnya gagal,
    // percobaan berikutnya mengulang dari awal karena db_baru belum ada.
    fs::copy(&db_lama, &db_baru)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menyalin_db_wal_dan_cadangan() {
        let akar = tempfile::tempdir().unwrap();
        let lama = akar.path().join(IDENTIFIER_LAMA);
        let baru = akar.path().join("io.github.gdmahayana.tabularium");
        fs::create_dir_all(lama.join("backups")).unwrap();
        fs::write(lama.join(NAMA_DB), b"db").unwrap();
        fs::write(lama.join("tabularium.sqlite-wal"), b"wal").unwrap();
        fs::write(lama.join("backups/c1.sqlite"), b"c1").unwrap();

        assert!(salin_bila_perlu(&lama, &baru).unwrap());
        assert_eq!(fs::read(baru.join(NAMA_DB)).unwrap(), b"db");
        assert_eq!(
            fs::read(baru.join("tabularium.sqlite-wal")).unwrap(),
            b"wal"
        );
        assert_eq!(fs::read(baru.join("backups/c1.sqlite")).unwrap(), b"c1");
        // Berkas lama tetap ada.
        assert!(lama.join(NAMA_DB).exists());
    }

    #[test]
    fn tidak_menimpa_db_baru() {
        let akar = tempfile::tempdir().unwrap();
        let lama = akar.path().join("lama");
        let baru = akar.path().join("baru");
        fs::create_dir_all(&lama).unwrap();
        fs::create_dir_all(&baru).unwrap();
        fs::write(lama.join(NAMA_DB), b"lama").unwrap();
        fs::write(baru.join(NAMA_DB), b"baru").unwrap();

        assert!(!salin_bila_perlu(&lama, &baru).unwrap());
        assert_eq!(fs::read(baru.join(NAMA_DB)).unwrap(), b"baru");
    }

    #[test]
    fn tanpa_db_lama_tidak_berbuat_apa_apa() {
        let akar = tempfile::tempdir().unwrap();
        let lama = akar.path().join("lama");
        let baru = akar.path().join("baru");
        assert!(!salin_bila_perlu(&lama, &baru).unwrap());
        assert!(!baru.exists());
    }
}
