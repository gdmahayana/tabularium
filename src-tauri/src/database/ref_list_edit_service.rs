// SPDX-License-Identifier: AGPL-3.0-only
//! Mengelola daftar acuan: mengubah baris, membandingkan dengan berkas atau rujukan nasional,
//! menghubungkan ke daftar lain. Spesifikasi: `docs/spec/daftar-acuan.md`.
//!
//! Id baris tidak pernah berubah saat nama atau kodenya diganti, sehingga data yang sudah menempel
//! ikut. Baris yang tidak berlaku lagi diberi `valid_to`, tidak dihapus.
//!
//! AREA BERISIKO: menulis ref_list dan ref_unit yang dirujuk data pengguna. Butuh tinjauan manusia.
use crate::database::audit::{buat_batch, catat_audit, EntriAudit};
use crate::database::ref_list_service::{self as rls, padat};
use crate::database::region_reference as rujukan;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// Satu baris daftar dari berkas atau rujukan. Isian kosong berarti tidak disebut, bukan dihapus.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Baris {
    pub kode: Option<String>,
    pub nama: String,
    /// Nama atau kode baris di daftar tujuan.
    pub hubungan: Option<String>,
}

/// Satu baris di halaman daftar acuan.
#[derive(Debug, Clone, Serialize)]
pub struct BarisKelola {
    pub id: i64,
    pub kode: Option<String>,
    pub nama: String,
    /// kecamatan | desa | kelurahan | item
    pub jenis: String,
    /// Nama kecamatan (daftar wilayah saja).
    pub kecamatan: Option<String>,
    pub hubungan_id: Option<i64>,
    pub hubungan: Option<String>,
    pub valid_to: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BarisInput {
    pub list_id: i64,
    /// Kosong untuk baris baru.
    pub id: Option<i64>,
    pub kode: String,
    pub nama: String,
    pub hubungan_id: Option<i64>,
    pub alasan: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Beda {
    pub kunci: String,
    /// baru | ubah | aktif (pernah dinonaktifkan) | hilang
    pub jenis: String,
    pub level: String,
    pub kode: Option<String>,
    pub nama: String,
    pub hubungan: Option<String>,
    pub kode_lama: Option<String>,
    pub nama_lama: Option<String>,
    pub hubungan_lama: Option<String>,
    pub punya_data: bool,
}

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

fn wajib_alasan(alasan: &str) -> Result<&str, String> {
    Some(alasan.trim()).filter(|a| !a.is_empty()).ok_or_else(|| "Alasan perubahan wajib diisi.".into())
}

// ── Kode wilayah ─────────────────────────────────────────────────────────────

fn tingkat(kode: &str) -> Option<&'static str> {
    match kode.len() {
        4 => Some("kabupaten"),
        6 => Some("kecamatan"),
        10 => Some("desa"),
        _ => None,
    }
}

/// Nama kabupaten/kota disimpan tanpa sebutan; sebutannya diturunkan dari kode.
fn nama_simpan(kode: &str, nama: &str) -> String {
    let nama = nama.split_whitespace().collect::<Vec<_>>().join(" ");
    if kode.len() == 4 {
        for awalan in ["Kabupaten ", "Kota ", "KABUPATEN ", "KOTA ", "Kab. "] {
            if let Some(n) = nama.strip_prefix(awalan) {
                return n.to_string();
            }
        }
    }
    nama
}

fn tanpa_titik(kode: &str) -> String {
    kode.chars().filter(|c| !matches!(c, '.' | ' ')).collect()
}

/// Kode wilayah tanpa titik, atau pesan bila bukan kecamatan atau desa di kabupaten `kab`.
fn kode_wilayah(kode: &str, nama: &str, kab: &str) -> Result<String, String> {
    let k = tanpa_titik(kode);
    if tingkat(&k).is_none() || !k.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!(
            "{nama}: \"{kode}\" bukan kode wilayah Kemendagri. Kode kecamatan 6 angka dan kode desa 10 angka."
        ));
    }
    if !k.starts_with(kab) {
        return Err(format!("{nama} ({kode}) bukan bagian dari daftar wilayah ini."));
    }
    Ok(k)
}

// ── Membaca daftar ───────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct Unit {
    id: i64,
    kode: Option<String>,
    nama: String,
    level: String,
    parent_id: Option<i64>,
    jenis: Option<String>,
    hubungan: Option<i64>,
    aktif: bool,
}

fn units(conn: &Connection, list: i64) -> Result<Vec<Unit>, String> {
    conn.prepare(
        "SELECT id, code, name, level, parent_id, village_type, link_unit_id, valid_to IS NULL
         FROM ref_unit WHERE list_id = ?1 AND level <> 'provinsi'
         ORDER BY valid_to IS NOT NULL, id",
    )
    .map_err(err)?
    .query_map([list], |r| {
        Ok(Unit {
            id: r.get(0)?,
            kode: r.get(1)?,
            nama: r.get(2)?,
            level: r.get(3)?,
            parent_id: r.get(4)?,
            jenis: r.get(5)?,
            hubungan: r.get(6)?,
            aktif: r.get(7)?,
        })
    })
    .map_err(err)?
    .collect::<Result<_, _>>()
    .map_err(err)
}

