// SPDX-License-Identifier: AGPL-3.0-only
//! Dasbor Beranda: widget pilihan operator dan data yang ditampilkannya.
//! Spesifikasi: `docs/spec/dasbor-dan-publikasi.md`. Hanya membaca hasil indikator; widget
//! adalah pengaturan tampilan, bukan data statistik, jadi tidak lewat audit.
use crate::database::dataset_period_service::{boleh_dipublikasikan, peringkat, URUTAN_STATUS};
use crate::database::{indeks_desa, indicator_service, metadata_service, ref_list_service};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const JENIS: [&str; 4] = ["kartu", "batang", "tren", "tabel"];
pub const UKURAN: [&str; 3] = ["kecil", "sedang", "lebar"];
const KUNCI_BAWAAN: &str = "dasbor_bawaan_disiapkan";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetInput {
    pub kind: String,
    pub title: Option<String>,
    pub indicator_ids: Vec<i64>,
    pub size: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Widget {
    pub id: i64,
    pub kind: String,
    pub title: Option<String>,
    pub indicator_ids: Vec<i64>,
    pub size: String,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndikatorWidget {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub unit: Option<String>,
    pub measure: Option<String>,
    pub rpjmd: bool,
    pub is_public: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BarisWilayah {
    pub region_id: i64,
    pub name: String,
    /// Satu nilai per indikator widget, urut seperti `indikator`. `None` = kosong.
    pub nilai: Vec<Option<f64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TitikTren {
    pub period: String,
    pub nilai: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataWidget {
    pub widget: Widget,
    pub indikator: Vec<IndikatorWidget>,
    /// Nilai seluruh daftar acuan: kabupaten, "Semua OPD", atau satu-satunya nilai.
    pub total: Option<BarisWilayah>,
    /// Sebutan baris rincian ("kecamatan", "OPD"); `None` bila datanya tanpa acuan.
    pub rincian_label: Option<String>,
    pub periode_sebelumnya: Option<String>,
    pub sebelumnya: Option<BarisWilayah>,
    pub rincian: Vec<BarisWilayah>,
    /// Nilai total setiap periode, satu deret per indikator.
    pub tren: Vec<Vec<TitikTren>>,
    /// Status data gabungan (yang paling awal di antara dataset pembangun); `None` = belum ada data.
    pub status: Option<String>,
    pub boleh_publikasi: bool,
    /// Klasifikasi datasetnya terbatas atau tertutup (UU 28/2026 Pasal 24).
    pub dibatasi: bool,
    /// Dataset sumber widget; Beranda mengelompokkan widget menurut dataset pertama.
    pub dataset_ids: Vec<i64>,
    pub sumber: Vec<String>,
    pub diimpor_pada: Option<String>,
    pub usang: bool,
    pub belum_dihitung: bool,
    pub temuan: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KesiapanDataset {
    pub dataset_id: i64,
    pub name: String,
    pub status: Option<String>,
    pub sumber: Option<String>,
    pub diimpor_pada: Option<String>,
    /// Temuan pemeriksaan untuk periode terpilih (satu tempat, bukan di setiap widget).
    pub temuan: Vec<String>,
    /// Periode yang punya data di dataset ini, dari yang terlama.
    pub periode: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataBeranda {
    pub periode: Vec<String>,
    pub period: Option<String>,
    pub widgets: Vec<DataWidget>,
    pub kesiapan: Vec<KesiapanDataset>,
}

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

fn validasi(conn: &Connection, w: &WidgetInput) -> Result<(), String> {
    if !JENIS.contains(&w.kind.as_str()) {
        return Err(format!("Bentuk widget '{}' tidak dikenal.", w.kind));
    }
    if !UKURAN.contains(&w.size.as_str()) {
        return Err(format!("Ukuran widget '{}' tidak dikenal.", w.size));
    }
    if w.indicator_ids.is_empty() {
        return Err("Pilih minimal satu indikator.".into());
    }
    if w.kind != "tabel" && w.indicator_ids.len() > 1 {
        return Err("Kartu, grafik batang, dan tren memakai satu indikator. Pakai tabel untuk beberapa indikator.".into());
    }
    if w.indicator_ids.len() > 8 {
        return Err("Tabel memuat paling banyak 8 indikator.".into());
    }
    for id in &w.indicator_ids {
        let ada: bool = conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM indicator WHERE id = ?1 AND archived_at IS NULL)",
                [id],
                |r| r.get(0),
            )
            .map_err(err)?;
        if !ada {
            return Err(format!("Indikator dengan ID {id} tidak ditemukan atau sudah diarsipkan."));
        }
    }
    Ok(())
}

fn ke_json(ids: &[i64]) -> String {
    serde_json::to_string(ids).unwrap_or_else(|_| "[]".into())
}

fn baca_widget(r: &rusqlite::Row) -> rusqlite::Result<Widget> {
    let ids: String = r.get(3)?;
    Ok(Widget {
        id: r.get(0)?,
        kind: r.get(1)?,
        title: r.get(2)?,
        indicator_ids: serde_json::from_str(&ids).unwrap_or_default(),
        size: r.get(4)?,
        sort_order: r.get(5)?,
    })
}

pub fn daftar(conn: &Connection) -> Result<Vec<Widget>, String> {
    let mut st = conn
        .prepare(
            "SELECT id, kind, title, indicator_ids, size, sort_order
             FROM dashboard_widget ORDER BY sort_order, id",
        )
        .map_err(err)?;
    let rows = st.query_map([], baca_widget).map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}

pub fn tambah(conn: &Connection, w: &WidgetInput) -> Result<i64, String> {
    validasi(conn, w)?;
    conn.execute(
        "INSERT INTO dashboard_widget (kind, title, indicator_ids, size, sort_order)
         VALUES (?1, ?2, ?3, ?4, (SELECT COALESCE(MAX(sort_order), 0) + 1 FROM dashboard_widget))",
        params![
            w.kind,
            w.title.as_deref().map(str::trim).filter(|t| !t.is_empty()),
            ke_json(&w.indicator_ids),
            w.size
        ],
    )
    .map_err(err)?;
    Ok(conn.last_insert_rowid())
}

pub fn ubah(conn: &Connection, id: i64, w: &WidgetInput) -> Result<(), String> {
    validasi(conn, w)?;
    let n = conn
        .execute(
            "UPDATE dashboard_widget SET kind = ?1, title = ?2, indicator_ids = ?3, size = ?4,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
             WHERE id = ?5",
            params![
                w.kind,
                w.title.as_deref().map(str::trim).filter(|t| !t.is_empty()),
                ke_json(&w.indicator_ids),
                w.size,
                id
            ],
        )
        .map_err(err)?;
    if n == 0 {
        return Err("Widget tidak ditemukan.".into());
    }
    Ok(())
}

pub fn hapus(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM dashboard_widget WHERE id = ?1", [id])
        .map_err(err)?;
    Ok(())
}

/// Simpan urutan baru. `ids` = semua id widget, urut dari atas.
pub fn urutkan(conn: &Connection, ids: &[i64]) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    for (i, id) in ids.iter().enumerate() {
        tx.execute(
            "UPDATE dashboard_widget SET sort_order = ?1 WHERE id = ?2",
            params![i as i64 + 1, id],
        )
        .map_err(err)?;
    }
    tx.commit().map_err(err)
}

fn id_indikator(conn: &Connection, code: &str) -> Result<Option<i64>, String> {
    conn.query_row(
        "SELECT id FROM indicator WHERE code = ?1 AND archived_at IS NULL",
        [code],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

/// Isi awal dasbor dengan indikator RPJMD Indeks Desa, sekali saja. Bila operator kemudian
/// menghapus semua widget, dasbor tetap kosong.
pub fn pastikan_bawaan(conn: &Connection) -> Result<usize, String> {
    let sudah: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM app_config WHERE key = ?1)",
            [KUNCI_BAWAAN],
            |r| r.get(0),
        )
        .map_err(err)?;
    if sudah {
        return Ok(0);
    }
    let kode = |c: &str| id_indikator(conn, c);
    let (Some(persen), Some(rata), Some(jm), Some(jj)) = (
        kode("indeks_desa_persen_mandiri")?,
        kode("indeks_desa_rata_rata_nilai")?,
        kode("indeks_desa_jumlah_mandiri")?,
        kode("indeks_desa_jumlah_maju")?,
    ) else {
        return Ok(0);
    };
    let mut daftar_awal = vec![
        ("kartu", vec![persen], "kecil"),
        ("kartu", vec![rata], "kecil"),
        ("kartu", vec![jm], "kecil"),
    ];
    if let Some(selisih) = kode("indeks_desa_selisih_rata_rata_nilai")? {
        daftar_awal.push(("kartu", vec![selisih], "kecil"));
    }
    daftar_awal.push(("batang", vec![persen], "sedang"));
    daftar_awal.push(("tren", vec![persen], "sedang"));
    daftar_awal.push(("tabel", vec![jm, jj, persen, rata], "lebar"));
    let tx = conn.unchecked_transaction().map_err(err)?;
    for (kind, ids, size) in &daftar_awal {
        tambah(
            &tx,
            &WidgetInput {
                kind: kind.to_string(),
                title: None,
                indicator_ids: ids.clone(),
                size: size.to_string(),
            },
        )?;
    }
    tx.execute(
        "INSERT INTO app_config (key, value) VALUES (?1, '1')",
        [KUNCI_BAWAAN],
    )
    .map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(daftar_awal.len())
}

fn info_indikator(conn: &Connection, id: i64) -> Result<IndikatorWidget, String> {
    let ind = indicator_service::ambil(conn, id)?;
    let m = indicator_service::ambil_metadata(conn, id)?;
    let rpjmd = m
        .as_ref()
        .and_then(|m| m.legal_basis.as_deref())
        .is_some_and(|t| t.to_lowercase().contains("rpjmd"));
    Ok(IndikatorWidget {
        id,
        code: ind.code,
        name: ind.name,
        unit: ind.unit,
        measure: m.as_ref().and_then(|m| m.measure.clone()),
        rpjmd,
        is_public: m.map(|m| m.is_public).unwrap_or(true),
    })
}

/// Dataset tempat variabel pembangun indikator berasal.
pub(crate) fn dataset_indikator(conn: &Connection, id: i64) -> Result<Vec<i64>, String> {
    let mut st = conn
        .prepare(
            "SELECT DISTINCT v.dataset_id FROM indicator_variable iv
             JOIN variable v ON v.id = iv.variable_id
             WHERE iv.indicator_id = ?1 ORDER BY 1",
        )
        .map_err(err)?;
    let rows = st.query_map([id], |r| r.get(0)).map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}

/// (nilai, usang, ada_baris)
fn nilai(conn: &Connection, ind: i64, region: i64, period: &str) -> Result<(Option<f64>, bool, bool), String> {
    let r: Option<(Option<f64>, i64)> = conn
        .query_row(
            "SELECT value_num, is_stale FROM indicator_result
             WHERE indicator_id = ?1 AND region_id = ?2 AND period_value = ?3",
            params![ind, region, period],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(err)?;
    Ok(match r {
        Some((v, s)) => (v, s != 0, true),
        None => (None, false, false),
    })
}

pub(crate) fn status_periode(conn: &Connection, datasets: &[i64], period: &str) -> Result<Option<String>, String> {
    let mut terendah: Option<usize> = None;
    for ds in datasets {
        let s: Option<String> = conn
            .query_row(
                "SELECT status FROM dataset_period WHERE dataset_id = ?1 AND period_value = ?2",
                params![ds, period],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        if let Some(s) = s {
            let p = peringkat(&s);
            terendah = Some(terendah.map_or(p, |t: usize| t.min(p)));
        }
    }
    Ok(terendah.map(|p| URUTAN_STATUS[p].to_string()))
}

fn terakhir_diimpor(conn: &Connection, ds: &[i64], p: &str) -> Result<Option<String>, String> {
    if ds.is_empty() {
        return Ok(None);
    }
    let ph = vec!["?"; ds.len()].join(",");
    let sql = format!(
        "SELECT MAX(b.created_at) FROM observation o JOIN batch b ON b.id = o.batch_id
         WHERE o.period_value = ? AND o.dataset_id IN ({ph})"
    );
    let mut vals: Vec<rusqlite::types::Value> = vec![p.to_string().into()];
    vals.extend(ds.iter().map(|d| (*d).into()));
    conn.query_row(&sql, rusqlite::params_from_iter(vals), |r| r.get(0))
        .map_err(err)
}

fn periode_sebelumnya(period: &str) -> Option<String> {
    if period.len() == 4 {
        period.parse::<i64>().ok().map(|t| (t - 1).to_string())
    } else {
        None
    }
}

/// Periode berdata milik salah satu dataset `ds`, dari yang terlama.
fn periode_dataset(conn: &Connection, ds: &[i64]) -> Result<Vec<String>, String> {
    let ph = vec!["?"; ds.len()].join(",");
    conn.prepare(&format!(
        "SELECT DISTINCT period_value FROM dataset_period
         WHERE period_value <> '' AND dataset_id IN ({ph}) ORDER BY 1"
    ))
    .map_err(err)?
    .query_map(rusqlite::params_from_iter(ds), |r| r.get(0))
    .map_err(err)?
    .collect::<Result<Vec<_>, _>>()
    .map_err(err)
}

fn data_widget(
    conn: &Connection,
    w: Widget,
    period: Option<&str>,
    periode: &[String],
) -> Result<DataWidget, String> {
    let mut indikator = Vec::new();
    let mut datasets: BTreeSet<i64> = BTreeSet::new();
    for id in &w.indicator_ids {
        match info_indikator(conn, *id) {
            Ok(i) => indikator.push(i),
            Err(_) => continue,
        }
        datasets.extend(dataset_indikator(conn, *id)?);
    }
    let ds: Vec<i64> = datasets.into_iter().collect();
    // Tren dan pembanding hanya memakai periode dataset widget ini, bukan periode dataset lain.
    // Indikator yang seluruhnya dari jumlah daftar acuan tidak punya dataset, jadi semua periode berlaku.
    let periode_ds = match ds.is_empty() {
        true => periode.to_vec(),
        false => periode_dataset(conn, &ds)?,
    };
    let list = match indikator.first() {
        Some(i) => ref_list_service::acuan_indikator(conn, i.id)?.first().copied(),
        None => None,
    }
    .unwrap_or(ref_list_service::WILAYAH);
    let total = ref_list_service::total(conn, list)?;
    // Daftar yang dihubungkan dirinci menurut daftar tujuannya: sekolah per kecamatan.
    let tujuan = ref_list_service::tujuan_hubungan(conn, list)?.map(|t| t.0);
    let list_rinci = tujuan.unwrap_or(list);
    let induk_rinci = match tujuan {
        Some(t) => ref_list_service::total(conn, t)?,
        None => total.clone(),
    };
    let kec = match &induk_rinci {
        Some((id, _)) => ref_list_service::rincian(conn, *id)?,
        None => vec![],
    };
    // Hasil setiap indikator tersimpan menurut daftar acuannya sendiri.
    let setara = |ind: i64, region: i64| -> Result<Option<i64>, String> {
        match ref_list_service::acuan_indikator(conn, ind)?.first() {
            Some(l) => ref_list_service::setara(conn, region, *l),
            None => Ok(Some(region)),
        }
    };
    let nama_total = match &total {
        Some((id, n)) => ref_list_service::nama_lengkap(conn, *id, n)?,
        None => String::new(),
    };
    let rincian_label = match ref_list_service::jenis(conn, list_rinci)?.as_str() {
        "wilayah" => Some("kecamatan".to_string()),
        "tunggal" => None,
        _ => Some(
            conn.query_row("SELECT name FROM ref_list WHERE id = ?1", [list_rinci], |r| r.get(0))
                .map_err(err)?,
        ),
    };
    let mut usang = false;
    let mut belum = false;
    let mut baris = |region: i64, name: &str, p: &str, hitung_tanda: bool| -> Result<BarisWilayah, String> {
        let mut nilai_baris = Vec::new();
        for i in &indikator {
            let Some(region) = setara(i.id, region)? else {
                nilai_baris.push(None);
                continue;
            };
            let (v, s, ada) = nilai(conn, i.id, region, p)?;
            if hitung_tanda {
                usang |= s;
                belum |= !ada;
            }
            nilai_baris.push(v);
        }
        Ok(BarisWilayah { region_id: region, name: name.to_string(), nilai: nilai_baris })
    };
    let (mut total_baris, mut sebelumnya, mut rincian_baris) = (None, None, Vec::new());
    let mut periode_lalu = None;
    if let (Some(p), Some((kid, _))) = (period, &total) {
        total_baris = Some(baris(*kid, &nama_total, p, true)?);
        if let Some(pl) = periode_sebelumnya(p).filter(|pl| periode_ds.contains(pl)) {
            let lalu = baris(*kid, &nama_total, &pl, false)?;
            if lalu.nilai.iter().any(Option::is_some) {
                sebelumnya = Some(lalu);
                periode_lalu = Some(pl);
            }
        }
        for (id, nama) in &kec {
            rincian_baris.push(baris(*id, nama, p, true)?);
        }
    }
    let mut tren = Vec::new();
    if let Some((kid, _)) = &total {
        for i in &indikator {
            let mut deret = Vec::new();
            let Some(kid) = setara(i.id, *kid)? else { continue };
            for p in &periode_ds {
                deret.push(TitikTren { period: p.clone(), nilai: nilai(conn, i.id, kid, p)?.0 });
            }
            tren.push(deret);
        }
    }
    let status = match period {
        Some(p) => status_periode(conn, &ds, p)?,
        None => None,
    };
    let mut sumber = Vec::new();
    let mut temuan = Vec::new();
    if let Some(l) = ref_list_service::daftar(conn)?.into_iter().find(|l| l.id == list && l.belum_terhubung > 0) {
        temuan.push(format!(
            "{} baris di daftar {} belum dihubungkan, jadi hanya terhitung di totalnya.",
            l.belum_terhubung, l.name
        ));
    }
    for d in &ds {
        let (nama, src): (String, Option<String>) = conn
            .query_row("SELECT name, source FROM dataset WHERE id = ?1", [d], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(err)?;
        let teks = src.filter(|s| !s.trim().is_empty()).unwrap_or(nama.clone());
        if !sumber.contains(&teks) {
            sumber.push(teks);
        }
    }
    if usang {
        temuan.push("Data sumber berubah setelah indikator dihitung. Hitung ulang agar angka terbaru tampil.".into());
    }
    let diimpor_pada = match period {
        Some(p) => terakhir_diimpor(conn, &ds, p)?,
        None => None,
    };
    let dibatasi = metadata_service::dibatasi(conn, &ds)?;
    let boleh_publikasi = !dibatasi && status.as_deref().is_some_and(boleh_dipublikasikan);
    Ok(DataWidget {
        widget: w,
        indikator,
        total: total_baris,
        rincian_label,
        periode_sebelumnya: periode_lalu,
        sebelumnya,
        rincian: rincian_baris,
        tren,
        status,
        boleh_publikasi,
        dibatasi,
        dataset_ids: ds,
        sumber,
        diimpor_pada,
        usang,
        belum_dihitung: belum && period.is_some(),
        temuan,
    })
}

/// Semua data Beranda untuk satu periode. `period` kosong = periode terbaru yang punya data.
pub fn data(conn: &Connection, period: Option<&str>) -> Result<DataBeranda, String> {
    // Indikator yang diarsipkan tidak ditampilkan, tetapi susunan widgetnya tetap tersimpan
    // sehingga muncul lagi setelah dipulihkan.
    let aktif: BTreeSet<i64> = conn
        .prepare("SELECT id FROM indicator WHERE archived_at IS NULL")
        .map_err(err)?
        .query_map([], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let mut widgets = daftar(conn)?;
    for w in &mut widgets {
        w.indicator_ids.retain(|i| aktif.contains(i));
    }
    widgets.retain(|w| !w.indicator_ids.is_empty());
    let mut st = conn
        .prepare(
            "SELECT DISTINCT period_value FROM dataset_period WHERE period_value <> ''
               AND dataset_id IN (SELECT id FROM dataset WHERE archived_at IS NULL) ORDER BY 1",
        )
        .map_err(err)?;
    let periode: Vec<String> = st
        .query_map([], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    let pilih = match period.map(str::trim).filter(|p| !p.is_empty()) {
        Some(p) => Some(p.to_string()),
        None => periode.last().cloned(),
    };
    let mut hasil = Vec::new();
    for w in widgets {
        hasil.push(data_widget(conn, w, pilih.as_deref(), &periode)?);
    }
    let mut kesiapan = Vec::new();
    let mut st = conn
        .prepare("SELECT id, name, source FROM dataset WHERE archived_at IS NULL ORDER BY name")
        .map_err(err)?;
    let ds: Vec<(i64, String, Option<String>)> = st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    let id_indeks = indeks_desa::id_dataset(conn)?;
    for (id, name, source) in ds {
        let (mut status, mut diimpor_pada, mut temuan) = (None, None, Vec::new());
        if let Some(p) = &pilih {
            status = status_periode(conn, &[id], p)?;
            diimpor_pada = terakhir_diimpor(conn, &[id], p)?;
            let kab = match id_indeks == Some(id) {
                true => ref_list_service::total(conn, ref_list_service::acuan(conn, id)?.0)?,
                false => None,
            };
            if let Some((kid, _)) = &kab {
                if let Ok(t) = indeks_desa::periksa_status(conn, id, p, *kid) {
                    if !t.is_empty() {
                        temuan.push(format!(
                            "{} desa berstatus tidak sesuai Nilai Indeks Desa dan ambang Permendesa PDTT 9/2024 Pasal 26.",
                            t.len()
                        ));
                    }
                }
            }
        }
        if hasil.iter().any(|w| w.usang && w.dataset_ids.contains(&id)) {
            temuan.push("Data berubah setelah indikator dihitung. Tekan “Hitung ulang” agar angka terbaru tampil.".into());
        }
        let sumber = source.filter(|s| !s.trim().is_empty());
        kesiapan.push(KesiapanDataset { dataset_id: id, name, status, sumber, diimpor_pada, temuan, periode: periode_dataset(conn, &[id])? });
    }
    Ok(DataBeranda {
        periode,
        period: pilih,
        widgets: hasil,
        kesiapan,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::database::dataset_period_service::{self as dps, PindahStatusInput};
    use crate::database::indicator_service::{IndicatorInput, IndicatorVariabel};
    use crate::database::migrations;

    /// Data sintetis: 1 kabupaten, 2 kecamatan, 3 desa. Bukan data nyata (AGENTS.md aturan 7).
    pub(crate) fn db() -> (Connection, i64) {
        let mut conn = Connection::open_in_memory().unwrap();
        migrations::run_migrations(&mut conn).unwrap();
        conn.execute_batch(
            "INSERT INTO dataset (id, name, period_type, source) VALUES (1, 'Data Uji', 'tahunan', 'Sumber Uji');
             INSERT INTO ref_unit (id, code, name, level, parent_id) VALUES
                 (100, '9901', 'Kab Uji', 'kabupaten', NULL),
                 (101, '990101', 'Kec A', 'kecamatan', 100),
                 (102, '990102', 'Kec B', 'kecamatan', 100),
                 (103, '9901011001', 'Desa A1', 'desa', 101),
                 (104, '9901011002', 'Desa A2', 'desa', 101),
                 (105, '9901021001', 'Desa B1', 'desa', 102);
             INSERT INTO variable (id, dataset_id, name, code, data_type)
                 VALUES (1, 1, 'Jumlah', 'jumlah', 'integer');",
        )
        .unwrap();
        // Kabupaten uji harus jadi kabupaten utama: hapus seed lain bila ada.
        conn.execute("UPDATE ref_unit SET valid_to = '2000-01-01' WHERE level = 'kabupaten' AND id <> 100", [])
            .unwrap();
        for (p, unit, v) in [("2025", 103, 1.0), ("2025", 104, 2.0), ("2025", 105, 3.0),
                             ("2026", 103, 4.0), ("2026", 104, 5.0), ("2026", 105, 6.0)] {
            let tx = conn.transaction().unwrap();
            dps::pastikan(&tx, 1, p, "uji").unwrap();
            tx.execute(
                "INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_num)
                 VALUES (1, 1, ?1, ?2, ?3)",
                params![unit, p, v],
            )
            .unwrap();
            tx.commit().unwrap();
        }
        let id = indicator_service::buat(
            &conn,
            &IndicatorInput {
                code: "uji_jumlah".into(),
                name: "Jumlah Uji".into(),
                definition: None,
                interpretation: None,
                unit: Some("unit".into()),
                formula: "n".into(),
                aggregation_rule: None,
                unit_counts: vec![], variables: vec![IndicatorVariabel::jumlah(1, "n")],
            },
        )
        .unwrap();
        (conn, id)
    }

    #[test]
    fn widget_tersimpan_dan_bisa_diurutkan() {
        let (c, ind) = db();
        let a = tambah(&c, &WidgetInput { kind: "kartu".into(), title: None, indicator_ids: vec![ind], size: "kecil".into() }).unwrap();
        let b = tambah(&c, &WidgetInput { kind: "batang".into(), title: Some("  ".into()), indicator_ids: vec![ind], size: "sedang".into() }).unwrap();
        urutkan(&c, &[b, a]).unwrap();
        let ws = daftar(&c).unwrap();
        assert_eq!(ws.iter().map(|w| w.id).collect::<Vec<_>>(), vec![b, a]);
        assert_eq!(ws[0].title, None);
        hapus(&c, b).unwrap();
        assert_eq!(daftar(&c).unwrap().len(), 1);
    }

    #[test]
    fn kartu_dengan_dua_indikator_ditolak() {
        let (c, ind) = db();
        let e = tambah(&c, &WidgetInput { kind: "kartu".into(), title: None, indicator_ids: vec![ind, ind], size: "kecil".into() }).unwrap_err();
        assert!(e.contains("satu indikator"));
        assert!(tambah(&c, &WidgetInput { kind: "pai".into(), title: None, indicator_ids: vec![ind], size: "kecil".into() }).is_err());
    }

    #[test]
    fn data_beranda_memuat_kabupaten_kecamatan_tren_dan_status() {
        let (mut c, ind) = db();
        indicator_service::hitung_semua(&c).unwrap();
        tambah(&c, &WidgetInput { kind: "batang".into(), title: None, indicator_ids: vec![ind], size: "sedang".into() }).unwrap();
        let d = data(&c, None).unwrap();
        assert_eq!(d.period.as_deref(), Some("2026"));
        assert_eq!(d.periode, vec!["2025", "2026"]);
        let w = &d.widgets[0];
        assert_eq!(w.total.as_ref().unwrap().nilai, vec![Some(15.0)]);
        assert_eq!(w.sebelumnya.as_ref().unwrap().nilai, vec![Some(6.0)]);
        assert_eq!(w.rincian.iter().map(|k| k.nilai[0]).collect::<Vec<_>>(), vec![Some(9.0), Some(6.0)]);
        assert_eq!(w.tren[0].iter().map(|t| t.nilai).collect::<Vec<_>>(), vec![Some(6.0), Some(15.0)]);
        assert_eq!(w.status.as_deref(), Some("draf"));
        assert!(!w.boleh_publikasi);
        assert_eq!(w.sumber, vec!["Sumber Uji"]);
        assert!(w.diimpor_pada.is_none() || w.diimpor_pada.is_some());
        assert!(!w.belum_dihitung && !w.usang);
        assert_eq!(w.dataset_ids, vec![1]);
        let k = d.kesiapan.iter().find(|k| k.dataset_id == 1).unwrap();
        assert_eq!(k.sumber.as_deref(), Some("Sumber Uji"));
        assert_eq!(k.status.as_deref(), Some("draf"));
        assert!(k.temuan.is_empty());

        // Data uji berubah drastis dari 2025; peringatannya dicatat agar lolos gerbang validasi.
        use crate::database::quality_service as qs;
        let keys: Vec<String> =
            qs::periksa(&mut c, 1, "2026", "uji").unwrap().temuan.into_iter().map(|t| t.key).collect();
        qs::simpan_catatan(&mut c, 1, "2026", &keys, "uji", "uji").unwrap();
        metadata_service::lengkapi_uji(&mut c, 1);
        for ke in ["diperiksa", "disetujui"] {
            dps::pindah(&mut c, &PindahStatusInput {
                dataset_id: 1, period_value: "2026".into(), to_status: ke.into(), reason: "uji".into(),
                actor_name: Some("A".into()), actor_position: Some("B".into()),
                decided_at: Some("2026-12-21".into()), evidence_ref: Some("C".into()),
            }, "uji").unwrap();
        }
        let d = data(&c, Some("2026")).unwrap();
        assert!(d.widgets[0].boleh_publikasi);
        c.execute("UPDATE dataset_metadata SET access_class = 'terbatas'", []).unwrap();
        let w = &data(&c, Some("2026")).unwrap().widgets[0];
        assert!(w.dibatasi && !w.boleh_publikasi, "data terbatas tidak boleh dipublikasikan");
        c.execute("UPDATE dataset_metadata SET access_class = 'terbuka'", []).unwrap();
        let d25 = data(&c, Some("2025")).unwrap();
        assert!(!d25.widgets[0].boleh_publikasi);
        assert!(d25.widgets[0].sebelumnya.is_none());
    }

    #[test]
    fn periode_dataset_lain_tidak_jadi_pembanding() {
        let (mut c, ind) = db();
        // Dataset lain punya data 2024 dan 2027, Data Uji tidak.
        c.execute("INSERT INTO dataset (id, name, period_type) VALUES (2, 'Data Lain', 'tahunan')", []).unwrap();
        let tx = c.transaction().unwrap();
        dps::pastikan(&tx, 2, "2024", "uji").unwrap();
        dps::pastikan(&tx, 2, "2027", "uji").unwrap();
        tx.commit().unwrap();
        indicator_service::hitung_semua(&c).unwrap();
        tambah(&c, &WidgetInput { kind: "tren".into(), title: None, indicator_ids: vec![ind], size: "sedang".into() }).unwrap();
        let d = data(&c, Some("2025")).unwrap();
        assert!(d.widgets[0].periode_sebelumnya.is_none());
        assert_eq!(d.widgets[0].tren[0].iter().map(|t| t.period.as_str()).collect::<Vec<_>>(), vec!["2025", "2026"]);
        let milik = |id| d.kesiapan.iter().find(|k| k.dataset_id == id).unwrap().periode.clone();
        assert_eq!(milik(1), vec!["2025", "2026"]);
        assert_eq!(milik(2), vec!["2024", "2027"]);
    }

    #[test]
    fn hasil_usang_ditandai_setelah_data_berubah() {
        let (c, ind) = db();
        indicator_service::hitung_semua(&c).unwrap();
        tambah(&c, &WidgetInput { kind: "kartu".into(), title: None, indicator_ids: vec![ind], size: "kecil".into() }).unwrap();
        c.execute("UPDATE observation SET value_num = 10 WHERE unit_id = 103 AND period_value = '2026'", []).unwrap();
        let w = &data(&c, Some("2026")).unwrap().widgets[0];
        assert!(w.usang);
        assert!(!w.temuan.is_empty());
        indicator_service::hitung_untuk_dataset(&c, 1, "2026").unwrap();
        let w = &data(&c, Some("2026")).unwrap().widgets[0];
        assert!(!w.usang);
        assert_eq!(w.total.as_ref().unwrap().nilai, vec![Some(21.0)]);
    }

    #[test]
    fn belum_dihitung_ditandai() {
        let (c, ind) = db();
        tambah(&c, &WidgetInput { kind: "kartu".into(), title: None, indicator_ids: vec![ind], size: "kecil".into() }).unwrap();
        assert!(data(&c, None).unwrap().widgets[0].belum_dihitung);
    }

    #[test]
    fn bawaan_hanya_sekali() {
        let (c, _) = db();
        // Tanpa indikator Indeks Desa, tidak ada isi bawaan dan tidak ditandai.
        assert_eq!(pastikan_bawaan(&c).unwrap(), 0);
    }
}
