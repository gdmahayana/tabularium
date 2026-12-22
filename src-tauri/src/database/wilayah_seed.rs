// SPDX-License-Identifier: AGPL-3.0-only
//! Data wilayah bawaan Kabupaten Karangasem (kode Kemendagri 51.07).
//!
//! * Dijalankan saat aplikasi dibuka ([perbaiki_bila_perlu]) hanya untuk data lama, bukan sebagai
//!   migrasi, agar tes in-memory bebas memakai data wilayah sintetis sendiri.
//! * Sumber kode dan nama: Kepmendagri tentang kode dan data wilayah administrasi
//!   pemerintahan, disalin dari github.com/cahyadsn/wilayah (`db/wilayah.sql`).
//!   Isi: 8 kecamatan, 75 desa, 3 kelurahan. Kode wilayah adalah data publik,
//!   bukan data pengguna.
//! * Versi lama aplikasi menanam data yang salah (kode 5108 = Buleleng, 68 desa,
//!   sebagian nama keliru). Data lama itu diperbaiki di tempat: id tidak berubah,
//!   sehingga observasi yang sudah menempel ikut pindah ke kode yang benar.
//!   Setiap perubahan dicatat di audit_log dalam satu batch `koreksi`.
//!
//! AREA BERISIKO: menulis ke data pengguna (ref_unit). Butuh tinjauan manusia.

use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::database::audit::{buat_batch, catat_audit, EntriAudit};

