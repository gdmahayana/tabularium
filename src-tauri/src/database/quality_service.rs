// SPDX-License-Identifier: AGPL-3.0-only
//! Validasi silang atas data tersimpan (PRD KF-07 sampai KF-10).
//! Spesifikasi: `docs/spec/validasi-silang.md`.
//!
//! * Aturan dibaca dari tabel `validation_rule`. Aturan standar dibuat otomatis dan sama untuk
//!   semua dataset; operator bisa menambah aturan silang sendiri.
//! * Temuan selalu dihitung dari data terkini, jadi tidak pernah kedaluwarsa. Hasilnya
//!   diarsipkan ke `validation_run` saat periode ditandai diperiksa ([gerbang]).
//!
//! AREA BERISIKO: menentukan boleh tidaknya data keluar dari status draf.
use crate::database::audit::{catat_audit, EntriAudit};
use crate::database::dataset_period_service::{self, DatasetPeriod};
use crate::database::{
    indeks_desa, indicator_service, metadata_service, record_column_service, record_quality, record_service, ref_list_service,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};

/// Batas bawaan perubahan antarperiode yang dianggap ekstrem.
const BATAS_PERUBAHAN_PERSEN: f64 = 50.0;
/// Pengaman pembulatan biner saat membandingkan dua desimal.
const EPS: f64 = 1e-6;

