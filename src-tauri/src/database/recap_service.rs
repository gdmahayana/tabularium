// SPDX-License-Identifier: AGPL-3.0-only
//! Rekap baris bebas: banyaknya baris atau jumlah satu kolom, boleh disaring menurut isi kolom lain.
//! Spesifikasi: `docs/spec/baris-bebas.md`.
//!
//! Setiap rekap adalah variabel biasa yang nilainya dihitung aplikasi ke `observation`, sehingga
//! indikator, dasbor, pemeriksaan, dan paket memakainya tanpa perlakuan khusus.
//!
//! AREA BERISIKO: menulis ke data pengguna, audit, dan indikator. Butuh tinjauan manusia.
use crate::database::audit::{buat_batch, catat_audit, EntriAudit};
use crate::database::indicator_service::{self, IndicatorInput, IndicatorVariabel};
use crate::database::record_column_service::{self as kolom_service, kode_kolom, Kolom, Penampil};
use crate::database::record_service;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

#[derive(Debug, Clone, Serialize)]
pub struct Rekap {
    pub variable_id: i64,
    pub name: String,
    pub unit: Option<String>,
    /// count | sum
    pub measure: String,
    pub column_id: Option<i64>,
    pub filter_column_id: Option<i64>,
    pub filter_value: Option<String>,
    /// Kalimat siap tampil, mis. "Banyaknya baris dengan Kondisi Rusak berat".
    pub keterangan: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RekapInput {
    pub dataset_id: i64,
    pub name: String,
    pub unit: Option<String>,
    pub measure: String,
    pub column_id: Option<i64>,
    pub filter_column_id: Option<i64>,
    pub filter_value: Option<String>,
}

fn keterangan(kolom: &[Kolom], r: &Rekap) -> String {
    let nama = |id: Option<i64>| kolom.iter().find(|k| Some(k.id) == id).map_or("", |k| k.name.as_str());
    let dasar = match r.measure.as_str() {
        "sum" => format!("Jumlah {}", nama(r.column_id)),
        _ => "Banyaknya baris".to_string(),
    };
    match &r.filter_value {
        Some(v) => format!("{dasar} dengan {} {v}", nama(r.filter_column_id)),
        None => dasar,
    }
}

pub fn daftar(conn: &Connection, dataset_id: i64) -> Result<Vec<Rekap>, String> {
    let kolom = kolom_service::daftar(conn, dataset_id)?;
    let mut hasil: Vec<Rekap> = conn
        .prepare(
            "SELECT v.id, v.name, v.unit, r.measure, r.column_id, r.filter_column_id, r.filter_value
             FROM recap r JOIN variable v ON v.id = r.variable_id
             WHERE v.dataset_id = ?1 AND v.archived_at IS NULL ORDER BY v.sort_order, v.id",
        )
        .map_err(err)?
        .query_map([dataset_id], |r| {
            Ok(Rekap {
                variable_id: r.get(0)?,
                name: r.get(1)?,
                unit: r.get(2)?,
                measure: r.get(3)?,
                column_id: r.get(4)?,
                filter_column_id: r.get(5)?,
                filter_value: r.get(6)?,
                keterangan: String::new(),
            })
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    for r in &mut hasil {
        r.keterangan = keterangan(&kolom, r);
    }
    Ok(hasil)
}

/// Kode yang belum dipakai variabel atau indikator mana pun: keduanya dirujuk menurut kode.
fn kode_unik(tx: &Transaction, ds: i64, nama: &str) -> Result<String, String> {
    let dataset: String = tx.query_row("SELECT name FROM dataset WHERE id = ?1", [ds], |r| r.get(0)).map_err(err)?;
    let dasar = format!("{}_{}", kode_kolom(&dataset), kode_kolom(nama));
    let mut kode = dasar.clone();
    let mut n = 2;
    while tx
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM variable WHERE code = ?1) OR EXISTS (SELECT 1 FROM indicator WHERE code = ?1)",
            [&kode],
            |r| r.get::<_, bool>(0),
        )
        .map_err(err)?
    {
        kode = format!("{dasar}_{n}");
        n += 1;
    }
    Ok(kode)
}

/// Buat rekap beserta indikatornya, lalu hitung untuk semua periode berstatus draf. Periode yang
/// sudah diperiksa atau lebih tidak disentuh. Mengembalikan periode yang dilewati itu.
pub fn buat(conn: &mut Connection, i: &RekapInput, oleh: &str) -> Result<Vec<String>, String> {
    let tx = conn.transaction().map_err(err)?;
    let batch = buat_batch(&tx, "manual", Some("Buat rekap"), oleh)?;
    let dilewati = buat_dan_hitung_tx(&tx, i, batch, oleh)?;
    tx.commit().map_err(err)?;
    Ok(dilewati)
}

/// Seperti [buat], di dalam transaksi dan batch pemanggil.
pub(crate) fn buat_dan_hitung_tx(tx: &Transaction, i: &RekapInput, batch: i64, oleh: &str) -> Result<Vec<String>, String> {
    buat_tx(tx, i, batch, oleh)?;
    let mut dilewati = Vec::new();
    for p in crate::database::dataset_period_service::daftar(tx, i.dataset_id)? {
        if p.status == "draf" {
            hitung(tx, i.dataset_id, &p.period_value, batch, oleh)?;
        } else {
            dilewati.push(p.period_value);
        }
    }
    Ok(dilewati)
}

pub(crate) fn buat_tx(tx: &Transaction, i: &RekapInput, batch: i64, oleh: &str) -> Result<i64, String> {
    kolom_service::wajib_bebas(tx, i.dataset_id)?;
    let kolom = kolom_service::daftar(tx, i.dataset_id)?;
    let cari = |id: Option<i64>| kolom.iter().find(|k| Some(k.id) == id);
    let nama = i.name.trim();
    if nama.is_empty() {
        return Err("Nama rekap wajib diisi, misalnya Jumlah barang rusak berat.".into());
    }
    let ganda: bool = tx
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM variable WHERE dataset_id = ?1 AND archived_at IS NULL AND lower(name) = lower(?2))",
            params![i.dataset_id, nama],
            |r| r.get(0),
        )
        .map_err(err)?;
    if ganda {
        return Err(format!("Rekap bernama {nama} sudah ada."));
    }
    let (column_id, tipe) = match i.measure.as_str() {
        "count" => (None, "integer"),
        "sum" => {
            let k = cari(i.column_id).filter(|k| k.numerik()).ok_or("Pilih kolom angka yang dijumlahkan.")?;
            (Some(k.id), k.data_type.as_str())
        }
        _ => return Err("Pilih cara merekap: banyaknya baris atau jumlah sebuah kolom.".into()),
    };
    let saring = match i.filter_column_id {
        None => None,
        Some(id) => {
            let k = cari(Some(id)).ok_or("Kolom penyaring tidak ditemukan.")?;
            // Isi saringan ikut tertulis di nama rekap, jadi akan keluar aplikasi.
            if k.is_personal {
                return Err(format!("{} ditandai pribadi, jadi tidak bisa menjadi saringan rekap.", k.name));
            }
            let v = i.filter_value.as_deref().map(str::trim).filter(|v| !v.is_empty());
            Some((k.id, v.ok_or_else(|| format!("Pilih isi {} yang dihitung.", k.name))?.to_string()))
        }
    };
    let satuan = i.unit.as_deref().map(str::trim).filter(|u| !u.is_empty()).map(String::from)
        .or_else(|| cari(column_id).and_then(|k| k.unit.clone()));
    let rekap = Rekap {
        variable_id: 0,
        name: nama.into(),
        unit: satuan.clone(),
        measure: i.measure.clone(),
        column_id,
        filter_column_id: saring.as_ref().map(|s| s.0),
        filter_value: saring.map(|s| s.1),
        keterangan: String::new(),
    };
    let definisi = format!("{}.", keterangan(&kolom, &rekap));
    let kode = kode_unik(tx, i.dataset_id, nama)?;
    tx.execute(
        "INSERT INTO variable (dataset_id, name, code, definition, data_type, unit, sort_order)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, (SELECT COALESCE(MAX(sort_order), 0) + 1 FROM variable WHERE dataset_id = ?1))",
        params![i.dataset_id, nama, kode, definisi, tipe, satuan],
    )
    .map_err(|e| format!("Gagal menyimpan rekap: {e}"))?;
    let id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO recap (variable_id, measure, column_id, filter_column_id, filter_value) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, rekap.measure, rekap.column_id, rekap.filter_column_id, rekap.filter_value],
    )
    .map_err(err)?;
    catat_audit(
        tx,
        &EntriAudit {
            entity_type: "variable",
            entity_id: id,
            dataset_id: Some(i.dataset_id),
            action: "create",
            field: None,
            old_value: None,
            new_value: Some(&format!("{nama}: {definisi}")),
            reason: None,
            batch_id: Some(batch),
            changed_by: oleh,
        },
    )?;
    // Dasbor menampilkan indikator, jadi rekap langsung punya indikatornya sendiri.
    indicator_service::buat_tx(
        tx,
        &IndicatorInput {
            code: kode,
            name: nama.into(),
            definition: Some(definisi),
            interpretation: None,
            unit: satuan,
            formula: "n".into(),
            aggregation_rule: None,
            unit_counts: vec![], variables: vec![IndicatorVariabel {
                variable_id: id,
                alias: "n".into(),
                aggregate: "sum".into(),
                filter_text: None,
                period_offset: 0,
            }],
        },
    )?;
    Ok(id)
}