/// (kode, nama, level, jenis desa). Jenis desa hanya untuk level `desa`:
/// digit ke-7 kode `1` = kelurahan, `2` = desa.
pub const WILAYAH_KARANGASEM: &[(&str, &str, &str, Option<&str>)] = &[
    ("51", "Bali", "provinsi", None),
    ("5107", "Karangasem", "kabupaten", None),
    ("510701", "Rendang", "kecamatan", None),
    ("5107012001", "Nongan", "desa", Some("desa")),
    ("5107012002", "Rendang", "desa", Some("desa")),
    ("5107012003", "Menanga", "desa", Some("desa")),
    ("5107012004", "Besakih", "desa", Some("desa")),
    ("5107012005", "Pempatan", "desa", Some("desa")),
    ("5107012006", "Pesaban", "desa", Some("desa")),
    ("510702", "Sidemen", "kecamatan", None),
    ("5107022001", "Tangkup", "desa", Some("desa")),
    ("5107022002", "Talibeng", "desa", Some("desa")),
    ("5107022003", "Sidemen", "desa", Some("desa")),
    ("5107022004", "Sangkan Gunung", "desa", Some("desa")),
    ("5107022005", "Telagatawang", "desa", Some("desa")),
    ("5107022006", "Sinduwati", "desa", Some("desa")),
    ("5107022007", "Tri Eka Buana", "desa", Some("desa")),
    ("5107022008", "Kertha Buana", "desa", Some("desa")),
    ("5107022009", "Lokasari", "desa", Some("desa")),
    ("5107022010", "Wisma Kerta", "desa", Some("desa")),
    ("510703", "Manggis", "kecamatan", None),
    ("5107032001", "Gegelang", "desa", Some("desa")),
    ("5107032002", "Antiga", "desa", Some("desa")),
    ("5107032003", "Ulakan", "desa", Some("desa")),
    ("5107032004", "Manggis", "desa", Some("desa")),
    ("5107032005", "Nyuh Tebel", "desa", Some("desa")),
    ("5107032006", "Tenganan", "desa", Some("desa")),
    ("5107032007", "Ngis", "desa", Some("desa")),
    ("5107032008", "Selumbung", "desa", Some("desa")),
    ("5107032009", "Padangbai", "desa", Some("desa")),
    ("5107032010", "Antiga Kelod", "desa", Some("desa")),
    ("5107032011", "Pesedahan", "desa", Some("desa")),
    ("5107032012", "Sengkidu", "desa", Some("desa")),
    ("510704", "Karangasem", "kecamatan", None),
    ("5107041002", "Subagan", "desa", Some("kelurahan")),
    ("5107041003", "Padangkerta", "desa", Some("kelurahan")),
    ("5107041004", "Karangasem", "desa", Some("kelurahan")),
    ("5107042001", "Bugbug", "desa", Some("desa")),
    ("5107042005", "Tumbu", "desa", Some("desa")),
    ("5107042006", "Seraya", "desa", Some("desa")),
    ("5107042007", "Seraya Barat", "desa", Some("desa")),
    ("5107042008", "Seraya Timur", "desa", Some("desa")),
    ("5107042009", "Pertima", "desa", Some("desa")),
    ("5107042010", "Tegalinggah", "desa", Some("desa")),
    ("5107042011", "Bukit", "desa", Some("desa")),
    ("510705", "Abang", "kecamatan", None),
    ("5107052001", "Ababi", "desa", Some("desa")),
    ("5107052002", "Tiyingtali", "desa", Some("desa")),
    ("5107052003", "Bunutan", "desa", Some("desa")),
    ("5107052004", "Tista", "desa", Some("desa")),
    ("5107052005", "Abang", "desa", Some("desa")),
    ("5107052006", "Pidpid", "desa", Some("desa")),
    ("5107052007", "Datah", "desa", Some("desa")),
    ("5107052008", "Culik", "desa", Some("desa")),
    ("5107052009", "Purwa Kerthi", "desa", Some("desa")),
    ("5107052010", "Kertha Mandala", "desa", Some("desa")),
    ("5107052011", "Laba Sari", "desa", Some("desa")),
    ("5107052012", "Nawa Kerti", "desa", Some("desa")),
    ("5107052013", "Kesimpar", "desa", Some("desa")),
    ("5107052014", "Tri Buana", "desa", Some("desa")),
    ("510706", "Bebandem", "kecamatan", None),
    ("5107062001", "Bungaya", "desa", Some("desa")),
    ("5107062002", "Budakeling", "desa", Some("desa")),
    ("5107062003", "Bebandem", "desa", Some("desa")),
    ("5107062004", "Sibetan", "desa", Some("desa")),
    ("5107062005", "Jungutan", "desa", Some("desa")),
    ("5107062006", "Bungaya Kangin", "desa", Some("desa")),
    ("5107062007", "Bhuana Giri", "desa", Some("desa")),
    ("5107062008", "Macang", "desa", Some("desa")),
    ("510707", "Selat", "kecamatan", None),
    ("5107072001", "Muncan", "desa", Some("desa")),
    ("5107072002", "Selat", "desa", Some("desa")),
    ("5107072003", "Duda", "desa", Some("desa")),
    ("5107072004", "Sebudi", "desa", Some("desa")),
    ("5107072005", "Duda Utara", "desa", Some("desa")),
    ("5107072006", "Duda Timur", "desa", Some("desa")),
    ("5107072007", "Peringsari", "desa", Some("desa")),
    ("5107072008", "Amerta Bhuana", "desa", Some("desa")),
    ("510708", "Kubu", "kecamatan", None),
    ("5107082001", "Ban", "desa", Some("desa")),
    ("5107082002", "Dukuh", "desa", Some("desa")),
    ("5107082003", "Kubu", "desa", Some("desa")),
    ("5107082004", "Tianyar", "desa", Some("desa")),
    ("5107082005", "Tianyar Barat", "desa", Some("desa")),
    ("5107082006", "Tianyar Tengah", "desa", Some("desa")),
    ("5107082007", "Tulamben", "desa", Some("desa")),
    ("5107082008", "Baturinggit", "desa", Some("desa")),
    ("5107082009", "Sukadana", "desa", Some("desa")),
];

