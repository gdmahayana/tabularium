// SPDX-License-Identifier: AGPL-3.0-only
//! Indicator Registry, penghitungan indikator, dan penandaan hasil usang.
use crate::database::audit::{buat_batch, catat_audit, EntriAudit};
use crate::database::{metadata_service, ref_list_service};
use crate::expression::{self, Context, Expr};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};

const FUNGSI_DIKENAL: [&str; 5] = ["sum", "avg", "count", "ratio", "if"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndicatorVariabel {
    pub variable_id: i64,
    pub alias: String,
    /// `sum` (bawaan), `count`, atau `count_text`. Lihat migrasi 0009.
    #[serde(default = "agregat_bawaan")]
    pub aggregate: String,
    /// Teks yang dihitung untuk `count_text` (tanpa beda huruf besar, awalan "Desa" diabaikan).
    #[serde(default)]
    pub filter_text: Option<String>,
    /// 0 = periode yang dihitung, -1 = tahun sebelumnya (hanya periode tahunan).
    #[serde(default)]
    pub period_offset: i64,
}

impl IndicatorVariabel {
    /// Variabel pembangun dengan cara hitung `sum` pada periode yang sama.
    pub fn jumlah(variable_id: i64, alias: &str) -> Self {
        Self {
            variable_id,
            alias: alias.to_string(),
            aggregate: agregat_bawaan(),
            filter_text: None,
            period_offset: 0,
        }
    }
}

fn agregat_bawaan() -> String {
    "sum".to_string()
}

const AGREGAT_DIKENAL: [&str; 3] = ["sum", "count", "count_text"];

/// Periode data untuk variabel bergeser: tahun `period` + `offset`.
fn geser_periode(period: &str, offset: i64) -> Result<String, String> {
    if offset == 0 {
        return Ok(period.to_string());
    }
    match period.parse::<i64>() {
        Ok(t) if period.len() == 4 => Ok((t + offset).to_string()),
        _ => Err(format!(
            "Periode '{period}' bukan tahun. Variabel tahun sebelumnya hanya untuk indikator tahunan."
        )),
    }
}

/// Banyaknya baris daftar acuan yang dipakai sebagai bilangan di rumus, misalnya jumlah desa.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct HitungAcuan {
    pub alias: String,
    pub list_id: i64,
    /// Lihat [ref_list_service::JENIS_HITUNG].
    pub unit_kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndicatorInput {
    pub code: String,
    pub name: String,
    pub definition: Option<String>,
    pub interpretation: Option<String>,
    pub unit: Option<String>,
    pub formula: String,
    pub aggregation_rule: Option<String>,
    pub variables: Vec<IndicatorVariabel>,
    #[serde(default)]
    pub unit_counts: Vec<HitungAcuan>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Indicator {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub definition: Option<String>,
    pub interpretation: Option<String>,
    pub unit: Option<String>,
    pub formula: String,
    pub aggregation_rule: String,
    pub method_version: i64,
    pub archived_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub variables: Vec<IndicatorVariabel>,
    pub unit_counts: Vec<HitungAcuan>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HasilIndikator {
    pub indicator_id: i64,
    pub region_id: i64,
    pub region_name: String,
    pub region_level: String,
    pub period_value: String,
    pub value_num: Option<f64>,
    pub value_status: String,
    pub is_stale: bool,
    pub method_version: i64,
    pub computed_at: String,
}

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

fn err_kode(e: rusqlite::Error) -> String {
    if e.to_string().contains("UNIQUE") {
        "Kode indikator sudah dipakai.".to_string()
    } else {
        err(e)
    }
}

/// Metadata Statistik Indikator (MS-Ind) di luar kolom tabel `indicator`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IndicatorMetadata {
    pub concept: Option<String>,
    pub method_text: Option<String>,
    pub measure: Option<String>,
    pub presentation_classification: Option<String>,
    pub is_composite: bool,
    pub builder_indicators: Option<String>,
    pub producing_activity: Option<String>,
    pub estimation_level: Option<String>,
    pub is_public: bool,
    pub legal_basis: Option<String>,
}

pub fn simpan_metadata(
    conn: &Connection,
    indicator_id: i64,
    m: &IndicatorMetadata,
) -> Result<(), String> {
    metadata_service::periksa_pilihan(conn, "ukuran", "Ukuran", &m.measure)?;
    conn.execute(
        "INSERT INTO indicator_metadata
             (indicator_id, concept, method_text, measure, presentation_classification,
              is_composite, builder_indicators, producing_activity, estimation_level,
              is_public, legal_basis, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11,
                 strftime('%Y-%m-%dT%H:%M:%fZ','now'))
         ON CONFLICT(indicator_id) DO UPDATE SET
             concept = excluded.concept, method_text = excluded.method_text,
             measure = excluded.measure,
             presentation_classification = excluded.presentation_classification,
             is_composite = excluded.is_composite,
             builder_indicators = excluded.builder_indicators,
             producing_activity = excluded.producing_activity,
             estimation_level = excluded.estimation_level,
             is_public = excluded.is_public, legal_basis = excluded.legal_basis,
             updated_at = excluded.updated_at",
        params![
            indicator_id,
            m.concept,
            m.method_text,
            m.measure,
            m.presentation_classification,
            m.is_composite as i64,
            m.builder_indicators,
            m.producing_activity,
            m.estimation_level,
            m.is_public as i64,
            m.legal_basis,
        ],
    )
    .map_err(|e| format!("Gagal menyimpan metadata indikator: {e}"))?;
    Ok(())
}

pub fn ambil_metadata(
    conn: &Connection,
    indicator_id: i64,
) -> Result<Option<IndicatorMetadata>, String> {
    use rusqlite::OptionalExtension;
    conn.query_row(
        "SELECT concept, method_text, measure, presentation_classification, is_composite,
                builder_indicators, producing_activity, estimation_level, is_public, legal_basis
         FROM indicator_metadata WHERE indicator_id = ?1",
        params![indicator_id],
        |r| {
            Ok(IndicatorMetadata {
                concept: r.get(0)?,
                method_text: r.get(1)?,
                measure: r.get(2)?,
                presentation_classification: r.get(3)?,
                is_composite: r.get::<_, i64>(4)? != 0,
                builder_indicators: r.get(5)?,
                producing_activity: r.get(6)?,
                estimation_level: r.get(7)?,
                is_public: r.get::<_, i64>(8)? != 0,
                legal_basis: r.get(9)?,
            })
        },
    )
    .optional()
    .map_err(err)
}

fn kumpulkan(e: &Expr, vars: &mut HashSet<String>, fns: &mut HashSet<String>) {
    match e {
        Expr::Num(_) => {}
        Expr::Var(n) => {
            vars.insert(n.clone());
        }
        Expr::BinOp { lhs, rhs, .. } => {
            kumpulkan(lhs, vars, fns);
            kumpulkan(rhs, vars, fns);
        }
        Expr::Call { name, args } => {
            fns.insert(name.clone());
            for a in args {
                kumpulkan(a, vars, fns);
            }
        }
    }
}

fn validasi(conn: &Connection, input: &IndicatorInput) -> Result<(), String> {
    if input.code.trim().is_empty() {
        return Err("Kode indikator wajib diisi.".into());
    }
    if input.name.trim().is_empty() {
        return Err("Nama indikator wajib diisi.".into());
    }
    let rule = input.aggregation_rule.as_deref().unwrap_or("sum");
    if rule != "sum" {
        return Err(format!(
            "Aturan agregasi '{rule}' belum didukung. Saat ini hanya: sum."
        ));
    }
    let expr = expression::parse(&input.formula)
        .map_err(|e| format!("Rumus tidak valid: {e}"))?;

    let mut aliases: HashSet<String> = HashSet::new();
    for v in &input.variables {
        if !aliases.insert(v.alias.clone()) {
            return Err(format!("Nama pendek '{}' dipakai lebih dari sekali.", v.alias));
        }
        if !AGREGAT_DIKENAL.contains(&v.aggregate.as_str()) {
            return Err(format!(
                "Cara hitung '{}' untuk bilangan '{}' tidak dikenal. Pilih: sum, count, atau count_text.",
                v.aggregate, v.alias
            ));
        }
        let ada_filter = v.filter_text.as_deref().is_some_and(|t| !t.trim().is_empty());
        if v.aggregate == "count_text" && !ada_filter {
            return Err(format!("Bilangan '{}' menghitung teks: isi teks yang dihitung.", v.alias));
        }
        if !(-10..=0).contains(&v.period_offset) {
            return Err(format!(
                "Pergeseran periode bilangan '{}' harus antara -10 dan 0 tahun.",
                v.alias
            ));
        }
        let ada: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM variable WHERE id = ?1",
                params![v.variable_id],
                |r| r.get(0),
            )
            .map_err(err)?;
        if ada == 0 {
            return Err(format!(
                "Variabel dengan ID {} tidak ditemukan.",
                v.variable_id
            ));
        }
    }

    // Dataset menentukan periode dan kapan indikator dihitung, jadi hitungan daftar saja tidak cukup.
    if input.variables.is_empty() && !input.unit_counts.is_empty() {
        return Err("Pakai minimal satu variabel dari dataset. Jumlah baris daftar acuan saja tidak punya periode.".into());
    }
    for h in &input.unit_counts {
        if h.alias.trim().is_empty() {
            return Err("Isi nama pendek untuk setiap jumlah baris daftar acuan.".into());
        }
        if !aliases.insert(h.alias.clone()) {
            return Err(format!("Nama pendek '{}' dipakai lebih dari sekali.", h.alias));
        }
        ref_list_service::periksa_hitungan(conn, h.list_id, &h.unit_kind)?;
    }

    let mut vars = HashSet::new();
    let mut fns = HashSet::new();
    kumpulkan(&expr, &mut vars, &mut fns);
    for f in &fns {
        if !FUNGSI_DIKENAL.contains(&f.as_str()) {
            return Err(format!(
                "Fungsi tidak dikenal: '{f}'. Yang tersedia: sum, avg, count, ratio, if."
            ));
        }
    }
    for n in &vars {
        if !aliases.contains(n) {
            return Err(format!(
                "Rumus memakai '{n}' yang belum dipetakan ke variabel."
            ));
        }
    }
    let ctx: Context = aliases.iter().map(|a| (a.clone(), 1.0)).collect();
    expression::eval(&expr, &ctx).map_err(|e| format!("Rumus tidak valid: {e}"))?;
    Ok(())
}

fn simpan_sumber(
    conn: &Connection,
    id: i64,
    vs: &[IndicatorVariabel],
    hs: &[HitungAcuan],
) -> Result<(), String> {
    for h in hs {
        conn.execute(
            "INSERT INTO indicator_unit_count (indicator_id, alias, list_id, unit_kind) VALUES (?1, ?2, ?3, ?4)",
            params![id, h.alias, h.list_id, h.unit_kind],
        )
        .map_err(err)?;
    }
    for v in vs {
        let filter = v
            .filter_text
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty() && v.aggregate == "count_text");
        conn.execute(
            "INSERT INTO indicator_variable
                 (indicator_id, variable_id, alias, aggregate, filter_text, period_offset)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, v.variable_id, v.alias, v.aggregate, filter, v.period_offset],
        )
        .map_err(err)?;
    }
    Ok(())
}

