-- SPDX-License-Identifier: AGPL-3.0-only
-- 0016: Baris bebas: satu baris adalah satu barang, kegiatan, atau kejadian, bukan baris daftar
-- acuan. Spesifikasi: docs/spec/baris-bebas.md, keputusan: docs/adr/0005-baris-bebas.md.
--
-- AREA BERISIKO (migrasi + audit): butuh tinjauan manusia. Hanya menambah kolom dan tabel;
-- tabel observation dan isinya tidak disentuh.

-- acuan: nilai menempel ke baris daftar acuan (perilaku lama).
-- bebas: barisnya ada di `record`, dan `observation` berisi rekapnya. list_id dan row_level
-- menentukan rekap itu dirinci menurut apa.
ALTER TABLE dataset ADD COLUMN row_kind TEXT NOT NULL DEFAULT 'acuan'
    CHECK (row_kind IN ('acuan','bebas'));

CREATE TABLE record_column (
    id          INTEGER PRIMARY KEY,
    dataset_id  INTEGER NOT NULL REFERENCES dataset(id) ON DELETE CASCADE,
    code        TEXT NOT NULL,                  -- nama kolom di berkas, stabil
    name        TEXT NOT NULL,
    definition  TEXT,
    data_type   TEXT NOT NULL
                CHECK (data_type IN ('integer','decimal','text','date','boolean','list')),
    unit        TEXT,
    -- Kolom 'list' berisi baris daftar acuan, misalnya OPD pemilik.
    list_id     INTEGER REFERENCES ref_list(id),
    list_level  TEXT CHECK (list_level IN ('desa','kecamatan','item')),
    -- key: pengenal baris (nomor register); group: penentu rincian rekap.
    role        TEXT CHECK (role IN ('key','group')),
    is_required INTEGER NOT NULL DEFAULT 0 CHECK (is_required IN (0,1)),
    sort_order  INTEGER NOT NULL DEFAULT 0,
    archived_at TEXT,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    CHECK ((data_type = 'list') = (list_id IS NOT NULL AND list_level IS NOT NULL)),
    CHECK (role IS NOT 'group' OR data_type = 'list'),
    UNIQUE (dataset_id, code)
) STRICT;
CREATE UNIQUE INDEX ux_record_column_role ON record_column(dataset_id, role) WHERE role IS NOT NULL;

-- AUTOINCREMENT: id yang sudah dihapus tidak dipakai lagi, karena audit dan pembatalan merujuknya.
CREATE TABLE record (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    dataset_id   INTEGER NOT NULL REFERENCES dataset(id),
    period_value TEXT NOT NULL DEFAULT '',
    record_key   TEXT COLLATE NOCASE,           -- salinan isi kolom pengenal
    unit_id      INTEGER NOT NULL REFERENCES ref_unit(id), -- salinan isi kolom rincian; 0 bila tidak dirinci
    -- {"<record_column.id>": nilai}. Isian kosong tidak ditulis, jadi tidak pernah menjadi nol.
    data_json    TEXT NOT NULL CHECK (json_valid(data_json) AND json_type(data_json) = 'object'),
    batch_id     INTEGER REFERENCES batch(id),
    created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    updated_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;
CREATE UNIQUE INDEX ux_record_key ON record(dataset_id, period_value, record_key)
    WHERE record_key IS NOT NULL;
CREATE INDEX ix_record_period ON record(dataset_id, period_value);
CREATE INDEX ix_record_unit   ON record(unit_id);

-- Definisi rekap. Hasilnya nilai biasa di `observation` milik variabel ini.
CREATE TABLE recap (
    variable_id      INTEGER PRIMARY KEY REFERENCES variable(id) ON DELETE CASCADE,
    measure          TEXT NOT NULL CHECK (measure IN ('count','sum')),
    column_id        INTEGER REFERENCES record_column(id),
    filter_column_id INTEGER REFERENCES record_column(id),
    filter_value     TEXT,
    CHECK ((measure = 'sum') = (column_id IS NOT NULL)),
    CHECK ((filter_column_id IS NULL) = (filter_value IS NULL))
) STRICT;

CREATE TRIGGER trg_record_acuan_ins BEFORE INSERT ON record
WHEN (SELECT list_id FROM ref_unit WHERE id = NEW.unit_id)
     IS NOT (SELECT list_id FROM dataset WHERE id = NEW.dataset_id AND row_kind = 'bebas')
BEGIN
    SELECT RAISE(ABORT, 'Baris ini bukan bagian dari daftar rincian dataset.');
END;
CREATE TRIGGER trg_record_acuan_upd BEFORE UPDATE OF unit_id ON record
WHEN (SELECT list_id FROM ref_unit WHERE id = NEW.unit_id)
     IS NOT (SELECT list_id FROM dataset WHERE id = NEW.dataset_id)
BEGIN
    SELECT RAISE(ABORT, 'Baris ini bukan bagian dari daftar rincian dataset.');
END;

-- Periode yang sudah diserahkan terkunci, sama seperti observation (0010).
CREATE TRIGGER trg_record_kunci_ins BEFORE INSERT ON record
WHEN EXISTS (SELECT 1 FROM dataset_period
             WHERE dataset_id = NEW.dataset_id AND period_value = NEW.period_value AND locked = 1)
BEGIN
    SELECT RAISE(ABORT, 'Periode ini sudah diserahkan dan terkunci. Buka revisi dulu di Katalog.');
END;
CREATE TRIGGER trg_record_kunci_upd
BEFORE UPDATE OF dataset_id, period_value, unit_id, data_json ON record
WHEN EXISTS (SELECT 1 FROM dataset_period
             WHERE locked = 1
               AND ((dataset_id = OLD.dataset_id AND period_value = OLD.period_value)
                 OR (dataset_id = NEW.dataset_id AND period_value = NEW.period_value)))
BEGIN
    SELECT RAISE(ABORT, 'Periode ini sudah diserahkan dan terkunci. Buka revisi dulu di Katalog.');
END;
CREATE TRIGGER trg_record_kunci_del BEFORE DELETE ON record
WHEN EXISTS (SELECT 1 FROM dataset_period
             WHERE dataset_id = OLD.dataset_id AND period_value = OLD.period_value AND locked = 1)
BEGIN
    SELECT RAISE(ABORT, 'Periode ini sudah diserahkan dan terkunci. Buka revisi dulu di Katalog.');
END;