/// Pemetaan baris data lama (kode 5108) ke kode resmi. Nama yang ejaannya berbeda
/// (mis. Telaga Tawang → Telagatawang) dan desa yang dulu salah kecamatan
/// (mis. Tianyar di Bebandem → Kubu) ikut diperbaiki lewat kode baru.
pub const PETA_KODE_LAMA: &[(&str, &str)] = &[
    ("5108", "5107"),
    ("510801", "510701"),
    ("510802", "510702"),
    ("510803", "510703"),
    ("510804", "510704"),
    ("510805", "510705"),
    ("510806", "510706"),
    ("510807", "510707"),
    ("510808", "510708"),
    // Rendang
    ("5108012001", "5107012005"), // Pempatan
    ("5108012002", "5107012002"), // Rendang
    ("5108012003", "5107012001"), // Nongan
    ("5108012004", "5107012003"), // Menanga
    ("5108012005", "5107012004"), // Besakih
    ("5108012007", "5107012006"), // Pesaban
    // Sidemen
    ("5108022001", "5107022003"), // Sidemen
    ("5108022002", "5107022005"), // Telaga Tawang → Telagatawang
    ("5108022003", "5107022004"), // Sangkan Gunung
    ("5108022004", "5107022006"), // Sinduwati
    ("5108022006", "5107022001"), // Tangkup
    ("5108022007", "5107022007"), // Tri Eka Buana
    ("5108022008", "5107022002"), // Talibeng
    // Manggis
    ("5108032001", "5107032004"), // Manggis
    ("5108032002", "5107032002"), // Antiga
    ("5108032003", "5107032010"), // Antiga Kelod
    ("5108032004", "5107032003"), // Ulakan
    ("5108032005", "5107032009"), // Padangbai
    ("5108032006", "5107032012"), // Sengkidu
    ("5108032007", "5107032007"), // Ngis
    ("5108032008", "5107032006"), // Tenganan
    ("5108032009", "5107032001"), // Gegelang
    // Karangasem
    ("5108042001", "5107041004"), // Karangasem (kelurahan)
    ("5108042002", "5107042001"), // Bugbug
    ("5108042003", "5107042006"), // Seraya
    ("5108042004", "5107042007"), // Seraya Barat
    ("5108042005", "5107042008"), // Seraya Timur
    ("5108042006", "5107042005"), // Tumbu
    ("5108042007", "5107041002"), // Subagan (kelurahan)
    ("5108042008", "5107042009"), // Pertima
    // Abang
    ("5108052001", "5107052005"), // Abang
    ("5108052002", "5107052006"), // Pidpid
    ("5108052003", "5107052008"), // Culik
    ("5108052004", "5107052004"), // Tista
    ("5108052005", "5107052013"), // Kesimpar
    ("5108052006", "5107052007"), // Datah
    ("5108052007", "5107052012"), // Nawakerti → Nawa Kerti
    ("5108052008", "5107052011"), // Labasari → Laba Sari
    ("5108052009", "5107052009"), // Purwakerti → Purwa Kerthi
    // Bebandem
    ("5108062001", "5107062003"), // Bebandem
    ("5108062002", "5107062001"), // Bungaya
    ("5108062003", "5107062006"), // Bungaya Kangin
    ("5108062004", "5107062005"), // Jungutan
    ("5108062005", "5107062008"), // Macang
    ("5108062006", "5107062004"), // Sibetan
    ("5108062007", "5107062007"), // Bhuana Giri
    ("5108062008", "5107082005"), // Tianyar Barat (pindah ke Kubu)
    ("5108062009", "5107082004"), // Tianyar (pindah ke Kubu)
    ("5108062010", "5107082006"), // Tianyar Tengah (pindah ke Kubu)
    // Selat
    ("5108072001", "5107072002"), // Selat
    ("5108072002", "5107072003"), // Duda
    ("5108072003", "5107072005"), // Duda Utara
    ("5108072004", "5107072006"), // Duda Timur
    ("5108072005", "5107072001"), // Muncan
    ("5108072006", "5107072008"), // Amerta Bhuana
    ("5108072007", "5107072004"), // Sebudi
    // Kubu
    ("5108082001", "5107082003"), // Kubu
    ("5108082003", "5107082001"), // Ban
    ("5108082004", "5107082008"), // Baturinggit
    ("5108082005", "5107082002"), // Dukuh
    ("5108082006", "5107082007"), // Tulamben
    ("5108082007", "5107082009"), // Sukadana
];