/// Semua baris daftar, termasuk yang tidak berlaku lagi, tanpa baris totalnya.
pub fn isi(conn: &Connection, list: i64) -> Result<Vec<BarisKelola>, String> {
    conn.prepare(
        "SELECT u.id, u.code, u.name, COALESCE(u.village_type, u.level),
                CASE u.level WHEN 'desa' THEN p.name WHEN 'kecamatan' THEN u.name END,
                u.link_unit_id, h.name, u.valid_to
         FROM ref_unit u LEFT JOIN ref_unit p ON p.id = u.parent_id LEFT JOIN ref_unit h ON h.id = u.link_unit_id
         WHERE u.list_id = ?1 AND u.level IN ('kecamatan','desa','item')
         ORDER BY u.code IS NULL, u.code, u.name, u.id",
    )
    .map_err(err)?
    .query_map([list], |r| {
        Ok(BarisKelola {
            id: r.get(0)?,
            kode: r.get(1)?,
            nama: r.get(2)?,
            jenis: r.get(3)?,
            kecamatan: r.get(4)?,
            hubungan_id: r.get(5)?,
            hubungan: r.get(6)?,
            valid_to: r.get(7)?,
        })
    })
    .map_err(err)?
    .collect::<Result<_, _>>()
    .map_err(err)
}

/// Kode kabupaten/kota daftar wilayah, tanpa titik.
pub fn kode_kabupaten(conn: &Connection, list: i64) -> Result<String, String> {
    let (id, _) = rls::total(conn, list)?.ok_or("Daftar wilayah ini masih kosong. Ambil dulu dari rujukan nasional.")?;
    conn.query_row("SELECT code FROM ref_unit WHERE id = ?1", [id], |r| r.get::<_, Option<String>>(0))
        .map_err(err)?
        .map(|k| tanpa_titik(&k))
        .ok_or_else(|| "Kabupaten/kota di daftar ini belum punya kode Kemendagri.".into())
}

// ── Berkas ───────────────────────────────────────────────────────────────────

fn teks_sel(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_string(),
        // Excel sering menyimpan kode sebagai angka.
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 => format!("{f:.0}"),
            _ => n.to_string(),
        },
        _ => String::new(),
    }
}

const KOLOM_KODE: [&str; 4] = ["kode", "kodewilayah", "code", "npsn"];
const KOLOM_NAMA: [&str; 3] = ["nama", "namawilayah", "name"];

/// Kolom kode, nama, dan hubungan pada tabel. Nama boleh berjudul sama dengan daftarnya ("OPD").
fn kolom<'a>(
    judul: &[&'a str],
    daftar: &str,
    tujuan: Option<&str>,
) -> (Option<&'a str>, Option<&'a str>, Option<&'a str>) {
    let cari = |f: &dyn Fn(&str) -> bool| judul.iter().copied().find(|k| f(&padat(k)));
    let nama_daftar = padat(daftar);
    let nama = cari(&|k| KOLOM_NAMA.contains(&k) || k == nama_daftar || k == format!("nama{nama_daftar}"))
        .or(if judul.len() == 1 { judul.first().copied() } else { None });
    let hubungan = tujuan.and_then(|t| {
        let t = padat(t);
        cari(&|k| k == "terhubungke" || k == t || k == format!("nama{t}"))
    });
    (cari(&|k| KOLOM_KODE.contains(&k)), nama, hubungan)
}

/// Sebutan daftar tujuan di judul kolom berkas: nama daftarnya, atau tingkat wilayahnya.
fn sebutan_tujuan(conn: &Connection, list: i64) -> Result<Option<String>, String> {
    let Some((t, level)) = rls::tujuan_hubungan(conn, list)? else { return Ok(None) };
    if level != "item" {
        return Ok(Some(level));
    }
    nama_daftar(conn, t).map(Some)
}

fn nama_daftar(conn: &Connection, list: i64) -> Result<String, String> {
    conn.query_row("SELECT name FROM ref_list WHERE id = ?1", [list], |r| r.get(0))
        .map_err(|_| "Daftar acuan tidak ditemukan.".to_string())
}

/// Baris daftar dari tabel Excel atau CSV. Nomor baris di pesan galat dihitung dari baris data.
pub fn baris_dari_tabel(conn: &Connection, list: i64, tabel: &[Value]) -> Result<Vec<Baris>, String> {
    let judul: Vec<&str> =
        tabel.first().and_then(Value::as_object).map(|o| o.keys().map(String::as_str).collect()).unwrap_or_default();
    let (k, n, h) = kolom(&judul, &nama_daftar(conn, list)?, sebutan_tujuan(conn, list)?.as_deref());
    let n = n.ok_or("Berkas harus punya kolom Nama. Kolom Kode boleh ditambahkan.")?;
    let sel = |v: &Value, kol: Option<&str>| kol.map(|c| teks_sel(&v[c])).filter(|t| !t.is_empty());
    let mut hasil = Vec::new();
    for (i, v) in tabel.iter().enumerate() {
        let (kode, nama, hubungan) = (sel(v, k), sel(v, Some(n)), sel(v, h));
        match nama {
            Some(nama) => hasil.push(Baris { kode, nama, hubungan }),
            None if kode.is_none() && hubungan.is_none() => {}
            None => return Err(format!("Baris {}: nama kosong.", i + 1)),
        }
    }
    if hasil.is_empty() {
        return Err("Berkas tidak berisi baris daftar.".into());
    }
    Ok(hasil)
}

