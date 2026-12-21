-- SPDX-License-Identifier: AGPL-3.0-only
-- 0010: Status pemeriksaan per dataset-periode (PRD KF-01 sampai KF-03, ADR-0003).
-- Spesifikasi: docs/spec/status-dataset-periode.md
--
-- AREA BERISIKO (migrasi + audit): butuh tinjauan manusia.
--
-- Status: draf -> diperiksa -> disetujui -> diserahkan -> diterima, dengan jalur kembali ke draf.
-- Aturan perpindahan dijaga di Rust (dataset_period_service). Mulai `diserahkan`, periode
-- terkunci: observasinya tidak bisa ditambah, diubah, atau dihapus sampai "buka revisi".

CREATE TABLE dataset_period (
    id           INTEGER PRIMARY KEY,
    dataset_id   INTEGER NOT NULL REFERENCES dataset(id),
    period_value TEXT NOT NULL,
    version      INTEGER NOT NULL DEFAULT 1 CHECK (version >= 1),
    status       TEXT NOT NULL DEFAULT 'draf'
                 CHECK (status IN ('draf','diperiksa','disetujui','diserahkan','diterima')),
    locked       INTEGER NOT NULL DEFAULT 0 CHECK (locked IN (0,1)),
    created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    updated_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    CHECK (locked = (status IN ('diserahkan','diterima'))),
    UNIQUE (dataset_id, period_value)
) STRICT;

-- Riwayat perpindahan status: tambah-saja.
CREATE TABLE dataset_period_transition (
    id                INTEGER PRIMARY KEY,
    dataset_period_id INTEGER NOT NULL REFERENCES dataset_period(id),
    version           INTEGER NOT NULL,
    from_status       TEXT,
    to_status         TEXT NOT NULL,
    reason            TEXT NOT NULL CHECK (length(trim(reason)) > 0),
    actor_name        TEXT NOT NULL,
    actor_role        TEXT NOT NULL CHECK (actor_role IN ('operator','walidata_pendukung','walidata','sistem')),
    actor_position    TEXT,
    decided_at        TEXT NOT NULL,
    evidence_ref      TEXT,
    recorded_at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;
CREATE INDEX ix_dpt_period ON dataset_period_transition(dataset_period_id);

CREATE TRIGGER dataset_period_transition_tolak_update
BEFORE UPDATE ON dataset_period_transition
BEGIN
    SELECT RAISE(ABORT, 'Riwayat status tidak dapat diubah.');
END;

CREATE TRIGGER dataset_period_transition_tolak_delete
BEFORE DELETE ON dataset_period_transition
BEGIN
    SELECT RAISE(ABORT, 'Riwayat status tidak dapat dihapus.');
END;

-- Kunci periode: data yang sudah diserahkan tidak bisa berubah diam-diam.
CREATE TRIGGER trg_obs_kunci_ins BEFORE INSERT ON observation
WHEN EXISTS (SELECT 1 FROM dataset_period
             WHERE dataset_id = NEW.dataset_id AND period_value = NEW.period_value AND locked = 1)
BEGIN
    SELECT RAISE(ABORT, 'Periode ini sudah diserahkan dan terkunci. Buka revisi dulu di Katalog.');
END;

CREATE TRIGGER trg_obs_kunci_upd BEFORE UPDATE ON observation
WHEN EXISTS (SELECT 1 FROM dataset_period
             WHERE locked = 1
               AND ((dataset_id = OLD.dataset_id AND period_value = OLD.period_value)
                 OR (dataset_id = NEW.dataset_id AND period_value = NEW.period_value)))
BEGIN
    SELECT RAISE(ABORT, 'Periode ini sudah diserahkan dan terkunci. Buka revisi dulu di Katalog.');
END;

CREATE TRIGGER trg_obs_kunci_del BEFORE DELETE ON observation
WHEN EXISTS (SELECT 1 FROM dataset_period
             WHERE dataset_id = OLD.dataset_id AND period_value = OLD.period_value AND locked = 1)
BEGIN
    SELECT RAISE(ABORT, 'Periode ini sudah diserahkan dan terkunci. Buka revisi dulu di Katalog.');
END;

-- Setiap pasangan (dataset, periode) yang sudah punya observasi mulai sebagai draf.
INSERT INTO dataset_period (dataset_id, period_value, status)
SELECT DISTINCT dataset_id, period_value, 'draf' FROM observation;

INSERT INTO dataset_period_transition
    (dataset_period_id, version, from_status, to_status, reason, actor_name, actor_role, decided_at)
SELECT id, 1, NULL, 'draf', 'Data periode ini sudah ada sebelum status per periode diterapkan.',
       'sistem', 'sistem', strftime('%Y-%m-%dT%H:%M:%fZ','now')
FROM dataset_period;