/// Arsipkan rekap beserta indikator yang hanya memakai rekap itu. Nilai lamanya tetap tersimpan.
pub fn arsipkan(conn: &mut Connection, variable_id: i64, oleh: &str) -> Result<(), String> {
    let tx = conn.transaction().map_err(err)?;
    let (ds, nama): (i64, String) = tx
        .query_row(
            "SELECT v.dataset_id, v.name FROM variable v JOIN recap r ON r.variable_id = v.id
             WHERE v.id = ?1 AND v.archived_at IS NULL",
            [variable_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(err)?
        .ok_or("Rekap tidak ditemukan.")?;
    let campuran: Option<String> = tx
        .query_row(
            "SELECT i.name FROM indicator i JOIN indicator_variable iv ON iv.indicator_id = i.id
             WHERE iv.variable_id = ?1 AND i.archived_at IS NULL
               AND (EXISTS (SELECT 1 FROM indicator_variable x WHERE x.indicator_id = i.id AND x.variable_id <> ?1)
                    OR EXISTS (SELECT 1 FROM indicator_unit_count c WHERE c.indicator_id = i.id)) LIMIT 1",
            [variable_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    if let Some(i) = campuran {
        return Err(format!("Rekap ini dipakai indikator {i}. Ubah atau arsipkan indikatornya dulu."));
    }
    let indikator: Vec<i64> = tx
        .prepare(
            "SELECT DISTINCT i.id FROM indicator i JOIN indicator_variable iv ON iv.indicator_id = i.id
             WHERE iv.variable_id = ?1 AND i.archived_at IS NULL",
        )
        .map_err(err)?
        .query_map([variable_id], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let batch = buat_batch(&tx, "manual", Some("Arsipkan rekap"), oleh)?;
    let saat: String =
        tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| r.get(0)).map_err(err)?;
    for i in indikator {
        indicator_service::arsipkan_tx(&tx, i, &saat, batch, oleh)?;
    }
    tx.execute("UPDATE variable SET archived_at = ?1 WHERE id = ?2", params![saat, variable_id])
        .map_err(err)?;
    catat_audit(
        &tx,
        &EntriAudit {
            entity_type: "variable",
            entity_id: variable_id,
            dataset_id: Some(ds),
            action: "archive",
            field: None,
            old_value: Some(&nama),
            new_value: None,
            reason: None,
            batch_id: Some(batch),
            changed_by: oleh,
        },
    )?;
    tx.commit().map_err(err)
}

/// Isi berbeda di satu kolom beserta banyaknya, terbanyak dulu. Beda huruf besar dianggap sama.
pub fn isi_kolom(conn: &Connection, dataset_id: i64, column_id: i64) -> Result<Vec<(String, usize)>, String> {
    let kolom = kolom_service::daftar(conn, dataset_id)?;
    let k = kolom.iter().find(|k| k.id == column_id).ok_or("Kolom tidak ditemukan.")?;
    let p = Penampil::baru(conn, &kolom)?;
    let mut hasil: HashMap<String, (String, usize)> = HashMap::new();
    for periode in crate::database::dataset_period_service::daftar(conn, dataset_id)? {
        for b in record_service::baca(conn, dataset_id, &periode.period_value)? {
            if let Some(t) = p.teks(k, &b.isi) {
                hasil.entry(t.to_lowercase()).or_insert((t, 0)).1 += 1;
            }
        }
    }
    let mut isi: Vec<(String, usize)> = hasil.into_values().collect();
    isi.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    Ok(isi)
}

/// Isi satu kelompok rekap, misalnya satu OPD.
#[derive(Debug, Default)]
pub(crate) struct Kelompok {
    /// Baris yang memenuhi saringan, dan di antaranya yang kolom angkanya terisi.
    pub cocok: usize,
    pub berisi: usize,
    pub jumlah: f64,
}

pub(crate) fn per_kelompok(
    conn: &Connection,
    kolom: &[Kolom],
    baris: &[record_service::Baris],
    r: &Rekap,
) -> Result<BTreeMap<i64, Kelompok>, String> {
    let p = Penampil::baru(conn, kolom)?;
    let saring = r.filter_column_id.and_then(|id| kolom.iter().find(|k| k.id == id)).zip(r.filter_value.as_deref());
    let kunci = r.column_id.map(|c| c.to_string());
    let mut hasil: BTreeMap<i64, Kelompok> = BTreeMap::new();
    for b in baris {
        let k = hasil.entry(b.unit_id).or_default();
        if !saring.is_none_or(|(k, v)| p.teks(k, &b.isi).is_some_and(|t| t.to_lowercase() == v.to_lowercase())) {
            continue;
        }
        k.cocok += 1;
        let angka = match &kunci {
            None => Some(1.0),
            Some(c) => b.isi.get(c).and_then(|v| v.as_f64()),
        };
        if let Some(n) = angka {
            k.berisi += 1;
            k.jumlah += n;
        }
    }
    Ok(hasil)
}

/// Hitung ulang semua rekap aktif satu periode. Hanya nilai yang berbeda yang ditulis dan diaudit.
///
/// Kelompok tanpa baris sama sekali tidak diberi nilai: belum tentu nol. Kelompok yang punya baris
/// tetapi tidak ada yang memenuhi saringan memang nol. Jumlah dari kolom yang semuanya kosong juga
/// tidak diberi nilai.
pub(crate) fn hitung(tx: &Transaction, ds: i64, period: &str, batch: i64, oleh: &str) -> Result<(), String> {
    let kolom = kolom_service::daftar(tx, ds)?;
    let baris = record_service::baca(tx, ds, period)?;
    for r in daftar(tx, ds)? {
        let nilai = per_kelompok(tx, &kolom, &baris, &r)?
            .into_iter()
            .map(|(unit, k)| (unit, (k.cocok == 0 || k.berisi > 0).then_some(k.jumlah)))
            .collect();
        tulis(tx, ds, r.variable_id, period, &nilai, batch, oleh)?;
    }
    // Penanda periode batch ini; dipakai pembatalan impor.
    catat_audit(
        tx,
        &EntriAudit {
            entity_type: "recap_run",
            entity_id: ds,
            dataset_id: Some(ds),
            action: "update",
            field: Some("period_value"),
            old_value: None,
            new_value: Some(&format!("{} baris", baris.len())),
            reason: Some(period),
            batch_id: Some(batch),
            changed_by: oleh,
        },
    )
}

fn tulis(tx: &Transaction, ds: i64, var: i64, period: &str, nilai: &BTreeMap<i64, Option<f64>>, batch: i64, oleh: &str) -> Result<(), String> {
    let lama: BTreeMap<i64, (i64, Option<f64>)> = tx
        .prepare(
            "SELECT unit_id, id, value_num FROM observation
             WHERE variable_id = ?1 AND period_value = ?2 AND dimension_value_id = 0",
        )
        .map_err(err)?
        .query_map(params![var, period], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    // Penjumlahan desimal menyisakan galat biner; enam angka di belakang koma sudah lebih dari cukup.
    let bulat = |n: f64| if n.fract() == 0.0 || n.abs() > 1e9 { n } else { (n * 1e6).round() / 1e6 };
    let catat = |id: i64, action: &str, dari: Option<f64>, ke: Option<f64>| {
        catat_audit(
            tx,
            &EntriAudit {
                entity_type: "observation",
                entity_id: id,
                dataset_id: Some(ds),
                action,
                field: Some("value"),
                old_value: dari.map(|n| n.to_string()).as_deref(),
                new_value: ke.map(|n| n.to_string()).as_deref(),
                reason: Some("Rekap otomatis"),
                batch_id: Some(batch),
                changed_by: oleh,
            },
        )
    };
    for (unit, n) in nilai {
        let n = n.map(bulat);
        match (lama.get(unit), n) {
            (Some((_, l)), Some(b)) if *l == Some(b) => {}
            (Some((id, l)), Some(b)) => {
                tx.execute(
                    "UPDATE observation SET value_status = 'terisi', value_num = ?1, batch_id = ?2,
                            updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?3",
                    params![b, batch, id],
                )
                .map_err(|e| format!("Gagal menyimpan rekap: {e}"))?;
                catat(*id, "update", *l, Some(b))?;
            }
            (None, Some(b)) => {
                tx.execute(
                    "INSERT INTO observation (dataset_id, variable_id, unit_id, period_value, value_num, batch_id)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![ds, var, unit, period, b, batch],
                )
                .map_err(|e| format!("Gagal menyimpan rekap: {e}"))?;
                catat(tx.last_insert_rowid(), "create", None, Some(b))?;
            }
            (_, None) => {}
        }
    }
    for (unit, (id, l)) in &lama {
        if nilai.get(unit).copied().flatten().is_none() {
            tx.execute("DELETE FROM observation WHERE id = ?1", [id])
                .map_err(|e| format!("Gagal menyimpan rekap: {e}"))?;
            catat(*id, "delete", *l, None)?;
        }
    }
    Ok(())
}