pub fn buat(conn: &Connection, input: &IndicatorInput) -> Result<i64, String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let id = buat_tx(&tx, input)?;
    tx.commit().map_err(err)?;
    Ok(id)
}

/// Seperti [buat], di dalam transaksi pemanggil.
pub(crate) fn buat_tx(tx: &Connection, input: &IndicatorInput) -> Result<i64, String> {
    validasi(tx, input)?;
    tx.execute(
        "INSERT INTO indicator (code, name, definition, interpretation, unit, formula,
             aggregation_rule, method_version, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1,
             strftime('%Y-%m-%dT%H:%M:%fZ','now'),
             strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        params![
            input.code.trim(),
            input.name.trim(),
            input.definition,
            input.interpretation,
            input.unit,
            input.formula.trim(),
            input.aggregation_rule.as_deref().unwrap_or("sum"),
        ],
    )
    .map_err(err_kode)?;
    let id = tx.last_insert_rowid();
    simpan_sumber(tx, id, &input.variables, &input.unit_counts)?;
    Ok(id)
}

type KunciVariabel = (String, i64, String, Option<String>, i64);

fn kunci_variabel(vs: &[IndicatorVariabel]) -> Vec<KunciVariabel> {
    let mut k: Vec<KunciVariabel> = vs
        .iter()
        .map(|v| {
            let filter = v
                .filter_text
                .as_deref()
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty() && v.aggregate == "count_text");
            (v.alias.clone(), v.variable_id, v.aggregate.clone(), filter, v.period_offset)
        })
        .collect();
    k.sort();
    k
}

