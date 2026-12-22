-- SPDX-License-Identifier: AGPL-3.0-only
-- 0015: Daftar acuan bisa dihubungkan ke daftar lain (sekolah ke kecamatan), dan boleh ada lebih
-- dari satu daftar wilayah. Spesifikasi: docs/spec/daftar-acuan.md.
--
-- ref_unit dibangun ulang karena CHECK lama hanya mengizinkan tingkat wilayah di daftar 1. Id
-- setiap baris dipertahankan. Dijalankan dengan foreign_keys OFF (BANGUN_ULANG di migrations.rs);
-- relasi dan isi semua tabel dibandingkan sebelum commit.

DROP TRIGGER trg_obs_acuan_ins;

-- Daftar tujuan dan tingkat barisnya. Keduanya kosong bila daftar tidak dihubungkan.
ALTER TABLE ref_list ADD COLUMN link_list_id INTEGER REFERENCES ref_list(id);
ALTER TABLE ref_list ADD COLUMN link_level TEXT CHECK (link_level IN ('kecamatan','desa','item'));

CREATE TABLE ref_unit_baru (
    id           INTEGER PRIMARY KEY,
    list_id      INTEGER NOT NULL DEFAULT 1 REFERENCES ref_list(id),
    code         TEXT,
    name         TEXT NOT NULL,
    level        TEXT NOT NULL
                 CHECK (level IN ('provinsi','kabupaten','kecamatan','desa','total','item')),
    parent_id    INTEGER REFERENCES ref_unit(id),
    valid_from   TEXT,
    valid_to     TEXT,
    created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    village_type TEXT CHECK (village_type IN ('desa','kelurahan')),
    link_unit_id INTEGER REFERENCES ref_unit(id),
    CHECK (valid_to IS NULL OR valid_from IS NULL OR valid_to >= valid_from),
    CHECK (parent_id IS NULL OR parent_id <> id)
) STRICT;

INSERT INTO ref_unit_baru
       (id, list_id, code, name, level, parent_id, valid_from, valid_to, created_at, village_type)
SELECT  id, list_id, code, name, level, parent_id, valid_from, valid_to, created_at, village_type
  FROM ref_unit;

DROP TABLE ref_unit;
ALTER TABLE ref_unit_baru RENAME TO ref_unit;

CREATE INDEX ix_ref_unit_parent ON ref_unit(parent_id);
CREATE INDEX ix_ref_unit_level  ON ref_unit(list_id, level);
CREATE INDEX ix_ref_unit_link   ON ref_unit(link_unit_id) WHERE link_unit_id IS NOT NULL;
CREATE UNIQUE INDEX ux_ref_unit_code
    ON ref_unit(list_id, code, COALESCE(valid_from, ''))
    WHERE code IS NOT NULL;
CREATE UNIQUE INDEX ux_ref_unit_total ON ref_unit(list_id) WHERE level = 'total';
CREATE UNIQUE INDEX ux_ref_unit_item  ON ref_unit(list_id, lower(name)) WHERE level = 'item';

CREATE TRIGGER trg_obs_acuan_ins BEFORE INSERT ON observation
WHEN (SELECT list_id FROM ref_unit WHERE id = NEW.unit_id)
     <> (SELECT list_id FROM dataset WHERE id = NEW.dataset_id)
BEGIN
    SELECT RAISE(ABORT, 'Baris ini bukan bagian dari daftar acuan dataset.');
END;

-- Baris hanya bisa dihubungkan ke daftar tujuan yang dipilih untuk daftarnya.
CREATE TRIGGER trg_ref_unit_link BEFORE UPDATE OF link_unit_id ON ref_unit
WHEN NEW.link_unit_id IS NOT NULL
     AND (SELECT list_id FROM ref_unit WHERE id = NEW.link_unit_id)
         IS NOT (SELECT link_list_id FROM ref_list WHERE id = NEW.list_id)
BEGIN
    SELECT RAISE(ABORT, 'Baris hanya bisa dihubungkan ke daftar tujuannya.');
END;
