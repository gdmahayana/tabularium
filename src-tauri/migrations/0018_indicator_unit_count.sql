-- SPDX-License-Identifier: AGPL-3.0-only
-- 0018: Indikator bisa memakai banyaknya baris daftar acuan (jumlah desa, sekolah, OPD) sebagai
-- bilangan di rumusnya. Spesifikasi: docs/spec/indikator-lintas-dataset.md.
--
-- Tabel tersendiri, bukan indicator_variable, karena baris di sini tidak punya variabel. Tabel lama
-- dan isinya tidak berubah.

CREATE TABLE indicator_unit_count (
    indicator_id INTEGER NOT NULL REFERENCES indicator(id),
    alias        TEXT NOT NULL CHECK (length(trim(alias)) > 0),
    list_id      INTEGER NOT NULL REFERENCES ref_list(id),
    -- desa_kelurahan, desa, kelurahan, kecamatan: daftar wilayah; item: daftar buatan pengguna.
    unit_kind    TEXT NOT NULL
                 CHECK (unit_kind IN ('desa_kelurahan','desa','kelurahan','kecamatan','item')),
    PRIMARY KEY (indicator_id, alias)
) STRICT;
CREATE INDEX ix_induc_list ON indicator_unit_count(list_id);

-- Hasil ikut usang saat isi daftar yang dihitung berubah.
CREATE TRIGGER trg_ref_unit_stale_ins AFTER INSERT ON ref_unit
BEGIN
    UPDATE indicator_result SET is_stale = 1
    WHERE indicator_id IN (SELECT indicator_id FROM indicator_unit_count WHERE list_id = NEW.list_id);
END;

CREATE TRIGGER trg_ref_unit_stale_upd
AFTER UPDATE OF list_id, level, parent_id, valid_to, village_type, link_unit_id ON ref_unit
BEGIN
    UPDATE indicator_result SET is_stale = 1
    WHERE indicator_id IN (SELECT indicator_id FROM indicator_unit_count
                           WHERE list_id IN (NEW.list_id, OLD.list_id));
END;

CREATE TRIGGER trg_ref_unit_stale_del AFTER DELETE ON ref_unit
BEGIN
    UPDATE indicator_result SET is_stale = 1
    WHERE indicator_id IN (SELECT indicator_id FROM indicator_unit_count WHERE list_id = OLD.list_id);
END;