/// Apakah lembar dengan kolom ini bisa dibaca sebagai isi daftar.
pub fn kolom_cocok(conn: &Connection, list: i64, judul: &[&str]) -> Result<bool, String> {
    Ok(kolom(judul, &nama_daftar(conn, list)?, None).1.is_some())
}

// ── Menulis dengan jejak ─────────────────────────────────────────────────────

struct Penulis<'a, 'b> {
    tx: &'a Transaction<'b>,
    list: i64,
    wilayah: bool,
    batch: i64,
    alasan: &'a str,
    oleh: &'a str,
}

/// Isi baris yang akan ditulis, sudah diperiksa.
#[derive(Debug, Clone)]
struct Isi {
    kode: Option<String>,
    nama: String,
    hubungan: Option<i64>,
}

impl<'a, 'b> Penulis<'a, 'b> {
    fn baru(tx: &'a Transaction<'b>, list: i64, catatan: &str, alasan: &'a str, oleh: &'a str) -> Result<Self, String> {
        let wilayah = rls::jenis(tx, list)? == "wilayah";
        let batch = buat_batch(tx, "manual", Some(catatan), oleh)?;
        Ok(Self { tx, list, wilayah, batch, alasan, oleh })
    }

    fn audit(&self, entitas: (&str, i64), aksi: &str, kolom: Option<&str>, lama: Option<&str>, baru: Option<&str>) -> Result<(), String> {
        catat_audit(
            self.tx,
            &EntriAudit {
                entity_type: entitas.0,
                entity_id: entitas.1,
                dataset_id: None,
                action: aksi,
                field: kolom,
                old_value: lama,
                new_value: baru,
                reason: Some(self.alasan),
                batch_id: Some(self.batch),
                changed_by: self.oleh,
            },
        )
    }

    /// Kecamatan untuk desa, kabupaten untuk kecamatan, baris total untuk daftar umum.
    fn induk(&self, isi: &Isi) -> Result<Option<i64>, String> {
        let kode = isi.kode.as_deref().unwrap_or("");
        if !self.wilayah || kode.len() == 6 {
            return Ok(rls::total(self.tx, self.list)?.map(|t| t.0));
        }
        if kode.len() < 6 {
            return Ok(None);
        }
        self.tx
            .query_row(
                "SELECT id FROM ref_unit WHERE list_id = ?1 AND level = 'kecamatan' AND valid_to IS NULL
                   AND replace(code, '.', '') = ?2",
                params![self.list, &kode[..6]],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?
            .map(Some)
            .ok_or_else(|| {
                format!("{} ({kode}) belum punya kecamatan berkode {}. Tambahkan kecamatannya dulu.", isi.nama, &kode[..6])
            })
    }

    fn gagal(&self, isi: &Isi, e: rusqlite::Error) -> String {
        match (e.to_string().contains("UNIQUE"), &isi.kode) {
            (true, Some(k)) => format!("{} atau kode {k} sudah ada di daftar ini.", isi.nama),
            (true, None) => format!("{} sudah ada di daftar ini.", isi.nama),
            _ => format!("Gagal menyimpan {}: {e}", isi.nama),
        }
    }

    fn tambah(&self, isi: &Isi) -> Result<i64, String> {
        let kode = isi.kode.as_deref().unwrap_or("");
        let level = if self.wilayah { tingkat(kode).ok_or("Kode wilayah wajib diisi.")? } else { "item" };
        self.tx
            .execute(
                "INSERT INTO ref_unit (list_id, code, name, level, parent_id, village_type)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    self.list,
                    isi.kode,
                    isi.nama,
                    level,
                    self.induk(isi)?,
                    if self.wilayah { rujukan::jenis_desa(kode) } else { None }
                ],
            )
            .map_err(|e| self.gagal(isi, e))?;
        let id = self.tx.last_insert_rowid();
        self.audit(("ref_unit", id), "create", None, None, Some(&isi.nama))?;
        self.hubungkan(id, None, isi.hubungan)?;
        Ok(id)
    }

    fn hubungkan(&self, id: i64, lama: Option<i64>, baru: Option<i64>) -> Result<(), String> {
        if lama == baru {
            return Ok(());
        }
        self.tx
            .execute("UPDATE ref_unit SET link_unit_id = ?1 WHERE id = ?2", params![baru, id])
            .map_err(err)?;
        let t = |v: Option<i64>| v.map(|v| v.to_string());
        self.audit(("ref_unit", id), "update", Some("link_unit_id"), t(lama).as_deref(), t(baru).as_deref())
    }

