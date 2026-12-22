// SPDX-License-Identifier: AGPL-3.0-only
//! Rujukan kode wilayah seluruh Indonesia (`data/wilayah.csv`, sumbernya di README folder itu).
//! Hanya bahan salinan untuk membuat atau memperbarui daftar; tidak ada daerah yang diwajibkan.
use crate::database::ref_list_edit_service::Baris;
use serde::Serialize;

const RUJUKAN: &str = include_str!("../../data/wilayah.csv");

fn rujukan() -> impl Iterator<Item = (&'static str, &'static str)> {
    RUJUKAN.lines().filter_map(|b| b.split_once(','))
}

pub fn nama(kode: &str) -> Option<&'static str> {
    rujukan().find(|(k, _)| *k == kode).map(|(_, n)| n)
}

/// Digit ke-7 kode desa: `1` kelurahan, selain itu desa (termasuk desa adat).
pub fn jenis_desa(kode: &str) -> Option<&'static str> {
    (kode.len() == 10).then(|| if &kode[6..7] == "1" { "kelurahan" } else { "desa" })
}

#[derive(Debug, Clone, Serialize)]
pub struct Pilihan {
    pub kode: String,
    pub nama: String,
    pub kecamatan: usize,
    pub desa: usize,
    pub kelurahan: usize,
}

/// Semua provinsi (`induk` kosong) atau kabupaten/kota di satu provinsi.
pub fn pilihan(induk: Option<&str>) -> Vec<Pilihan> {
    let awalan = induk.unwrap_or("");
    let panjang = if induk.is_some() { 4 } else { 2 };
    let mut hasil: Vec<Pilihan> = Vec::new();
    for (k, n) in rujukan().filter(|(k, _)| k.starts_with(awalan)) {
        if k.len() == panjang {
            hasil.push(Pilihan { kode: k.into(), nama: n.into(), kecamatan: 0, desa: 0, kelurahan: 0 });
        } else if let Some(p) = hasil.last_mut().filter(|p| k.starts_with(&p.kode)) {
            match (k.len(), jenis_desa(k)) {
                (6, _) => p.kecamatan += 1,
                (_, Some("kelurahan")) => p.kelurahan += 1,
                (_, Some(_)) => p.desa += 1,
                _ => {}
            }
        }
    }
    hasil
}

/// Wilayah berawalan `kode` dengan panjang kode tertentu, urut kode.
pub fn baris(kode: &str, panjang: &[usize]) -> Vec<Baris> {
    rujukan()
        .filter(|(k, _)| k.starts_with(kode) && panjang.contains(&k.len()))
        .map(|(k, n)| Baris { kode: Some(k.into()), nama: n.into(), hubungan: None })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rujukan_lengkap_dan_berjenjang() {
        assert_eq!(pilihan(None).len(), 38);
        let kab: usize = pilihan(None).iter().map(|p| pilihan(Some(&p.kode)).len()).sum();
        assert_eq!(kab, 514);
        let p = pilihan(Some("51")).into_iter().find(|p| p.kode == "5107").unwrap();
        assert_eq!((p.kecamatan, p.desa, p.kelurahan), (8, 75, 3));
        assert_eq!(baris("5107", &[4, 6, 10]).len(), 87);
        assert_eq!(nama("51"), Some("Bali"));
    }
}
