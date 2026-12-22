-- SPDX-License-Identifier: AGPL-3.0-only
-- 0014: Daftar acuan umum. Wilayah menjadi salah satu daftar, bukan satu-satunya acuan.
-- Spesifikasi: docs/spec/dataset-umum.md, keputusan: docs/adr/0004-daftar-acuan.md.
--
-- Tabel ref_unit dibangun ulang karena CHECK pada kolom level tidak bisa diubah di tempat.
-- Id setiap baris dipertahankan dan tabel observation tidak disentuh. Migrasi ini dijalankan
-- dengan foreign_keys OFF (lihat BANGUN_ULANG di migrations.rs); relasi dan isi semua tabel
-- dibandingkan sebelum commit.

CREATE TABLE ref_list (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL COLLATE NOCASE UNIQUE,
    -- wilayah: bertingkat menurut kode Kemendagri; tunggal: satu baris untuk data tanpa acuan;
    -- umum: daftar buatan pengguna (OPD, sekolah, pasar, ...).
    kind        TEXT NOT NULL CHECK (kind IN ('wilayah','tunggal','umum')),
    description TEXT,
    created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;

INSERT INTO ref_list (id, name, kind) VALUES
    (0, 'Tanpa acuan', 'tunggal'),
    (1, 'Wilayah', 'wilayah');

CREATE TABLE ref_unit_baru (
    id           INTEGER PRIMARY KEY,
    list_id      INTEGER NOT NULL DEFAULT 1 REFERENCES ref_list(id),
    code         TEXT,
    name         TEXT NOT NULL,
    -- Daftar umum: satu baris 'total' (induk) dan baris-baris 'item' di bawahnya.
    level        TEXT NOT NULL
                 CHECK (level IN ('provinsi','kabupaten','kecamatan','desa','total','item')),
    parent_id    INTEGER REFERENCES ref_unit(id),
    valid_from   TEXT,
    valid_to     TEXT,
    created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    village_type TEXT CHECK (village_type IN ('desa','kelurahan')),
    CHECK (valid_to IS NULL OR valid_from IS NULL OR valid_to >= valid_from),
    CHECK (parent_id IS NULL OR parent_id <> id),
    CHECK ((list_id = 1) = (level NOT IN ('total','item')))
) STRICT;

INSERT INTO ref_unit_baru
       (id, code, name, level, parent_id, valid_from, valid_to, created_at, village_type)
SELECT  id, code, name, level, parent_id, valid_from, valid_to, created_at, village_type
  FROM ref_unit;

DROP TABLE ref_unit;
ALTER TABLE ref_unit_baru RENAME TO ref_unit;

CREATE INDEX ix_ref_unit_parent ON ref_unit(parent_id);
CREATE INDEX ix_ref_unit_level  ON ref_unit(list_id, level);
CREATE UNIQUE INDEX ux_ref_unit_code
    ON ref_unit(list_id, code, COALESCE(valid_from, ''))
    WHERE code IS NOT NULL;
CREATE UNIQUE INDEX ux_ref_unit_total ON ref_unit(list_id) WHERE level = 'total';
CREATE UNIQUE INDEX ux_ref_unit_item  ON ref_unit(list_id, lower(name)) WHERE level = 'item';

-- Baris id = 0 dipakai semua dataset tanpa acuan (sama seperti dimension_value id = 0).
INSERT INTO ref_unit (id, list_id, name, level) VALUES (0, 0, 'Keseluruhan', 'total');

-- Dataset yang sudah ada memakai daftar Wilayah tingkat desa, sama seperti sebelumnya.
ALTER TABLE dataset ADD COLUMN list_id INTEGER NOT NULL DEFAULT 1 REFERENCES ref_list(id);
ALTER TABLE dataset ADD COLUMN row_level TEXT NOT NULL DEFAULT 'desa'
    CHECK (row_level IN ('desa','kecamatan','item','total'));

-- Nilai tidak boleh menempel ke baris dari daftar lain.
CREATE TRIGGER trg_obs_acuan_ins BEFORE INSERT ON observation
WHEN (SELECT list_id FROM ref_unit WHERE id = NEW.unit_id)
     <> (SELECT list_id FROM dataset WHERE id = NEW.dataset_id)
BEGIN
    SELECT RAISE(ABORT, 'Baris ini bukan bagian dari daftar acuan dataset.');
END;