    /// Samakan baris `u` dengan `isi`. Id tetap, dan hanya kolom yang berubah yang dicatat.
    fn samakan(&self, u: &Unit, isi: &Isi) -> Result<(), String> {
        let induk = self.induk(isi)?;
        let jenis = if self.wilayah { rujukan::jenis_desa(isi.kode.as_deref().unwrap_or("")) } else { None };
        self.tx
            .execute(
                "UPDATE ref_unit SET code = ?1, name = ?2, parent_id = ?3, village_type = ?4, valid_to = NULL
                 WHERE id = ?5",
                params![isi.kode, isi.nama, induk, jenis, u.id],
            )
            .map_err(|e| self.gagal(isi, e))?;
        let t = |v: Option<i64>| v.map(|v| v.to_string());
        for (kolom, lama, baru) in [
            ("code", u.kode.clone(), isi.kode.clone()),
            ("name", Some(u.nama.clone()), Some(isi.nama.clone())),
            ("parent_id", t(u.parent_id), t(induk)),
            ("village_type", u.jenis.clone(), jenis.map(String::from)),
        ] {
            if lama != baru {
                self.audit(("ref_unit", u.id), "update", Some(kolom), lama.as_deref(), baru.as_deref())?;
            }
        }
        if !u.aktif {
            self.audit(("ref_unit", u.id), "update", Some("valid_to"), Some("tidak berlaku"), None)?;
        }
        self.hubungkan(u.id, u.hubungan, isi.hubungan)
    }

    fn nonaktifkan(&self, u: &Unit) -> Result<(), String> {
        let anak: i64 = self
            .tx
            .query_row("SELECT count(*) FROM ref_unit WHERE parent_id = ?1 AND valid_to IS NULL", [u.id], |r| r.get(0))
            .map_err(err)?;
        if anak > 0 {
            return Err(format!(
                "Kecamatan {} masih punya {anak} desa atau kelurahan. Pindahkan atau nonaktifkan dulu.",
                u.nama
            ));
        }
        self.tx
            .execute(
                "UPDATE ref_unit SET valid_to = max(strftime('%Y-%m-%d','now'), COALESCE(valid_from, ''))
                 WHERE id = ?1 AND valid_to IS NULL",
                [u.id],
            )
            .map_err(err)?;
        let tgl: Option<String> =
            self.tx.query_row("SELECT valid_to FROM ref_unit WHERE id = ?1", [u.id], |r| r.get(0)).map_err(err)?;
        self.audit(("ref_unit", u.id), "archive", Some("valid_to"), None, tgl.as_deref())
    }

    /// Rekap indikator berubah bila susunan atau hubungan baris berubah.
    fn tandai_usang(&self) -> Result<(), String> {
        self.tx.execute("UPDATE indicator_result SET is_stale = 1 WHERE is_stale = 0", []).map_err(err)?;
        Ok(())
    }
}

/// Baris daftar tujuan yang boleh dipilih untuk daftar ini.
pub fn pilihan_hubungan(conn: &Connection, list: i64) -> Result<Vec<rls::BarisAcuan>, String> {
    match rls::tujuan_hubungan(conn, list)? {
        Some((t, level)) => rls::baris_tingkat(conn, t, &level),
        None => Ok(Vec::new()),
    }
}

/// Tambah atau ubah satu baris.
pub fn simpan(conn: &mut Connection, i: &BarisInput, oleh: &str) -> Result<(), String> {
    let alasan = wajib_alasan(&i.alasan)?;
    let kind = rls::jenis(conn, i.list_id)?;
    let mut isi = Isi {
        kode: Some(i.kode.trim().to_string()).filter(|k| !k.is_empty()),
        nama: nama_simpan("", &i.nama),
        hubungan: i.hubungan_id,
    };
    if isi.nama.is_empty() {
        return Err("Nama wajib diisi.".into());
    }
    if kind == "tunggal" {
        return Err("Daftar ini tidak bisa diubah.".into());
    }
    if kind == "wilayah" {
        let k = kode_wilayah(&i.kode, &isi.nama, &kode_kabupaten(conn, i.list_id)?)?;
        if k.len() == 4 {
            return Err("Kode kecamatan 6 angka dan kode desa 10 angka.".into());
        }
        isi.kode = Some(k);
    }
    if i.hubungan_id.is_some_and(|h| !pilihan_hubungan(conn, i.list_id).is_ok_and(|p| p.iter().any(|b| b.id == h))) {
        return Err("Baris tujuan tidak ada di daftar yang dihubungkan.".into());
    }
    let semua = units(conn, i.list_id)?;
    let kunci = padat(&isi.nama);
    if kind == "umum" && semua.iter().any(|u| Some(u.id) != i.id && u.level == "item" && padat(&u.nama) == kunci) {
        return Err(format!("{} sudah ada di daftar ini. Bila tidak berlaku, aktifkan lagi barisnya.", isi.nama));
    }
    let tx = conn.transaction().map_err(err)?;
    let p = Penulis::baru(&tx, i.list_id, "Ubah daftar acuan", alasan, oleh)?;
    match i.id {
        None => {
            p.tambah(&isi)?;
        }
        Some(id) => {
            let u = semua
                .iter()
                .find(|u| u.id == id && u.aktif && !matches!(u.level.as_str(), "total" | "kabupaten"))
                .ok_or("Baris tidak ditemukan. Muat ulang halaman.")?;
            if kind == "wilayah" && tingkat(isi.kode.as_deref().unwrap_or("")) != Some(u.level.as_str()) {
                return Err(format!("{} adalah {}. Jumlah angka kodenya tidak boleh berubah.", u.nama, u.level));
            }
            p.samakan(u, &isi)?;
            if u.level == "kecamatan" && u.kode != isi.kode {
                return Err("Kode kecamatan yang sudah ada diganti lewat Perbarui, supaya kode desanya ikut berubah.".into());
            }
        }
    }
    p.tandai_usang()?;
    tx.commit().map_err(err)
}

