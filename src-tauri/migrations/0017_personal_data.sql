-- SPDX-License-Identifier: AGPL-3.0-only
-- 0017: Pelindungan data pribadi pada baris bebas. Spesifikasi: docs/spec/data-pribadi.md,
-- keputusan: docs/adr/0006-data-pribadi.md.
--
-- AREA BERISIKO (migrasi + audit): butuh tinjauan manusia. Hanya menambah kolom dan tabel, serta
-- mengganti satu trigger kunci; isi tabel yang ada tidak disentuh.

-- Isi kolom pribadi tidak ditulis ke audit dan tidak ikut keluar aplikasi.
ALTER TABLE record_column ADD COLUMN is_personal INTEGER NOT NULL DEFAULT 0 CHECK (is_personal IN (0,1));

-- Terisi bila data pribadinya sudah dihapus. Barisnya tetap ada supaya rekapnya tidak berubah.
ALTER TABLE record ADD COLUMN erased_at TEXT;

-- Bekal pembatalan impor terakhir untuk dataset yang memuat data pribadi. Berbeda dari audit, isinya
-- dihapus begitu periode itu berubah lagi, naik dari Draf, atau aplikasi dibuka ulang.
CREATE TABLE record_undo (
    id         INTEGER PRIMARY KEY,
    batch_id   INTEGER NOT NULL REFERENCES batch(id),
    dataset_id INTEGER NOT NULL REFERENCES dataset(id) ON DELETE CASCADE,
    period_value TEXT NOT NULL,
    record_id  INTEGER NOT NULL,
    action     TEXT NOT NULL CHECK (action IN ('create','update','delete')),
    old_json   TEXT,
    new_json   TEXT
) STRICT;
CREATE INDEX ix_record_undo_batch   ON record_undo(batch_id);
CREATE INDEX ix_record_undo_dataset ON record_undo(dataset_id, period_value);

-- Sama seperti 0016, dengan satu pengecualian: menghapus data pribadi seseorang tetap boleh pada
-- periode terkunci, karena baris rincian dan rekapnya tidak berubah.
DROP TRIGGER trg_record_kunci_upd;
CREATE TRIGGER trg_record_kunci_upd
BEFORE UPDATE OF dataset_id, period_value, unit_id, data_json ON record
WHEN EXISTS (SELECT 1 FROM dataset_period
             WHERE locked = 1
               AND ((dataset_id = OLD.dataset_id AND period_value = OLD.period_value)
                 OR (dataset_id = NEW.dataset_id AND period_value = NEW.period_value)))
 AND NOT (OLD.erased_at IS NULL AND NEW.erased_at IS NOT NULL
          AND NEW.dataset_id = OLD.dataset_id AND NEW.period_value = OLD.period_value
          AND NEW.unit_id = OLD.unit_id)
BEGIN
    SELECT RAISE(ABORT, 'Periode ini sudah diserahkan dan terkunci. Buka revisi dulu di Katalog.');
END;