/// Baris data lama yang tidak punya padanan di Karangasem: Pering, Sukawana,
/// Ban dan Sukadana (tercatat ganda di Abang), Tianyar Timur, Langgahan.
pub const KODE_LAMA_TANPA_PADANAN: &[&str] = &[
    "5108012006",
    "5108022005",
    "5108052010",
    "5108052011",
    "5108082002",
    "5108082008",
];

/// Ringkasan yang dikembalikan ke pemanggil (untuk log).
#[derive(Debug, Default, PartialEq)]
pub struct LaporanWilayah {
    /// Baris lama yang kodenya diganti ke kode resmi.
    pub diperbaiki: usize,
    /// Baris resmi yang baru ditambahkan.
    pub ditambah: usize,
    /// Baris lama tanpa padanan yang dihapus (tidak dipakai data apa pun).
    pub dihapus: usize,
    /// Baris lama tanpa padanan yang masih dipakai data: tidak dihapus, hanya
    /// diberi `valid_to` agar pengguna bisa memindahkan datanya sendiri.
    pub dinonaktifkan: Vec<String>,
}

const OLEH: &str = "sistem";

fn id_dari_kode(tx: &Transaction, kode: &str) -> Result<Option<i64>, String> {
    tx.query_row(
        "SELECT id FROM ref_unit WHERE list_id=1 AND code=?1 AND valid_from IS NULL",
        [kode],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| format!("Gagal membaca wilayah {kode}: {e}"))
}

fn resmi(
    kode: &str,
) -> Option<&'static (
    &'static str,
    &'static str,
    &'static str,
    Option<&'static str>,
)> {
    WILAYAH_KARANGASEM.iter().find(|w| w.0 == kode)
}

/// Kode induk menurut pola kode Kemendagri (2/4/6/10 digit).
fn kode_induk(kode: &str) -> Option<&str> {
    match kode.len() {
        4 => Some(&kode[..2]),
        6 => Some(&kode[..4]),
        10 => Some(&kode[..6]),
        _ => None,
    }
}

/// Apakah baris wilayah ini dipakai data lain (observasi, impor, validasi,
/// indikator, atau punya anak wilayah).
fn dipakai(tx: &Transaction, id: i64) -> Result<bool, String> {
    let n: i64 = tx
        .query_row(
            "SELECT (SELECT count(*) FROM observation      WHERE unit_id=?1)
                  + (SELECT count(*) FROM import_unit_match WHERE unit_id=?1)
                  + (SELECT count(*) FROM validation_issue  WHERE unit_id=?1)
                  + (SELECT count(*) FROM data_correction_item WHERE unit_id=?1)
                  + (SELECT count(*) FROM indicator_result  WHERE region_id=?1)
                  + (SELECT count(*) FROM ref_unit          WHERE parent_id=?1)",
            [id],
            |r| r.get(0),
        )
        .map_err(|e| format!("Gagal memeriksa pemakaian wilayah {id}: {e}"))?;
    Ok(n > 0)
}

struct Penulis<'a, 'b> {
    tx: &'a Transaction<'b>,
    batch: Option<i64>,
}

impl Penulis<'_, '_> {
    fn batch(&mut self) -> Result<i64, String> {
        if let Some(b) = self.batch {
            return Ok(b);
        }
        let b = buat_batch(
            self.tx,
            "koreksi",
            Some("Perbaikan data wilayah bawaan Karangasem (kode Kemendagri 51.07)"),
            OLEH,
        )?;
        self.batch = Some(b);
        Ok(b)
    }