pub fn atur_aktif(conn: &mut Connection, id: i64, aktif: bool, alasan: &str, oleh: &str) -> Result<(), String> {
    let alasan = wajib_alasan(alasan)?;
    let list: i64 = conn
        .query_row("SELECT list_id FROM ref_unit WHERE id = ?1 AND level IN ('kecamatan','desa','item')", [id], |r| r.get(0))
        .map_err(|_| "Baris tidak ditemukan. Muat ulang halaman.".to_string())?;
    let u = units(conn, list)?.into_iter().find(|u| u.id == id).ok_or("Baris tidak ditemukan.")?;
    if u.aktif == aktif {
        return Ok(());
    }
    let tx = conn.transaction().map_err(err)?;
    let p = Penulis::baru(&tx, list, "Ubah masa berlaku baris daftar acuan", alasan, oleh)?;
    if aktif {
        let isi = Isi { kode: u.kode.as_deref().map(|k| if p.wilayah { tanpa_titik(k) } else { k.into() }), nama: u.nama.clone(), hubungan: u.hubungan };
        p.samakan(&u, &isi)?;
    } else {
        p.nonaktifkan(&u)?;
    }
    p.tandai_usang()?;
    tx.commit().map_err(err)
}

pub fn ganti_nama(conn: &mut Connection, list: i64, nama: &str, oleh: &str) -> Result<(), String> {
    let nama = nama_simpan("", nama);
    if nama.is_empty() {
        return Err("Nama daftar wajib diisi.".into());
    }
    let lama = nama_daftar(conn, list)?;
    let kind = rls::jenis(conn, list)?;
    if kind == "tunggal" {
        return Err("Daftar ini tidak bisa diubah.".into());
    }
    let tx = conn.transaction().map_err(err)?;
    let p = Penulis::baru(&tx, list, "Ganti nama daftar acuan", "Ganti nama daftar", oleh)?;
    tx.execute("UPDATE ref_list SET name = ?1 WHERE id = ?2", params![nama, list]).map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            format!("Daftar bernama {nama} sudah ada.")
        } else {
            err(e)
        }
    })?;
    p.audit(("ref_list", list), "update", Some("name"), Some(&lama), Some(&nama))?;
    if kind == "umum" {
        tx.execute(
            "UPDATE ref_unit SET name = ?1 WHERE list_id = ?2 AND level = 'total'",
            params![format!("Semua {nama}"), list],
        )
        .map_err(err)?;
    }
    tx.commit().map_err(err)
}

/// Hubungkan daftar umum ke satu tingkat di daftar lain, atau lepaskan (`tujuan` kosong). Hubungan
/// lama setiap baris dihapus karena menunjuk ke daftar yang berbeda.
pub fn atur_tujuan(conn: &mut Connection, list: i64, tujuan: Option<(i64, String)>, oleh: &str) -> Result<(), String> {
    let lama = rls::tujuan_hubungan(conn, list)?;
    if lama == tujuan {
        return Ok(());
    }
    if rls::jenis(conn, list)? != "umum" {
        return Err("Hanya daftar buatan sendiri yang bisa dihubungkan.".into());
    }
    if let Some((t, level)) = &tujuan {
        let sah = match rls::jenis(conn, *t)?.as_str() {
            "wilayah" => level == "kecamatan" || level == "desa",
            "umum" => level == "item" && *t != list,
            _ => false,
        };
        if !sah {
            return Err("Daftar tujuan tidak bisa dipakai.".into());
        }
        // Rekap hanya menelusuri satu hubungan.
        let berantai: bool = conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM ref_list WHERE (id = ?1 AND link_list_id IS NOT NULL) OR link_list_id = ?2)",
                [*t, list],
                |r| r.get(0),
            )
            .map_err(err)?;
        if berantai {
            return Err("Hubungan tidak bisa berantai. Hubungkan langsung ke daftar yang tidak punya hubungan lagi.".into());
        }
    }
    let semua = units(conn, list)?;
    let teks = |t: &Option<(i64, String)>| t.as_ref().map(|(i, l)| format!("{i}:{l}"));
    let tx = conn.transaction().map_err(err)?;
    let p = Penulis::baru(&tx, list, "Ubah hubungan daftar acuan", "Ubah hubungan daftar", oleh)?;
    for u in semua.iter().filter(|u| u.hubungan.is_some()) {
        p.hubungkan(u.id, u.hubungan, None)?;
    }
    tx.execute(
        "UPDATE ref_list SET link_list_id = ?1, link_level = ?2 WHERE id = ?3",
        params![tujuan.as_ref().map(|t| t.0), tujuan.as_ref().map(|t| &t.1), list],
    )
    .map_err(err)?;
    p.audit(("ref_list", list), "update", Some("link_list_id"), teks(&lama).as_deref(), teks(&tujuan).as_deref())?;
    p.tandai_usang()?;
    tx.commit().map_err(err)
}

// ── Membandingkan dan memperbarui ────────────────────────────────────────────

struct Rencana {
    beda: Beda,
    lama: Option<Unit>,
    isi: Isi,
}

