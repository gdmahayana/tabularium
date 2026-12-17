-- SPDX-License-Identifier: AGPL-3.0-only
-- 0007: Bedakan desa dan kelurahan.
-- Desa dan kelurahan berada di tingkat yang sama (level 'desa'); jenisnya disimpan
-- di kolom baru agar kode yang memakai level 'desa' tidak perlu berubah.
-- Isi awal diturunkan dari kode Kemendagri 10 digit: digit ke-7 '1' = kelurahan.

ALTER TABLE ref_unit ADD COLUMN village_type TEXT
    CHECK (village_type IN ('desa','kelurahan'));

UPDATE ref_unit
   SET village_type = CASE
         WHEN code GLOB '[0-9][0-9][0-9][0-9][0-9][0-9]1[0-9][0-9][0-9]' THEN 'kelurahan'
         ELSE 'desa'
       END
 WHERE level = 'desa';
