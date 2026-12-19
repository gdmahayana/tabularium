-- SPDX-License-Identifier: AGPL-3.0-only
-- 0009: Cara agregasi per variabel pembangun indikator, pergeseran periode, dan MS-Ind.
--
-- indicator_variable.aggregate:
--   sum        jumlah value_num di wilayah (perilaku lama, bawaan)
--   count      banyaknya unit dengan nilai terisi (penyebut rata-rata dan persentase)
--   count_text banyaknya unit dengan nilai teks sama dengan filter_text (mis. status 'Mandiri')
-- indicator_variable.period_offset: 0 = periode yang dihitung, -1 = tahun sebelumnya.
-- Hanya untuk periode tahunan; dipakai indikator perubahan antartahun.

ALTER TABLE indicator_variable ADD COLUMN aggregate TEXT NOT NULL DEFAULT 'sum'
    CHECK (aggregate IN ('sum','count','count_text'));
ALTER TABLE indicator_variable ADD COLUMN filter_text TEXT
    CHECK (filter_text IS NULL OR length(trim(filter_text)) > 0);
ALTER TABLE indicator_variable ADD COLUMN period_offset INTEGER NOT NULL DEFAULT 0
    CHECK (period_offset BETWEEN -10 AND 0);

-- Hasil berperiode P yang memakai data periode P + offset ikut usang saat data itu berubah.
CREATE TRIGGER trg_obs_stale_offset_ins AFTER INSERT ON observation
BEGIN
    UPDATE indicator_result SET is_stale = 1
    WHERE EXISTS (SELECT 1 FROM indicator_variable iv
                  WHERE iv.indicator_id = indicator_result.indicator_id
                    AND iv.variable_id = NEW.variable_id
                    AND iv.period_offset <> 0
                    AND indicator_result.period_value
                        = CAST(CAST(NEW.period_value AS INTEGER) - iv.period_offset AS TEXT));
END;

CREATE TRIGGER trg_obs_stale_offset_upd AFTER UPDATE ON observation
BEGIN
    UPDATE indicator_result SET is_stale = 1
    WHERE EXISTS (SELECT 1 FROM indicator_variable iv
                  WHERE iv.indicator_id = indicator_result.indicator_id
                    AND iv.variable_id IN (NEW.variable_id, OLD.variable_id)
                    AND iv.period_offset <> 0
                    AND indicator_result.period_value IN
                        (CAST(CAST(NEW.period_value AS INTEGER) - iv.period_offset AS TEXT),
                         CAST(CAST(OLD.period_value AS INTEGER) - iv.period_offset AS TEXT)));
END;

CREATE TRIGGER trg_obs_stale_offset_del AFTER DELETE ON observation
BEGIN
    UPDATE indicator_result SET is_stale = 1
    WHERE EXISTS (SELECT 1 FROM indicator_variable iv
                  WHERE iv.indicator_id = indicator_result.indicator_id
                    AND iv.variable_id = OLD.variable_id
                    AND iv.period_offset <> 0
                    AND indicator_result.period_value
                        = CAST(CAST(OLD.period_value AS INTEGER) - iv.period_offset AS TEXT));
END;

-- Metadata Statistik Indikator (MS-Ind), Peraturan BPS 5/2020. Nama, definisi, interpretasi,
-- satuan, dan rumus ada di tabel indicator; variabel pembangun di indicator_variable.
CREATE TABLE indicator_metadata (
    indicator_id                INTEGER PRIMARY KEY NOT NULL REFERENCES indicator(id),
    concept                     TEXT,
    method_text                 TEXT,   -- metode/rumus penghitungan dalam kalimat
    measure                     TEXT CHECK (measure IN
                                    ('jumlah','persentase','rasio','indeks','rata_rata','selisih')),
    presentation_classification TEXT,   -- klasifikasi penyajian
    is_composite                INTEGER NOT NULL DEFAULT 0 CHECK (is_composite IN (0,1)),
    builder_indicators          TEXT,   -- nama indikator pembangun (bila komposit)
    producing_activity          TEXT,   -- kegiatan penghasil (sementara teks, sebelum MS-Keg)
    estimation_level            TEXT,   -- level estimasi
    is_public                   INTEGER NOT NULL DEFAULT 1 CHECK (is_public IN (0,1)),
    legal_basis                 TEXT,
    updated_at                  TEXT NOT NULL
) STRICT;