fn rencana(conn: &Connection, list: i64, baris: &[Baris]) -> Result<Vec<Rencana>, String> {
    let wilayah = match rls::jenis(conn, list)?.as_str() {
        "wilayah" => true,
        "umum" => false,
        _ => return Err("Daftar ini tidak bisa diperbarui.".into()),
    };
    let kab = if wilayah { kode_kabupaten(conn, list)? } else { String::new() };
    // Rapikan dulu, sehingga perbandingan di bawah tidak terganggu titik dan spasi.
    let mut rapi: Vec<Baris> = Vec::new();
    let (mut kode_ada, mut nama_ada) = (HashSet::new(), HashSet::new());
    for b in baris {
        let kode = match &b.kode {
            Some(k) if wilayah => {
                // Berkas boleh memuat baris provinsinya.
                if tanpa_titik(k).len() == 2 {
                    continue;
                }
                Some(kode_wilayah(k, &b.nama, &kab)?)
            }
            None if wilayah => return Err(format!("{}: kode wilayah kosong.", b.nama)),
            k => k.clone(),
        };
        let nama = nama_simpan(kode.as_deref().filter(|_| wilayah).unwrap_or(""), &b.nama);
        if kode.as_ref().is_some_and(|k| !kode_ada.insert(k.clone())) {
            return Err(format!("Kode {} ({nama}) tertulis lebih dari sekali.", kode.unwrap_or_default()));
        }
        if !wilayah && !nama_ada.insert(padat(&nama)) {
            return Err(format!("{nama} tertulis lebih dari sekali."));
        }
        rapi.push(Baris { kode, nama, hubungan: b.hubungan.clone() });
    }

    // Hubungan dicocokkan ke daftar tujuan; yang tidak ditemukan menghentikan pembaruan.
    let tujuan = rls::tujuan_hubungan(conn, list)?;
    let mut hubungan: HashMap<String, i64> = HashMap::new();
    if let Some((t, level)) = &tujuan {
        let teks: Vec<String> = rapi.iter().filter_map(|b| b.hubungan.clone()).collect();
        let mut gagal = Vec::new();
        for c in rls::cocok_baris(&rls::baris_tingkat(conn, *t, level)?, &rls::jenis(conn, *t)?, &teks) {
            match c.unit_id {
                Some(id) => drop(hubungan.insert(c.source_name, id)),
                None if gagal.contains(&c.source_name) => {}
                None => gagal.push(c.source_name),
            }
        }
        if !gagal.is_empty() {
            return Err(format!("Tidak ada di daftar {}: {}.", nama_daftar(conn, *t)?, gagal.join(", ")));
        }
    }

    let semua: Vec<Unit> = units(conn, list)?.into_iter().filter(|u| u.level != "total").collect();
    let kode_unit = |u: &Unit| u.kode.as_deref().map(|k| if wilayah { tanpa_titik(k) } else { k.to_string() });
    let level_baris = |b: &Baris| if wilayah { tingkat(b.kode.as_deref().unwrap_or("")).unwrap_or("desa") } else { "item" };
    // `units` mendahulukan baris yang masih berlaku, jadi `or_insert` memilihnya bila kode ganda.
    let mut menurut_kode: HashMap<String, usize> = HashMap::new();
    for (i, u) in semua.iter().enumerate() {
        if let Some(k) = kode_unit(u) {
            menurut_kode.entry(k).or_insert(i);
        }
    }
    let mut pasangan: Vec<Option<usize>> =
        rapi.iter().map(|b| b.kode.as_ref().and_then(|k| menurut_kode.get(k).copied())).collect();
    let mut terpakai: HashSet<usize> = pasangan.iter().flatten().copied().collect();
    // Sisanya dicocokkan menurut nama yang tidak ganda, supaya ganti kode tidak memutus datanya.
    for (n, b) in rapi.iter().enumerate() {
        if pasangan[n].is_some() {
            continue;
        }
        let (kunci, level) = (padat(&b.nama), level_baris(b));
        let kembar =
            rapi.iter().zip(&pasangan).filter(|(c, p)| p.is_none() && level_baris(c) == level && padat(&c.nama) == kunci).count();
        let calon: Vec<usize> = (0..semua.len())
            .filter(|i| !terpakai.contains(i) && semua[*i].level == level && padat(&semua[*i].nama) == kunci)
            .filter(|i| !wilayah || semua[*i].aktif)
            .collect();
        if let ([i], 1) = (&calon[..], kembar) {
            pasangan[n] = Some(*i);
            terpakai.insert(*i);
        }
    }

    let nama_unit = |id: Option<i64>| -> Result<Option<String>, String> {
        id.map(|id| conn.query_row("SELECT name FROM ref_unit WHERE id = ?1", [id], |r| r.get(0)).map_err(err)).transpose()
    };
    let punya_data = |id: i64| -> Result<bool, String> {
        conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM observation WHERE unit_id = ?1)
                 OR EXISTS (SELECT 1 FROM record_column k JOIN record r ON r.dataset_id = k.dataset_id
                            WHERE k.data_type = 'list' AND json_extract(r.data_json, '$.\"' || k.id || '\"') = ?1)",
            [id],
            |r| r.get(0),
        )
        .map_err(err)
    };
    let mut hasil = Vec::new();
    for (b, p) in rapi.iter().zip(&pasangan) {
        let u = p.map(|i| &semua[i]);
        let isi = Isi {
            kode: b.kode.clone().or_else(|| u.and_then(|u| u.kode.clone())),
            nama: b.nama.clone(),
            hubungan: b
                .hubungan
                .as_ref()
                .and_then(|h| hubungan.get(h).copied())
                .or_else(|| u.and_then(|u| u.hubungan)),
        };
        let jenis = match u {
            None => "baru",
            Some(u) if !u.aktif => "aktif",
            Some(u) if u.nama != isi.nama || kode_unit(u) != isi.kode || u.hubungan != isi.hubungan => "ubah",
            Some(_) => continue,
        };
        hasil.push(Rencana {
            beda: Beda {
                kunci: match (u, &isi.kode) {
                    (Some(u), _) => format!("id:{}", u.id),
                    (None, Some(k)) => format!("kode:{k}"),
                    (None, None) => format!("nama:{}", padat(&isi.nama)),
                },
                jenis: jenis.into(),
                level: level_baris(b).into(),
                kode: isi.kode.clone(),
                nama: isi.nama.clone(),
                hubungan: nama_unit(isi.hubungan)?,
                kode_lama: u.and_then(kode_unit),
                nama_lama: u.map(|u| u.nama.clone()),
                hubungan_lama: nama_unit(u.and_then(|u| u.hubungan))?,
                punya_data: u.map_or(Ok(false), |u| punya_data(u.id))?,
            },
            lama: u.cloned(),
            isi,
        });
    }
    for (i, u) in semua.iter().enumerate() {
        if terpakai.contains(&i) || !u.aktif || u.level == "kabupaten" {
            continue;
        }
        hasil.push(Rencana {
            beda: Beda {
                kunci: format!("id:{}", u.id),
                jenis: "hilang".into(),
                level: u.level.clone(),
                kode: kode_unit(u),
                nama: u.nama.clone(),
                hubungan: None,
                kode_lama: None,
                nama_lama: None,
                hubungan_lama: None,
                punya_data: punya_data(u.id)?,
            },
            isi: Isi { kode: u.kode.clone(), nama: u.nama.clone(), hubungan: u.hubungan },
            lama: Some(u.clone()),
        });
    }
    Ok(hasil)
}