// ── Tipe ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct Aturan {
    pub id: i64,
    pub dataset_id: i64,
    pub kind: String,
    pub variable_id: Option<i64>,
    pub params: Value,
    pub severity: String,
    pub version: i64,
    pub active: bool,
    pub origin: String,
    /// Kalimat siap tampil, mis. "Nilai Indeks Desa antara 0 dan 100".
    pub judul: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AturanInput {
    pub id: Option<i64>,
    pub dataset_id: i64,
    pub kind: String,
    pub variable_id: Option<i64>,
    pub params: Value,
    pub severity: String,
    /// Wajib saat mengubah aturan yang sudah ada.
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Temuan {
    pub key: String,
    pub rule_id: i64,
    pub rule_version: i64,
    pub kind: String,
    pub judul_aturan: String,
    pub severity: String,
    pub unit_id: Option<i64>,
    pub unit_name: Option<String>,
    pub unit_level: Option<String>,
    /// Variabel yang terkait, untuk langsung menuju sel yang perlu diperbaiki.
    pub variable_ids: Vec<i64>,
    pub message: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HasilPeriksa {
    pub periode: DatasetPeriod,
    pub ada_data: bool,
    pub galat: usize,
    pub peringatan: usize,
    pub tanpa_catatan: usize,
    /// True bila syarat gerbang ke status diperiksa terpenuhi.
    pub siap: bool,
    /// Banyaknya bagian metadata wajib yang belum lengkap (KF-11).
    pub metadata_kurang: usize,
    pub temuan: Vec<Temuan>,
}

/// Sisi pembanding pada aturan `cross_check`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Operan {
    Variable { id: i64 },
    Indicator { id: i64 },
}

#[derive(Debug, Clone, Deserialize)]
struct ParamValidity {
    min: Option<f64>,
    max: Option<f64>,
}
#[derive(Debug, Clone, Deserialize)]
struct ParamCoverage {
    units: String,
}
#[derive(Debug, Clone, Deserialize)]
struct ParamSum {
    total: i64,
    parts: Vec<i64>,
    #[serde(default)]
    tolerance: f64,
}
#[derive(Debug, Clone, Deserialize)]
struct ParamRatio {
    num: i64,
    den: i64,
}
#[derive(Debug, Clone, Deserialize)]
struct ParamCross {
    left: Operan,
    right: Operan,
    level: String,
    #[serde(default)]
    tolerance: f64,
}
#[derive(Debug, Clone, Deserialize)]
struct ParamPerubahan {
    max_change_pct: f64,
}

struct Var {
    id: i64,
    name: String,
    data_type: String,
    unit: Option<String>,
    is_required: bool,
}

impl Var {
    fn numerik(&self) -> bool {
        matches!(self.data_type.as_str(), "integer" | "decimal")
    }
}

struct Unit {
    id: i64,
    name: String,
    level: String,
    parent_id: Option<i64>,
    village_type: Option<String>,
    aktif: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Nilai {
    Num(f64),
    Teks(String),
    /// kosong, tidak_berlaku, atau tidak_diketahui
    Tanpa(String),
}

impl Nilai {
    fn num(&self) -> Option<f64> {
        match self {
            Nilai::Num(n) => Some(*n),
            _ => None,
        }
    }
    fn tampil(&self) -> String {
        match self {
            Nilai::Num(n) => angka(*n),
            Nilai::Teks(t) => t.clone(),
            Nilai::Tanpa(s) => s.replace('_', " "),
        }
    }
}

type Data = HashMap<(i64, i64), Nilai>; // (variable_id, unit_id)

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

/// Angka gaya Indonesia, paling banyak dua desimal: 1234.5 → "1.234,5".
pub(crate) fn angka(n: f64) -> String {
    let teks = format!("{:.2}", n.abs());
    let (bulat, desimal) = teks.split_once('.').unwrap_or((&teks, ""));
    let mut ribuan = String::new();
    for (i, c) in bulat.chars().enumerate() {
        if i > 0 && (bulat.len() - i) % 3 == 0 {
            ribuan.push('.');
        }
        ribuan.push(c);
    }
    let desimal = desimal.trim_end_matches('0');
    let tanda = if n < 0.0 && (ribuan != "0" || !desimal.is_empty()) { "-" } else { "" };
    if desimal.is_empty() {
        format!("{tanda}{ribuan}")
    } else {
        format!("{tanda}{ribuan},{desimal}")
    }
}

/// Huruf pertama kapital, untuk awal kalimat.
fn kapital(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or(String::new(), |a| a.to_uppercase().chain(c).collect())
}

// ── Pembacaan ────────────────────────────────────────────────────────────────

fn baca_variabel(conn: &Connection, dataset_id: i64) -> Result<Vec<Var>, String> {
    let mut st = conn
        .prepare(
            "SELECT id, name, data_type, unit, is_required FROM variable
             WHERE dataset_id = ?1 AND archived_at IS NULL ORDER BY sort_order, id",
        )
        .map_err(err)?;
    let rows = st
        .query_map([dataset_id], |r| {
            Ok(Var {
                id: r.get(0)?,
                name: r.get(1)?,
                data_type: r.get(2)?,
                unit: r.get(3)?,
                is_required: r.get::<_, i64>(4)? != 0,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Baris daftar acuan yang dipakai dataset ini.
fn baca_unit(conn: &Connection, dataset_id: i64) -> Result<Vec<Unit>, String> {
    let mut st = conn
        .prepare(
            "SELECT id, name, level, parent_id, village_type, valid_to IS NULL
             FROM ref_unit WHERE list_id = (SELECT list_id FROM dataset WHERE id = ?1)
             ORDER BY COALESCE(code, ''), name, id",
        )
        .map_err(err)?;
    let rows = st
        .query_map([dataset_id], |r| {
            Ok(Unit {
                id: r.get(0)?,
                name: r.get(1)?,
                level: r.get(2)?,
                parent_id: r.get(3)?,
                village_type: r.get(4)?,
                aktif: r.get(5)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Observasi satu periode untuk variabel yang memenuhi `filter` (dataset atau variabel).
fn baca_data(conn: &Connection, filter: &str, id: i64, period: &str) -> Result<Data, String> {
    let mut st = conn
        .prepare(&format!(
            "SELECT variable_id, unit_id, value_status, value_num, COALESCE(value_text, value_date)
             FROM observation WHERE {filter} = ?1 AND period_value = ?2 AND dimension_value_id = 0"
        ))
        .map_err(err)?;
    let rows = st
        .query_map(params![id, period], |r| {
            let (status, num, teks): (String, Option<f64>, Option<String>) =
                (r.get(2)?, r.get(3)?, r.get(4)?);
            let nilai = match (status.as_str(), num, teks) {
                ("terisi", Some(n), _) => Nilai::Num(n),
                ("terisi", None, Some(t)) => Nilai::Teks(t),
                _ => Nilai::Tanpa(status),
            };
            Ok(((r.get(0)?, r.get(1)?), nilai))
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

fn kelurahan(u: &Unit) -> bool {
    u.village_type.as_deref() == Some("kelurahan")
}

/// Apakah wilayah termasuk cakupan aturan `coverage`.
fn dalam_cakupan(u: &Unit, cakupan: &str) -> bool {
    u.aktif
        && match cakupan {
            "desa_kelurahan" => u.level == "desa",
            "desa" => u.level == "desa" && !kelurahan(u),
            tingkat => u.level == tingkat,
        }
}

fn dataset_indeks_desa(conn: &Connection, dataset_id: i64) -> Result<bool, String> {
    let id: Option<String> = conn
        .query_row(
            "SELECT value FROM app_config WHERE key = ?1",
            [indeks_desa::KUNCI_DATASET],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    Ok(id.and_then(|v| v.parse::<i64>().ok()) == Some(dataset_id))
}

// ── Aturan ───────────────────────────────────────────────────────────────────

fn nama_variabel(conn: &Connection, id: i64) -> Result<Option<(String, i64)>, String> {
    conn.query_row(
        "SELECT name, dataset_id FROM variable WHERE id = ?1 AND archived_at IS NULL",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .map_err(err)
}

/// Nama sisi pembanding; `None` bila variabel atau indikatornya sudah diarsipkan.
fn nama_operan(conn: &Connection, o: &Operan, dataset_id: i64) -> Result<Option<String>, String> {
    match o {
        Operan::Variable { id } => {
            let Some((nama, ds)) = nama_variabel(conn, *id)? else { return Ok(None) };
            if ds == dataset_id {
                return Ok(Some(nama));
            }
            let dataset: String = conn
                .query_row("SELECT name FROM dataset WHERE id = ?1", [ds], |r| r.get(0))
                .map_err(err)?;
            Ok(Some(format!("{nama} ({dataset})")))
        }
        Operan::Indicator { id } => conn
            .query_row(
                "SELECT name FROM indicator WHERE id = ?1 AND archived_at IS NULL",
                [id],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map(|n| n.map(|n| format!("indikator {n}")))
            .map_err(err),
    }
}

fn uraikan<T: serde::de::DeserializeOwned>(params: &Value) -> Result<T, String> {
    serde_json::from_value(params.clone())
        .map_err(|e| format!("Isian aturan validasi tidak lengkap: {e}"))
}

fn nama_tingkat(t: &str) -> &str {
    match t {
        "desa_kelurahan" => "desa dan kelurahan",
        "item" => "baris",
        "total" => "keseluruhan",
        t => t,
    }
}

/// Pemeriksaan isi baris bebas ditandai `{"baris": "<nama>"}` di isian aturannya.
fn periksa_baris(p: &Value) -> Option<&str> {
    p["baris"].as_str()
}

/// Judul aturan. `None` bila variabel yang dipakai sudah diarsipkan (aturan dilewati).
fn judul(conn: &Connection, dataset_id: i64, kind: &str, variable_id: Option<i64>, p: &Value) -> Result<Option<String>, String> {
    if let Some(nama) = periksa_baris(p) {
        return Ok(record_quality::PEMERIKSAAN.iter().find(|x| x.0 == nama).map(|x| x.3.to_string()));
    }
    let var = |id: i64| -> Result<Option<String>, String> { Ok(nama_variabel(conn, id)?.map(|v| v.0)) };
    let utama = match variable_id {
        Some(id) => match var(id)? {
            Some(n) => n,
            None => return Ok(None),
        },
        None => String::new(),
    };
    Ok(Some(match kind {
        "completeness" => match ref_list_service::jenis(conn, ref_list_service::acuan(conn, dataset_id)?.0)?.as_str() {
            "wilayah" => format!("{utama} terisi di semua wilayah"),
            "tunggal" => format!("{utama} terisi"),
            _ => format!("{utama} terisi di semua baris"),
        },
        "validity" => {
            let b: ParamValidity = uraikan(p)?;
            match (b.min, b.max) {
                (Some(a), Some(z)) => format!("{utama} antara {} dan {}", angka(a), angka(z)),
                (Some(a), None) => format!("{utama} paling kecil {}", angka(a)),
                (None, Some(z)) => format!("{utama} paling besar {}", angka(z)),
                (None, None) => format!("{utama} berupa angka"),
            }
        }
        "coverage" => {
            let c: ParamCoverage = uraikan(p)?;
            format!("Semua {} punya data", nama_tingkat(&c.units))
        }
        "sum_equals" => {
            let s: ParamSum = uraikan(p)?;
            let Some(total) = var(s.total)? else { return Ok(None) };
            let mut bagian = Vec::new();
            for id in s.parts {
                let Some(n) = var(id)? else { return Ok(None) };
                bagian.push(n);
            }
            format!("{total} = {}", bagian.join(" + "))
        }
        "ratio_bound" => {
            let r: ParamRatio = uraikan(p)?;
            match (var(r.num)?, var(r.den)?) {
                (Some(a), Some(b)) => format!("{a} tidak melebihi {b}"),
                _ => return Ok(None),
            }
        }
        "cross_check" => {
            let c: ParamCross = uraikan(p)?;
            match (nama_operan(conn, &c.left, dataset_id)?, nama_operan(conn, &c.right, dataset_id)?) {
                (Some(a), Some(b)) => kapital(&format!("{a} sama dengan {b}, per {}", nama_tingkat(&c.level))),
                _ => return Ok(None),
            }
        }
        "period_change" => {
            let c: ParamPerubahan = uraikan(p)?;
            format!("Perubahan {utama} paling besar {}% dari periode lalu", angka(c.max_change_pct))
        }
        "village_status" => "Status desa sesuai Nilai Indeks Desa".into(),
        lain => return Err(format!("Jenis aturan '{lain}' tidak dikenal.")),
    }))
}

/// Aturan satu dataset yang masih berlaku (variabelnya belum diarsipkan).
pub fn daftar_aturan(conn: &Connection, dataset_id: i64) -> Result<Vec<Aturan>, String> {
    let mut st = conn
        .prepare(
            "SELECT id, kind, variable_id, params_json, severity, version, active, origin
             FROM validation_rule WHERE dataset_id = ?1 AND archived_at IS NULL
               AND kind NOT IN ('uniqueness','referential')
             ORDER BY CASE kind WHEN 'coverage' THEN 0 WHEN 'cross_check' THEN 1
                                WHEN 'sum_equals' THEN 2 WHEN 'ratio_bound' THEN 3
                                WHEN 'village_status' THEN 4 WHEN 'completeness' THEN 5
                                WHEN 'validity' THEN 6 ELSE 7 END, id",
        )
        .map_err(err)?;
    let mentah: Vec<Aturan> = st
        .query_map([dataset_id], |r| {
            Ok(Aturan {
                id: r.get(0)?,
                dataset_id,
                kind: r.get(1)?,
                variable_id: r.get(2)?,
                params: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or(Value::Null),
                severity: r.get(4)?,
                version: r.get(5)?,
                active: r.get::<_, i64>(6)? != 0,
                origin: r.get(7)?,
                judul: String::new(),
            })
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let mut hasil = Vec::new();
    for mut a in mentah {
        if let Some(j) = judul(conn, dataset_id, &a.kind, a.variable_id, &a.params)? {
            a.judul = j;
            hasil.push(a);
        }
    }
    Ok(hasil)
}

fn audit_aturan(
    tx: &Transaction,
    a: (i64, i64),
    action: &str,
    lama: Option<&str>,
    baru: Option<&str>,
    alasan: Option<&str>,
    batch: Option<i64>,
    oleh: &str,
) -> Result<(), String> {
    catat_audit(
        tx,
        &EntriAudit {
            entity_type: "validation_rule",
            entity_id: a.0,
            dataset_id: Some(a.1),
            action,
            field: None,
            old_value: lama,
            new_value: baru,
            reason: alasan,
            batch_id: batch,
            changed_by: oleh,
        },
    )
}

/// Buat aturan standar yang belum ada: cakupan wilayah, kelengkapan, rentang nilai, dan
/// perubahan antarperiode. Sama untuk semua dataset. Aman dijalankan berulang; aturan yang
/// sudah diubah atau dimatikan operator tidak disentuh.
pub fn pastikan_aturan_standar(tx: &Transaction, dataset_id: i64, oleh: &str) -> Result<(), String> {
    let indeks = dataset_indeks_desa(tx, dataset_id)?;
    let mut perlu: Vec<(&str, Option<i64>, Value, &str)> = Vec::new();

    // Tingkat wilayah terendah yang dipakai dataset ini menentukan cakupannya. Kelurahan ikut
    // dihitung secara bawaan; Indeks Desa hanya mengukur desa.
    let terendah: Option<String> = tx
        .query_row(
            "SELECT u.level FROM observation o JOIN ref_unit u ON u.id = o.unit_id
             WHERE o.dataset_id = ?1
             ORDER BY CASE u.level WHEN 'desa' THEN 0 WHEN 'item' THEN 0 WHEN 'kecamatan' THEN 1
                                   WHEN 'kabupaten' THEN 2 ELSE 3 END LIMIT 1",
            [dataset_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    // Baris bebas tidak punya cakupan: kelompok tanpa baris belum tentu terlewat.
    let bebas = record_column_service::bebas(tx, dataset_id)?;
    if bebas {
        for (nama, kind, severity, _) in record_quality::PEMERIKSAAN {
            perlu.push((kind, None, json!({ "baris": nama }), severity));
        }
    }
    if let Some(t) = terendah.filter(|_| !bebas) {
        let cakupan = match t.as_str() {
            "desa" if !indeks => "desa_kelurahan".to_string(),
            _ => t,
        };
        perlu.push(("coverage", None, json!({ "units": cakupan }), "fail"));
    }
    if indeks {
        perlu.push(("village_status", None, json!({}), "fail"));
    }
    for v in baca_variabel(tx, dataset_id)? {
        if !bebas {
            perlu.push((
                "completeness",
                Some(v.id),
                json!({}),
                if v.is_required { "fail" } else { "warning" },
            ));
        }
        if v.numerik() {
            let satuan = v.unit.as_deref().unwrap_or("").trim().to_lowercase();
            if matches!(satuan.as_str(), "persen" | "%" | "persentase") {
                perlu.push(("validity", Some(v.id), json!({ "min": 0, "max": 100 }), "fail"));
            } else {
                perlu.push(("validity", Some(v.id), json!({ "min": 0 }), "warning"));
            }
            perlu.push((
                "period_change",
                Some(v.id),
                json!({ "max_change_pct": BATAS_PERUBAHAN_PERSEN }),
                "warning",
            ));
        }
    }
    for (kind, var, p, severity) in perlu {
        let n = tx
            .execute(
                "INSERT INTO validation_rule (dataset_id, kind, variable_id, params_json, severity, origin)
                 SELECT ?1, ?2, ?3, ?4, ?5, 'standar'
                 WHERE NOT EXISTS (SELECT 1 FROM validation_rule
                                   WHERE dataset_id = ?1 AND kind = ?2 AND variable_id IS ?3
                                     AND origin = 'standar'
                                     AND (?6 IS NULL OR json_extract(params_json, '$.baris') = ?6))",
                params![dataset_id, kind, var, p.to_string(), severity, periksa_baris(&p)],
            )
            .map_err(err)?;
        if n > 0 {
            let id = tx.last_insert_rowid();
            audit_aturan(tx, (id, dataset_id), "create", None, Some(kind), Some("Aturan standar"), None, oleh)?;
        }
    }
    Ok(())
}

fn periksa_isian_aturan(conn: &Connection, i: &AturanInput) -> Result<(), String> {
    if !matches!(i.severity.as_str(), "warning" | "fail") {
        return Err("Tingkat aturan harus peringatan atau galat.".into());
    }
    if periksa_baris(&i.params).is_some() {
        return Err("Aturan ini hanya bisa dinyalakan atau dimatikan.".into());
    }
    let milik = |id: i64| -> Result<(), String> {
        match nama_variabel(conn, id)? {
            Some((_, ds)) if ds == i.dataset_id => Ok(()),
            _ => Err("Variabel yang dipilih bukan bagian dari dataset ini.".into()),
        }
    };
    let toleransi = |t: f64| {
        if t.is_finite() && t >= 0.0 { Ok(()) } else { Err("Toleransi tidak boleh negatif.".to_string()) }
    };
    if matches!(i.kind.as_str(), "completeness" | "validity" | "period_change") {
        milik(i.variable_id.ok_or("Pilih variabelnya dulu.")?)?;
    }
    match i.kind.as_str() {
        "completeness" | "village_status" => {}
        "validity" => {
            let p: ParamValidity = uraikan(&i.params)?;
            if let (Some(a), Some(b)) = (p.min, p.max) {
                if a > b {
                    return Err("Batas bawah tidak boleh lebih besar dari batas atas.".into());
                }
            }
        }
        "coverage" => {
            let p: ParamCoverage = uraikan(&i.params)?;
            if !matches!(p.units.as_str(), "desa_kelurahan" | "desa" | "kecamatan" | "kabupaten" | "provinsi" | "item" | "total") {
                return Err("Cakupan data tidak dikenal.".into());
            }
        }
        "sum_equals" => {
            let p: ParamSum = uraikan(&i.params)?;
            milik(p.total)?;
            if p.parts.is_empty() || p.parts.contains(&p.total) {
                return Err("Pilih minimal satu rincian yang berbeda dari totalnya.".into());
            }
            for id in &p.parts {
                milik(*id)?;
            }
            toleransi(p.tolerance)?;
        }
        "ratio_bound" => {
            let p: ParamRatio = uraikan(&i.params)?;
            milik(p.num)?;
            milik(p.den)?;
            if p.num == p.den {
                return Err("Pilih dua variabel yang berbeda.".into());
            }
        }
        "cross_check" => {
            let p: ParamCross = uraikan(&i.params)?;
            if p.left == p.right {
                return Err("Pilih dua data yang berbeda untuk dibandingkan.".into());
            }
            if !matches!(p.level.as_str(), "desa" | "kecamatan" | "kabupaten" | "item" | "total") {
                return Err("Pilih tingkat perbandingannya.".into());
            }
            for o in [&p.left, &p.right] {
                nama_operan(conn, o, i.dataset_id)?
                    .ok_or("Data pembanding tidak ditemukan atau sudah diarsipkan.")?;
                if let Operan::Variable { id } = o {
                    let ds = nama_variabel(conn, *id)?.map_or(i.dataset_id, |v| v.1);
                    if ref_list_service::acuan(conn, ds)?.0 != ref_list_service::acuan(conn, i.dataset_id)?.0 {
                        return Err("Kedua data harus memakai daftar acuan yang sama supaya barisnya bisa dibandingkan.".into());
                    }
                }
            }
            toleransi(p.tolerance)?;
        }
        "period_change" => {
            let p: ParamPerubahan = uraikan(&i.params)?;
            if !(p.max_change_pct.is_finite() && p.max_change_pct > 0.0) {
                return Err("Batas perubahan harus lebih dari 0 persen.".into());
            }
        }
        lain => return Err(format!("Jenis aturan '{lain}' tidak dikenal.")),
    }
    Ok(())
}

fn alasan_wajib(alasan: Option<&str>) -> Result<&str, String> {
    alasan
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| "Alasan mengubah aturan wajib diisi.".to_string())
}

fn ambil_aturan(tx: &Transaction, id: i64) -> Result<(i64, String, String, bool), String> {
    tx.query_row(
        "SELECT dataset_id, params_json, severity, active FROM validation_rule
         WHERE id = ?1 AND archived_at IS NULL",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, i64>(3)? != 0)),
    )
    .optional()
    .map_err(err)?
    .ok_or_else(|| "Aturan tidak ditemukan.".to_string())
}

/// Tambah aturan baru, atau ubah isian dan tingkat aturan yang ada (versi naik satu).
pub fn simpan_aturan(conn: &mut Connection, i: &AturanInput, oleh: &str) -> Result<i64, String> {
    let tx = conn.transaction().map_err(err)?;
    let id = simpan_aturan_tx(&tx, i, "pengguna", None, oleh)?;
    tx.commit().map_err(err)?;
    Ok(id)
}

fn simpan_aturan_tx(tx: &Transaction, i: &AturanInput, asal: &str, batch: Option<i64>, oleh: &str) -> Result<i64, String> {
    periksa_isian_aturan(tx, i)?;
    let isian = i.params.to_string();
    let id = match i.id {
        None => {
            tx.execute(
                "INSERT INTO validation_rule (dataset_id, kind, variable_id, params_json, severity, origin)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![i.dataset_id, i.kind, i.variable_id, isian, i.severity, asal],
            )
            .map_err(err)?;
            let id = tx.last_insert_rowid();
            audit_aturan(tx, (id, i.dataset_id), "create", None, Some(&format!("{} {isian} {}", i.kind, i.severity)), i.reason.as_deref(), batch, oleh)?;
            id
        }
        Some(id) => {
            let alasan = alasan_wajib(i.reason.as_deref())?;
            let (ds, lama, tingkat, _) = ambil_aturan(tx, id)?;
            let n = tx
                .execute(
                    "UPDATE validation_rule SET params_json = ?1, severity = ?2, version = version + 1
                     WHERE id = ?3 AND dataset_id = ?4 AND kind = ?5",
                    params![isian, i.severity, id, i.dataset_id, i.kind],
                )
                .map_err(err)?;
            if n == 0 {
                return Err("Jenis aturan tidak bisa diganti. Buat aturan baru.".into());
            }
            audit_aturan(tx, (id, ds), "update", Some(&format!("{lama} {tingkat}")), Some(&format!("{isian} {}", i.severity)), Some(alasan), batch, oleh)?;
            id
        }
    };
    Ok(id)
}

/// Nasib satu aturan saat diimpor dari berkas.
#[derive(Debug, PartialEq)]
pub(crate) enum AturanImpor {
    Baru,
    /// Aturan standar yang belum pernah disentuh operator menerima isian dari berkas.
    Disesuaikan,
    Sama,
    /// Operator sudah mengubahnya, jadi isiannya dipertahankan.
    Berbeda,
}

fn isian_sama(a: &Value, b: &Value) -> bool {
    let (Some(x), Some(y)) = (a.as_object(), b.as_object()) else { return a == b };
    let sama = |k: &String| match (a[k].as_f64(), b[k].as_f64()) {
        (Some(p), Some(q)) => p == q,
        _ => a[k] == b[k],
    };
    x.keys().chain(y.keys()).all(sama)
}

/// Pasang aturan dari berkas. Cakupan, kelengkapan, rentang, dan perubahan hanya satu per variabel
/// dan dibuat otomatis; bila belum ada, dibuat sebagai aturan standar supaya tidak menjadi ganda
/// saat pemeriksaan pertama.
pub(crate) fn impor_aturan_tx(tx: &Transaction, i: &AturanInput, batch: i64, oleh: &str) -> Result<AturanImpor, String> {
    let standar = matches!(i.kind.as_str(), "coverage" | "completeness" | "validity" | "period_change");
    let ada: Vec<(i64, String, String, i64, String)> = tx
        .prepare(
            "SELECT id, params_json, severity, version, origin FROM validation_rule
             WHERE dataset_id = ?1 AND kind = ?2 AND variable_id IS ?3 AND archived_at IS NULL ORDER BY id",
        )
        .map_err(err)?
        .query_map(params![i.dataset_id, i.kind, i.variable_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let isian = |t: &str| serde_json::from_str::<Value>(t).unwrap_or_default();
    if ada.iter().any(|a| isian_sama(&isian(&a.1), &i.params) && a.2 == i.severity) {
        return Ok(AturanImpor::Sama);
    }
    if !standar {
        simpan_aturan_tx(tx, i, "pengguna", Some(batch), oleh)?;
        return Ok(AturanImpor::Baru);
    }
    match ada.first() {
        None => {
            simpan_aturan_tx(tx, i, "standar", Some(batch), oleh)?;
            Ok(AturanImpor::Baru)
        }
        Some(a) if a.3 == 1 && a.4 == "standar" => {
            simpan_aturan_tx(tx, &AturanInput { id: Some(a.0), ..i.clone() }, "standar", Some(batch), oleh)?;
            Ok(AturanImpor::Disesuaikan)
        }
        Some(_) => {
            periksa_isian_aturan(tx, i)?;
            Ok(AturanImpor::Berbeda)
        }
    }
}

/// Nyalakan atau matikan aturan. Mematikan melonggarkan pemeriksaan, jadi alasannya dicatat.
pub fn atur_aktif(conn: &mut Connection, id: i64, aktif: bool, alasan: &str, oleh: &str) -> Result<(), String> {
    let alasan = alasan_wajib(Some(alasan))?;
    let tx = conn.transaction().map_err(err)?;
    let (ds, _, _, lama) = ambil_aturan(&tx, id)?;
    if lama != aktif {
        tx.execute(
            "UPDATE validation_rule SET active = ?1, version = version + 1 WHERE id = ?2",
            params![aktif as i64, id],
        )
        .map_err(err)?;
        let teks = |a: bool| if a { "aktif" } else { "dimatikan" };
        audit_aturan(&tx, (id, ds), "update", Some(teks(lama)), Some(teks(aktif)), Some(alasan), None, oleh)?;
    }
    tx.commit().map_err(err)
}

/// Hapus aturan buatan operator (diarsipkan, karena hasil lama bisa merujuknya).
pub fn hapus_aturan(conn: &mut Connection, id: i64, alasan: &str, oleh: &str) -> Result<(), String> {
    let alasan = alasan_wajib(Some(alasan))?;
    let tx = conn.transaction().map_err(err)?;
    let (ds, ..) = ambil_aturan(&tx, id)?;
    let n = tx
        .execute(
            "UPDATE validation_rule SET archived_at = strftime('%Y-%m-%dT%H:%M:%fZ','now'), active = 0
             WHERE id = ?1 AND origin = 'pengguna'",
            [id],
        )
        .map_err(err)?;
    if n == 0 {
        return Err("Aturan standar tidak bisa dihapus, hanya bisa dimatikan.".into());
    }
    audit_aturan(&tx, (id, ds), "archive", None, None, Some(alasan), None, oleh)?;
    tx.commit().map_err(err)
}

// ── Mesin validasi ───────────────────────────────────────────────────────────

struct Konteks<'a> {
    conn: &'a Connection,
    dataset_id: i64,
    period: &'a str,
    vars: Vec<Var>,
    units: Vec<Unit>,
    data: Data,
    temuan: Vec<Temuan>,
}

impl Konteks<'_> {
    fn unit(&self, id: i64) -> Option<&Unit> {
        self.units.iter().find(|u| u.id == id)
    }

    /// "Desa, Kec. Induk" agar desa bernama sama di dua kecamatan bisa dibedakan.
    fn nama_unit(&self, id: i64) -> String {
        let Some(u) = self.unit(id) else { return format!("Wilayah {id}") };
        match u.parent_id.and_then(|p| self.unit(p)) {
            Some(k) if u.level == "desa" => format!("{}, Kec. {}", u.name, k.name),
            _ if u.level == "kecamatan" => format!("Kec. {}", u.name),
            _ => u.name.clone(),
        }
    }

    fn var(&self, id: i64) -> Option<&Var> {
        self.vars.iter().find(|v| v.id == id)
    }

    fn nilai(&self, var: i64, unit: i64) -> Option<&Nilai> {
        self.data.get(&(var, unit))
    }

    fn catat(&mut self, a: &Aturan, severity: &str, unit: Option<i64>, vars: &[i64], message: String) {
        let key = format!("{}|{}|{message}", a.id, unit.map_or("-".into(), |u| u.to_string()));
        self.temuan.push(Temuan {
            key,
            rule_id: a.id,
            rule_version: a.version,
            kind: a.kind.clone(),
            judul_aturan: a.judul.clone(),
            severity: severity.into(),
            unit_id: unit,
            unit_name: unit.map(|u| self.nama_unit(u)),
            unit_level: unit.and_then(|u| self.unit(u)).map(|u| u.level.clone()),
            variable_ids: vars.to_vec(),
            message,
            note: None,
        });
    }

    /// Wilayah yang punya baris data di periode ini, urut kode.
    fn unit_berdata(&self) -> Vec<i64> {
        let ada: BTreeSet<i64> = self.data.keys().map(|k| k.1).collect();
        self.units.iter().map(|u| u.id).filter(|id| ada.contains(id)).collect()
    }
}

fn jalankan(k: &mut Konteks, a: &Aturan, cakupan: Option<&str>) -> Result<(), String> {
    if let Some(nama) = periksa_baris(&a.params) {
        for pesan in record_quality::periksa(k.conn, k.dataset_id, k.period, nama)? {
            k.catat(a, &a.severity, None, &[], pesan);
        }
        return Ok(());
    }
    let berdata = k.unit_berdata();
    match a.kind.as_str() {
        "coverage" => {
            let c: ParamCoverage = uraikan(&a.params)?;
            let tingkat = if c.units == "desa_kelurahan" { "desa" } else { c.units.as_str() };
            let harus: Vec<(i64, Option<i64>)> = k
                .units
                .iter()
                .filter(|u| dalam_cakupan(u, &c.units))
                .map(|u| (u.id, u.parent_id))
                .collect();
            for (id, induk) in &harus {
                if berdata.contains(id) {
                    continue;
                }
                let sesama: Vec<i64> = harus.iter().filter(|h| h.1 == *induk).map(|h| h.0).collect();
                let terisi = sesama.iter().filter(|s| berdata.contains(s)).count();
                let mut pesan = "Belum ada data.".to_string();
                if let (Some(p), "desa") = (induk, tingkat) {
                    pesan += &format!(" {} baru terisi {terisi} dari {}.", k.nama_unit(*p), sesama.len());
                }
                k.catat(a, &a.severity, Some(*id), &[], pesan);
            }
            // Wilayah setingkat di luar cakupan (kelurahan, atau wilayah yang sudah tidak berlaku)
            // membuat jumlah kabupaten ikut membengkak.
            for id in &berdata {
                let luar = k.unit(*id).is_some_and(|u| u.level == tingkat && !dalam_cakupan(u, &c.units));
                if luar {
                    k.catat(a, "warning", Some(*id), &[], "Punya data, padahal di luar cakupan dataset ini.".into());
                }
            }
        }
        "completeness" => {
            let Some(v) = a.variable_id.and_then(|id| k.var(id)) else { return Ok(()) };
            let (vid, nama) = (v.id, v.name.clone());
            // Wilayah tanpa data sama sekali sudah dilaporkan aturan cakupan.
            let peringkat = |l: &str| match l { "desa" | "item" => 0, "kecamatan" => 1, "kabupaten" => 2, _ => 3 };
            let terendah = berdata.iter().filter_map(|id| k.unit(*id)).map(|u| peringkat(&u.level)).min();
            let diperiksa: Vec<i64> = berdata
                .iter()
                .copied()
                .filter(|id| {
                    k.unit(*id).is_some_and(|u| match cakupan {
                        Some(c) => dalam_cakupan(u, c),
                        None => Some(peringkat(&u.level)) == terendah,
                    })
                })
                .collect();
            for id in diperiksa {
                let kosong = match k.nilai(vid, id) {
                    None => true,
                    Some(Nilai::Tanpa(s)) => s == "kosong",
                    _ => false,
                };
                if kosong {
                    k.catat(a, &a.severity, Some(id), &[vid], format!("{nama} belum terisi."));
                }
            }
        }
        "validity" => {
            let b: ParamValidity = uraikan(&a.params)?;
            let Some(v) = a.variable_id.and_then(|id| k.var(id)) else { return Ok(()) };
            let (vid, nama, bulat) = (v.id, v.name.clone(), v.data_type == "integer");
            for id in berdata {
                let pesan = match k.nilai(vid, id) {
                    Some(Nilai::Teks(t)) => format!("{nama} berisi “{t}”, bukan angka."),
                    Some(Nilai::Num(n)) => {
                        let n = *n;
                        if b.min.is_some_and(|m| n < m - EPS) || b.max.is_some_and(|m| n > m + EPS) {
                            format!("{nama} bernilai {}, di luar batas.", angka(n))
                        } else if bulat && (n - n.round()).abs() > EPS {
                            format!("{nama} bernilai {}, seharusnya bilangan bulat.", angka(n))
                        } else {
                            continue;
                        }
                    }
                    _ => continue,
                };
                k.catat(a, &a.severity, Some(id), &[vid], pesan);
            }
        }
        "sum_equals" => {
            let s: ParamSum = uraikan(&a.params)?;
            let mut semua = vec![s.total];
            semua.extend(&s.parts);
            for id in berdata {
                let total = k.nilai(s.total, id).and_then(Nilai::num);
                let bagian: Vec<Option<f64>> =
                    s.parts.iter().map(|p| k.nilai(*p, id).and_then(Nilai::num)).collect();
                // Rincian yang belum terisi dilaporkan aturan kelengkapan, bukan dianggap nol.
                let (Some(t), Some(b)) = (total, bagian.into_iter().collect::<Option<Vec<_>>>()) else {
                    continue;
                };
                let jumlah: f64 = b.iter().sum();
                if (t - jumlah).abs() > s.tolerance + EPS {
                    k.catat(a, &a.severity, Some(id), &semua, format!(
                        "Total tertulis {}, sedangkan jumlah rinciannya {} (selisih {}).",
                        angka(t), angka(jumlah), angka((t - jumlah).abs())
                    ));
                }
            }
        }
        "ratio_bound" => {
            let r: ParamRatio = uraikan(&a.params)?;
            for id in berdata {
                if let (Some(n), Some(d)) =
                    (k.nilai(r.num, id).and_then(Nilai::num), k.nilai(r.den, id).and_then(Nilai::num))
                {
                    if n > d + EPS {
                        let nama = |v| k.var(v).map_or("", |x| x.name.as_str()).to_string();
                        let pesan = format!("{} {} melebihi {} {}.", nama(r.num), angka(n), nama(r.den), angka(d));
                        k.catat(a, &a.severity, Some(id), &[r.num, r.den], pesan);
                    }
                }
            }
        }
        "period_change" => {
            let c: ParamPerubahan = uraikan(&a.params)?;
            let Some(v) = a.variable_id.and_then(|id| k.var(id)) else { return Ok(()) };
            let (vid, nama) = (v.id, v.name.clone());
            let lalu: Option<String> = k
                .conn
                .query_row(
                    "SELECT MAX(period_value) FROM observation WHERE variable_id = ?1 AND period_value < ?2",
                    params![vid, k.period],
                    |r| r.get(0),
                )
                .map_err(err)?;
            let Some(lalu) = lalu else { return Ok(()) };
            let sebelum = baca_data(k.conn, "variable_id", vid, &lalu)?;
            for id in berdata {
                let (Some(kini), Some(dulu)) = (
                    k.nilai(vid, id).and_then(Nilai::num),
                    sebelum.get(&(vid, id)).and_then(Nilai::num),
                ) else {
                    continue;
                };
                // Dari nol, persentase perubahan tidak terdefinisi.
                if dulu.abs() < EPS {
                    continue;
                }
                let persen = (kini - dulu) / dulu.abs() * 100.0;
                if persen.abs() > c.max_change_pct + EPS {
                    let arah = if persen > 0.0 { "naik" } else { "turun" };
                    k.catat(a, &a.severity, Some(id), &[vid], format!(
                        "{nama} {arah} {}%: {} di {lalu}, {} di {}.",
                        angka(persen.abs().round()), angka(dulu), angka(kini), k.period
                    ));
                }
            }
        }
        "village_status" => {
            let akar: Vec<i64> = k.units.iter().filter(|u| u.parent_id.is_none()).map(|u| u.id).collect();
            let kode = |c: &str| -> Result<Option<i64>, String> {
                k.conn
                    .query_row(
                        "SELECT id FROM variable WHERE dataset_id = ?1 AND code = ?2",
                        params![k.dataset_id, c],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(err)
            };
            let vars: Vec<i64> = [kode(indeks_desa::KODE_SKOR)?, kode(indeks_desa::KODE_STATUS)?]
                .into_iter()
                .flatten()
                .collect();
            for r in akar {
                for t in indeks_desa::periksa_status(k.conn, k.dataset_id, k.period, r)? {
                    // Skor atau status yang kosong dilaporkan aturan kelengkapan; skor di luar 0-100
                    // dilaporkan aturan rentang nilai.
                    let (Some(status), Some(_)) = (&t.status_tercatat, &t.status_menurut_skor) else { continue };
                    if t.skor.is_none() {
                        continue;
                    }
                    let pesan = format!("Tercatat {status}. {}", t.keterangan);
                    k.catat(a, &a.severity, Some(t.unit_id), &vars, pesan);
                }
            }
        }
        "cross_check" => silang(k, a)?,
        _ => {}
    }
    Ok(())
}

/// Nilai variabel di satu wilayah: nilai yang tercatat langsung di wilayah itu, atau jumlah
/// nilai wilayah di bawahnya. Kosong tetap kosong, tidak dianggap nol.
fn nilai_wilayah(units: &[Unit], data: &Data, var: i64, region: i64) -> Option<Nilai> {
    match data.get(&(var, region)) {
        Some(Nilai::Tanpa(_)) => return None,
        Some(n) => return Some(n.clone()),
        None => {}
    }
    let mut jumlah = None;
    for u in units.iter().filter(|u| u.parent_id == Some(region)) {
        if let Some(Nilai::Num(n)) = nilai_wilayah(units, data, var, u.id) {
            jumlah = Some(jumlah.unwrap_or(0.0) + n);
        }
    }
    jumlah.map(Nilai::Num)
}

fn silang(k: &mut Konteks, a: &Aturan) -> Result<(), String> {
    let c: ParamCross = uraikan(&a.params)?;
    let wilayah: Vec<i64> =
        k.units.iter().filter(|u| u.aktif && u.level == c.level).map(|u| u.id).collect();
    let mut sisi: Vec<(String, Vec<Option<Nilai>>)> = Vec::new();
    for o in [&c.left, &c.right] {
        let Some(nama) = nama_operan(k.conn, o, k.dataset_id)? else { return Ok(()) };
        let nilai = match o {
            Operan::Variable { id } => {
                let data = baca_data(k.conn, "variable_id", *id, k.period)?;
                wilayah.iter().map(|r| nilai_wilayah(&k.units, &data, *id, *r)).collect()
            }
            Operan::Indicator { id } => {
                let ind = indicator_service::ambil(k.conn, *id)?;
                wilayah
                    .iter()
                    .map(|r| Ok(indicator_service::hitung_wilayah(k.conn, &ind, *r, k.period)?.0.map(Nilai::Num)))
                    .collect::<Result<Vec<_>, String>>()?
            }
        };
        sisi.push((nama, nilai));
    }
    let vars: Vec<i64> = [&c.left, &c.right]
        .into_iter()
        .filter_map(|o| match o {
            Operan::Variable { id } if k.var(*id).is_some() => Some(*id),
            _ => None,
        })
        .collect();
    // Satu sisi belum punya data sama sekali: satu peringatan, bukan satu per wilayah.
    for (nama, nilai) in &sisi {
        if nilai.iter().all(Option::is_none) {
            let pesan = format!("Belum bisa dibandingkan: {nama} belum punya data untuk {}.", k.period);
            k.catat(a, "warning", None, &[], pesan);
            return Ok(());
        }
    }
    let (kanan, kiri) = (sisi.pop().unwrap(), sisi.pop().unwrap());
    for ((r, x), y) in wilayah.iter().zip(&kiri.1).zip(&kanan.1) {
        let pesan = match (x, y) {
            (None, None) => continue,
            (Some(n), None) => format!("{} = {}, sedangkan {} kosong.", kiri.0, n.tampil(), kanan.0),
            (None, Some(n)) => format!("{} = {}, sedangkan {} kosong.", kanan.0, n.tampil(), kiri.0),
            (Some(Nilai::Num(p)), Some(Nilai::Num(q))) => {
                if (p - q).abs() <= c.tolerance + EPS {
                    continue;
                }
                format!(
                    "{} = {}, sedangkan {} = {} (selisih {}).",
                    kiri.0, angka(*p), kanan.0, angka(*q), angka((p - q).abs())
                )
            }
            (Some(p), Some(q)) => {
                if p.tampil().trim().eq_ignore_ascii_case(q.tampil().trim()) {
                    continue;
                }
                format!("{} = {}, sedangkan {} = {}.", kiri.0, p.tampil(), kanan.0, q.tampil())
            }
        };
        k.catat(a, &a.severity, Some(*r), &vars, kapital(&pesan));
    }
    Ok(())
}

/// Jalankan semua aturan aktif atas data tersimpan satu dataset-periode.
pub fn periksa_tx(tx: &Transaction, dp: &DatasetPeriod, oleh: &str) -> Result<HasilPeriksa, String> {
    pastikan_aturan_standar(tx, dp.dataset_id, oleh)?;
    let data = baca_data(tx, "dataset_id", dp.dataset_id, &dp.period_value)?;
    let ada_data = !data.is_empty() || record_service::ada_baris(tx, dp.dataset_id, &dp.period_value)?;
    let mut k = Konteks {
        conn: tx,
        dataset_id: dp.dataset_id,
        period: &dp.period_value,
        vars: baca_variabel(tx, dp.dataset_id)?,
        units: baca_unit(tx, dp.dataset_id)?,
        data,
        temuan: Vec::new(),
    };
    if ada_data {
        let aturan: Vec<Aturan> =
            daftar_aturan(tx, dp.dataset_id)?.into_iter().filter(|a| a.active).collect();
        let cakupan = aturan
            .iter()
            .find(|a| a.kind == "coverage")
            .and_then(|a| a.params["units"].as_str().map(String::from));
        for a in &aturan {
            jalankan(&mut k, a, cakupan.as_deref())?;
        }
    }
    let mut temuan = k.temuan;

    let mut st = tx
        .prepare("SELECT issue_key, note FROM validation_note WHERE dataset_period_id = ?1")
        .map_err(err)?;
    let mut catatan: HashMap<String, String> = st
        .query_map([dp.id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    for t in &mut temuan {
        t.note = catatan.remove(&t.key);
    }
    temuan.sort_by_key(|t| t.severity != "fail"); // galat dulu; urutan aturan tetap

    let galat = temuan.iter().filter(|t| t.severity == "fail").count();
    let tanpa_catatan = temuan.iter().filter(|t| t.severity != "fail" && t.note.is_none()).count();
    let metadata_kurang = metadata_service::kelengkapan(tx, dp.dataset_id)?.kekurangan.len();
    Ok(HasilPeriksa {
        periode: dp.clone(),
        ada_data,
        galat,
        peringatan: temuan.len() - galat,
        tanpa_catatan,
        siap: ada_data && galat == 0 && tanpa_catatan == 0 && metadata_kurang == 0,
        metadata_kurang,
        temuan,
    })
}

fn periode_wajib(conn: &Connection, dataset_id: i64, period: &str) -> Result<DatasetPeriod, String> {
    dataset_period_service::ambil(conn, dataset_id, period)?.ok_or_else(|| {
        format!("Periode {period} belum punya data di dataset ini. Impor datanya dulu.")
    })
}

pub fn periksa(conn: &mut Connection, dataset_id: i64, period: &str, oleh: &str) -> Result<HasilPeriksa, String> {
    let tx = conn.transaction().map_err(err)?;
    let dp = periode_wajib(&tx, dataset_id, period)?;
    let hasil = periksa_tx(&tx, &dp, oleh)?;
    tx.commit().map_err(err)?; // aturan standar yang baru dibuat
    Ok(hasil)
}

/// Simpan satu catatan untuk satu atau beberapa peringatan. Catatan kosong menghapusnya.
pub fn simpan_catatan(
    conn: &mut Connection,
    dataset_id: i64,
    period: &str,
    keys: &[String],
    note: &str,
    oleh: &str,
) -> Result<(), String> {
    let tx = conn.transaction().map_err(err)?;
    let dp = periode_wajib(&tx, dataset_id, period)?;
    if dp.status != "draf" {
        return Err("Catatan pemeriksaan hanya bisa diubah selama data berstatus Draf.".into());
    }
    let note = note.trim();
    for key in keys {
        let lama: Option<String> = tx
            .query_row(
                "SELECT note FROM validation_note WHERE dataset_period_id = ?1 AND issue_key = ?2",
                params![dp.id, key],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        if lama.as_deref().unwrap_or("") == note {
            continue;
        }
        if note.is_empty() {
            tx.execute(
                "DELETE FROM validation_note WHERE dataset_period_id = ?1 AND issue_key = ?2",
                params![dp.id, key],
            )
            .map_err(err)?;
        } else {
            tx.execute(
                "INSERT INTO validation_note (dataset_period_id, issue_key, note, created_by)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(dataset_period_id, issue_key) DO UPDATE SET note = excluded.note,
                     created_by = excluded.created_by, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')",
                params![dp.id, key, note, oleh],
            )
            .map_err(err)?;
        }
        catat_audit(
            &tx,
            &EntriAudit {
                entity_type: "dataset_period",
                entity_id: dp.id,
                dataset_id: Some(dataset_id),
                action: "update",
                field: Some("validation_note"),
                old_value: lama.as_deref(),
                new_value: (!note.is_empty()).then_some(note),
                reason: Some(key),
                batch_id: None,
                changed_by: oleh,
            },
        )?;
    }
    tx.commit().map_err(err)
}

/// Syarat pindah ke status diperiksa. Bila lolos, hasilnya diarsipkan bersama versi aturan
/// dan catatannya sebagai bukti pemeriksaan.
pub fn gerbang(tx: &Transaction, dp: &DatasetPeriod, oleh: &str) -> Result<(), String> {
    let h = periksa_tx(tx, dp, oleh)?;
    if !h.ada_data {
        return Err(format!("Periode {} belum punya data. Impor datanya dulu.", dp.period_value));
    }
    if !h.siap {
        let mut sebab = Vec::new();
        if h.galat > 0 {
            sebab.push(format!("{} galat yang harus diperbaiki", h.galat));
        }
        if h.tanpa_catatan > 0 {
            sebab.push(format!("{} peringatan tanpa catatan", h.tanpa_catatan));
        }
        if sebab.is_empty() {
            return metadata_service::wajib_lengkap(tx, dp.dataset_id);
        }
        return Err(format!(
            "Belum bisa ditandai diperiksa: masih ada {}. Selesaikan di menu Kualitas Data.",
            sebab.join(" dan ")
        ));
    }
    tx.execute(
        "INSERT INTO validation_run (dataset_id, dataset_period_id, data_version, result, ran_at)
         VALUES (?1, ?2, ?3, ?4, strftime('%Y-%m-%dT%H:%M:%fZ','now'))",
        params![
            dp.dataset_id,
            dp.id,
            dp.version,
            if h.peringatan > 0 { "peringatan" } else { "lolos" }
        ],
    )
    .map_err(err)?;
    let run = tx.last_insert_rowid();
    for t in &h.temuan {
        tx.execute(
            "INSERT INTO validation_issue (run_id, rule_id, rule_version, unit_id, severity, message, note)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![run, t.rule_id, t.rule_version, t.unit_id, t.severity, t.message, t.note],
        )
        .map_err(err)?;
    }
    Ok(())
}

/// Cakupan wilayah aktif dataset ini (`units` dari aturan cakupan), bila ada.
pub(crate) fn cakupan_dataset(conn: &Connection, dataset_id: i64) -> Result<Option<String>, String> {
    match daftar_aturan(conn, dataset_id)?.into_iter().find(|a| a.kind == "coverage") {
        Some(a) if a.active => Ok(a.params["units"].as_str().map(String::from)),
        Some(_) => Ok(None),
        // Belum ada data, jadi aturannya belum dibuat: pakai tingkat baris dataset.
        None => Ok(Some(match ref_list_service::acuan(conn, dataset_id)?.1.as_str() {
            "desa" if !dataset_indeks_desa(conn, dataset_id)? => "desa_kelurahan".into(),
            t => t.to_string(),
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::dataset_period_service::{pastikan, pindah, PindahStatusInput};
    use crate::database::migrations;

    /// Data sintetis: 1 kabupaten, 1 kecamatan, 8 desa, 1 kelurahan (AGENTS.md aturan 7).
    fn db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        migrations::configure(&c).unwrap();
        migrations::run_migrations(&mut c).unwrap();
        c.execute_batch(
            "INSERT INTO ref_unit (id, name, level) VALUES (1, 'Kab Uji', 'kabupaten');
             INSERT INTO ref_unit (id, name, level, parent_id) VALUES (10, 'Satu', 'kecamatan', 1);
             INSERT INTO dataset (id, name, period_type) VALUES (1, 'Uji', 'tahunan'), (2, 'Lain', 'tahunan');
             INSERT INTO variable (id, dataset_id, name, code, data_type, unit, is_required) VALUES
                 (1, 1, 'Total', 'total', 'integer', 'orang', 1),
                 (2, 1, 'Laki-laki', 'l', 'integer', 'orang', 0),
                 (3, 1, 'Perempuan', 'p', 'integer', 'orang', 0),
                 (4, 1, 'Cakupan', 'cakupan', 'decimal', 'persen', 0),
                 (5, 2, 'Total lain', 'total_lain', 'integer', 'orang', 0);",
        )
        .unwrap();
        for i in 1..=8 {
            c.execute(
                "INSERT INTO ref_unit (id, name, level, parent_id, village_type) VALUES (?1, ?2, 'desa', 10, 'desa')",
                params![100 + i, format!("Desa {i}")],
            )
            .unwrap();
        }
        metadata_service::lengkapi_uji(&mut c, 1);
        c
    }

    fn isi(c: &mut Connection, ds: i64, var: i64, unit: i64, period: &str, n: f64) {
        let tx = c.transaction().unwrap();
        pastikan(&tx, ds, period, "uji").unwrap();
        tx.execute(
            "INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_num)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![ds, var, unit, period, n],
        )
        .unwrap();
        tx.commit().unwrap();
    }

    /// Semua variabel dataset 1 terisi dan konsisten untuk desa 1..=n.
    fn isi_rapi(c: &mut Connection, period: &str, n: i64) {
        for i in 1..=n {
            for (v, x) in [(1, 10.0), (2, 4.0), (3, 6.0), (4, 50.0)] {
                isi(c, 1, v, 100 + i, period, x);
            }
        }
    }

    fn ubah(c: &Connection, var: i64, unit: i64, period: &str, n: f64) {
        c.execute(
            "UPDATE observation SET value_num = ?4 WHERE variable_id = ?1 AND unit_id = ?2 AND period_value = ?3",
            params![var, unit, period, n],
        )
        .unwrap();
    }

    fn aturan(kind: &str, p: Value) -> AturanInput {
        AturanInput {
            id: None,
            dataset_id: 1,
            kind: kind.into(),
            variable_id: None,
            params: p,
            severity: "fail".into(),
            reason: None,
        }
    }

    fn temuan(c: &mut Connection, kind: &str) -> Vec<Temuan> {
        periksa(c, 1, "2026", "uji").unwrap().temuan.into_iter().filter(|t| t.kind == kind).collect()
    }

    fn ke_diperiksa() -> PindahStatusInput {
        PindahStatusInput {
            dataset_id: 1,
            period_value: "2026".into(),
            to_status: "diperiksa".into(),
            reason: "uji".into(),
            actor_name: None,
            actor_position: None,
            decided_at: None,
            evidence_ref: None,
        }
    }

    #[test]
    fn data_lengkap_dan_konsisten_lolos() {
        let mut c = db();
        isi_rapi(&mut c, "2026", 8);
        let h = periksa(&mut c, 1, "2026", "uji").unwrap();
        assert!(h.siap, "{:?}", h.temuan);
    }

    #[test]
    fn metadata_kurang_membuat_data_belum_siap() {
        let mut c = db();
        isi_rapi(&mut c, "2026", 8);
        c.execute("UPDATE dataset_metadata SET data_kind = NULL", []).unwrap();
        let h = periksa(&mut c, 1, "2026", "uji").unwrap();
        assert!(!h.siap && h.metadata_kurang == 1 && h.galat == 0);
    }

    #[test]
    fn tujuh_dari_delapan_desa_adalah_galat_cakupan() {
        let mut c = db();
        isi_rapi(&mut c, "2026", 7);
        let t = temuan(&mut c, "coverage");
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].severity, "fail");
        assert_eq!(t[0].unit_name.as_deref(), Some("Desa 8, Kec. Satu"));
        assert!(t[0].message.contains("7 dari 8"), "{}", t[0].message);
        // Tidak dilaporkan dua kali oleh aturan kelengkapan.
        assert!(temuan(&mut c, "completeness").is_empty());
    }

    #[test]
    fn kelurahan_ikut_cakupan_dan_bisa_dikecualikan() {
        let mut c = db();
        c.execute(
            "INSERT INTO ref_unit (id, name, level, parent_id, village_type) VALUES (200, 'Lurah', 'desa', 10, 'kelurahan')",
            [],
        )
        .unwrap();
        isi_rapi(&mut c, "2026", 8);
        assert_eq!(temuan(&mut c, "coverage").len(), 1);
        let id = daftar_aturan(&c, 1).unwrap().iter().find(|a| a.kind == "coverage").unwrap().id;
        let mut a = aturan("coverage", json!({ "units": "desa" }));
        a.id = Some(id);
        assert!(simpan_aturan(&mut c, &a, "uji").is_err(), "alasan wajib");
        a.reason = Some("Hanya desa".into());
        simpan_aturan(&mut c, &a, "uji").unwrap();
        assert!(temuan(&mut c, "coverage").is_empty());
        assert_eq!(daftar_aturan(&c, 1).unwrap().iter().find(|a| a.id == id).unwrap().version, 2);
        // Data kelurahan kini di luar cakupan: peringatan.
        isi(&mut c, 1, 1, 200, "2026", 1.0);
        assert_eq!(temuan(&mut c, "coverage")[0].severity, "warning");
    }

    #[test]
    fn kosong_berbeda_dari_tidak_berlaku() {
        let mut c = db();
        isi_rapi(&mut c, "2026", 8);
        c.execute("UPDATE observation SET value_num = NULL, value_status = 'kosong' WHERE variable_id = 1 AND unit_id = 101", []).unwrap();
        c.execute("UPDATE observation SET value_num = NULL, value_status = 'tidak_berlaku' WHERE variable_id = 1 AND unit_id = 102", []).unwrap();
        c.execute("DELETE FROM observation WHERE variable_id = 2 AND unit_id = 103", []).unwrap();
        let t = temuan(&mut c, "completeness");
        let ringkas: Vec<_> = t.iter().map(|t| (t.unit_id.unwrap(), t.severity.as_str())).collect();
        // Variabel wajib = galat, variabel lain = peringatan.
        assert_eq!(ringkas, [(101, "fail"), (103, "warning")]);
    }

    #[test]
    fn persentase_di_atas_seratus_galat() {
        let mut c = db();
        isi_rapi(&mut c, "2026", 8);
        ubah(&c, 4, 103, "2026", 105.0);
        let t = temuan(&mut c, "validity");
        assert_eq!((t.len(), t[0].severity.as_str(), t[0].unit_id), (1, "fail", Some(103)));
    }

    #[test]
    fn jumlah_rincian_lolos_bila_dan_hanya_bila_sama() {
        let mut c = db();
        isi_rapi(&mut c, "2026", 8);
        let mut a = aturan("sum_equals", json!({ "total": 1, "parts": [2, 3], "tolerance": 1 }));
        a.dataset_id = 1;
        simpan_aturan(&mut c, &a, "uji").unwrap();
        for total in 5..=15 {
            ubah(&c, 1, 101, "2026", total as f64);
            let lolos = temuan(&mut c, "sum_equals").is_empty();
            assert_eq!(lolos, (total - 10i32).abs() <= 1, "total {total}");
        }
    }

    #[test]
    fn pembilang_melebihi_penyebut_galat() {
        let mut c = db();
        isi_rapi(&mut c, "2026", 8);
        simpan_aturan(&mut c, &aturan("ratio_bound", json!({ "num": 2, "den": 1 })), "uji").unwrap();
        assert!(temuan(&mut c, "ratio_bound").is_empty());
        ubah(&c, 2, 101, "2026", 11.0);
        assert_eq!(temuan(&mut c, "ratio_bound")[0].variable_ids, [2, 1]);
    }

    #[test]
    fn perubahan_ekstrem_diperingatkan() {
        let mut c = db();
        isi_rapi(&mut c, "2025", 8);
        isi_rapi(&mut c, "2026", 8);
        ubah(&c, 1, 101, "2026", 15.0); // +50%: tepat di batas
        ubah(&c, 1, 102, "2026", 22.0); // +120%
        ubah(&c, 2, 103, "2025", 0.0); // dari nol: dilewati
        let t = temuan(&mut c, "period_change");
        assert_eq!(t.len(), 1, "{t:?}");
        assert_eq!(t[0].message, "Total naik 120%: 10 di 2025, 22 di 2026.");
    }

    #[test]
    fn dua_dataset_dibandingkan_per_kabupaten() {
        let mut c = db();
        isi_rapi(&mut c, "2026", 8);
        let a = aturan("cross_check", json!({
            "left": { "type": "variable", "id": 1 }, "right": { "type": "variable", "id": 5 },
            "level": "kabupaten"
        }));
        simpan_aturan(&mut c, &a, "uji").unwrap();
        let t = temuan(&mut c, "cross_check");
        assert_eq!((t.len(), t[0].severity.as_str()), (1, "warning"), "pembanding belum ada");
        // Angka kabupaten dicatat langsung di dataset lain.
        isi(&mut c, 2, 5, 1, "2026", 82.0);
        let t = temuan(&mut c, "cross_check");
        assert_eq!(t[0].severity, "fail");
        assert_eq!(t[0].message, "Total = 80, sedangkan Total lain (Lain) = 82 (selisih 2).");
        ubah(&c, 5, 1, "2026", 80.0);
        assert!(temuan(&mut c, "cross_check").is_empty());
    }

    #[test]
    fn dibandingkan_dengan_indikator() {
        let mut c = db();
        isi_rapi(&mut c, "2026", 8);
        c.execute_batch(
            "INSERT INTO indicator (id, code, name, formula, created_at, updated_at) VALUES (1, 'x', 'Jumlah X', 'a', '', '');
             INSERT INTO indicator_variable (indicator_id, variable_id, alias) VALUES (1, 2, 'a');",
        )
        .unwrap();
        let a = aturan("cross_check", json!({
            "left": { "type": "variable", "id": 1 }, "right": { "type": "indicator", "id": 1 },
            "level": "kecamatan"
        }));
        simpan_aturan(&mut c, &a, "uji").unwrap();
        let t = temuan(&mut c, "cross_check");
        assert_eq!(t[0].message, "Total = 80, sedangkan indikator Jumlah X = 32 (selisih 48).");
        let n: i64 = c.query_row("SELECT count(*) FROM indicator_result", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0, "validasi tidak menulis hasil indikator");
    }

    #[test]
    fn gerbang_menahan_galat_dan_peringatan_tanpa_catatan() {
        let mut c = db();
        isi_rapi(&mut c, "2025", 8);
        isi_rapi(&mut c, "2026", 8);
        ubah(&c, 4, 101, "2026", 105.0);
        let e = pindah(&mut c, &ke_diperiksa(), "uji").unwrap_err();
        assert!(e.contains("1 galat") && e.contains("peringatan tanpa catatan"), "{e}");

        ubah(&c, 4, 101, "2026", 90.0); // masih +80% dari 2025
        let e = pindah(&mut c, &ke_diperiksa(), "uji").unwrap_err();
        assert!(!e.contains("galat") && e.contains("1 peringatan tanpa catatan"), "{e}");

        let keys: Vec<String> = temuan(&mut c, "period_change").into_iter().map(|t| t.key).collect();
        simpan_catatan(&mut c, 1, "2026", &keys, "Sudah dikonfirmasi ke desa", "uji").unwrap();
        pindah(&mut c, &ke_diperiksa(), "uji").unwrap();
        let (hasil, catatan): (String, String) = c
            .query_row(
                "SELECT r.result, i.note FROM validation_run r JOIN validation_issue i ON i.run_id = r.id",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((hasil.as_str(), catatan.as_str()), ("peringatan", "Sudah dikonfirmasi ke desa"));
        assert!(simpan_catatan(&mut c, 1, "2026", &keys, "x", "uji").is_err());
    }

    #[test]
    fn catatan_gugur_saat_nilai_berubah() {
        let mut c = db();
        isi_rapi(&mut c, "2025", 8);
        isi_rapi(&mut c, "2026", 8);
        ubah(&c, 1, 101, "2026", 30.0);
        let key = temuan(&mut c, "period_change")[0].key.clone();
        simpan_catatan(&mut c, 1, "2026", &[key], "benar", "uji").unwrap();
        assert_eq!(periksa(&mut c, 1, "2026", "uji").unwrap().tanpa_catatan, 0);
        ubah(&c, 1, 101, "2026", 40.0);
        assert_eq!(periksa(&mut c, 1, "2026", "uji").unwrap().tanpa_catatan, 1);
    }

    #[test]
    fn aturan_standar_tidak_ganda_dan_bisa_dimatikan() {
        let mut c = db();
        isi_rapi(&mut c, "2026", 7);
        periksa(&mut c, 1, "2026", "uji").unwrap();
        let n = daftar_aturan(&c, 1).unwrap().len();
        periksa(&mut c, 1, "2026", "uji").unwrap();
        assert_eq!(daftar_aturan(&c, 1).unwrap().len(), n);
        let id = daftar_aturan(&c, 1).unwrap()[0].id;
        assert!(atur_aktif(&mut c, id, false, " ", "uji").is_err());
        atur_aktif(&mut c, id, false, "Data sampel", "uji").unwrap();
        assert!(temuan(&mut c, "coverage").is_empty());
        assert!(hapus_aturan(&mut c, id, "x", "uji").is_err());
    }

    #[test]
    fn variabel_diarsipkan_aturannya_dilewati() {
        let mut c = db();
        isi_rapi(&mut c, "2026", 8);
        ubah(&c, 4, 101, "2026", 105.0);
        assert_eq!(temuan(&mut c, "validity").len(), 1);
        c.execute("UPDATE variable SET archived_at = 'x' WHERE id = 4", []).unwrap();
        assert!(temuan(&mut c, "validity").is_empty());
    }

    #[test]
    fn angka_gaya_indonesia() {
        for (n, t) in [(0.0, "0"), (1234.5, "1.234,5"), (-1234567.0, "-1.234.567"), (79.63, "79,63"), (-0.001, "0")] {
            assert_eq!(angka(n), t);
        }
    }

    #[test]
    fn migrasi_mempertahankan_aturan_dan_hasil_lama() {
        let mut c = Connection::open_in_memory().unwrap();
        migrations::configure(&c).unwrap();
        migrations::run_migrations_sampai(&mut c, 11).unwrap();
        c.execute_batch(
            "INSERT INTO dataset (id, name, period_type) VALUES (1, 'Lama', 'tahunan');
             INSERT INTO validation_rule (id, dataset_id, kind) VALUES (7, 1, 'completeness');
             INSERT INTO validation_run (id, dataset_id, result, ran_at) VALUES (1, 1, 'lolos', 'x');
             INSERT INTO validation_issue (run_id, severity, message) VALUES (1, 'warning', 'lama');",
        )
        .unwrap();
        migrations::run_migrations(&mut c).unwrap();
        let v: i64 = c.query_row("SELECT id FROM validation_rule WHERE kind = 'completeness'", [], |r| r.get(0)).unwrap();
        assert_eq!(v, 7);
        c.execute("INSERT INTO validation_issue (run_id, rule_id, severity, message) VALUES (1, 7, 'fail', 'baru')", []).unwrap();
        assert!(c.execute("INSERT INTO validation_issue (run_id, rule_id, severity, message) VALUES (1, 99, 'fail', 'x')", []).is_err());
        let rusak: i64 = c.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r.get(0)).unwrap();
        assert_eq!(rusak, 0);
    }
}
