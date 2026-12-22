// SPDX-License-Identifier: AGPL-3.0-only
//! Pemeriksaan baris bebas, dijalankan mesin aturan `quality_service`. Setiap temuan merangkum
//! baris-baris yang bermasalah, bukan satu temuan per baris. Spesifikasi: `docs/spec/baris-bebas.md`.
use crate::database::personal_service;
use crate::database::record_column_service::{self as kolom_service, pengenal, teks_nilai, Kolom, Penampil};
use crate::database::record_service::{baca, sebutan_tersimpan as sebutan, sidik, Baris};
use crate::database::ref_list_service::padat;
use rusqlite::{params, Connection};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Banyaknya baris yang disebut namanya dalam satu temuan.
const CONTOH: usize = 5;

/// (nama pemeriksaan, jenis aturan, tingkat, judul)
pub(crate) const PEMERIKSAAN: [(&str, &str, &str, &str); 8] = [
    ("wajib", "completeness", "fail", "Kolom wajib terisi di setiap baris"),
    ("direkap", "completeness", "warning", "Kolom yang dijumlahkan rekap terisi di setiap baris"),
    ("ejaan", "validity", "warning", "Isi yang sama ditulis seragam"),
    ("kembar", "validity", "warning", "Tidak ada baris yang isinya sama persis"),
    ("negatif", "validity", "warning", "Angka tidak negatif"),
    ("acuan", "validity", "warning", "Isian dari daftar acuan masih berlaku"),
    ("hilang", "period_change", "warning", "Baris periode lalu masih tercatat"),
    ("kecil", "validity", "warning", "Kelompok rekap tidak terlalu kecil"),
];

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

/// "A001, A002, dan 3 lainnya"
fn contoh(nama: &[String]) -> String {
    let awal = nama.iter().take(CONTOH).cloned().collect::<Vec<_>>().join(", ");
    match nama.len().saturating_sub(CONTOH) {
        0 => awal,
        n => format!("{awal}, dan {n} lainnya"),
    }
}