/// Perbedaan daftar tersimpan dengan `baris`, tanpa mengubah apa pun.
pub fn banding(conn: &Connection, list: i64, baris: &[Baris]) -> Result<Vec<Beda>, String> {
    Ok(rencana(conn, list, baris)?.into_iter().map(|r| r.beda).collect())
}

/// Terapkan perbedaan yang dipilih dalam satu transaksi. Mengembalikan banyaknya.
pub fn terapkan(
    conn: &mut Connection,
    list: i64,
    baris: &[Baris],
    pilihan: &[String],
    alasan: &str,
    oleh: &str,
) -> Result<usize, String> {
    let alasan = wajib_alasan(alasan)?;
    let pilih: HashSet<&String> = pilihan.iter().collect();
    let mut kerja: Vec<Rencana> =
        rencana(conn, list, baris)?.into_iter().filter(|r| pilih.contains(&r.beda.kunci)).collect();
    if kerja.len() != pilih.len() || kerja.is_empty() {
        return Err("Daftar sudah berubah sejak dibandingkan. Bandingkan lagi.".into());
    }
    // Kecamatan dulu supaya desanya punya induk; penonaktifan paling akhir, desa sebelum kecamatan.
    kerja.sort_by_key(|r| match (r.beda.jenis.as_str(), r.beda.level.as_str()) {
        ("hilang", "kecamatan") => 9,
        ("hilang", _) => 8,
        (_, "kabupaten") => 0,
        (_, "kecamatan") => 1,
        _ => 2,
    });
    let tx = conn.transaction().map_err(err)?;
    let p = Penulis::baru(&tx, list, "Perbarui daftar acuan", alasan, oleh)?;
    // Dua baris bisa bertukar nama atau kode. Kosongkan dulu keduanya supaya tidak bentrok di tengah
    // jalan; nilai akhirnya ditulis dan dicatat di audit oleh `samakan`.
    for u in kerja.iter().filter(|r| r.beda.jenis != "hilang").filter_map(|r| r.lama.as_ref()) {
        tx.execute("UPDATE ref_unit SET code = NULL, name = char(1) || id WHERE id = ?1", [u.id]).map_err(err)?;
    }
    for r in &kerja {
        match (&r.lama, r.beda.jenis.as_str()) {
            (Some(u), "hilang") => p.nonaktifkan(u)?,
            (Some(u), _) => p.samakan(u, &r.isi)?,
            (None, _) => drop(p.tambah(&r.isi)?),
        }
    }
    if p.wilayah {
        // Kode kecamatan yang berubah harus diikuti kode desanya.
        let lepas: Option<String> = tx
            .query_row(
                "SELECT d.name FROM ref_unit d JOIN ref_unit k ON k.id = d.parent_id
                 WHERE d.list_id = ?1 AND d.level = 'desa' AND d.valid_to IS NULL AND d.code IS NOT NULL
                   AND (k.valid_to IS NOT NULL OR substr(replace(d.code, '.', ''), 1, 6) <> replace(k.code, '.', ''))
                 LIMIT 1",
                [list],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        if let Some(d) = lepas {
            return Err(format!("Kode {d} tidak lagi cocok dengan kecamatannya. Pilih juga perubahan untuk desa itu."));
        }
    }
    p.tandai_usang()?;
    tx.commit().map_err(err)?;
    Ok(kerja.len())
}

// ── Rujukan nasional ─────────────────────────────────────────────────────────

/// Buat daftar dari rujukan nasional. Kode kabupaten/kota (4 angka) menjadi daftar wilayah berisi
/// kecamatan dan desanya; kode provinsi (2 angka) menjadi daftar kabupaten/kota di dalamnya.
pub fn pasang_rujukan(conn: &mut Connection, kode: &str, oleh: &str) -> Result<i64, String> {
    let nama = rujukan::nama(kode).ok_or("Daerah ini tidak ada di rujukan nasional.")?;
    let provinsi = match kode.len() {
        2 => true,
        4 => false,
        _ => return Err("Pilih provinsi atau kabupaten/kota.".into()),
    };
    if !provinsi {
        let sudah: Option<String> = conn
            .query_row(
                "SELECT l.name FROM ref_unit u JOIN ref_list l ON l.id = u.list_id
                 WHERE u.level = 'kabupaten' AND u.valid_to IS NULL AND replace(u.code, '.', '') = ?1",
                [kode],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        if let Some(l) = sudah {
            return Err(format!("{nama} sudah ada di daftar {l}. Pakai Perbarui bila isinya berubah."));
        }
    }
    let baris = rujukan::baris(kode, if provinsi { &[4] } else { &[4, 6, 10] });
    // Daftar Wilayah bawaan dipakai dulu bila masih kosong.
    let bawaan_kosong = !provinsi && rls::total(conn, rls::WILAYAH)?.is_none();
    let judul = if provinsi { format!("Kabupaten/Kota di {nama}") } else { nama.to_string() };
    let tx = conn.transaction().map_err(err)?;
    let list = if bawaan_kosong {
        tx.execute("UPDATE ref_list SET name = ?1 WHERE id = ?2", params![judul, rls::WILAYAH]).map_err(err)?;
        rls::WILAYAH
    } else {
        tx.execute(
            "INSERT INTO ref_list (name, kind) VALUES (?1, ?2)",
            params![judul, if provinsi { "umum" } else { "wilayah" }],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                format!("Daftar bernama {judul} sudah ada.")
            } else {
                err(e)
            }
        })?;
        tx.last_insert_rowid()
    };
    let p = Penulis::baru(&tx, list, &format!("Ambil {judul} dari rujukan nasional"), "Rujukan kode wilayah nasional", oleh)?;
    p.audit(("ref_list", list), if bawaan_kosong { "update" } else { "create" }, None, None, Some(&judul))?;
    if provinsi {
        tx.execute(
            "INSERT INTO ref_unit (list_id, name, level) VALUES (?1, ?2, 'total')",
            params![list, format!("Semua {judul}")],
        )
        .map_err(err)?;
    }
    let mut urut: Vec<&Baris> = baris.iter().collect();
    urut.sort_by_key(|b| b.kode.as_ref().map_or(0, String::len));
    for b in urut {
        // Nama kabupaten dan kota yang sama (Bogor) dibedakan sebutannya di daftar umum.
        let kode = b.kode.as_deref().unwrap_or("");
        let nama = if provinsi { b.nama.clone() } else { nama_simpan(kode, &b.nama) };
        p.tambah(&Isi { kode: b.kode.clone(), nama, hubungan: None })?;
    }
    tx.commit().map_err(err)?;
    Ok(list)
}

