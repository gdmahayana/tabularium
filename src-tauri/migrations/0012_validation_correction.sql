-- SPDX-License-Identifier: AGPL-3.0-only
-- 0012: Validasi silang (KF-07 sampai KF-10) dan perbaikan data berjejak.
-- Spesifikasi: docs/spec/validasi-silang.md dan docs/spec/perbaikan-data.md
--
-- AREA BERISIKO (migrasi + audit): butuh tinjauan manusia.

-- validation_rule dibuat ulang karena CHECK pada kolom kind tidak bisa diubah di tempat.
-- Sebelum migrasi ini tidak ada kode yang mengisi tabel tersebut; isinya tetap disalin.
CREATE TABLE validation_rule_baru (
    id          INTEGER PRIMARY KEY,
    dataset_id  INTEGER REFERENCES dataset(id) ON DELETE CASCADE,
    kind        TEXT NOT NULL CHECK (kind IN
                    ('completeness','validity','uniqueness','referential','coverage',
                     'sum_equals','ratio_bound','cross_check','period_change','village_status')),
    variable_id INTEGER REFERENCES variable(id),
    params_json TEXT NOT NULL DEFAULT '{}',
    severity    TEXT NOT NULL DEFAULT 'warning' CHECK (severity IN ('warning','fail')),
    version     INTEGER NOT NULL DEFAULT 1,
    active      INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0,1)),
    -- standar = dibuat otomatis dan sama untuk semua dataset; pengguna = ditambahkan operator
    origin      TEXT NOT NULL DEFAULT 'pengguna' CHECK (origin IN ('standar','pengguna')),
    archived_at TEXT
) STRICT;
INSERT INTO validation_rule_baru (id, dataset_id, kind, variable_id, params_json, severity, version, active)
SELECT id, dataset_id, kind, variable_id, params_json, severity, version, active FROM validation_rule;
DROP TABLE validation_rule;
ALTER TABLE validation_rule_baru RENAME TO validation_rule;
CREATE INDEX ix_rule_dataset ON validation_rule(dataset_id);

-- Hasil validasi yang diarsipkan saat data ditandai diperiksa.
ALTER TABLE validation_run ADD COLUMN dataset_period_id INTEGER REFERENCES dataset_period(id);
ALTER TABLE validation_run ADD COLUMN data_version INTEGER;
ALTER TABLE validation_issue ADD COLUMN rule_version INTEGER;
ALTER TABLE validation_issue ADD COLUMN note TEXT;

-- Catatan tindak lanjut peringatan. issue_key memuat aturan, wilayah, dan nilai, sehingga
-- catatan tidak berlaku lagi bila nilainya berubah.
CREATE TABLE validation_note (
    id                INTEGER PRIMARY KEY,
    dataset_period_id INTEGER NOT NULL REFERENCES dataset_period(id),
    issue_key         TEXT NOT NULL,
    note              TEXT NOT NULL CHECK (length(trim(note)) > 0),
    created_by        TEXT NOT NULL,
    updated_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    UNIQUE (dataset_period_id, issue_key)
) STRICT;

-- Perbaikan data: satu baris per tindakan, dengan rincian nilai lama dan baru. Tambah-saja.
CREATE TABLE data_correction (
    id                INTEGER PRIMARY KEY,
    dataset_period_id INTEGER NOT NULL REFERENCES dataset_period(id),
    data_version      INTEGER NOT NULL,          -- versi data setelah perbaikan
    from_status       TEXT NOT NULL,             -- status periode sebelum perbaikan
    reason            TEXT NOT NULL CHECK (length(trim(reason)) > 0),
    evidence_ref      TEXT,
    batch_id          INTEGER NOT NULL REFERENCES batch(id),
    corrected_by      TEXT NOT NULL,
    corrected_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;
CREATE INDEX ix_correction_period ON data_correction(dataset_period_id);

CREATE TABLE data_correction_item (
    id            INTEGER PRIMARY KEY,
    correction_id INTEGER NOT NULL REFERENCES data_correction(id),
    variable_id   INTEGER NOT NULL REFERENCES variable(id),
    unit_id       INTEGER NOT NULL REFERENCES ref_unit(id),
    old_status    TEXT,                          -- NULL = sebelumnya belum ada nilai
    old_value     TEXT,
    new_status    TEXT NOT NULL,
    new_value     TEXT
) STRICT;
CREATE INDEX ix_correction_item ON data_correction_item(correction_id);

CREATE TRIGGER data_correction_tolak_update BEFORE UPDATE ON data_correction
BEGIN SELECT RAISE(ABORT, 'Riwayat perbaikan tidak dapat diubah.'); END;
CREATE TRIGGER data_correction_tolak_delete BEFORE DELETE ON data_correction
BEGIN SELECT RAISE(ABORT, 'Riwayat perbaikan tidak dapat dihapus.'); END;
CREATE TRIGGER data_correction_item_tolak_update BEFORE UPDATE ON data_correction_item
BEGIN SELECT RAISE(ABORT, 'Riwayat perbaikan tidak dapat diubah.'); END;
CREATE TRIGGER data_correction_item_tolak_delete BEFORE DELETE ON data_correction_item
BEGIN SELECT RAISE(ABORT, 'Riwayat perbaikan tidak dapat dihapus.'); END;