    fn audit(
        &mut self,
        id: i64,
        action: &str,
        field: Option<&str>,
        lama: Option<&str>,
        baru: Option<&str>,
    ) -> Result<(), String> {
        let batch = self.batch()?;
        catat_audit(
            self.tx,
            &EntriAudit {
                entity_type: "ref_unit",
                entity_id: id,
                dataset_id: None,
                action,
                field,
                old_value: lama,
                new_value: baru,
                reason: Some("Data wilayah bawaan disesuaikan dengan kode Kemendagri 51.07"),
                batch_id: Some(batch),
                changed_by: OLEH,
            },
        )
    }
}

/// Perbaiki data bawaan versi awal. Kode 5108 sebenarnya Buleleng, jadi perbaikan hanya berjalan
/// bila 5108 tercatat bernama Karangasem.
pub fn perbaiki_bila_perlu(conn: &mut Connection) -> Result<LaporanWilayah, String> {
    let perlu: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM ref_unit
                            WHERE list_id = 1 AND code = '5108' AND name = 'Karangasem' AND valid_to IS NULL)",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("Gagal memeriksa data wilayah lama: {e}"))?;
    if perlu { pastikan_wilayah_karangasem(conn) } else { Ok(LaporanWilayah::default()) }
}

/// Pastikan data wilayah Karangasem lengkap dan benar. Aman dijalankan berulang:
/// bila semuanya sudah benar, tidak ada yang ditulis. Semua perubahan dalam satu
/// transaksi; bila gagal, database tidak berubah.
pub fn pastikan_wilayah_karangasem(conn: &mut Connection) -> Result<LaporanWilayah, String> {
    let tx = conn
        .transaction()
        .map_err(|e| format!("Gagal memulai transaksi wilayah: {e}"))?;
    let mut laporan = LaporanWilayah::default();
    let mut tulis = Penulis {
        tx: &tx,
        batch: None,
    };

    // 1. Perbaiki data lama berkode 5108 (urutan PETA_KODE_LAMA: kabupaten, kecamatan, desa,
    //    sehingga induk sudah berkode baru saat anaknya diperbaiki).
    for (lama, baru) in PETA_KODE_LAMA {
        let Some(id) = id_dari_kode(&tx, lama)? else {
            continue;
        };
        if id_dari_kode(&tx, baru)?.is_some() {
            // Kode resmi sudah ada (mis. diimpor manual): baris lama diperlakukan
            // seperti baris tanpa padanan di langkah 2.
            continue;
        }
        let (_, nama, _, jenis) = resmi(baru).expect("kode baru ada di daftar resmi");
        let induk = match kode_induk(baru) {
            Some(k) => id_dari_kode(&tx, k)?,
            None => None,
        };
        let (nama_lama, induk_lama, jenis_lama): (String, Option<i64>, Option<String>) = tx
            .query_row(
                "SELECT name, parent_id, village_type FROM ref_unit WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|e| format!("Gagal membaca wilayah {lama}: {e}"))?;
        tx.execute(
            "UPDATE ref_unit SET code=?1, name=?2, parent_id=?3, village_type=?4 WHERE id=?5",
            params![baru, nama, induk, jenis, id],
        )
        .map_err(|e| format!("Gagal memperbaiki wilayah {lama} → {baru}: {e}"))?;
        tulis.audit(id, "update", Some("code"), Some(lama), Some(baru))?;
        if nama_lama != *nama {
            tulis.audit(id, "update", Some("name"), Some(&nama_lama), Some(nama))?;
        }
        if induk_lama != induk {
            let (a, b) = (
                induk_lama.map(|v| v.to_string()),
                induk.map(|v| v.to_string()),
            );
            tulis.audit(id, "update", Some("parent_id"), a.as_deref(), b.as_deref())?;
        }
        if jenis_lama.as_deref() != *jenis {
            tulis.audit(
                id,
                "update",
                Some("village_type"),
                jenis_lama.as_deref(),
                *jenis,
            )?;
        }
        laporan.diperbaiki += 1;
    }

    // 2. Baris lama yang masih tersisa: hapus bila tidak dipakai, nonaktifkan bila dipakai.
    //    Urutan terbalik (desa dulu) agar kecamatan/kabupaten lama yang tersisa bisa ikut dihapus.
    let sisa: Vec<&str> = PETA_KODE_LAMA
        .iter()
        .map(|(l, _)| *l)
        .chain(KODE_LAMA_TANPA_PADANAN.iter().copied())
        .collect();
    let mut sisa_urut = sisa.clone();
    sisa_urut.sort_by_key(|k| std::cmp::Reverse(k.len()));
    for kode in sisa_urut {
        let Some(id) = id_dari_kode(&tx, kode)? else {
            continue;
        };
        if dipakai(&tx, id)? {
            let n = tx
                .execute(
                    "UPDATE ref_unit SET valid_to=strftime('%Y-%m-%d','now') WHERE id=?1 AND valid_to IS NULL",
                    [id],
                )
                .map_err(|e| format!("Gagal menonaktifkan wilayah {kode}: {e}"))?;
            if n > 0 {
                let tgl: String = tx
                    .query_row("SELECT valid_to FROM ref_unit WHERE id=?1", [id], |r| {
                        r.get(0)
                    })
                    .map_err(|e| format!("Gagal membaca wilayah {kode}: {e}"))?;
                tulis.audit(id, "archive", Some("valid_to"), None, Some(&tgl))?;
                laporan.dinonaktifkan.push(kode.to_string());
            }
        } else {
            let nama: String = tx
                .query_row("SELECT name FROM ref_unit WHERE id=?1", [id], |r| r.get(0))
                .map_err(|e| format!("Gagal membaca wilayah {kode}: {e}"))?;
            tx.execute("DELETE FROM ref_unit WHERE id=?1", [id])
                .map_err(|e| format!("Gagal menghapus wilayah {kode}: {e}"))?;
            tulis.audit(id, "delete", None, Some(&nama), None)?;
            laporan.dihapus += 1;
        }
    }

    // 3. Tambahkan baris resmi yang belum ada.
    for (kode, nama, level, jenis) in WILAYAH_KARANGASEM {
        if id_dari_kode(&tx, kode)?.is_some() {
            continue;
        }
        let induk = match kode_induk(kode) {
            Some(k) => id_dari_kode(&tx, k)?,
            None => None,
        };
        tx.execute(
            "INSERT INTO ref_unit (code, name, level, parent_id, village_type) VALUES (?1,?2,?3,?4,?5)",
            params![kode, nama, level, induk, jenis],
        )
        .map_err(|e| format!("Gagal menambah wilayah {kode} {nama}: {e}"))?;
        let id = tx.last_insert_rowid();
        tulis.audit(id, "create", None, None, Some(nama))?;
        laporan.ditambah += 1;
    }

    tx.commit()
        .map_err(|e| format!("Gagal menyimpan perbaikan wilayah: {e}"))?;
    Ok(laporan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::migrations;

    /// Seed lama (salah) persis seperti yang dipasang versi sebelumnya.
    const SEED_LAMA_5108: &str = include_str!("../../tests/fixtures/seed_wilayah_lama_5108.sql");

    fn baru() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        migrations::configure(&c).unwrap();
        migrations::run_migrations(&mut c).unwrap();
        c
    }

    fn hitung(c: &Connection, sql: &str) -> i64 {
        c.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn id(c: &Connection, kode: &str) -> i64 {
        c.query_row("SELECT id FROM ref_unit WHERE code=?1", [kode], |r| {
            r.get(0)
        })
        .unwrap()
    }

    fn cek_lengkap(c: &Connection) {
        assert_eq!(
            hitung(
                c,
                "SELECT count(*) FROM ref_unit WHERE code LIKE '5108%' AND valid_to IS NULL"
            ),
            0
        );
        assert_eq!(
            hitung(
                c,
                "SELECT count(*) FROM ref_unit WHERE level='kecamatan' AND code LIKE '5107%'"
            ),
            8
        );
        assert_eq!(hitung(c, "SELECT count(*) FROM ref_unit WHERE level='desa' AND code LIKE '5107%' AND village_type='desa'"), 75);
        assert_eq!(hitung(c, "SELECT count(*) FROM ref_unit WHERE level='desa' AND code LIKE '5107%' AND village_type='kelurahan'"), 3);
        // Setiap desa/kelurahan menempel ke kecamatan yang kodenya jadi awalan kodenya.
        assert_eq!(
            hitung(
                c,
                "SELECT count(*) FROM ref_unit d JOIN ref_unit k ON k.id=d.parent_id
                       WHERE d.code LIKE '5107%' AND d.level='desa' AND substr(d.code,1,6)=k.code"
            ),
            78
        );
    }

    #[test]
    fn daftar_resmi_berisi_75_desa_dan_3_kelurahan_per_kecamatan() {
        let jumlah = |kec: &str, jenis: &str| {
            WILAYAH_KARANGASEM
                .iter()
                .filter(|w| w.0.starts_with(kec) && w.3 == Some(jenis))
                .count()
        };
        let harapan = [
            ("510701", 6, 0),
            ("510702", 10, 0),
            ("510703", 12, 0),
            ("510704", 8, 3),
            ("510705", 14, 0),
            ("510706", 8, 0),
            ("510707", 8, 0),
            ("510708", 9, 0),
        ];
        for (kec, desa, kel) in harapan {
            assert_eq!(jumlah(kec, "desa"), desa, "desa {kec}");
            assert_eq!(jumlah(kec, "kelurahan"), kel, "kelurahan {kec}");
        }
        for (kode, _, _, jenis) in WILAYAH_KARANGASEM.iter().filter(|w| w.2 == "desa") {
            let harap = if &kode[6..7] == "1" {
                "kelurahan"
            } else {
                "desa"
            };
            assert_eq!(*jenis, Some(harap), "{kode}");
        }
    }

    #[test]
    fn peta_kode_lama_lengkap_dan_tidak_ganda() {
        let lama: Vec<_> = PETA_KODE_LAMA
            .iter()
            .map(|p| p.0)
            .chain(KODE_LAMA_TANPA_PADANAN.iter().copied())
            .collect();
        let mut unik = lama.clone();
        unik.sort();
        unik.dedup();
        assert_eq!(unik.len(), lama.len(), "kode lama ganda");
        // Semua kode di seed lama tercakup (2 provinsi/kabupaten + 8 kecamatan + 68 desa - '51').
        assert_eq!(lama.len(), 1 + 8 + 68);
        let mut baru: Vec<_> = PETA_KODE_LAMA.iter().map(|p| p.1).collect();
        baru.sort();
        let n = baru.len();
        baru.dedup();
        assert_eq!(baru.len(), n, "dua kode lama menuju kode baru yang sama");
        assert!(PETA_KODE_LAMA.iter().all(|p| resmi(p.1).is_some()));
    }

    #[test]
    fn database_baru_terisi_lengkap_dan_kedua_kali_tidak_berubah() {
        let mut c = baru();
        let l = pastikan_wilayah_karangasem(&mut c).unwrap();
        assert_eq!(l.ditambah, 1 + 1 + 8 + 78);
        cek_lengkap(&c);
        let audit = hitung(&c, "SELECT count(*) FROM audit_log");
        assert_eq!(audit, 88);

        let l2 = pastikan_wilayah_karangasem(&mut c).unwrap();
        assert_eq!(l2, LaporanWilayah::default());
        assert_eq!(hitung(&c, "SELECT count(*) FROM audit_log"), audit);
        assert_eq!(hitung(&c, "SELECT count(*) FROM batch"), 1);
    }

    #[test]
    fn database_lama_5108_diperbaiki_tanpa_memutus_observasi() {
        let mut c = baru();
        c.execute_batch(SEED_LAMA_5108).unwrap();
        // Observasi menempel ke Tianyar (dulu salah di Bebandem) dan ke Pering (bukan desa Karangasem).
        let tianyar = id(&c, "5108062009");
        let pering = id(&c, "5108012006");
        c.execute_batch(&format!(
            "INSERT INTO dataset (id, name, period_type) VALUES (1, 'Uji', 'tahunan');
             INSERT INTO variable (id, dataset_id, name, code, data_type) VALUES (1, 1, 'Jumlah', 'jumlah', 'integer');
             INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_status, value_num)
                 VALUES (1, 1, {tianyar}, '2025', 'terisi', 5), (1, 1, {pering}, '2025', 'terisi', 7);"
        ))
        .unwrap();

        let l = pastikan_wilayah_karangasem(&mut c).unwrap();
        assert_eq!(l.diperbaiki, PETA_KODE_LAMA.len());
        assert_eq!(l.dihapus, 5);
        assert_eq!(l.dinonaktifkan, vec!["5108012006".to_string()]);
        assert_eq!(l.ditambah, 78 - 62);
        cek_lengkap(&c);

        // Id Tianyar tetap; kini kode resmi, di bawah Kubu.
        let (kode, induk): (String, i64) = c
            .query_row(
                "SELECT code, parent_id FROM ref_unit WHERE id=?1",
                [tianyar],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(kode, "5107082004");
        assert_eq!(induk, id(&c, "510708"));
        // Karangasem dan Subagan kini kelurahan.
        assert_eq!(
            hitung(&c, "SELECT count(*) FROM ref_unit WHERE code IN ('5107041002','5107041004') AND village_type='kelurahan'"),
            2
        );
        // Ejaan resmi.
        assert_eq!(
            hitung(
                &c,
                "SELECT count(*) FROM ref_unit WHERE code='5107022005' AND name='Telagatawang'"
            ),
            1
        );
        // Observasi tidak hilang; Pering dinonaktifkan, bukan dihapus.
        assert_eq!(hitung(&c, "SELECT count(*) FROM observation"), 2);
        assert_eq!(
            hitung(
                &c,
                &format!(
                    "SELECT count(*) FROM ref_unit WHERE id={pering} AND valid_to IS NOT NULL"
                )
            ),
            1
        );
        // Semua perubahan tercatat dalam satu batch koreksi.
        assert_eq!(
            hitung(&c, "SELECT count(*) FROM batch WHERE source='koreksi'"),
            1
        );
        assert!(
            hitung(
                &c,
                "SELECT count(*) FROM audit_log WHERE entity_type='ref_unit'"
            ) > 0
        );

        // Dijalankan lagi: tidak ada perubahan.
        assert_eq!(
            pastikan_wilayah_karangasem(&mut c).unwrap(),
            LaporanWilayah::default()
        );
    }

    #[test]
    fn kode_resmi_yang_sudah_ada_tidak_ditimpa() {
        let mut c = baru();
        c.execute_batch(SEED_LAMA_5108).unwrap();
        // Pengguna pernah mengimpor Kubu dengan kode resmi; baris lama Kubu tidak boleh menimpanya.
        c.execute_batch(
            "INSERT INTO ref_unit (code, name, level) VALUES ('5107082003', 'Kubu (impor)', 'desa');",
        )
        .unwrap();
        pastikan_wilayah_karangasem(&mut c).unwrap();
        assert_eq!(
            hitung(
                &c,
                "SELECT count(*) FROM ref_unit WHERE code='5107082003' AND name='Kubu (impor)'"
            ),
            1
        );
        assert_eq!(
            hitung(&c, "SELECT count(*) FROM ref_unit WHERE code='5108082001'"),
            0
        );
    }
}