/// Pesan temuan satu pemeriksaan. Kosong berarti lolos.
pub(crate) fn periksa(conn: &Connection, ds: i64, period: &str, nama: &str) -> Result<Vec<String>, String> {
    let kolom = kolom_service::daftar(conn, ds)?;
    let baris = baca(conn, ds, period)?;
    let p = Penampil::baru(conn, &kolom)?;
    let per_kolom = |pilih: &dyn Fn(&Kolom) -> bool, buruk: &dyn Fn(&Kolom, &Baris) -> bool, pesan: &dyn Fn(&Kolom, usize) -> String| {
        kolom
            .iter()
            .filter(|k| pilih(k))
            .filter_map(|k| {
                let kena: Vec<String> =
                    baris.iter().filter(|b| buruk(k, b)).map(|b| sebutan(&kolom, &p, b)).collect();
                (!kena.is_empty()).then(|| format!("{}: {}.", pesan(k, kena.len()), contoh(&kena)))
            })
            .collect::<Vec<_>>()
    };
    let kosong = |k: &Kolom, b: &Baris| !b.isi.contains_key(&k.kunci());

    Ok(match nama {
        "wajib" => per_kolom(&|k| k.is_required, &|k, b| kosong(k, b) && !b.terhapus, &|k, n| format!("{} kosong di {n} baris", k.name)),
        "direkap" => {
            let dijumlah: HashSet<i64> =
                crate::database::recap_service::daftar(conn, ds)?.into_iter().filter_map(|r| r.column_id).collect();
            per_kolom(&|k| dijumlah.contains(&k.id) && !k.is_required, &kosong, &|k, n| {
                format!("{} kosong di {n} baris sehingga tidak ikut dijumlahkan", k.name)
            })
        }
        "negatif" => per_kolom(
            &Kolom::numerik,
            &|k, b| b.isi.get(&k.kunci()).and_then(|v| v.as_f64()).is_some_and(|n| n < 0.0),
            &|k, n| format!("{} bernilai negatif di {n} baris", k.name),
        ),
        "acuan" => {
            let usang: HashSet<i64> = conn
                .prepare("SELECT id FROM ref_unit WHERE valid_to IS NOT NULL")
                .map_err(err)?
                .query_map([], |r| r.get(0))
                .map_err(err)?
                .collect::<Result<_, _>>()
                .map_err(err)?;
            per_kolom(
                &|k| k.list_id.is_some(),
                &|k, b| b.isi.get(&k.kunci()).and_then(|v| v.as_i64()).is_some_and(|id| usang.contains(&id)),
                &|k, n| format!("{} sudah tidak berlaku di {n} baris", k.name),
            )
        }
        "ejaan" => {
            let mut pesan = Vec::new();
            for k in kolom.iter().filter(|k| k.data_type == "text" && k.role.is_none() && !k.is_personal) {
                let mut bentuk: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
                for v in baris.iter().filter_map(|b| b.isi.get(&k.kunci())) {
                    let t = teks_nilai(v);
                    *bentuk.entry(padat(&t)).or_default().entry(t).or_default() += 1;
                }
                for (_, b) in bentuk.into_iter().filter(|(kunci, b)| !kunci.is_empty() && b.len() > 1) {
                    let mut b: Vec<(String, usize)> = b.into_iter().collect();
                    b.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
                    let isi: Vec<String> = b.iter().map(|(t, n)| format!("“{t}” ({n})")).collect();
                    pesan.push(format!("{} ditulis berbeda-beda: {}.", k.name, contoh(&isi)));
                }
            }
            pesan
        }
        "kembar" if pengenal(&kolom).is_none() => {
            let mut sama: HashMap<String, Vec<&Baris>> = HashMap::new();
            for b in baris.iter().filter(|b| !b.terhapus) {
                sama.entry(sidik(&b.isi)).or_default().push(b);
            }
            let mut kembar: Vec<Vec<&Baris>> = sama.into_values().filter(|b| b.len() > 1).collect();
            kembar.sort_by_key(|b| b[0].id);
            let n: usize = kembar.iter().map(|b| b.len() - 1).sum();
            let nama: Vec<String> = kembar.iter().map(|b| format!("{} ({} kali)", sebutan(&kolom, &p, b[0]), b.len())).collect();
            if n == 0 { vec![] } else { vec![format!("{n} baris mungkin tercatat ganda: {}.", nama.join("; "))] }
        }
        "hilang" if pengenal(&kolom).is_some() => {
            let lalu: Option<String> = conn
                .query_row(
                    "SELECT MAX(period_value) FROM record WHERE dataset_id = ?1 AND period_value < ?2",
                    params![ds, period],
                    |r| r.get(0),
                )
                .map_err(err)?;
            let Some(lalu) = lalu else { return Ok(vec![]) };
            let kini: HashSet<String> = baris.iter().filter_map(|b| b.key.as_deref()).map(str::to_lowercase).collect();
            let hilang: Vec<String> = baca(conn, ds, &lalu)?
                .into_iter()
                .filter_map(|b| b.key)
                .filter(|k| !kini.contains(&k.to_lowercase()))
                .collect();
            if hilang.is_empty() {
                vec![]
            } else if kolom.iter().any(|k| k.is_personal) {
                vec![format!("{} baris di {lalu} tidak ada lagi di {period}.", hilang.len())]
            } else {
                vec![format!("{} baris di {lalu} tidak ada lagi di {period}: {}.", hilang.len(), contoh(&hilang))]
            }
        }
        "kecil" => personal_service::rekap_kecil(conn, ds, period)?
            .into_iter()
            .map(|r| format!("Kurang dari {} orang sehingga bisa ditebak siapa. {r}.", personal_service::BATAS_KECIL))
            .collect(),
        _ => vec![],
    })
}
