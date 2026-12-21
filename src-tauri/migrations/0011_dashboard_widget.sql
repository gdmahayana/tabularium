-- SPDX-License-Identifier: AGPL-3.0-only
-- 0011: Widget dasbor Beranda yang dipilih operator.
-- Spesifikasi: docs/spec/dasbor-dan-publikasi.md
--
-- kind:  kartu (angka kabupaten), batang (per kecamatan), tren (antarperiode), tabel (per kecamatan)
-- size:  kecil (1/4 lebar), sedang (1/2), lebar (penuh)
-- indicator_ids: larik JSON id indikator. Kartu, batang, dan tren memakai satu indikator;
--                tabel boleh sampai 8 indikator (satu kolom per indikator).

CREATE TABLE dashboard_widget (
    id            INTEGER PRIMARY KEY,
    kind          TEXT NOT NULL CHECK (kind IN ('kartu','batang','tren','tabel')),
    title         TEXT,
    indicator_ids TEXT NOT NULL
                  CHECK (json_valid(indicator_ids)
                         AND json_type(indicator_ids) = 'array'
                         AND json_array_length(indicator_ids) BETWEEN 1 AND 8),
    size          TEXT NOT NULL DEFAULT 'sedang' CHECK (size IN ('kecil','sedang','lebar')),
    sort_order    INTEGER NOT NULL DEFAULT 0,
    created_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    updated_at    TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;
CREATE INDEX ix_dashboard_widget_order ON dashboard_widget(sort_order);
