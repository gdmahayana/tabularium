// SPDX-License-Identifier: AGPL-3.0-only
//! Profil instansi pemakai aplikasi: nama, daerah, jabatan penyetuju, dan kop.
//!
//! Disimpan sebagai satu JSON di `app_config`, jadi ikut cadangan dan tidak butuh migrasi.
//! Spesifikasi: `docs/spec/profil-instansi.md`.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::audit::{catat_audit, EntriAudit};
use super::ref_list_service as rls;

const KUNCI: &str = "institution_profile";
pub const ENTITAS: &str = "institution_profile";
/// Panjang data URL logo. Base64 menambah sepertiga, jadi berkasnya sekitar 1 MB.
const BATAS_LOGO: usize = 1_400_000;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfilInstansi {
    /// Nama tanpa daerah, mis. "Dinas Contoh".
    pub name: String,
    pub short_name: String,
    /// Mis. "Kabupaten Contoh" atau "Provinsi Contoh".
    pub region: String,
    pub approver_position: String,
    pub address: String,
    /// Gambar sebagai data URL.
    pub logo: String,
    /// Kosong berarti disusun dari nama dan daerah.
    pub letterhead_1: String,
    pub letterhead_2: String,
    pub publisher: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfilTersimpan {
    #[serde(flatten)]
    pub profil: ProfilInstansi,
    /// False selama operator belum mengisi; `region` saat itu hanya usulan dari daftar wilayah.
    pub is_saved: bool,
}

fn err(e: rusqlite::Error) -> String {
    format!("Gagal membaca atau menyimpan Profil instansi: {e}")
}

fn baca(conn: &Connection) -> Result<Option<ProfilInstansi>, String> {
    let isi: Option<String> = conn
        .query_row("SELECT value FROM app_config WHERE key = ?1", [KUNCI], |r| r.get(0))
        .optional()
        .map_err(err)?;
    isi.map(|t| serde_json::from_str(&t).map_err(|e| format!("Profil instansi tidak terbaca: {e}"))).transpose()
}

/// Kabupaten/kota yang terpasang, hanya bila tepat satu.
fn usulan_daerah(conn: &Connection) -> Result<String, String> {
    let ada: Vec<(i64, String)> = conn
        .prepare("SELECT id, name FROM ref_unit WHERE level = 'kabupaten' AND valid_to IS NULL LIMIT 2")
        .and_then(|mut s| s.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
        .map_err(err)?;
    match ada.as_slice() {
        [(id, nama)] => rls::nama_lengkap(conn, *id, nama),
        _ => Ok(String::new()),
    }
}

pub fn ambil(conn: &Connection) -> Result<ProfilTersimpan, String> {
    Ok(match baca(conn)? {
        Some(profil) => ProfilTersimpan { profil, is_saved: true },
        None => ProfilTersimpan {
            profil: ProfilInstansi { region: usulan_daerah(conn)?, ..Default::default() },
            is_saved: false,
        },
    })
}

/// "Dinas Contoh Kabupaten Contoh" bila profil sudah diisi.
pub fn nama_lengkap(conn: &Connection) -> Result<Option<String>, String> {
    Ok(baca(conn)?.map(|p| {
        if p.name.to_lowercase().contains(&p.region.to_lowercase()) {
            p.name
        } else {
            format!("{} {}", p.name, p.region)
        }
    }))
}

fn kolom(p: &ProfilInstansi) -> [(&'static str, &str); 9] {
    [
        ("name", &p.name),
        ("short_name", &p.short_name),
        ("region", &p.region),
        ("approver_position", &p.approver_position),
        ("address", &p.address),
        ("logo", &p.logo),
        ("letterhead_1", &p.letterhead_1),
        ("letterhead_2", &p.letterhead_2),
        ("publisher", &p.publisher),
    ]
}

pub fn simpan(conn: &mut Connection, input: ProfilInstansi, oleh: &str) -> Result<(), String> {
    let rapi = |t: String| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let p = ProfilInstansi {
        name: rapi(input.name),
        short_name: rapi(input.short_name),
        region: rapi(input.region),
        approver_position: rapi(input.approver_position),
        address: rapi(input.address),
        logo: input.logo,
        letterhead_1: rapi(input.letterhead_1),
        letterhead_2: rapi(input.letterhead_2),
        publisher: rapi(input.publisher),
    };
    if p.name.is_empty() || p.region.is_empty() {
        return Err("Isi nama instansi dan daerahnya.".into());
    }
    if !p.logo.is_empty()
        && !["data:image/png;base64,", "data:image/jpeg;base64,"].iter().any(|a| p.logo.starts_with(a))
    {
        return Err("Logo harus berupa gambar PNG atau JPG.".into());
    }
    if p.logo.len() > BATAS_LOGO {
        return Err("Ukuran logo terlalu besar. Pakai gambar paling besar 1 MB.".into());
    }
    let lama = baca(conn)?;
    let aksi = if lama.is_some() { "update" } else { "create" };
    let lama = lama.unwrap_or_default();
    let isi = serde_json::to_string(&p).map_err(|e| format!("Gagal menyimpan Profil instansi: {e}"))?;

    let tx = conn.transaction().map_err(err)?;
    tx.execute(
        "INSERT INTO app_config (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
        params![KUNCI, isi],
    )
    .map_err(err)?;
    for ((field, dulu), (_, kini)) in kolom(&lama).into_iter().zip(kolom(&p)) {
        if dulu == kini {
            continue;
        }
        // Gambarnya tidak disalin ke riwayat.
        let (dulu, kini) = if field == "logo" {
            (
                if dulu.is_empty() { "" } else { "gambar lama" },
                if kini.is_empty() { "" } else { "gambar baru" },
            )
        } else {
            (dulu, kini)
        };
        catat_audit(
            &tx,
            &EntriAudit {
                entity_type: ENTITAS,
                entity_id: 1,
                dataset_id: None,
                action: aksi,
                field: Some(field),
                old_value: (!dulu.is_empty()).then_some(dulu),
                new_value: (!kini.is_empty()).then_some(kini),
                reason: None,
                batch_id: None,
                changed_by: oleh,
            },
        )?;
    }
    tx.commit().map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::{
        history_service::{self, SaringanRiwayat},
        migrations,
    };

    fn db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        migrations::configure(&c).unwrap();
        migrations::run_migrations(&mut c).unwrap();
        c
    }

    fn contoh() -> ProfilInstansi {
        ProfilInstansi {
            name: " Dinas  Contoh ".into(),
            region: "Kota Uji".into(),
            logo: "data:image/png;base64,AAAA".into(),
            ..Default::default()
        }
    }

    #[test]
    fn belum_diisi_mengusulkan_satu_satunya_daerah() {
        let c = db();
        let p = ambil(&c).unwrap();
        assert!(!p.is_saved);
        assert_eq!(p.profil, ProfilInstansi::default());
        assert_eq!(nama_lengkap(&c).unwrap(), None);
        c.execute("INSERT INTO ref_unit (id, code, name, level) VALUES (5, '9971', 'Uji', 'kabupaten')", []).unwrap();
        assert_eq!(ambil(&c).unwrap().profil.region, "Kota Uji");
        c.execute("INSERT INTO ref_unit (id, code, name, level) VALUES (6, '9902', 'Lain', 'kabupaten')", []).unwrap();
        assert_eq!(ambil(&c).unwrap().profil.region, "", "dua daerah: tidak menebak");
    }

    #[test]
    fn tersimpan_rapi_dan_tercatat_di_riwayat() {
        let mut c = db();
        simpan(&mut c, contoh(), "uji").unwrap();
        let p = ambil(&c).unwrap();
        assert!(p.is_saved);
        assert_eq!(p.profil.name, "Dinas Contoh");
        assert_eq!(nama_lengkap(&c).unwrap().as_deref(), Some("Dinas Contoh Kota Uji"));

        let logo: String = c
            .query_row("SELECT new_value FROM audit_log WHERE field = 'logo'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(logo, "gambar baru");
        let h = history_service::daftar(&c, &SaringanRiwayat::default(), None, 10).unwrap().peristiwa;
        assert_eq!(h[0].judul, "Profil instansi diisi");
        let r = history_service::rincian(&c, h[0].id_awal, h[0].id, &h[0].kunci).unwrap();
        assert_eq!(r.baris.len(), 3);
        assert!(r.baris.iter().all(|b| b.objek.is_empty()));

        // Simpan ulang tanpa perubahan tidak menambah riwayat.
        let n = |c: &Connection| c.query_row("SELECT count(*) FROM audit_log", [], |r| r.get::<_, i64>(0)).unwrap();
        let awal = n(&c);
        simpan(&mut c, contoh(), "uji").unwrap();
        assert_eq!(n(&c), awal);
    }

    #[test]
    fn nama_yang_sudah_memuat_daerah_tidak_digandakan() {
        let mut c = db();
        simpan(&mut c, ProfilInstansi { name: "Dinas Contoh Kota Uji".into(), ..contoh() }, "uji").unwrap();
        assert_eq!(nama_lengkap(&c).unwrap().as_deref(), Some("Dinas Contoh Kota Uji"));
    }

    #[test]
    fn isian_tidak_sah_ditolak() {
        let mut c = db();
        assert!(simpan(&mut c, ProfilInstansi { region: " ".into(), ..contoh() }, "uji").is_err());
        assert!(simpan(&mut c, ProfilInstansi { logo: "data:image/svg+xml,x".into(), ..contoh() }, "uji").is_err());
        let besar = format!("data:image/png;base64,{}", "A".repeat(BATAS_LOGO));
        assert!(simpan(&mut c, ProfilInstansi { logo: besar, ..contoh() }, "uji").unwrap_err().contains("1 MB"));
        assert!(!ambil(&c).unwrap().is_saved);
    }
}