/// Hapus daftar yang belum dipakai dataset, daftar lain, atau indikator, misalnya yang salah dibuat.
pub fn hapus(conn: &mut Connection, list: i64, oleh: &str) -> Result<(), String> {
    let nama = nama_daftar(conn, list)?;
    let dipakai: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM dataset WHERE list_id = ?1)
                 OR EXISTS (SELECT 1 FROM ref_list WHERE link_list_id = ?1)
                 OR EXISTS (SELECT 1 FROM record_column WHERE list_id = ?1)
                 OR EXISTS (SELECT 1 FROM indicator_unit_count WHERE list_id = ?1)",
            [list],
            |r| r.get(0),
        )
        .map_err(err)?;
    if dipakai {
        return Err(format!("Daftar {nama} masih dipakai, jadi tidak bisa dihapus."));
    }
    if list <= rls::WILAYAH {
        return Err("Daftar bawaan tidak bisa dihapus.".into());
    }
    let tx = conn.transaction().map_err(err)?;
    let p = Penulis::baru(&tx, list, &format!("Hapus daftar acuan {nama}"), "Hapus daftar yang tidak dipakai", oleh)?;
    tx.execute("DELETE FROM indicator_result WHERE region_id IN (SELECT id FROM ref_unit WHERE list_id = ?1)", [list])
        .map_err(err)?;
    for level in ["desa", "item", "kecamatan", "kabupaten", "total"] {
        tx.execute("DELETE FROM ref_unit WHERE list_id = ?1 AND level = ?2", params![list, level])
            .map_err(|e| format!("Daftar {nama} masih dipakai data lain: {e}"))?;
    }
    tx.execute("DELETE FROM ref_list WHERE id = ?1", [list]).map_err(err)?;
    p.audit(("ref_list", list), "delete", None, Some(&nama), None)?;
    tx.commit().map_err(err)
}
