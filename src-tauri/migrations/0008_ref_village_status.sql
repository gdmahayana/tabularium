-- SPDX-License-Identifier: AGPL-3.0-only
-- 0008: Rujukan status kemajuan dan kemandirian desa (Indeks Desa).
--
-- Sumber: Permendesa PDTT 9/2024 tentang Indeks Desa, Pasal 26 dan Lampiran bagian 3
-- "Klasifikasi Status Indeks Desa". Batas bawah dan atas sama-sama termasuk (≤ ID ≤),
-- dua desimal, sesuai skor Indeks Desa yang ditetapkan Kepmendesa PDT tiap tahun.
-- Ambang berubah hanya lewat migrasi baru, karena itu UPDATE dan DELETE ditolak.

CREATE TABLE ref_village_status (
    code        TEXT PRIMARY KEY NOT NULL,
    name        TEXT NOT NULL UNIQUE,
    min_score   REAL NOT NULL,
    max_score   REAL NOT NULL,
    sort_order  INTEGER NOT NULL UNIQUE,
    legal_basis TEXT NOT NULL,
    CHECK (min_score >= 0 AND max_score <= 100 AND min_score < max_score)
) STRICT;

INSERT INTO ref_village_status (code, name, min_score, max_score, sort_order, legal_basis) VALUES
    ('sangat_tertinggal', 'Sangat Tertinggal',  0.00,  49.48, 1, 'Permendesa PDTT 9/2024 Pasal 26'),
    ('tertinggal',        'Tertinggal',        49.49,  57.38, 2, 'Permendesa PDTT 9/2024 Pasal 26'),
    ('berkembang',        'Berkembang',        57.39,  69.34, 3, 'Permendesa PDTT 9/2024 Pasal 26'),
    ('maju',              'Maju',              69.35,  79.62, 4, 'Permendesa PDTT 9/2024 Pasal 26'),
    ('mandiri',           'Mandiri',           79.63, 100.00, 5, 'Permendesa PDTT 9/2024 Pasal 26');

CREATE TRIGGER trg_ref_village_status_no_update
BEFORE UPDATE ON ref_village_status
BEGIN
    SELECT RAISE(ABORT, 'Ambang status desa hanya boleh diubah lewat migrasi baru.');
END;

CREATE TRIGGER trg_ref_village_status_no_delete
BEFORE DELETE ON ref_village_status
BEGIN
    SELECT RAISE(ABORT, 'Ambang status desa hanya boleh diubah lewat migrasi baru.');
END;
