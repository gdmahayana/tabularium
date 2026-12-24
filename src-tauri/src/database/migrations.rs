//! Pembuka koneksi SQLite dan sistem migrasi TABULARIUM.
//!
//! Aturan:
//! * Migrasi = file SQL bernomor di `src-tauri/migrations/`, disematkan ke biner
//!   lewat `include_str!` (pemasang tidak perlu membawa folder terpisah).
//! * Migrasi yang sudah dijalankan tidak boleh diubah: checksum SHA-256 dicatat
//!   dan dibandingkan setiap kali aplikasi dibuka.
//! * Tiap migrasi berjalan dalam satu transaksi; gagal berarti tidak ada yang berubah.
//! * Hanya Rust yang menulis ke database (keputusan K-02).

use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

/// Mode WAL diuji dulu sebelum diterapkan permanen (dokumen induk 8.3).
/// Ubah ke `false` bila uji menunjukkan masalah.
const GUNAKAN_WAL: bool = true;

pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

/// Daftar migrasi, berurutan. Tambahkan entri baru di akhir; jangan mengubah yang lama.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "0001_init",
        sql: include_str!("../../migrations/0001_init.sql"),
    },
    Migration {
        version: 2,
        name: "0002_audit_triggers",
        sql: include_str!("../../migrations/0002_audit_triggers.sql"),
    },
    Migration {
        version: 3,
        name: "0003_import_quality",
        sql: include_str!("../../migrations/0003_import_quality.sql"),
    },
    Migration {
        version: 4,
        name: "0004_indicator",
        sql: include_str!("../../migrations/0004_indicator.sql"),
    },
    Migration {
        version: 5,
        name: "0005_portal_mapping",
        sql: include_str!("../../migrations/0005_portal_mapping.sql"),
    },
    Migration {
        version: 6,
        name: "0006_sdi_workbench",
        sql: include_str!("../../migrations/0006_sdi_workbench.sql"),
    },
    Migration {
        version: 7,
        name: "0007_ref_unit_village_type",
        sql: include_str!("../../migrations/0007_ref_unit_village_type.sql"),
    },
    Migration {
        version: 8,
        name: "0008_ref_village_status",
        sql: include_str!("../../migrations/0008_ref_village_status.sql"),
    },
    Migration {
        version: 9,
        name: "0009_indicator_aggregate_metadata",
        sql: include_str!("../../migrations/0009_indicator_aggregate_metadata.sql"),
    },
    Migration {
        version: 10,
        name: "0010_dataset_period",
        sql: include_str!("../../migrations/0010_dataset_period.sql"),
    },
    Migration {
        version: 11,
        name: "0011_dashboard_widget",
        sql: include_str!("../../migrations/0011_dashboard_widget.sql"),
    },
    Migration {
        version: 12,
        name: "0012_validation_correction",
        sql: include_str!("../../migrations/0012_validation_correction.sql"),
    },
    Migration {
        version: 13,
        name: "0013_metadata_package",
        sql: include_str!("../../migrations/0013_metadata_package.sql"),
    },
    Migration {
        version: 14,
        name: "0014_reference_list",
        sql: include_str!("../../migrations/0014_reference_list.sql"),
    },
    Migration {
        version: 15,
        name: "0015_list_link",
        sql: include_str!("../../migrations/0015_list_link.sql"),
    },
    Migration {
        version: 16,
        name: "0016_free_rows",
        sql: include_str!("../../migrations/0016_free_rows.sql"),
    },
    Migration {
        version: 17,
        name: "0017_personal_data",
        sql: include_str!("../../migrations/0017_personal_data.sql"),
    },
    Migration {
        version: 18,
        name: "0018_indicator_unit_count",
        sql: include_str!("../../migrations/0018_indicator_unit_count.sql"),
    },
    Migration {
        version: 19,
        name: "0019_dataset_archive",
        sql: include_str!("../../migrations/0019_dataset_archive.sql"),
    },
];

/// Migrasi yang membangun ulang tabel yang dirujuk tabel lain. SQLite hanya bisa melakukannya
/// dengan `foreign_keys` OFF, dan pengaturan itu tidak bisa diubah di dalam transaksi. Sebagai
/// gantinya relasi diperiksa dan isi setiap tabel dibandingkan sebelum commit.
const BANGUN_ULANG: &[i64] = &[14, 15];