fn urut(hs: &[HitungAcuan]) -> Vec<HitungAcuan> {
    let mut h = hs.to_vec();
    h.sort();
    h
}

/// Simpan perubahan di dalam transaksi pemanggil. Mengembalikan apakah cara hitungnya berubah;
/// bila ya, hasil lama ditandai usang dan belum dihitung ulang.
fn ubah_tx(tx: &Connection, id: i64, input: &IndicatorInput) -> Result<bool, String> {
    validasi(tx, input)?;
    let lama = ambil(tx, id)?;
    let aturan = input
        .aggregation_rule
        .clone()
        .unwrap_or_else(|| "sum".to_string());
    let metode_berubah = lama.formula != input.formula.trim()
        || lama.aggregation_rule != aturan
        || kunci_variabel(&lama.variables) != kunci_variabel(&input.variables)
        || urut(&lama.unit_counts) != urut(&input.unit_counts);
    tx.execute(
        "UPDATE indicator
         SET code = ?1, name = ?2, definition = ?3, interpretation = ?4,
             unit = ?5, formula = ?6, aggregation_rule = ?7,
             method_version = method_version + ?8,
             updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
         WHERE id = ?9",
        params![
            input.code.trim(),
            input.name.trim(),
            input.definition,
            input.interpretation,
            input.unit,
            input.formula.trim(),
            aturan,
            if metode_berubah { 1i64 } else { 0i64 },
            id,
        ],
    )
    .map_err(err_kode)?;
    if metode_berubah {
        tx.execute(
            "DELETE FROM indicator_variable WHERE indicator_id = ?1",
            params![id],
        )
        .map_err(err)?;
        tx.execute("DELETE FROM indicator_unit_count WHERE indicator_id = ?1", params![id]).map_err(err)?;
        simpan_sumber(tx, id, &input.variables, &input.unit_counts)?;
        tx.execute(
            "UPDATE indicator_result SET is_stale = 1 WHERE indicator_id = ?1",
            params![id],
        )
        .map_err(err)?;
    }
    Ok(metode_berubah)
}

/// Hasil satu wilayah atau baris acuan di satu periode yang ikut berubah.
struct Beda {
    region: i64,
    period: String,
    lama: Option<String>,
    baru: Option<String>,
}

type Hasil = HashMap<(String, i64), (Option<f64>, String)>;

fn semua_hasil(conn: &Connection, id: i64) -> Result<Hasil, String> {
    conn.prepare("SELECT period_value, region_id, value_num, value_status FROM indicator_result WHERE indicator_id = ?1")
        .map_err(err)?
        .query_map([id], |r| Ok(((r.get(0)?, r.get(1)?), (r.get(2)?, r.get(3)?))))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)
}

/// Baris yang mewakili seluruh daftar acuan indikator ini, misalnya kabupaten.
fn baris_total(conn: &Connection, id: i64) -> Result<Option<i64>, String> {
    match ref_list_service::acuan_indikator(conn, id)?.first() {
        Some(l) => Ok(ref_list_service::total(conn, *l)?.map(|t| t.0)),
        None => Ok(None),
    }
}

struct Perubahan {
    metode_berubah: bool,
    lama: Indicator,
    baru: Indicator,
    hasil_lama: Hasil,
    hasil_baru: Hasil,
    total_lama: Option<i64>,
    total_baru: Option<i64>,
}

impl Perubahan {
    /// Hasil yang berbeda; yang mewakili seluruh daftar lebih dulu.
    fn beda(&self) -> Vec<Beda> {
        let kunci: BTreeSet<&(String, i64)> = self.hasil_lama.keys().chain(self.hasil_baru.keys()).collect();
        // Kosong dan belum dihitung sama artinya bagi pembaca.
        let isi = |h: &Hasil, k: &(String, i64)| {
            h.get(k).and_then(|(n, s)| n.map(|n| n.to_string()).or_else(|| (s != "kosong").then(|| s.clone())))
        };
        let mut b: Vec<Beda> = kunci
            .into_iter()
            .map(|k| Beda { region: k.1, period: k.0.clone(), lama: isi(&self.hasil_lama, k), baru: isi(&self.hasil_baru, k) })
            .filter(|b| b.lama != b.baru)
            .collect();
        b.sort_by_key(|b| Some(b.region) != self.total_lama && Some(b.region) != self.total_baru);
        b
    }
}

