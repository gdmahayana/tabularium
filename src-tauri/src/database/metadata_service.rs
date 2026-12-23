// SPDX-License-Identifier: AGPL-3.0-only
//! Metadata kegiatan (MS-Keg), dataset (UU 28/2026 Pasal 23-25 dan 53), dan variabel (MS-Var),
//! pemeriksaan kelengkapan, serta kaidah nama indikator (PRD KF-11 sampai KF-14).
//! Spesifikasi: `docs/spec/metadata.md`. Area berisiko: menulis audit.
use crate::database::audit::{catat_audit, EntriAudit};
use crate::database::personal_service;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};

fn err(e: rusqlite::Error) -> String {
    format!("Kesalahan database: {e}")
}

pub(crate) fn ada_isi(t: &Option<String>) -> bool {
    t.as_deref().is_some_and(|s| !s.trim().is_empty())
}

fn rapikan(t: &Option<String>) -> Option<String> {
    t.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

// ── Pilihan ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct Pilihan {
    pub kind: String,
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    pub legal_basis: Option<String>,
}

pub fn daftar_pilihan(conn: &Connection) -> Result<Vec<Pilihan>, String> {
    let mut st = conn
        .prepare(
            "SELECT kind, code, name, description, legal_basis FROM ref_metadata_option
             ORDER BY kind, sort_order, code",
        )
        .map_err(err)?;
    let rows = st
        .query_map([], |r| {
            Ok(Pilihan {
                kind: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                description: r.get(3)?,
                legal_basis: r.get(4)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Kode harus terdaftar di `ref_metadata_option`; kosong boleh (berarti belum diisi).
pub(crate) fn periksa_pilihan(
    conn: &Connection,
    kind: &str,
    isian: &str,
    code: &Option<String>,
) -> Result<(), String> {
    let Some(code) = rapikan(code) else { return Ok(()) };
    let ada: bool = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM ref_metadata_option WHERE kind = ?1 AND code = ?2)",
            [kind, &code],
            |r| r.get(0),
        )
        .map_err(err)?;
    if ada {
        Ok(())
    } else {
        Err(format!("{isian} \"{code}\" tidak dikenal. Pilih dari daftar."))
    }
}

// ── Penyimpanan berjejak ─────────────────────────────────────────────────────

struct Tujuan<'a> {
    tabel: &'static str,
    kunci: &'static str,
    id: i64,
    entitas: &'static str,
    dataset_id: Option<i64>,
    batch: Option<i64>,
    oleh: &'a str,
}

/// Simpan kolom yang berubah saja; setiap perubahan menulis satu baris audit.
/// Nama tabel dan kolom hanya berasal dari konstanta di modul ini.
fn simpan_kolom(tx: &Transaction, t: &Tujuan, kolom: &[(&'static str, Option<String>)]) -> Result<usize, String> {
    let mut berubah = 0;
    for (nama, baru) in kolom {
        let lama: Option<String> = tx
            .query_row(
                &format!("SELECT CAST({nama} AS TEXT) FROM {} WHERE {} = ?1", t.tabel, t.kunci),
                [t.id],
                |r| r.get(0),
            )
            .map_err(err)?;
        if lama == *baru {
            continue;
        }
        tx.execute(
            &format!(
                "UPDATE {} SET {nama} = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE {} = ?2",
                t.tabel, t.kunci
            ),
            params![baru, t.id],
        )
        .map_err(|e| format!("Gagal menyimpan metadata: {e}"))?;
        catat_audit(
            tx,
            &EntriAudit {
                entity_type: t.entitas,
                entity_id: t.id,
                dataset_id: t.dataset_id,
                action: "update",
                field: Some(nama),
                old_value: lama.as_deref(),
                new_value: baru.as_deref(),
                reason: None,
                batch_id: t.batch,
                changed_by: t.oleh,
            },
        )?;
        berubah += 1;
    }
    Ok(berubah)
}

// ── MS-Keg ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kegiatan {
    pub id: Option<i64>,
    pub title: String,
    pub activity_year: Option<String>,
    pub collection_way: Option<String>,
    pub sector: Option<String>,
    pub recommendation_no: Option<String>,
    pub organizer: Option<String>,
    pub organizer_address: Option<String>,
    pub responsible_unit: Option<String>,
    pub responsible_person: Option<String>,
    pub background: Option<String>,
    pub objective: Option<String>,
    pub schedule: Option<String>,
    pub frequency: Option<String>,
    pub coverage_area: Option<String>,
    pub collection_method: Option<String>,
    pub collection_tool: Option<String>,
    pub observation_unit: Option<String>,
    pub quality_control: Option<String>,
    pub presentation_level: Option<String>,
    pub release_plan: Option<String>,
    /// Hanya dibaca: nama dataset yang dipayungi.
    pub datasets: Vec<String>,
    /// Hanya dibaca: isian wajib yang masih kosong.
    pub kurang: Vec<String>,
}

impl Kegiatan {
    fn isian_kurang(&self) -> Vec<String> {
        [
            ("cara pengumpulan data", &self.collection_way),
            ("penyelenggara", &self.organizer),
            ("unit penanggung jawab", &self.responsible_unit),
            ("tujuan", &self.objective),
            ("jadwal", &self.schedule),
            ("frekuensi", &self.frequency),
            ("cakupan wilayah", &self.coverage_area),
            ("metode pengumpulan", &self.collection_method),
            ("sarana pengumpulan", &self.collection_tool),
            ("unit observasi", &self.observation_unit),
        ]
        .into_iter()
        .filter(|(_, v)| !ada_isi(v))
        .map(|(n, _)| n.to_string())
        .collect()
    }
}

pub fn daftar_kegiatan(conn: &Connection) -> Result<Vec<Kegiatan>, String> {
    let mut st = conn
        .prepare(
            "SELECT id, title, activity_year, collection_way, sector, recommendation_no, organizer,
                    organizer_address, responsible_unit, responsible_person, background, objective,
                    schedule, frequency, coverage_area, collection_method, collection_tool,
                    observation_unit, quality_control, presentation_level, release_plan
             FROM statistical_activity WHERE archived_at IS NULL ORDER BY title",
        )
        .map_err(err)?;
    let mut daftar: Vec<Kegiatan> = st
        .query_map([], |r| {
            Ok(Kegiatan {
                id: r.get(0)?,
                title: r.get(1)?,
                activity_year: r.get(2)?,
                collection_way: r.get(3)?,
                sector: r.get(4)?,
                recommendation_no: r.get(5)?,
                organizer: r.get(6)?,
                organizer_address: r.get(7)?,
                responsible_unit: r.get(8)?,
                responsible_person: r.get(9)?,
                background: r.get(10)?,
                objective: r.get(11)?,
                schedule: r.get(12)?,
                frequency: r.get(13)?,
                coverage_area: r.get(14)?,
                collection_method: r.get(15)?,
                collection_tool: r.get(16)?,
                observation_unit: r.get(17)?,
                quality_control: r.get(18)?,
                presentation_level: r.get(19)?,
                release_plan: r.get(20)?,
                datasets: Vec::new(),
                kurang: Vec::new(),
            })
        })
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    let mut st = conn
        .prepare(
            "SELECT d.name FROM dataset_metadata m JOIN dataset d ON d.id = m.dataset_id
             WHERE m.activity_id = ?1 ORDER BY d.name",
        )
        .map_err(err)?;
    for k in &mut daftar {
        k.kurang = k.isian_kurang();
        k.datasets = st
            .query_map([k.id], |r| r.get(0))
            .map_err(err)?
            .collect::<Result<_, _>>()
            .map_err(err)?;
    }
    Ok(daftar)
}

pub(crate) fn simpan_kegiatan_tx(tx: &Transaction, k: &Kegiatan, batch: Option<i64>, oleh: &str) -> Result<i64, String> {
    let judul = k.title.trim();
    if judul.is_empty() {
        return Err("Judul kegiatan wajib diisi.".into());
    }
    periksa_pilihan(tx, "cara_pengumpulan", "Cara pengumpulan", &k.collection_way)?;
    if let Some(t) = rapikan(&k.activity_year) {
        periksa_tahun(&t, "Tahun kegiatan")?;
    }
    let bentrok: Option<i64> = tx
        .query_row("SELECT id FROM statistical_activity WHERE title = ?1", [judul], |r| r.get(0))
        .optional()
        .map_err(err)?;
    if bentrok.is_some() && bentrok != k.id {
        return Err(format!("Kegiatan berjudul \"{judul}\" sudah ada. Pakai judul lain."));
    }
    let id = match k.id {
        Some(id) => {
            let ada: bool = tx
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM statistical_activity WHERE id = ?1 AND archived_at IS NULL)",
                    [id],
                    |r| r.get(0),
                )
                .map_err(err)?;
            if !ada {
                return Err("Kegiatan tidak ditemukan. Muat ulang halaman ini.".into());
            }
            id
        }
        None => {
            tx.execute("INSERT INTO statistical_activity (title) VALUES (?1)", [judul]).map_err(err)?;
            let id = tx.last_insert_rowid();
            catat_audit(
                tx,
                &EntriAudit {
                    entity_type: "statistical_activity",
                    entity_id: id,
                    dataset_id: None,
                    action: "create",
                    field: None,
                    old_value: None,
                    new_value: Some(judul),
                    reason: None,
                    batch_id: batch,
                    changed_by: oleh,
                },
            )?;
            id
        }
    };
    let t = Tujuan {
        tabel: "statistical_activity",
        kunci: "id",
        id,
        entitas: "statistical_activity",
        dataset_id: None,
        batch,
        oleh,
    };
    simpan_kolom(
        tx,
        &t,
        &[
            ("title", Some(judul.to_string())),
            ("activity_year", rapikan(&k.activity_year)),
            ("collection_way", rapikan(&k.collection_way)),
            ("sector", rapikan(&k.sector)),
            ("recommendation_no", rapikan(&k.recommendation_no)),
            ("organizer", rapikan(&k.organizer)),
            ("organizer_address", rapikan(&k.organizer_address)),
            ("responsible_unit", rapikan(&k.responsible_unit)),
            ("responsible_person", rapikan(&k.responsible_person)),
            ("background", rapikan(&k.background)),
            ("objective", rapikan(&k.objective)),
            ("schedule", rapikan(&k.schedule)),
            ("frequency", rapikan(&k.frequency)),
            ("coverage_area", rapikan(&k.coverage_area)),
            ("collection_method", rapikan(&k.collection_method)),
            ("collection_tool", rapikan(&k.collection_tool)),
            ("observation_unit", rapikan(&k.observation_unit)),
            ("quality_control", rapikan(&k.quality_control)),
            ("presentation_level", rapikan(&k.presentation_level)),
            ("release_plan", rapikan(&k.release_plan)),
        ],
    )?;
    Ok(id)
}

pub fn simpan_kegiatan(conn: &mut Connection, k: &Kegiatan, oleh: &str) -> Result<i64, String> {
    let tx = conn.transaction().map_err(err)?;
    let id = simpan_kegiatan_tx(&tx, k, None, oleh)?;
    tx.commit().map_err(err)?;
    Ok(id)
}

/// Arsipkan kegiatan. Ditolak bila masih memayungi dataset.
pub fn arsipkan_kegiatan(conn: &mut Connection, id: i64, oleh: &str) -> Result<(), String> {
    let tx = conn.transaction().map_err(err)?;
    let dipakai: i64 = tx
        .query_row("SELECT count(*) FROM dataset_metadata WHERE activity_id = ?1", [id], |r| r.get(0))
        .map_err(err)?;
    if dipakai > 0 {
        return Err(format!(
            "Kegiatan ini masih dipakai {dipakai} dataset. Pindahkan dataset itu ke kegiatan lain dulu di tab Metadata."
        ));
    }
    let judul: String = tx
        .query_row(
            "SELECT title FROM statistical_activity WHERE id = ?1 AND archived_at IS NULL",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?
        .ok_or("Kegiatan tidak ditemukan atau sudah diarsipkan.")?;
    tx.execute(
        "UPDATE statistical_activity SET archived_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?1",
        [id],
    )
    .map_err(err)?;
    catat_audit(
        &tx,
        &EntriAudit {
            entity_type: "statistical_activity",
            entity_id: id,
            dataset_id: None,
            action: "archive",
            field: None,
            old_value: Some(&judul),
            new_value: None,
            reason: None,
            batch_id: None,
            changed_by: oleh,
        },
    )?;
    tx.commit().map_err(err)
}

// ── Metadata dataset ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MetadataDataset {
    pub dataset_id: i64,
    pub activity_id: Option<i64>,
    pub cluster: Option<String>,
    pub access_class: Option<String>,
    pub data_kind: Option<String>,
    pub primary_producer: Option<String>,
    pub compiler: Option<String>,
    pub collection_time: Option<String>,
    pub update_schedule: Option<String>,
    pub data_list_year: Option<String>,
    pub data_list_ba_number: Option<String>,
    pub data_list_ba_date: Option<String>,
    /// Kolom `dataset.source`; ikut disunting di formulir metadata.
    pub source: Option<String>,
}

fn periksa_tahun(t: &str, isian: &str) -> Result<(), String> {
    if t.len() == 4 && t.chars().all(|c| c.is_ascii_digit()) {
        Ok(())
    } else {
        Err(format!("{isian} harus empat angka, misalnya 2027."))
    }
}

pub fn ambil_dataset(conn: &Connection, dataset_id: i64) -> Result<MetadataDataset, String> {
    conn.query_row(
        "SELECT d.id, m.activity_id, m.cluster, m.access_class, m.data_kind, m.primary_producer,
                m.compiler, m.collection_time, m.update_schedule, m.data_list_year,
                m.data_list_ba_number, m.data_list_ba_date, d.source
         FROM dataset d LEFT JOIN dataset_metadata m ON m.dataset_id = d.id WHERE d.id = ?1",
        [dataset_id],
        |r| {
            Ok(MetadataDataset {
                dataset_id: r.get(0)?,
                activity_id: r.get(1)?,
                cluster: r.get(2)?,
                access_class: r.get(3)?,
                data_kind: r.get(4)?,
                primary_producer: r.get(5)?,
                compiler: r.get(6)?,
                collection_time: r.get(7)?,
                update_schedule: r.get(8)?,
                data_list_year: r.get(9)?,
                data_list_ba_number: r.get(10)?,
                data_list_ba_date: r.get(11)?,
                source: r.get(12)?,
            })
        },
    )
    .optional()
    .map_err(err)?
    .ok_or_else(|| "Dataset tidak ditemukan.".to_string())
}

pub(crate) fn simpan_dataset_tx(tx: &Transaction, m: &MetadataDataset, batch: Option<i64>, oleh: &str) -> Result<(), String> {
    ambil_dataset(tx, m.dataset_id)?;
    periksa_pilihan(tx, "klaster", "Klaster", &m.cluster)?;
    periksa_pilihan(tx, "klasifikasi", "Klasifikasi", &m.access_class)?;
    periksa_pilihan(tx, "jenis_data", "Jenis data", &m.data_kind)?;
    if !matches!(rapikan(&m.access_class).as_deref(), Some("terbatas" | "tertutup"))
        && personal_service::pribadi(tx, m.dataset_id)?
    {
        return Err("Dataset ini memuat data pribadi, jadi klasifikasinya harus Terbatas atau Tertutup.".into());
    }
    if let Some(t) = rapikan(&m.data_list_year) {
        periksa_tahun(&t, "Tahun Daftar Data")?;
    }
    tx.execute("INSERT OR IGNORE INTO dataset_metadata (dataset_id) VALUES (?1)", [m.dataset_id])
        .map_err(err)?;
    let mut t = Tujuan {
        tabel: "dataset_metadata",
        kunci: "dataset_id",
        id: m.dataset_id,
        entitas: "dataset",
        dataset_id: Some(m.dataset_id),
        batch,
        oleh,
    };
    simpan_kolom(
        tx,
        &t,
        &[
            ("activity_id", m.activity_id.map(|i| i.to_string())),
            ("cluster", rapikan(&m.cluster)),
            ("access_class", rapikan(&m.access_class)),
            ("data_kind", rapikan(&m.data_kind)),
            ("primary_producer", rapikan(&m.primary_producer)),
            ("compiler", rapikan(&m.compiler)),
            ("collection_time", rapikan(&m.collection_time)),
            ("update_schedule", rapikan(&m.update_schedule)),
            ("data_list_year", rapikan(&m.data_list_year)),
            ("data_list_ba_number", rapikan(&m.data_list_ba_number)),
            ("data_list_ba_date", rapikan(&m.data_list_ba_date)),
        ],
    )?;
    t.tabel = "dataset";
    t.kunci = "id";
    simpan_kolom(tx, &t, &[("source", rapikan(&m.source))])?;
    Ok(())
}

/// Isi keterangan dataset yang tidak ada di formulir metadata.
pub(crate) fn simpan_keterangan_tx(
    tx: &Transaction,
    dataset_id: i64,
    description: Option<String>,
    domain: Option<String>,
    owner: Option<String>,
    batch: Option<i64>,
    oleh: &str,
) -> Result<(), String> {
    let t = Tujuan { tabel: "dataset", kunci: "id", id: dataset_id, entitas: "dataset", dataset_id: Some(dataset_id), batch, oleh };
    simpan_kolom(tx, &t, &[("description", description), ("domain", domain), ("owner", owner)])?;
    Ok(())
}

pub fn simpan_dataset(conn: &mut Connection, m: &MetadataDataset, oleh: &str) -> Result<(), String> {
    let tx = conn.transaction().map_err(err)?;
    simpan_dataset_tx(&tx, m, None, oleh)?;
    tx.commit().map_err(err)
}

/// True bila salah satu dataset berklasifikasi terbatas atau tertutup, sehingga tidak boleh masuk
/// lembar input portal atau publikasi (UU 28/2026 Pasal 24).
pub fn dibatasi(conn: &Connection, datasets: &[i64]) -> Result<bool, String> {
    for d in datasets {
        let ya: bool = conn
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM dataset_metadata
                                WHERE dataset_id = ?1 AND access_class IN ('terbatas','tertutup'))
                     OR EXISTS (SELECT 1 FROM record_column WHERE dataset_id = ?1 AND is_personal = 1)",
                [d],
                |r| r.get(0),
            )
            .map_err(err)?;
        if ya {
            return Ok(true);
        }
    }
    Ok(false)
}