/// SHA-256 dari isi SQL. Akhir baris dinormalisasi agar hasilnya sama di Windows dan Linux.
pub fn checksum(sql: &str) -> String {
    let normal = sql.replace("\r\n", "\n");
    Sha256::digest(normal.as_bytes())
        .iter()
        .map(|b| format!("{:02x}", b))
        .collect()
}

/// Pengaturan wajib untuk setiap koneksi. `foreign_keys` tidak tersimpan di berkas
/// database sehingga harus diaktifkan pada setiap koneksi baru.
pub fn configure(conn: &Connection) -> Result<(), String> {
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(|e| format!("Gagal mengaktifkan pemeriksaan relasi data: {e}"))?;
    // Isi yang dihapus ditimpa nol, supaya data pribadi yang dihapus tidak tersisa di berkas.
    conn.pragma_update_and_check(None, "secure_delete", "ON", |_| Ok(()))
        .map_err(|e| format!("Gagal mengaktifkan penghapusan aman: {e}"))?;
    conn.busy_timeout(Duration::from_secs(5))
        .map_err(|e| format!("Gagal mengatur batas tunggu database: {e}"))?;
    if GUNAKAN_WAL {
        conn.pragma_update_and_check(None, "journal_mode", "WAL", |r| r.get::<_, String>(0))
            .map_err(|e| format!("Gagal mengaktifkan mode WAL: {e}"))?;
    }
    Ok(())
}

/// Buka (atau buat) database di `path`, atur koneksi, lalu jalankan migrasi tertunda.
pub fn open_and_migrate(path: &Path) -> Result<Connection, String> {
    let mut conn = Connection::open(path)
        .map_err(|e| format!("Tidak dapat membuka database di {}: {e}", path.display()))?;
    configure(&conn)?;
    run_migrations(&mut conn)?;
    crate::database::personal_service::buang_semua_bekal(&conn)?;
    Ok(conn)
}

/// Seperti [open_and_migrate], tetapi database yang sudah berisi dicadangkan dulu bila ada
/// migrasi yang akan dijalankan. Bila cadangan gagal dibuat, database tidak diubah.
pub fn buka_dengan_cadangan(path: &Path, backup_dir: &Path) -> Result<Connection, String> {
    let mut conn = Connection::open(path)
        .map_err(|e| format!("Tidak dapat membuka database di {}: {e}", path.display()))?;
    configure(&conn)?;
    if !migrasi_tertunda(&conn)?.is_empty() && !migrasi_terpasang(&conn)?.is_empty() {
        crate::database::backup::buat_backup(&conn, backup_dir)
            .map_err(|e| format!("Database belum diperbarui karena cadangannya gagal dibuat. {e}"))?;
    }
    run_migrations(&mut conn)?;
    crate::database::personal_service::buang_semua_bekal(&conn)?;
    Ok(conn)
}

fn pastikan_tabel_migrasi(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS migration (
            version    INTEGER PRIMARY KEY NOT NULL,
            name       TEXT NOT NULL,
            checksum   TEXT NOT NULL,
            applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
        ) STRICT;",
    )
    .map_err(|e| format!("Gagal menyiapkan tabel riwayat migrasi: {e}"))
}

/// version -> checksum yang tercatat.
fn migrasi_terpasang(conn: &Connection) -> Result<HashMap<i64, String>, String> {
    let mut stmt = conn
        .prepare("SELECT version, checksum FROM migration")
        .map_err(|e| format!("Gagal membaca riwayat migrasi: {e}"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| format!("Gagal membaca riwayat migrasi: {e}"))?;
    let mut hasil = HashMap::new();
    for baris in rows {
        let (v, c) = baris.map_err(|e| format!("Gagal membaca riwayat migrasi: {e}"))?;
        hasil.insert(v, c);
    }
    Ok(hasil)
}

/// Nama migrasi yang belum dijalankan. Dipakai pemanggil untuk membuat backup
/// otomatis sebelum migrasi (dokumen induk 8.6).
pub fn migrasi_tertunda(conn: &Connection) -> Result<Vec<&'static str>, String> {
    pastikan_tabel_migrasi(conn)?;
    let terpasang = migrasi_terpasang(conn)?;
    Ok(MIGRATIONS
        .iter()
        .filter(|m| !terpasang.contains_key(&m.version))
        .map(|m| m.name)
        .collect())
}