/// Simpan perubahan dan hitung ulang semua periode yang punya data atau pernah punya hasil.
fn terapkan_tx(tx: &Connection, id: i64, input: &IndicatorInput) -> Result<Perubahan, String> {
    let lama = ambil(tx, id)?;
    let hasil_lama = semua_hasil(tx, id)?;
    let total_lama = baris_total(tx, id)?;
    let metode_berubah = ubah_tx(tx, id, input)?;
    if metode_berubah {
        let mut periode: BTreeSet<String> = hasil_lama.keys().map(|k| k.0.clone()).collect();
        periode.extend(periode_tersedia(tx, id)?);
        for p in &periode {
            hitung_tx(tx, id, p)?;
        }
    }
    Ok(Perubahan {
        metode_berubah,
        lama,
        baru: ambil(tx, id)?,
        hasil_baru: semua_hasil(tx, id)?,
        hasil_lama,
        total_lama,
        total_baru: baris_total(tx, id)?,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DampakPeriode {
    pub period: String,
    /// Hasil keseluruhan (kabupaten atau total daftar) sebelum dan sesudah; kosong berarti tidak ada hasil.
    pub lama: Option<f64>,
    pub baru: Option<f64>,
    /// Banyaknya wilayah atau baris acuan yang hasilnya berbeda.
    pub berubah: usize,
    /// Status data yang paling jauh di antara dataset pembangunnya.
    pub status: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DampakIndikator {
    pub metode_berubah: bool,
    pub periode: Vec<DampakPeriode>,
}

/// Akibat perubahan terhadap hasil setiap periode. Dijalankan sungguhan lalu dibatalkan.
pub fn dampak(conn: &mut Connection, id: i64, input: &IndicatorInput) -> Result<DampakIndikator, String> {
    let tx = conn.transaction().map_err(err)?;
    let p = terapkan_tx(&tx, id, input)?;
    let mut berubah: std::collections::BTreeMap<String, usize> = Default::default();
    for b in p.beda() {
        *berubah.entry(b.period).or_default() += 1;
    }
    let nilai = |h: &Hasil, total: Option<i64>, periode: &str| {
        total.and_then(|t| h.get(&(periode.to_string(), t))).and_then(|h| h.0)
    };
    let periode = berubah
        .into_iter()
        .map(|(period, berubah)| {
            Ok(DampakPeriode {
                lama: nilai(&p.hasil_lama, p.total_lama, &period),
                baru: nilai(&p.hasil_baru, p.total_baru, &period),
                berubah,
                status: status_terjauh(&tx, &p, &period)?,
                period,
            })
        })
        .collect::<Result<_, String>>()?;
    tx.rollback().map_err(err)?;
    Ok(DampakIndikator { metode_berubah: p.metode_berubah, periode })
}

fn status_terjauh(conn: &Connection, p: &Perubahan, period: &str) -> Result<Option<String>, String> {
    let variabel: BTreeSet<i64> = p.lama.variables.iter().chain(&p.baru.variables).map(|v| v.variable_id).collect();
    let mut terjauh: Option<(i64, String)> = None;
    for v in variabel {
        let status: Option<(i64, String)> = conn
            .prepare(
                "SELECT CASE dp.status WHEN 'draf' THEN 0 WHEN 'diperiksa' THEN 1 WHEN 'disetujui' THEN 2
                                       WHEN 'diserahkan' THEN 3 WHEN 'diterima' THEN 4 ELSE 0 END, dp.status
                 FROM dataset_period dp JOIN variable v ON v.dataset_id = dp.dataset_id
                 WHERE v.id = ?1 AND dp.period_value = ?2",
            )
            .map_err(err)?
            .query_map(params![v, period], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(err)?
            .next()
            .transpose()
            .map_err(err)?;
        terjauh = terjauh.max(status);
    }
    Ok(terjauh.map(|t| t.1))
}

/// "cocok = banyaknya baris Status dengan isian Maju; n = jumlah Skor", untuk riwayat perubahan.
fn uraian_sumber(conn: &Connection, i: &Indicator) -> Result<String, String> {
    let mut bagian = Vec::new();
    for v in &i.variables {
        let nama: String =
            conn.query_row("SELECT name FROM variable WHERE id = ?1", [v.variable_id], |r| r.get(0)).map_err(err)?;
        let cara = match v.aggregate.as_str() {
            "count" => format!("banyaknya baris {nama} yang berisi"),
            "count_text" => format!("banyaknya baris {nama} dengan isian {}", v.filter_text.as_deref().unwrap_or("")),
            _ => format!("jumlah {nama}"),
        };
        let geser = if v.period_offset == 0 { String::new() } else { format!(", {} periode sebelumnya", -v.period_offset) };
        bagian.push(format!("{} = {cara}{geser}", v.alias));
    }
    for h in &i.unit_counts {
        bagian.push(format!("{} = {}", h.alias, ref_list_service::sebutan_hitungan(conn, h.list_id, &h.unit_kind)?));
    }
    Ok(bagian.join("; "))
}

/// Ubah indikator, hitung ulang, dan catat isi serta hasil lamanya di riwayat. Alasan wajib bila
/// cara hitungnya berubah, karena hasil periode lama ikut berubah.
pub fn ubah(conn: &mut Connection, id: i64, input: &IndicatorInput, alasan: Option<&str>, oleh: &str) -> Result<(), String> {
    let tx: Transaction = conn.transaction().map_err(err)?;
    let sumber_lama = uraian_sumber(&tx, &ambil(&tx, id)?)?;
    let p = terapkan_tx(&tx, id, input)?;
    let alasan = alasan.map(str::trim).filter(|a| !a.is_empty());
    if p.metode_berubah && alasan.is_none() {
        return Err("Alasan mengubah cara hitung wajib diisi.".into());
    }
    let sumber_baru = uraian_sumber(&tx, &p.baru)?;
    let (l, b) = (&p.lama, &p.baru);
    let kolom: [(&str, Option<&str>, Option<&str>); 8] = [
        ("formula", Some(&l.formula), Some(&b.formula)),
        ("sumber", Some(&sumber_lama), Some(&sumber_baru)),
        ("aggregation_rule", Some(&l.aggregation_rule), Some(&b.aggregation_rule)),
        ("code", Some(&l.code), Some(&b.code)),
        ("name", Some(&l.name), Some(&b.name)),
        ("unit", l.unit.as_deref(), b.unit.as_deref()),
        ("definition", l.definition.as_deref(), b.definition.as_deref()),
        ("interpretation", l.interpretation.as_deref(), b.interpretation.as_deref()),
    ];
    let berubah: Vec<_> = kolom.into_iter().filter(|k| k.1.unwrap_or("") != k.2.unwrap_or("")).collect();
    let beda = p.beda();
    if !berubah.is_empty() || !beda.is_empty() {
        let batch = buat_batch(&tx, "manual", Some("Ubah indikator"), oleh)?;
        let dataset_id = dataset_pertama(&tx, id)?;
        let catat = |entity_type, entity_id, field, old_value, new_value| {
            catat_audit(&tx, &EntriAudit {
                entity_type, entity_id, dataset_id, action: "update", field: Some(field), old_value, new_value,
                reason: alasan, batch_id: Some(batch), changed_by: oleh,
            })
        };
        for (field, lama, baru) in berubah {
            catat("indicator", id, field, lama, baru)?;
        }
        for h in &beda {
            catat("indicator_result", h.region, &h.period, h.lama.as_deref(), h.baru.as_deref())?;
        }
    }
    tx.commit().map_err(err)
}

/// Apakah bilangan pembangun keduanya sama.
pub(crate) fn sumber_sama(a: &Indicator, b: &IndicatorInput) -> bool {
    kunci_variabel(&a.variables) == kunci_variabel(&b.variables) && urut(&a.unit_counts) == urut(&b.unit_counts)
}

/// Isi keterangan indikator. Cara hitungnya tidak tersentuh, jadi versi metodenya tetap.
pub(crate) fn simpan_keterangan(conn: &Connection, i: &Indicator) -> Result<(), String> {
    conn.execute(
        "UPDATE indicator SET definition = ?1, interpretation = ?2, unit = ?3,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?4",
        params![i.definition, i.interpretation, i.unit, i.id],
    )
    .map_err(err)?;
    Ok(())
}

/// Dataset variabel pertama indikator, untuk mengelompokkan riwayatnya.
pub(crate) fn dataset_pertama(conn: &Connection, id: i64) -> Result<Option<i64>, String> {
    conn.query_row(
        "SELECT v.dataset_id FROM indicator_variable iv JOIN variable v ON v.id = iv.variable_id
         WHERE iv.indicator_id = ?1 ORDER BY iv.alias LIMIT 1",
        [id],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

/// Arsipkan indikator di dalam transaksi dan batch pemanggil. `saat` = waktu pengarsipannya.
pub(crate) fn arsipkan_tx(tx: &Transaction, id: i64, saat: &str, batch: i64, oleh: &str) -> Result<(), String> {
    let nama = ambil(tx, id)?.name;
    let n = tx
        .execute(
            "UPDATE indicator SET archived_at = ?1, updated_at = ?1 WHERE id = ?2 AND archived_at IS NULL",
            params![saat, id],
        )
        .map_err(err)?;
    if n == 0 {
        return Err("Indikator sudah diarsipkan.".into());
    }
    catat_audit(tx, &EntriAudit {
        entity_type: "indicator", entity_id: id, dataset_id: dataset_pertama(tx, id)?, action: "archive", field: None,
        old_value: Some(&nama), new_value: None, reason: None, batch_id: Some(batch), changed_by: oleh,
    })
}

pub fn ambil(conn: &Connection, id: i64) -> Result<Indicator, String> {
    let mut ind = conn
        .query_row(
            "SELECT id, code, name, definition, interpretation, unit, formula,
                    aggregation_rule, method_version, archived_at, created_at, updated_at
             FROM indicator WHERE id = ?1",
            params![id],
            |r| {
                Ok(Indicator {
                    id: r.get(0)?,
                    code: r.get(1)?,
                    name: r.get(2)?,
                    definition: r.get(3)?,
                    interpretation: r.get(4)?,
                    unit: r.get(5)?,
                    formula: r.get(6)?,
                    aggregation_rule: r.get(7)?,
                    method_version: r.get(8)?,
                    archived_at: r.get(9)?,
                    created_at: r.get(10)?,
                    updated_at: r.get(11)?,
                    variables: vec![],
                    unit_counts: vec![],
                })
            },
        )
        .map_err(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => {
                format!("Indikator dengan ID {id} tidak ditemukan.")
            }
            other => err(other),
        })?;
    let mut st = conn
        .prepare(
            "SELECT variable_id, alias, aggregate, filter_text, period_offset
             FROM indicator_variable WHERE indicator_id = ?1 ORDER BY alias",
        )
        .map_err(err)?;
    let rows = st
        .query_map(params![id], |r| {
            Ok(IndicatorVariabel {
                variable_id: r.get(0)?,
                alias: r.get(1)?,
                aggregate: r.get(2)?,
                filter_text: r.get(3)?,
                period_offset: r.get(4)?,
            })
        })
        .map_err(err)?;
    for row in rows {
        ind.variables.push(row.map_err(err)?);
    }
    ind.unit_counts = conn
        .prepare("SELECT alias, list_id, unit_kind FROM indicator_unit_count WHERE indicator_id = ?1 ORDER BY alias")
        .map_err(err)?
        .query_map(params![id], |r| Ok(HitungAcuan { alias: r.get(0)?, list_id: r.get(1)?, unit_kind: r.get(2)? }))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    Ok(ind)
}

pub fn daftar(conn: &Connection) -> Result<Vec<Indicator>, String> {
    let mut st = conn
        .prepare(
            "SELECT id FROM indicator WHERE archived_at IS NULL ORDER BY code",
        )
        .map_err(err)?;
    let ids: Vec<i64> = st
        .query_map([], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<Vec<i64>, _>>()
        .map_err(err)?;
    ids.into_iter().map(|id| ambil(conn, id)).collect()
}

/// Nilai indikator satu wilayah dihitung langsung dari observasi, tanpa menulis hasil.
pub(crate) fn hitung_wilayah(
    conn: &Connection,
    ind: &Indicator,
    region: i64,
    period: &str,
) -> Result<(Option<f64>, &'static str), String> {
    let mut ctx = Context::new();
    for v in &ind.variables {
        let periode_data = geser_periode(period, v.period_offset)?;
        let list: i64 = conn
            .query_row(
                "SELECT d.list_id FROM variable v JOIN dataset d ON d.id = v.dataset_id WHERE v.id = ?1",
                [v.variable_id],
                |r| r.get(0),
            )
            .map_err(err)?;
        // Variabel dari daftar acuan lain hanya bisa digabung di tingkat totalnya.
        let Some(region) = ref_list_service::setara(conn, region, list)? else {
            return Ok((None, "kosong"));
        };
        let (jumlah, banyak, cocok): (Option<f64>, i64, i64) = conn
            .query_row(
                "WITH RECURSIVE sub(id) AS (
                     SELECT ?1
                     UNION ALL
                     SELECT u.id FROM ref_unit u JOIN sub s ON u.parent_id = s.id
                 )
                 SELECT SUM(value_num),
                        COUNT(*),
                        COUNT(CASE WHEN lower(trim(value_text)) IN (?4, 'desa ' || ?4) THEN 1 END)
                 FROM observation
                 WHERE variable_id = ?2
                   AND period_value = ?3
                   AND dimension_value_id = 0
                   AND value_status = 'terisi'
                   AND (unit_id IN (SELECT id FROM sub)
                        OR unit_id IN (SELECT id FROM ref_unit WHERE link_unit_id IN (SELECT id FROM sub)))",
                params![
                    region,
                    v.variable_id,
                    periode_data,
                    v.filter_text.as_deref().unwrap_or("").trim().to_lowercase(),
                ],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(err)?;
        // Nilai kosong bukan nol: wilayah tanpa data sama sekali tetap kosong.
        let nilai = match v.aggregate.as_str() {
            "count" if banyak > 0 => Some(banyak as f64),
            "count_text" if banyak > 0 => Some(cocok as f64),
            "sum" => jumlah,
            _ => None,
        };
        match nilai {
            Some(t) => {
                ctx.insert(v.alias.clone(), t);
            }
            None => return Ok((None, "kosong")),
        }
    }
    for h in &ind.unit_counts {
        let Some(n) = ref_list_service::banyak_baris(conn, region, h.list_id, &h.unit_kind)? else {
            return Ok((None, "kosong"));
        };
        ctx.insert(h.alias.clone(), n as f64);
    }
    match expression::evaluate(&ind.formula, &ctx) {
        Ok(Some(v)) if v.is_finite() => Ok((Some(v), "terisi")),
        Ok(_) => Ok((None, "tidak_berlaku")),
        Err(e) => Err(format!("Gagal menghitung {}: {e}", ind.code)),
    }
}

pub fn hitung(
    conn: &Connection,
    indicator_id: i64,
    period: &str,
) -> Result<usize, String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let n = hitung_tx(&tx, indicator_id, period)?;
    tx.commit().map_err(err)?;
    Ok(n)
}

/// Seperti [hitung], di dalam transaksi pemanggil.
fn hitung_tx(tx: &Connection, indicator_id: i64, period: &str) -> Result<usize, String> {
    let ind = ambil(tx, indicator_id)?;
    if ind.archived_at.is_some() {
        return Err("Indikator sudah diarsipkan.".into());
    }
    let mut st = tx
        .prepare(
            "WITH dipakai(id, tujuan) AS (
                 SELECT l.id, l.link_list_id FROM indicator_variable iv
                 JOIN variable v ON v.id = iv.variable_id JOIN dataset d ON d.id = v.dataset_id
                 JOIN ref_list l ON l.id = d.list_id
                 WHERE iv.indicator_id = ?1)
             SELECT id FROM ref_unit
             WHERE list_id IN (SELECT id FROM dipakai UNION SELECT tujuan FROM dipakai)
             ORDER BY id",
        )
        .map_err(err)?;
    let regions: Vec<i64> = st
        .query_map([indicator_id], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<Vec<i64>, _>>()
        .map_err(err)?;
    // Baris yang tidak lagi terkait, misalnya sesudah hubungan daftar dilepas, tidak boleh
    // meninggalkan hasil lama.
    tx.execute(
        "DELETE FROM indicator_result WHERE indicator_id = ?1 AND period_value = ?2",
        params![indicator_id, period],
    )
    .map_err(err)?;
    for region in &regions {
        let (nilai, status) = hitung_wilayah(tx, &ind, *region, period)?;
        tx.execute(
            "INSERT INTO indicator_result
                 (indicator_id, method_version, region_id, period_value,
                  value_num, value_status, is_stale, computed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0,
                 strftime('%Y-%m-%dT%H:%M:%fZ','now'))
             ON CONFLICT(indicator_id, region_id, period_value) DO UPDATE SET
                 method_version = excluded.method_version,
                 value_num      = excluded.value_num,
                 value_status   = excluded.value_status,
                 is_stale       = 0,
                 computed_at    = excluded.computed_at",
            params![
                indicator_id,
                ind.method_version,
                region,
                period,
                nilai,
                status,
            ],
        )
        .map_err(err)?;
    }
    Ok(regions.len())
}

pub fn hasil(
    conn: &Connection,
    indicator_id: i64,
    period: &str,
) -> Result<Vec<HasilIndikator>, String> {
    let mut st = conn
        .prepare(
            "SELECT r.indicator_id, r.region_id, u.name, u.level,
                    r.period_value, r.value_num, r.value_status,
                    r.is_stale, r.method_version, r.computed_at
             FROM indicator_result r
             JOIN ref_unit u ON u.id = r.region_id
             WHERE r.indicator_id = ?1 AND r.period_value = ?2
             ORDER BY
                 CASE u.level
                     WHEN 'provinsi'   THEN 0
                     WHEN 'total'      THEN 0
                     WHEN 'kabupaten'  THEN 1
                     WHEN 'kecamatan'  THEN 2
                     ELSE 3
                 END, u.name",
        )
        .map_err(err)?;
    let rows = st
        .query_map(params![indicator_id, period], |r| {
            Ok(HasilIndikator {
                indicator_id: r.get(0)?,
                region_id: r.get(1)?,
                region_name: r.get(2)?,
                region_level: r.get(3)?,
                period_value: r.get(4)?,
                value_num: r.get(5)?,
                value_status: r.get(6)?,
                is_stale: r.get::<_, i64>(7)? != 0,
                method_version: r.get(8)?,
                computed_at: r.get(9)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}

pub fn jumlah_usang(conn: &Connection) -> Result<i64, String> {
    conn.query_row(
        "SELECT COUNT(*) FROM indicator_result r JOIN indicator i ON i.id = r.indicator_id
         WHERE r.is_stale = 1 AND i.archived_at IS NULL",
        [],
        |r| r.get(0),
    )
    .map_err(err)
}

pub fn hitung_ulang_usang(conn: &Connection) -> Result<usize, String> {
    let mut st = conn
        .prepare(
            "SELECT DISTINCT r.indicator_id, r.period_value
             FROM indicator_result r
             JOIN indicator i ON i.id = r.indicator_id
             WHERE r.is_stale = 1 AND i.archived_at IS NULL",
        )
        .map_err(err)?;
    let pasangan: Vec<(i64, String)> = st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    for (id, periode) in &pasangan {
        hitung(conn, *id, periode)?;
    }
    Ok(pasangan.len())
}

/// Id indikator aktif yang memakai variabel dari dataset ini, dengan pergeseran periode terkecil.
fn indikator_dataset(conn: &Connection, dataset_id: i64) -> Result<Vec<(i64, i64)>, String> {
    let mut st = conn
        .prepare(
            "SELECT iv.indicator_id, MIN(iv.period_offset)
             FROM indicator_variable iv
             JOIN variable v ON v.id = iv.variable_id
             JOIN indicator i ON i.id = iv.indicator_id
             WHERE v.dataset_id = ?1 AND i.archived_at IS NULL
             GROUP BY iv.indicator_id ORDER BY iv.indicator_id",
        )
        .map_err(err)?;
    let rows = st
        .query_map([dataset_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(err)
}

fn ada_data(conn: &Connection, dataset_id: i64, period: &str) -> Result<bool, String> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM observation WHERE dataset_id = ?1 AND period_value = ?2)",
        params![dataset_id, period],
        |r| r.get(0),
    )
    .map_err(err)
}

/// Hitung semua indikator yang dibangun dari dataset ini untuk `period`. Indikator yang membaca
/// tahun sebelumnya juga dihitung ulang untuk tahun sesudahnya bila tahun itu sudah punya data.
/// Mengembalikan banyaknya pasangan indikator-periode yang dihitung.
pub fn hitung_untuk_dataset(conn: &Connection, dataset_id: i64, period: &str) -> Result<usize, String> {
    let mut n = 0;
    for (id, offset_min) in indikator_dataset(conn, dataset_id)? {
        hitung(conn, id, period)?;
        n += 1;
        if offset_min < 0 {
            if let Ok(t) = period.parse::<i64>() {
                for k in 1..=(-offset_min) {
                    let p = (t + k).to_string();
                    if ada_data(conn, dataset_id, &p)? {
                        hitung(conn, id, &p)?;
                        n += 1;
                    }
                }
            }
        }
    }
    Ok(n)
}

/// Hitung satu indikator untuk setiap periode yang punya data di dataset pembangunnya, supaya
/// indikator baru langsung berisi tanpa menunggu impor berikutnya.
pub fn hitung_periode_tersedia(conn: &Connection, id: i64) -> Result<usize, String> {
    let periode = periode_tersedia(conn, id)?;
    for p in &periode {
        hitung(conn, id, p)?;
    }
    Ok(periode.len())
}

fn periode_tersedia(conn: &Connection, id: i64) -> Result<Vec<String>, String> {
    conn.prepare(
            "SELECT DISTINCT o.period_value FROM observation o
             WHERE o.dataset_id IN (SELECT v.dataset_id FROM indicator_variable iv
                                    JOIN variable v ON v.id = iv.variable_id WHERE iv.indicator_id = ?1)
             ORDER BY 1",
        )
        .map_err(err)?
        .query_map([id], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)
}

/// Hitung semua indikator aktif untuk setiap periode yang punya data di dataset pembangunnya.
pub fn hitung_semua(conn: &Connection) -> Result<usize, String> {
    let mut st = conn
        .prepare("SELECT DISTINCT dataset_id, period_value FROM observation ORDER BY 1, 2")
        .map_err(err)?;
    let pasangan: Vec<(i64, String)> = st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(err)?;
    let mut n = 0;
    for (ds, p) in &pasangan {
        for (id, _) in indikator_dataset(conn, *ds)? {
            hitung(conn, id, p)?;
            n += 1;
        }
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        crate::database::migrations::configure(&conn).unwrap();
        crate::database::migrations::run_migrations(&mut conn).unwrap();
        conn.execute_batch(
            "INSERT INTO dataset (id, name, period_type) VALUES (1, 'Data PKK', 'tahunan');
             INSERT INTO ref_unit (id, name, level, parent_id) VALUES
                 (1, 'Karangasem', 'kabupaten', NULL),
                 (2, 'Rendang',    'kecamatan', 1),
                 (3, 'Desa A',     'desa',      2),
                 (4, 'Desa B',     'desa',      2);
             INSERT INTO variable (id, dataset_id, name, code, data_type) VALUES
                 (1, 1, 'Jumlah kelompok', 'jumlah_kelompok', 'integer'),
                 (2, 1, 'Kelompok binaan', 'jumlah_binaan',   'integer'),
                 (3, 1, 'Jumlah kader',   'jumlah_kader',    'integer');"
        ).unwrap();
        conn
    }

    fn obs(conn: &Connection, var: i64, unit: i64, period: &str, v: f64) {
        conn.execute(
            "INSERT INTO observation
                 (dataset_id, variable_id, unit_id, period_value, value_num)
             VALUES (1, ?1, ?2, ?3, ?4)",
            params![var, unit, period, v],
        )
        .unwrap();
    }

    fn isi_penuh(conn: &Connection) {
        obs(conn, 1, 3, "2026", 10.0);
        obs(conn, 1, 4, "2026", 20.0);
        obs(conn, 2, 3, "2026",  5.0);
        obs(conn, 2, 4, "2026", 15.0);
    }

    fn pkk() -> IndicatorInput {
        IndicatorInput {
            code: "pkk_binaan_persen".into(),
            name: "Persentase kelompok PKK binaan".into(),
            definition: None,
            interpretation: None,
            unit: Some("persen".into()),
            formula: "ratio(binaan, kelompok) * 100".into(),
            aggregation_rule: None,
            unit_counts: vec![],
            variables: vec![
                IndicatorVariabel::jumlah(2, "binaan"),
                IndicatorVariabel::jumlah(1, "kelompok"),
            ],
        }
    }

    fn nilai(
        conn: &Connection,
        ind: i64,
        wilayah: &str,
    ) -> (Option<f64>, String) {
        let h = hasil(conn, ind, "2026").unwrap();
        let r = h.iter().find(|x| x.region_name == wilayah).unwrap();
        (r.value_num, r.value_status.clone())
    }

    #[test]
    fn cara_hitung_dan_pergeseran_divalidasi() {
        let conn = db();
        let mut ind = pkk();
        ind.variables[0].aggregate = "median".into();
        assert!(buat(&conn, &ind).unwrap_err().contains("tidak dikenal"));
        ind.variables[0].aggregate = "count_text".into();
        assert!(buat(&conn, &ind).unwrap_err().contains("isi teks"));
        ind.variables[0].filter_text = Some("Mandiri".into());
        ind.variables[0].period_offset = 1;
        assert!(buat(&conn, &ind).unwrap_err().contains("antara -10 dan 0"));
        ind.variables[0].period_offset = -1;
        let id = buat(&conn, &ind).unwrap();
        let v = ambil(&conn, id).unwrap().variables;
        let v = v.iter().find(|v| v.aggregate == "count_text").unwrap();
        assert_eq!((v.filter_text.as_deref(), v.period_offset), (Some("Mandiri"), -1));
        // Periode bukan tahun tidak bisa digeser.
        assert!(hitung(&conn, id, "2026-S1").unwrap_err().contains("bukan tahun"));
    }

    #[test]
    fn buat_dan_validasi() {
        let conn = db();
        let id = buat(&conn, &pkk()).unwrap();
        assert_eq!(ambil(&conn, id).unwrap().variables.len(), 2);
        assert!(buat(&conn, &pkk()).unwrap_err().contains("sudah dipakai"));

        let mut a = pkk();
        a.code = "x1".into();
        a.formula = "foo(binaan)".into();
        assert!(buat(&conn, &a).unwrap_err().contains("Fungsi tidak dikenal"));

        let mut b = pkk();
        b.code = "x2".into();
        b.formula = "binaan / tak_ada".into();
        assert!(buat(&conn, &b).unwrap_err().contains("belum dipetakan"));
    }

    #[test]
    fn hitung_dan_agregasi_naik_tingkat() {
        let conn = db();
        isi_penuh(&conn);
        let id = buat(&conn, &pkk()).unwrap();
        assert_eq!(hitung(&conn, id, "2026").unwrap(), 4);
        assert!((nilai(&conn, id, "Desa A").0.unwrap()    - 50.0).abs() < 1e-9);
        assert!((nilai(&conn, id, "Desa B").0.unwrap()    - 75.0).abs() < 1e-9);
        let kec = 20.0 / 30.0 * 100.0;
        assert!((nilai(&conn, id, "Rendang").0.unwrap()    - kec).abs() < 1e-9);
        assert!((nilai(&conn, id, "Karangasem").0.unwrap() - kec).abs() < 1e-9);
    }

    #[test]
    fn data_hilang_dan_bagi_nol() {
        let conn = db();
        // Desa A punya data, Desa B pembilang nol → tidak_berlaku
        obs(&conn, 1, 3, "2026", 10.0);
        obs(&conn, 2, 3, "2026",  5.0);
        obs(&conn, 1, 4, "2026",  0.0);
        obs(&conn, 2, 4, "2026",  0.0);
        let id = buat(&conn, &pkk()).unwrap();
        hitung(&conn, id, "2026").unwrap();
        assert_eq!(nilai(&conn, id, "Desa B").1, "tidak_berlaku");

        // Desa B tanpa data → kosong
        let conn2 = db();
        obs(&conn2, 1, 3, "2026", 10.0);
        obs(&conn2, 2, 3, "2026",  5.0);
        let id2 = buat(&conn2, &pkk()).unwrap();
        hitung(&conn2, id2, "2026").unwrap();
        assert_eq!(nilai(&conn2, id2, "Desa B").1, "kosong");
    }

    #[test]
    fn hasil_menjadi_usang_dan_dihitung_ulang() {
        let conn = db();
        isi_penuh(&conn);
        let id = buat(&conn, &pkk()).unwrap();
        hitung(&conn, id, "2026").unwrap();
        assert_eq!(jumlah_usang(&conn).unwrap(), 0);

        // variabel kader tidak dipakai indikator → tidak mempengaruhi
        obs(&conn, 3, 3, "2026", 99.0);
        assert_eq!(jumlah_usang(&conn).unwrap(), 0);

        // ubah observasi variabel yang dipakai → usang
        conn.execute(
            "UPDATE observation SET value_num = 8 WHERE variable_id = 2 AND unit_id = 3",
            [],
        )
        .unwrap();
        assert_eq!(jumlah_usang(&conn).unwrap(), 4);
        assert!(hasil(&conn, id, "2026")
            .unwrap()
            .iter()
            .all(|h| h.is_stale));

        assert_eq!(hitung_ulang_usang(&conn).unwrap(), 1);
        assert_eq!(jumlah_usang(&conn).unwrap(), 0);
        assert!((nilai(&conn, id, "Desa A").0.unwrap() - 80.0).abs() < 1e-9);
    }

    #[test]
    fn ubah_formula_menaikkan_versi_dan_menandai_usang() {
        let conn = db();
        isi_penuh(&conn);
        let id = buat(&conn, &pkk()).unwrap();
        hitung(&conn, id, "2026").unwrap();

        let mut baru = pkk();
        baru.formula = "ratio(binaan, kelompok)".into();
        ubah_tx(&conn, id, &baru).unwrap();
        assert_eq!(ambil(&conn, id).unwrap().method_version, 2);
        assert_eq!(jumlah_usang(&conn).unwrap(), 4);

        // ubah nama saja → versi tidak naik
        let mut nama = baru.clone();
        nama.name = "Rasio binaan".into();
        ubah_tx(&conn, id, &nama).unwrap();
        assert_eq!(ambil(&conn, id).unwrap().method_version, 2);
    }
}