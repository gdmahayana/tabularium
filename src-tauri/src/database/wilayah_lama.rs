// SPDX-License-Identifier: AGPL-3.0-only
//! Perbaikan data wilayah bawaan versi lama.
//!
//! Versi awal aplikasi menanam wilayah Karangasem dengan kode yang salah (5108, 68 desa, sebagian
//! nama keliru). Data itu diperbaiki di tempat: id tidak berubah, sehingga observasi yang sudah
//! menempel ikut pindah ke kode yang benar. Setiap perubahan dicatat dalam satu batch `koreksi`.
//!
//! Kode 5108 yang sebenarnya adalah Kabupaten Buleleng. Karena itu perbaikan hanya berjalan bila
//! 5108 tercatat dengan nama Karangasem, tanda pasti data bawaan yang salah.
//!
//! AREA BERISIKO: menulis ke data pengguna (ref_unit). Butuh tinjauan manusia.

use rusqlite::{Connection, OptionalExtension};

use crate::database::wilayah_service::{baris_rujukan, Baris, Penulis};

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

fn aktif(conn: &Connection, kode: &str) -> Result<Option<i64>, String> {
    conn.query_row(
        "SELECT id FROM ref_unit WHERE code = ?1 AND valid_from IS NULL AND valid_to IS NULL",
        [kode],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| format!("Gagal membaca wilayah {kode}: {e}"))
}

/// Perbaiki data bawaan lama bila ada; selain itu tidak menulis apa pun. Semua perubahan dalam satu
/// transaksi; bila gagal, database tidak berubah.
pub fn perbaiki(conn: &mut Connection) -> Result<LaporanWilayah, String> {
    let mut laporan = LaporanWilayah::default();
    let perlu: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM ref_unit
                            WHERE code = '5108' AND name = 'Karangasem' AND valid_to IS NULL)",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("Gagal memeriksa data wilayah lama: {e}"))?;
    if !perlu {
        return Ok(laporan);
    }
    let resmi = baris_rujukan("5107");
    let tx = conn.transaction().map_err(|e| format!("Gagal memulai transaksi wilayah: {e}"))?;
    let tulis = Penulis::baru(
        &tx,
        "koreksi",
        "Perbaikan data wilayah bawaan Karangasem (kode Kemendagri 51.07)",
        "Data wilayah bawaan disesuaikan dengan kode Kemendagri 51.07",
        "sistem",
    )?;

    // 1. Ganti kode lama ke kode resmi. PETA_KODE_LAMA urut kabupaten, kecamatan, desa,
    //    sehingga induk sudah berkode baru saat anaknya diperbaiki.
    for (lama, baru) in PETA_KODE_LAMA {
        let Some(id) = aktif(&tx, lama)? else { continue };
        // Kode resmi sudah ada (mis. diimpor manual): baris lama disingkirkan di langkah 2.
        if aktif(&tx, baru)?.is_some() {
            continue;
        }
        let b: &Baris = resmi
            .iter()
            .find(|b| b.kode == *baru)
            .ok_or_else(|| format!("Kode {baru} tidak ada di rujukan wilayah."))?;
        tulis.samakan(id, b)?;
        laporan.diperbaiki += 1;
    }

    // 2. Tambahkan baris resmi yang belum ada.
    for b in &resmi {
        if aktif(&tx, &b.kode)?.is_none() {
            tulis.pasang(b)?;
            laporan.ditambah += 1;
        }
    }

    // 3. Baris lama yang tersisa: hapus bila tidak dipakai, nonaktifkan bila dipakai.
    //    Desa dulu agar kecamatan dan kabupaten lama yang tersisa bisa ikut.
    let mut sisa: Vec<&str> = PETA_KODE_LAMA
        .iter()
        .map(|(l, _)| *l)
        .chain(KODE_LAMA_TANPA_PADANAN.iter().copied())
        .collect();
    sisa.sort_by_key(|k| std::cmp::Reverse(k.len()));
    for kode in sisa {
        let Some(id) = aktif(&tx, kode)? else { continue };
        if tulis.singkirkan(id)? {
            laporan.dihapus += 1;
        } else {
            laporan.dinonaktifkan.push(kode.to_string());
        }
    }

    tx.commit().map_err(|e| format!("Gagal menyimpan perbaikan wilayah: {e}"))?;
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
        assert!(PETA_KODE_LAMA.iter().all(|p| crate::database::wilayah_service::nama_rujukan(p.1).is_some()));
    }

    #[test]
    fn buleleng_yang_sebenarnya_dan_database_kosong_tidak_disentuh() {
        let mut c = baru();
        assert_eq!(perbaiki(&mut c).unwrap(), LaporanWilayah::default());
        assert_eq!(hitung(&c, "SELECT count(*) FROM ref_unit"), 0);

        crate::database::wilayah_service::pilih_daerah(&mut c, &baris_rujukan("5108"), "uji", "uji").unwrap();
        let sebelum = hitung(&c, "SELECT count(*) FROM audit_log");
        assert_eq!(perbaiki(&mut c).unwrap(), LaporanWilayah::default());
        assert_eq!(hitung(&c, "SELECT count(*) FROM audit_log"), sebelum);
        assert_eq!(hitung(&c, "SELECT count(*) FROM ref_unit WHERE code='5108' AND name='Buleleng'"), 1);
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

        let l = perbaiki(&mut c).unwrap();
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
            perbaiki(&mut c).unwrap(),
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
        perbaiki(&mut c).unwrap();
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