/// Jalankan semua migrasi yang belum terpasang. Mengembalikan nama migrasi yang baru dijalankan.
pub fn run_migrations(conn: &mut Connection) -> Result<Vec<String>, String> {
    run_migrations_sampai(conn, i64::MAX)
}

/// Seperti [run_migrations], tetapi berhenti di versi `sampai`. Dipakai tes migrasi data lama.
pub fn run_migrations_sampai(conn: &mut Connection, sampai: i64) -> Result<Vec<String>, String> {
    pastikan_tabel_migrasi(conn)?;
    let terpasang = migrasi_terpasang(conn)?;

    // Database dibuat oleh versi aplikasi yang lebih baru.
    let versi_tertinggi = MIGRATIONS.iter().map(|m| m.version).max().unwrap_or(0);
    if let Some(v) = terpasang.keys().filter(|v| **v > versi_tertinggi).max() {
        return Err(format!(
            "Database ini dibuat oleh versi TABULARIUM yang lebih baru (migrasi {v}). \
             Perbarui aplikasi sebelum membukanya."
        ));
    }

    // Migrasi lama tidak boleh berubah.
    for m in MIGRATIONS {
        if let Some(tercatat) = terpasang.get(&m.version) {
            if *tercatat != checksum(m.sql) {
                return Err(format!(
                    "Berkas migrasi {} berbeda dari yang pernah dijalankan pada database ini. \
                     Migrasi lama tidak boleh diubah; buat migrasi baru.",
                    m.name
                ));
            }
        }
    }

    let mut dijalankan = Vec::new();
    for m in MIGRATIONS
        .iter()
        .filter(|m| !terpasang.contains_key(&m.version) && m.version <= sampai)
    {
        if BANGUN_ULANG.contains(&m.version) {
            conn.pragma_update(None, "foreign_keys", "OFF")
                .map_err(|e| format!("Gagal menyiapkan migrasi {}: {e}", m.name))?;
            let hasil = jalankan(conn, m, true);
            conn.pragma_update(None, "foreign_keys", "ON")
                .map_err(|e| format!("Gagal mengaktifkan pemeriksaan relasi data: {e}"))?;
            hasil?;
        } else {
            jalankan(conn, m, false)?;
        }
        dijalankan.push(m.name.to_string());
    }
    Ok(dijalankan)
}

/// Satu migrasi dalam satu transaksi. `bandingkan`: tolak bila isi lama berubah atau relasi putus.
fn jalankan(conn: &mut Connection, m: &Migration, bandingkan: bool) -> Result<(), String> {
    let tx = conn
        .transaction()
        .map_err(|e| format!("Gagal memulai migrasi {}: {e}", m.name))?;
    let sebelum = if bandingkan { sidik_semua(&tx)? } else { Vec::new() };
    tx.execute_batch(m.sql)
        .map_err(|e| format!("Migrasi {} gagal dan dibatalkan: {e}", m.name))?;
    if bandingkan {
        for lama in &sebelum {
            if sidik(&tx, &lama.tabel, &lama.kolom, lama.rentang)? != (lama.baris, lama.sidik.clone()) {
                return Err(format!(
                    "Migrasi {} dibatalkan: isi tabel {} berubah. Data Anda tetap seperti semula.",
                    m.name, lama.tabel
                ));
            }
        }
        let putus: i64 = tx
            .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r.get(0))
            .map_err(|e| format!("Gagal memeriksa relasi data: {e}"))?;
        if putus > 0 {
            return Err(format!(
                "Migrasi {} dibatalkan: {putus} relasi data terputus. Data Anda tetap seperti semula.",
                m.name
            ));
        }
    }
    tx.execute(
        "INSERT INTO migration (version, name, checksum) VALUES (?1, ?2, ?3)",
        params![m.version, m.name, checksum(m.sql)],
    )
    .map_err(|e| format!("Gagal mencatat migrasi {}: {e}", m.name))?;
    tx.commit()
        .map_err(|e| format!("Gagal menyelesaikan migrasi {}: {e}", m.name))
}