// ── MS-Var ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MetadataVariabel {
    pub variable_id: i64,
    pub name: String,
    pub code: String,
    pub data_type: String,
    pub concept: Option<String>,
    pub definition: Option<String>,
    pub unit: Option<String>,
    pub alias: Option<String>,
    pub selection_ref: Option<String>,
    pub time_ref: Option<String>,
    pub value_domain: Option<String>,
    pub question_text: Option<String>,
    pub is_public: bool,
}

impl MetadataVariabel {
    fn isian_kurang(&self) -> Vec<String> {
        let mut k = Vec::new();
        if !ada_isi(&self.concept) {
            k.push("konsep".into());
        }
        if !ada_isi(&self.definition) {
            k.push("definisi".into());
        }
        if matches!(self.data_type.as_str(), "integer" | "decimal") && !ada_isi(&self.unit) {
            k.push("satuan".into());
        }
        k
    }
}

pub fn daftar_variabel(conn: &Connection, dataset_id: i64) -> Result<Vec<MetadataVariabel>, String> {
    let mut st = conn
        .prepare(
            "SELECT v.id, v.name, v.code, v.data_type, v.concept, v.definition, v.unit,
                    m.alias, m.selection_ref, m.time_ref, m.value_domain, m.question_text,
                    COALESCE(m.is_public, '1') = '1'
             FROM variable v LEFT JOIN variable_metadata m ON m.variable_id = v.id
             WHERE v.dataset_id = ?1 AND v.archived_at IS NULL ORDER BY v.sort_order, v.id",
        )
        .map_err(err)?;
    let rows = st
        .query_map([dataset_id], |r| {
            Ok(MetadataVariabel {
                variable_id: r.get(0)?,
                name: r.get(1)?,
                code: r.get(2)?,
                data_type: r.get(3)?,
                concept: r.get(4)?,
                definition: r.get(5)?,
                unit: r.get(6)?,
                alias: r.get(7)?,
                selection_ref: r.get(8)?,
                time_ref: r.get(9)?,
                value_domain: r.get(10)?,
                question_text: r.get(11)?,
                is_public: r.get(12)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

pub(crate) fn simpan_variabel_tx(tx: &Transaction, m: &MetadataVariabel, batch: Option<i64>, oleh: &str) -> Result<(), String> {
    if m.name.trim().is_empty() {
        return Err("Nama variabel wajib diisi.".into());
    }
    let dataset_id: i64 = tx
        .query_row(
            "SELECT dataset_id FROM variable WHERE id = ?1 AND archived_at IS NULL",
            [m.variable_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?
        .ok_or("Variabel tidak ditemukan atau sudah diarsipkan.")?;
    tx.execute("INSERT OR IGNORE INTO variable_metadata (variable_id) VALUES (?1)", [m.variable_id])
        .map_err(err)?;
    let mut t = Tujuan {
        tabel: "variable",
        kunci: "id",
        id: m.variable_id,
        entitas: "variable",
        dataset_id: Some(dataset_id),
        batch,
        oleh,
    };
    simpan_kolom(
        tx,
        &t,
        &[
            ("name", Some(m.name.trim().to_string())),
            ("concept", rapikan(&m.concept)),
            ("definition", rapikan(&m.definition)),
            ("unit", rapikan(&m.unit)),
        ],
    )?;
    t.tabel = "variable_metadata";
    t.kunci = "variable_id";
    simpan_kolom(
        tx,
        &t,
        &[
            ("alias", rapikan(&m.alias)),
            ("selection_ref", rapikan(&m.selection_ref)),
            ("time_ref", rapikan(&m.time_ref)),
            ("value_domain", rapikan(&m.value_domain)),
            ("question_text", rapikan(&m.question_text)),
            // Bawaan (boleh diakses umum) disimpan sebagai NULL agar tidak tercatat sebagai perubahan.
            ("is_public", (!m.is_public).then(|| "0".to_string())),
        ],
    )?;
    Ok(())
}

pub fn simpan_variabel(conn: &mut Connection, m: &MetadataVariabel, oleh: &str) -> Result<(), String> {
    let tx = conn.transaction().map_err(err)?;
    simpan_variabel_tx(&tx, m, None, oleh)?;
    tx.commit().map_err(err)
}

// ── Kelengkapan dan kaidah nama ──────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Kekurangan {
    /// dataset | kegiatan | variabel | indikator
    pub bagian: String,
    pub id: Option<i64>,
    pub nama: String,
    pub isian: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Kelengkapan {
    pub lengkap: bool,
    pub kekurangan: Vec<Kekurangan>,
    /// Saran kaidah nama BPS. Tidak menghalangi, karena nama dari Perda tidak bisa diubah operator.
    pub saran: Vec<String>,
}

/// Indikator aktif yang memakai variabel dataset ini.
pub fn indikator_dataset(conn: &Connection, dataset_id: i64) -> Result<Vec<i64>, String> {
    let mut st = conn
        .prepare(
            "SELECT DISTINCT i.id FROM indicator i
             JOIN indicator_variable iv ON iv.indicator_id = i.id
             JOIN variable v ON v.id = iv.variable_id
             WHERE v.dataset_id = ?1 AND i.archived_at IS NULL ORDER BY i.code",
        )
        .map_err(err)?;
    let rows = st.query_map([dataset_id], |r| r.get(0)).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Kaidah nama indikator Peraturan BPS 5/2020 (KF-12).
pub fn saran_nama(
    pilihan: &[Pilihan],
    nama: &str,
    definisi: Option<&str>,
    ukuran: Option<&str>,
    satuan: Option<&str>,
) -> Vec<String> {
    let mut saran = Vec::new();
    let awalan = |p: &Pilihan| -> bool {
        p.description.as_deref().unwrap_or(&p.name).split('|').any(|a| {
            nama.strip_prefix(a).is_some_and(|sisa| sisa.is_empty() || sisa.starts_with(' '))
        })
    };
    let ukuran_dikenal: Vec<&Pilihan> = pilihan.iter().filter(|p| p.kind == "ukuran").collect();
    if !ukuran_dikenal.iter().any(|p| awalan(p)) {
        saran.push(format!(
            "\"{nama}\" belum diawali ukuran, misalnya Jumlah, Persentase, atau Rata-rata."
        ));
    } else if let Some(p) = ukuran_dikenal.iter().find(|p| Some(p.code.as_str()) == ukuran) {
        if !awalan(p) {
            saran.push(format!("\"{nama}\" berukuran {}, tetapi namanya diawali ukuran lain.", p.name));
        }
    }
    let kata: Vec<&str> = nama.split(|c: char| !c.is_alphanumeric()).collect();
    for p in pilihan.iter().filter(|p| p.kind == "singkatan") {
        let panjang = p.description.as_deref().unwrap_or_default();
        let dijelaskan = definisi.is_some_and(|d| d.to_lowercase().contains(&panjang.to_lowercase()));
        if kata.contains(&p.code.as_str()) && !dijelaskan {
            saran.push(format!("\"{nama}\" memuat singkatan {}. Tulis {panjang}.", p.code));
        }
    }
    if let (Some(u), Some(s)) = (ukuran, satuan) {
        if u != "persentase" && s.trim().to_lowercase() == u.replace('_', "-") {
            saran.push(format!("Satuan \"{nama}\" sama dengan ukurannya. Isi satuan seperti desa, orang, atau rupiah."));
        }
    }
    saran
}

pub fn kelengkapan(conn: &Connection, dataset_id: i64) -> Result<Kelengkapan, String> {
    let nama_dataset: String = conn
        .query_row("SELECT name FROM dataset WHERE id = ?1", [dataset_id], |r| r.get(0))
        .optional()
        .map_err(err)?
        .ok_or("Dataset tidak ditemukan.")?;
    let m = ambil_dataset(conn, dataset_id)?;
    let mut kekurangan = Vec::new();
    let mut tambah = |bagian: &str, id: Option<i64>, nama: String, isian: Vec<String>| {
        if !isian.is_empty() {
            kekurangan.push(Kekurangan { bagian: bagian.into(), id, nama, isian });
        }
    };
    let mut isian: Vec<String> = [
        ("klaster", &m.cluster),
        ("klasifikasi", &m.access_class),
        ("jenis data", &m.data_kind),
        ("produsen data", &m.primary_producer),
        ("sumber", &m.source),
        ("waktu pengumpulan", &m.collection_time),
        ("jadwal pemutakhiran", &m.update_schedule),
    ]
    .into_iter()
    .filter(|(_, v)| !ada_isi(v))
    .map(|(n, _)| n.to_string())
    .collect();
    if m.activity_id.is_none() {
        isian.push("kegiatan statistik".into());
    }
    tambah("dataset", Some(dataset_id), nama_dataset, isian);
    if let Some(k) = m.activity_id {
        if let Some(k) = daftar_kegiatan(conn)?.into_iter().find(|x| x.id == Some(k)) {
            tambah("kegiatan", k.id, k.title.clone(), k.kurang);
        }
    }
    for v in daftar_variabel(conn, dataset_id)? {
        tambah("variabel", Some(v.variable_id), v.name.clone(), v.isian_kurang());
    }
    let pilihan = daftar_pilihan(conn)?;
    let mut saran = Vec::new();
    for id in indikator_dataset(conn, dataset_id)? {
        let i = crate::database::indicator_service::ambil(conn, id)?;
        let mi = crate::database::indicator_service::ambil_metadata(conn, id)?.unwrap_or_default();
        let isian = [
            ("konsep", &mi.concept),
            ("definisi", &i.definition),
            ("interpretasi", &i.interpretation),
            ("ukuran", &mi.measure),
            ("satuan", &i.unit),
            ("klasifikasi penyajian", &mi.presentation_classification),
            ("level estimasi", &mi.estimation_level),
        ]
        .into_iter()
        .filter(|(_, v)| !ada_isi(v))
        .map(|(n, _)| n.to_string())
        .collect();
        saran.extend(saran_nama(
            &pilihan,
            &i.name,
            i.definition.as_deref(),
            mi.measure.as_deref(),
            i.unit.as_deref(),
        ));
        tambah("indikator", Some(id), i.name, isian);
    }
    Ok(Kelengkapan { lengkap: kekurangan.is_empty(), kekurangan, saran })
}

/// Pesan untuk gerbang status dan pembuatan paket.
pub(crate) fn wajib_lengkap(conn: &Connection, dataset_id: i64) -> Result<(), String> {
    let k = kelengkapan(conn, dataset_id)?;
    let Some(p) = k.kekurangan.first() else { return Ok(()) };
    let lain = match k.kekurangan.len() - 1 {
        0 => String::new(),
        n => format!(", dan {n} bagian lain"),
    };
    Err(format!(
        "Metadata belum lengkap: {} \"{}\" belum punya {}{lain}. Lengkapi di Katalog, tab Metadata.",
        p.bagian,
        p.nama,
        p.isian.join(", ")
    ))
}

/// Isi metadata wajib dataset uji agar lolos gerbang.
#[cfg(test)]
pub(crate) fn lengkapi_uji(c: &mut Connection, dataset_id: i64) {
    let s = |t: &str| Some(t.to_string());
    let ada = daftar_kegiatan(c).unwrap().into_iter().find(|k| k.title == "Kompilasi Uji");
    let kid = ada.and_then(|k| k.id).unwrap_or_else(|| {
        simpan_kegiatan(
            c,
            &Kegiatan {
                title: "Kompilasi Uji".into(),
                collection_way: s("kompilasi"),
                organizer: s("Dinas Uji"),
                responsible_unit: s("Bidang Uji"),
                objective: s("Uji"),
                schedule: s("Januari"),
                frequency: s("Tahunan"),
                coverage_area: s("Kab Uji"),
                collection_method: s("Data sekunder"),
                collection_tool: s("Excel"),
                observation_unit: s("Desa"),
                ..Default::default()
            },
            "uji",
        )
        .unwrap()
    });
    let mut m = ambil_dataset(c, dataset_id).unwrap();
    m.activity_id = Some(kid);
    m.cluster = s("sosial");
    m.access_class = m.access_class.or(s("terbuka"));
    m.data_kind = s("administrasi");
    m.primary_producer = s("Pemerintah desa");
    m.collection_time = s("Januari");
    m.update_schedule = s("Tahunan");
    m.source = m.source.or(s("Sumber Uji"));
    simpan_dataset(c, &m, "uji").unwrap();
    for mut v in daftar_variabel(c, dataset_id).unwrap() {
        v.concept = s("Konsep");
        v.definition = s("Definisi");
        v.unit = v.unit.or(s("orang"));
        simpan_variabel(c, &v, "uji").unwrap();
    }
    c.execute_batch("UPDATE indicator SET definition = 'D', interpretation = 'I', unit = COALESCE(unit, 'orang');").unwrap();
    for i in indikator_dataset(c, dataset_id).unwrap() {
        crate::database::indicator_service::simpan_metadata(
            c,
            i,
            &crate::database::indicator_service::IndicatorMetadata {
                concept: s("K"),
                measure: s("jumlah"),
                presentation_classification: s("Kecamatan"),
                estimation_level: s("Kabupaten"),
                is_public: true,
                ..Default::default()
            },
        )
        .unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::migrations;

    fn db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        migrations::configure(&c).unwrap();
        migrations::run_migrations(&mut c).unwrap();
        c.execute_batch(
            "INSERT INTO dataset (id, name, period_type) VALUES (1, 'Uji', 'tahunan');
             INSERT INTO variable (id, dataset_id, name, code, data_type) VALUES
                 (1, 1, 'Jumlah', 'jumlah', 'integer'), (2, 1, 'Status', 'status', 'category');",
        )
        .unwrap();
        c
    }

    fn audit(c: &Connection) -> i64 {
        c.query_row("SELECT count(*) FROM audit_log", [], |r| r.get(0)).unwrap()
    }

    #[test]
    fn dataset_baru_belum_lengkap_dan_pesannya_menyebut_isian() {
        let c = db();
        let k = kelengkapan(&c, 1).unwrap();
        assert!(!k.lengkap);
        assert_eq!(k.kekurangan[0].isian.len(), 8);
        let v: Vec<_> = k.kekurangan.iter().filter(|x| x.bagian == "variabel").collect();
        assert_eq!(v[0].isian, ["konsep", "definisi", "satuan"]);
        assert_eq!(v[1].isian, ["konsep", "definisi"], "satuan tidak wajib untuk kategori");
        let e = wajib_lengkap(&c, 1).unwrap_err();
        assert!(e.contains("klaster") && e.contains("tab Metadata"), "{e}");
    }

    #[test]
    fn lengkap_setelah_diisi() {
        let mut c = db();
        lengkapi_uji(&mut c, 1);
        let k = kelengkapan(&c, 1).unwrap();
        assert!(k.lengkap, "{:?}", k.kekurangan);
        assert_eq!(daftar_kegiatan(&c).unwrap()[0].datasets, ["Uji"]);
    }

    #[test]
    fn hanya_perubahan_yang_diaudit() {
        let mut c = db();
        lengkapi_uji(&mut c, 1);
        let n = audit(&c);
        let mut m = ambil_dataset(&c, 1).unwrap();
        simpan_dataset(&mut c, &m, "uji").unwrap();
        let v = daftar_variabel(&c, 1).unwrap().remove(0);
        simpan_variabel(&mut c, &v, "uji").unwrap();
        assert_eq!(audit(&c), n, "simpan tanpa perubahan tidak menulis audit");
        m.cluster = Some("fiskal".into());
        simpan_dataset(&mut c, &m, "uji").unwrap();
        assert_eq!(audit(&c), n + 1);
    }

    #[test]
    fn pilihan_di_luar_daftar_ditolak() {
        let mut c = db();
        let mut m = ambil_dataset(&c, 1).unwrap();
        m.cluster = Some("ngawur".into());
        assert!(simpan_dataset(&mut c, &m, "uji").unwrap_err().contains("Klaster"));
        m.cluster = None;
        m.data_list_year = Some("27".into());
        assert!(simpan_dataset(&mut c, &m, "uji").is_err());
    }

    #[test]
    fn klasifikasi_terbatas_membatasi() {
        let mut c = db();
        assert!(!dibatasi(&c, &[1]).unwrap(), "belum ditandai tidak menghalangi alur lama");
        let mut m = ambil_dataset(&c, 1).unwrap();
        m.access_class = Some("terbatas".into());
        simpan_dataset(&mut c, &m, "uji").unwrap();
        assert!(dibatasi(&c, &[1]).unwrap());
    }

    #[test]
    fn kegiatan_dipakai_tidak_bisa_diarsipkan_dan_judul_unik() {
        let mut c = db();
        lengkapi_uji(&mut c, 1);
        let id = daftar_kegiatan(&c).unwrap()[0].id.unwrap();
        assert!(arsipkan_kegiatan(&mut c, id, "uji").is_err());
        let k = Kegiatan { title: "Kompilasi Uji".into(), ..Default::default() };
        assert!(simpan_kegiatan(&mut c, &k, "uji").unwrap_err().contains("sudah ada"));
    }

    #[test]
    fn kaidah_nama() {
        let p = daftar_pilihan(&db()).unwrap();
        let s = |n: &str, d: Option<&str>, u: &str, sat: &str| saran_nama(&p, n, d, Some(u), Some(sat)).len();
        assert_eq!(s("Persentase Desa Mandiri", None, "persentase", "persen"), 0);
        assert_eq!(s("Cakupan Pembinaan Desa", None, "persentase", "persen"), 1);
        assert_eq!(s("Jumlahan Desa", None, "jumlah", "desa"), 1);
        assert_eq!(s("Jumlah Kelompok PKK", None, "jumlah", "kelompok"), 1);
        assert_eq!(
            s("Jumlah Kelompok PKK", Some("Kelompok Pemberdayaan dan Kesejahteraan Keluarga"), "jumlah", "kelompok"),
            0
        );
        assert_eq!(s("Jumlah Desa", None, "persentase", "persen"), 1, "awalan berbeda dari ukuran");
        assert_eq!(s("Jumlah Desa", None, "jumlah", "jumlah"), 1);
    }

    #[test]
    fn migrasi_mempertahankan_ms_ind() {
        let mut c = Connection::open_in_memory().unwrap();
        migrations::configure(&c).unwrap();
        migrations::run_migrations_sampai(&mut c, 12).unwrap();
        c.execute_batch(
            "INSERT INTO indicator (id, code, name, formula, created_at, updated_at)
                 VALUES (1, 'a', 'Jumlah A', 'x', 'x', 'x');
             INSERT INTO indicator_metadata (indicator_id, concept, measure, is_public, updated_at)
                 VALUES (1, 'K', 'jumlah', 0, 'x');",
        )
        .unwrap();
        migrations::run_migrations(&mut c).unwrap();
        let m = crate::database::indicator_service::ambil_metadata(&c, 1).unwrap().unwrap();
        assert_eq!((m.concept.as_deref(), m.measure.as_deref(), m.is_public), (Some("K"), Some("jumlah"), false));
    }
}
