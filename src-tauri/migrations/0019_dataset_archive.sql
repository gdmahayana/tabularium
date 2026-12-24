-- SPDX-License-Identifier: AGPL-3.0-only
-- 0019: Dataset bisa diarsipkan. Spesifikasi: docs/spec/arsip.md.
--
-- Hanya menambah satu kolom kosong. Isi tabel lama tidak berubah dan tidak ada yang diarsipkan.

ALTER TABLE dataset ADD COLUMN archived_at TEXT;