struct SidikTabel {
    tabel: String,
    kolom: Vec<String>,
    /// rowid terkecil dan terbesar sebelum migrasi; baris bawaan baru berada di luarnya.
    rentang: (i64, i64),
    baris: i64,
    sidik: String,
}

/// Jumlah baris dan SHA-256 seluruh isi kolom `kolom`, urut rowid.
fn sidik(conn: &Connection, tabel: &str, kolom: &[String], rentang: (i64, i64)) -> Result<(i64, String), String> {
    let gagal = |e: rusqlite::Error| format!("Gagal membandingkan tabel {tabel}: {e}");
    let daftar = kolom.iter().map(|k| format!("\"{k}\"")).collect::<Vec<_>>().join(", ");
    let mut st = conn
        .prepare(&format!(
            "SELECT rowid, {daftar} FROM \"{tabel}\" WHERE rowid BETWEEN ?1 AND ?2 ORDER BY rowid"
        ))
        .map_err(gagal)?;
    let mut rows = st.query([rentang.0, rentang.1]).map_err(gagal)?;
    let (mut n, mut h) = (0, Sha256::new());
    while let Some(r) = rows.next().map_err(gagal)? {
        n += 1;
        for i in 0..=kolom.len() {
            h.update(format!("{:?}\u{1f}", r.get_ref(i).map_err(gagal)?).as_bytes());
        }
    }
    Ok((n, h.finalize().iter().map(|b| format!("{b:02x}")).collect()))
}

fn sidik_semua(conn: &Connection) -> Result<Vec<SidikTabel>, String> {
    let gagal = |e: rusqlite::Error| format!("Gagal membaca susunan tabel: {e}");
    let tabel: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name <> 'migration'")
        .map_err(gagal)?
        .query_map([], |r| r.get(0))
        .map_err(gagal)?
        .collect::<Result<_, _>>()
        .map_err(gagal)?;
    let mut hasil = Vec::new();
    for t in tabel {
        let rentang: (Option<i64>, Option<i64>) = conn
            .query_row(&format!("SELECT min(rowid), max(rowid) FROM \"{t}\""), [], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(gagal)?;
        let (Some(a), Some(b)) = rentang else { continue };
        let kolom: Vec<String> = conn
            .prepare("SELECT name FROM pragma_table_info(?1)")
            .map_err(gagal)?
            .query_map([&t], |r| r.get(0))
            .map_err(gagal)?
            .collect::<Result<_, _>>()
            .map_err(gagal)?;
        let (baris, sidik) = sidik(conn, &t, &kolom, (a, b))?;
        hasil.push(SidikTabel { tabel: t, kolom, rentang: (a, b), baris, sidik });
    }
    Ok(hasil)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn baru() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        configure(&c).unwrap();
        run_migrations(&mut c).unwrap();
        c
    }

    fn seed(c: &Connection) {
        c.execute_batch(
            "INSERT INTO ref_unit (id, name, level) VALUES (1, 'Karangasem', 'kabupaten');
             INSERT INTO ref_unit (id, name, level, parent_id) VALUES (2, 'Desa A', 'desa', 1);
             INSERT INTO dataset (id, name, period_type) VALUES (1, 'PKK', 'tahunan');
             INSERT INTO dataset (id, name, period_type) VALUES (2, 'Aset', 'tahunan');
             INSERT INTO variable (id, dataset_id, name, code, data_type)
                 VALUES (1, 1, 'Jumlah kelompok PKK', 'jumlah_kelompok_pkk', 'integer');",
        )
        .unwrap();
    }

    fn obs(c: &Connection, dataset: i64, periode: &str, status: &str, nilai: Option<f64>) -> rusqlite::Result<usize> {
        c.execute(
            "INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_status, value_num)
             VALUES (?1, 1, 2, ?2, ?3, ?4)",
            params![dataset, periode, status, nilai],
        )
    }

    #[test]
    fn migrasi_bersih_membuat_semua_tabel() {
        let c = baru();
        for tabel in [
            "app_config", "ref_unit", "ref_period_type", "batch", "dataset", "variable",
            "label", "dataset_label", "variable_label", "dimension", "dimension_value",
            "observation", "audit_log", "migration",
        ] {
            let n: i64 = c
                .query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1", [tabel], |r| r.get(0))
                .unwrap();
            assert_eq!(n, 1, "tabel {tabel} tidak ada");
        }
    }

    #[test]
    fn migrasi_kedua_kali_tidak_menjalankan_apa_apa() {
        let mut c = baru();
        assert!(run_migrations(&mut c).unwrap().is_empty());
        assert!(migrasi_tertunda(&c).unwrap().is_empty());
    }

    #[test]
    fn perubahan_berkas_migrasi_lama_terdeteksi() {
        let mut c = baru();
        c.execute("UPDATE migration SET checksum = 'palsu' WHERE version = 1", []).unwrap();
        let err = run_migrations(&mut c).unwrap_err();
        assert!(err.contains("0001_init"), "{err}");
    }

    #[test]
    fn database_dari_versi_lebih_baru_ditolak() {
        let mut c = baru();
        c.execute("INSERT INTO migration (version, name, checksum) VALUES (999, 'masa_depan', 'x')", []).unwrap();
        assert!(run_migrations(&mut c).unwrap_err().contains("lebih baru"));
    }

    #[test]
    fn catatan_audit_tidak_bisa_diubah_atau_dihapus() {
        let c = baru();
        c.execute(
            "INSERT INTO audit_log (entity_type, entity_id, action, changed_by) VALUES ('dataset', 1, 'create', 'uji')",
            [],
        ).unwrap();
        assert!(c.execute("UPDATE audit_log SET reason = 'x'", []).is_err());
        assert!(c.execute("DELETE FROM audit_log", []).is_err());
    }

    #[test]
    fn nol_sebenarnya_berbeda_dari_kosong() {
        let c = baru();
        seed(&c);
        obs(&c, 1, "2026", "terisi", Some(0.0)).unwrap(); // nol sebenarnya: sah
        assert!(obs(&c, 1, "2027", "kosong", Some(0.0)).is_err()); // kosong tidak boleh membawa nilai
        assert!(obs(&c, 1, "2028", "terisi", None).is_err()); // terisi wajib bernilai
        obs(&c, 1, "2029", "tidak_berlaku", None).unwrap();
    }

    #[test]
    fn observasi_ganda_ditolak() {
        let c = baru();
        seed(&c);
        obs(&c, 1, "2026", "terisi", Some(1.0)).unwrap();
        assert!(obs(&c, 1, "2026", "terisi", Some(2.0)).is_err());
    }

    #[test]
    fn variabel_harus_milik_dataset_yang_sama() {
        let c = baru();
        seed(&c);
        assert!(obs(&c, 2, "2026", "terisi", Some(1.0)).is_err()); // variabel 1 milik dataset 1
    }

    #[test]
    fn dataset_berobservasi_tidak_bisa_dihapus() {
        let c = baru();
        seed(&c);
        obs(&c, 1, "2026", "terisi", Some(1.0)).unwrap();
        assert!(c.execute("DELETE FROM dataset WHERE id = 1", []).is_err());
        assert!(c.execute("DELETE FROM dataset WHERE id = 2", []).is_ok()); // dataset kosong boleh
    }

    /// Database versi 13 dengan isi sintetis di banyak tabel.
    fn versi_13(c: &mut Connection) {
        run_migrations_sampai(c, 13).unwrap();
        seed(c);
        c.execute_batch(
            "UPDATE ref_unit SET code = '99', valid_from = '2020-01-01' WHERE id = 1;
             UPDATE ref_unit SET village_type = 'desa' WHERE id = 2;
             INSERT INTO dataset_period (dataset_id, period_value, status) VALUES (1, '2025', 'draf'), (1, '2026', 'draf');
             INSERT INTO indicator (id, code, name, formula, created_at, updated_at) VALUES (1, 'i', 'I', 'a', 'x', 'x');
             INSERT INTO indicator_result (indicator_id, method_version, region_id, period_value, value_num, value_status, computed_at)
                 VALUES (1, 1, 2, '2026', 7.5, 'terisi', 'x');
             INSERT INTO audit_log (entity_type, entity_id, action, changed_by) VALUES ('dataset', 1, 'create', 'uji');",
        )
        .unwrap();
        obs(c, 1, "2025", "terisi", Some(0.0)).unwrap();
        obs(c, 1, "2026", "terisi", Some(7.5)).unwrap();
        obs(c, 1, "2027", "tidak_berlaku", None).unwrap();
        c.execute("UPDATE dataset_period SET status = 'diserahkan', locked = 1 WHERE period_value = '2025'", []).unwrap();
    }

    #[test]
    fn daftar_acuan_tidak_mengubah_data_lama() {
        let mut c = Connection::open_in_memory().unwrap();
        configure(&c).unwrap();
        versi_13(&mut c);
        let lama = sidik_semua(&c).unwrap();
        assert!(lama.iter().any(|t| t.tabel == "observation" && t.baris == 3));
        run_migrations(&mut c).unwrap();
        for t in &lama {
            assert_eq!(sidik(&c, &t.tabel, &t.kolom, t.rentang).unwrap(), (t.baris, t.sidik.clone()), "{}", t.tabel);
        }
        let fk: i64 = c.query_row("PRAGMA foreign_keys", [], |r| r.get(0)).unwrap();
        assert_eq!(fk, 1);
        let acuan: (i64, String) = c
            .query_row("SELECT list_id, row_level FROM dataset WHERE id = 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(acuan, (1, "desa".into()));
        // Relasi dan kunci periode tetap berlaku sesudah tabel dibangun ulang.
        assert!(c.execute("DELETE FROM ref_unit WHERE id = 2", []).is_err());
        assert!(c.execute("UPDATE observation SET value_num = 1 WHERE period_value = '2025'", []).is_err());
    }

    #[test]
    fn migrasi_yang_mengubah_isi_dibatalkan() {
        let mut c = Connection::open_in_memory().unwrap();
        configure(&c).unwrap();
        versi_13(&mut c);
        let rusak = |sql| Migration { version: 99, name: "rusak", sql };
        let e = jalankan(&mut c, &rusak("UPDATE observation SET value_num = 8 WHERE value_num = 7.5;"), true).unwrap_err();
        assert!(e.contains("observation berubah"), "{e}");
        let n: f64 = c.query_row("SELECT max(value_num) FROM observation", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 7.5);
        c.pragma_update(None, "foreign_keys", "OFF").unwrap();
        let e = jalankan(&mut c, &rusak("INSERT INTO variable (dataset_id, name, code, data_type) VALUES (77, 'x', 'x', 'text');"), true)
            .unwrap_err();
        assert!(e.contains("relasi"), "{e}");
    }

    #[test]
    fn cadangan_dibuat_sebelum_migrasi() {
        let dir = tempfile::tempdir().unwrap();
        let (db, cadangan) = (dir.path().join("a.sqlite"), dir.path().join("cadangan"));
        let jumlah = || std::fs::read_dir(&cadangan).map_or(0, |d| {
            d.filter(|f| f.as_ref().is_ok_and(|f| f.path().extension().is_some_and(|e| e == "sqlite"))).count()
        });
        {
            let mut c = Connection::open(&db).unwrap();
            configure(&c).unwrap();
            versi_13(&mut c);
        }
        drop(buka_dengan_cadangan(&db, &cadangan).unwrap());
        assert_eq!(jumlah(), 1);
        let isi = crate::database::backup::daftar_backup(&cadangan).unwrap().remove(0);
        let c = Connection::open(isi).unwrap();
        assert_eq!(migrasi_tertunda(&c).unwrap(), ["0014_reference_list", "0015_list_link", "0016_free_rows", "0017_personal_data", "0018_indicator_unit_count", "0019_dataset_archive"]);
        // Sudah terbaru, atau baru dibuat: tidak ada cadangan tambahan.
        drop(buka_dengan_cadangan(&db, &cadangan).unwrap());
        drop(buka_dengan_cadangan(&dir.path().join("baru.sqlite"), &cadangan).unwrap());
        assert_eq!(jumlah(), 1);
    }

    #[test]
    fn nilai_hanya_untuk_baris_dari_daftar_yang_sama() {
        let c = baru();
        seed(&c);
        c.execute("INSERT INTO ref_list (id, name, kind) VALUES (5, 'OPD', 'umum')", []).unwrap();
        c.execute("INSERT INTO ref_unit (id, list_id, name, level) VALUES (50, 5, 'Dinas A', 'item')", []).unwrap();
        assert!(c
            .execute("INSERT INTO observation (dataset_id, variable_id, unit_id, value_num) VALUES (1, 1, 50, 1)", [])
            .is_err());
    }
}
