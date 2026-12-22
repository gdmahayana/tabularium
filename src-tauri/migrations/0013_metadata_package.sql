-- SPDX-License-Identifier: AGPL-3.0-only
-- 0013: Metadata MS-Keg, dataset, dan MS-Var (KF-11 sampai KF-14) serta paket serah data (KF-15).
-- Spesifikasi: docs/spec/metadata.md dan docs/spec/paket-serah-data.md
--
-- AREA BERISIKO (migrasi + audit): butuh tinjauan manusia.

-- Pilihan isian metadata. Disimpan sebagai data, bukan di kode, karena PP pelaksana UU 28/2026
-- (paling lambat 3 November 2027) akan merinci klaster dan klasifikasi.
CREATE TABLE ref_metadata_option (
    kind        TEXT NOT NULL CHECK (kind IN
                    ('klaster','klasifikasi','jenis_data','cara_pengumpulan','ukuran','singkatan')),
    code        TEXT NOT NULL,
    name        TEXT NOT NULL,
    description TEXT,          -- ukuran: awalan nama indikator, dipisah '|'; singkatan: kepanjangan
    legal_basis TEXT,
    sort_order  INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (kind, code)
) STRICT;

INSERT INTO ref_metadata_option (kind, code, name, description, legal_basis, sort_order) VALUES
    ('klaster','kependudukan','Kependudukan',NULL,'UU 28/2026 Pasal 23',1),
    ('klaster','sosial','Sosial',NULL,'UU 28/2026 Pasal 23',2),
    ('klaster','ekonomi','Ekonomi',NULL,'UU 28/2026 Pasal 23',3),
    ('klaster','fiskal','Fiskal',NULL,'UU 28/2026 Pasal 23',4),
    ('klaster','pertahanan_keamanan','Pertahanan dan keamanan',NULL,'UU 28/2026 Pasal 23',5),
    ('klaster','sda_lingkungan','Sumber daya alam dan lingkungan hidup',NULL,'UU 28/2026 Pasal 23',6),
    ('klaster','belum_ada','Belum ada klaster yang sesuai','Diusulkan di Forum Satu Data.',NULL,7),
    ('klasifikasi','terbuka','Terbuka','Dapat diakses dan digunakan publik secara luas.','UU 28/2026 Pasal 24',1),
    ('klasifikasi','terbatas','Terbatas','Hanya melalui otorisasi, misalnya data yang memuat nama orang.','UU 28/2026 Pasal 24',2),
    ('klasifikasi','tertutup','Tertutup','Rahasia, hanya untuk pihak yang berwenang.','UU 28/2026 Pasal 24',3),
    ('jenis_data','statistik','Data statistik',NULL,'UU 28/2026 Pasal 25',1),
    ('jenis_data','geospasial','Data geospasial',NULL,'UU 28/2026 Pasal 25',2),
    ('jenis_data','keuangan_negara','Data keuangan negara',NULL,'UU 28/2026 Pasal 25',3),
    ('jenis_data','kependudukan','Data kependudukan',NULL,'UU 28/2026 Pasal 25',4),
    ('jenis_data','administrasi','Data administrasi',NULL,'UU 28/2026 Pasal 25',5),
    ('jenis_data','lainnya','Data lainnya',NULL,'UU 28/2026 Pasal 25',6),
    ('cara_pengumpulan','kompilasi','Kompilasi produk administrasi',NULL,'Peraturan BPS 5/2020',1),
    ('cara_pengumpulan','pencacahan_lengkap','Pencacahan lengkap',NULL,'Peraturan BPS 5/2020',2),
    ('cara_pengumpulan','survei','Survei',NULL,'Peraturan BPS 5/2020',3),
    ('cara_pengumpulan','lainnya','Cara lain sesuai perkembangan teknologi',NULL,'Peraturan BPS 5/2020',4),
    ('ukuran','jumlah','Jumlah','Jumlah','Peraturan BPS 5/2020',1),
    ('ukuran','persentase','Persentase','Persentase','Peraturan BPS 5/2020',2),
    ('ukuran','rasio','Rasio','Rasio','Peraturan BPS 5/2020',3),
    ('ukuran','indeks','Indeks','Indeks|Nilai Indeks','Peraturan BPS 5/2020',4),
    ('ukuran','rata_rata','Rata-rata','Rata-rata','Peraturan BPS 5/2020',5),
    ('ukuran','selisih','Selisih','Selisih|Perubahan',NULL,6),
    ('ukuran','nilai','Nilai','Nilai',NULL,7),
    ('ukuran','skor','Skor','Skor',NULL,8),
    ('singkatan','ADD','ADD','Alokasi Dana Desa',NULL,1),
    ('singkatan','APBDes','APBDes','Anggaran Pendapatan dan Belanja Desa',NULL,2),
    ('singkatan','BLT','BLT','Bantuan Langsung Tunai',NULL,3),
    ('singkatan','BPD','BPD','Badan Permusyawaratan Desa',NULL,4),
    ('singkatan','BUMDes','BUMDes','Badan Usaha Milik Desa',NULL,5),
    ('singkatan','BUPDA','BUPDA','Baga Utsaha Padruwen Desa Adat',NULL,6),
    ('singkatan','DD','DD','Dana Desa',NULL,7),
    ('singkatan','DTSEN','DTSEN','Data Tunggal Sosial Ekonomi Nasional',NULL,8),
    ('singkatan','KK','KK','Kartu Keluarga',NULL,9),
    ('singkatan','LKD','LKD','Lembaga Kemasyarakatan Desa',NULL,10),
    ('singkatan','LPM','LPM','Lembaga Pemberdayaan Masyarakat',NULL,11),
    ('singkatan','PADes','PADes','Pendapatan Asli Desa',NULL,12),
    ('singkatan','PKK','PKK','Pemberdayaan dan Kesejahteraan Keluarga',NULL,13),
    ('singkatan','SiLPA','SiLPA','Sisa Lebih Pembiayaan Anggaran',NULL,14);

-- MS-Keg: kegiatan statistik yang memayungi satu atau lebih dataset.
CREATE TABLE statistical_activity (
    id                 INTEGER PRIMARY KEY,
    title              TEXT NOT NULL UNIQUE CHECK (length(trim(title)) > 0),
    activity_year      TEXT,      -- kosong = mengikuti tahun data
    collection_way     TEXT,      -- ref_metadata_option 'cara_pengumpulan'
    sector             TEXT,
    recommendation_no  TEXT,      -- nomor rekomendasi BPS, hanya untuk survei
    organizer          TEXT,
    organizer_address  TEXT,
    responsible_unit   TEXT,
    responsible_person TEXT,      -- jabatan penanggung jawab teknis
    background         TEXT,
    objective          TEXT,
    schedule           TEXT,
    frequency          TEXT,
    coverage_area      TEXT,
    collection_method  TEXT,
    collection_tool    TEXT,
    observation_unit   TEXT,
    quality_control    TEXT,
    presentation_level TEXT,
    release_plan       TEXT,
    archived_at        TEXT,
    created_at         TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    updated_at         TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;

-- Metadata tingkat dataset: penandaan UU 28/2026 (Pasal 23-25), isi metadata Pasal 53 ayat 2,
-- dan rujukan Daftar Data (KF-14).
CREATE TABLE dataset_metadata (
    dataset_id          INTEGER PRIMARY KEY NOT NULL REFERENCES dataset(id) ON DELETE CASCADE,
    activity_id         INTEGER REFERENCES statistical_activity(id),
    cluster             TEXT,
    access_class        TEXT,
    data_kind           TEXT,
    primary_producer    TEXT,     -- mis. pemerintah desa untuk Prodeskel, Siskeudes, SID (Pasal 36)
    compiler            TEXT,
    collection_time     TEXT,
    update_schedule     TEXT,
    data_list_year      TEXT,
    data_list_ba_number TEXT,
    data_list_ba_date   TEXT,
    updated_at          TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;

-- MS-Var di luar kolom tabel variable. Isian kosong diturunkan saat ekspor.
CREATE TABLE variable_metadata (
    variable_id    INTEGER PRIMARY KEY NOT NULL REFERENCES variable(id) ON DELETE CASCADE,
    alias          TEXT,
    selection_ref  TEXT,
    time_ref       TEXT,
    value_domain   TEXT,
    question_text  TEXT,
    is_public      TEXT CHECK (is_public IS NULL OR is_public IN ('1','0')),
    updated_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
) STRICT;

-- indicator_metadata dibuat ulang agar ukuran mengikuti ref_metadata_option (diperiksa di Rust),
-- karena CHECK lama tidak mengenal nilai dan skor.
CREATE TABLE indicator_metadata_baru (
    indicator_id                INTEGER PRIMARY KEY NOT NULL REFERENCES indicator(id),
    concept                     TEXT,
    method_text                 TEXT,
    measure                     TEXT,
    presentation_classification TEXT,
    is_composite                INTEGER NOT NULL DEFAULT 0 CHECK (is_composite IN (0,1)),
    builder_indicators          TEXT,
    producing_activity          TEXT,
    estimation_level            TEXT,
    is_public                   INTEGER NOT NULL DEFAULT 1 CHECK (is_public IN (0,1)),
    legal_basis                 TEXT,
    updated_at                  TEXT NOT NULL
) STRICT;
INSERT INTO indicator_metadata_baru
SELECT indicator_id, concept, method_text, measure, presentation_classification, is_composite,
       builder_indicators, producing_activity, estimation_level, is_public, legal_basis, updated_at
FROM indicator_metadata;
DROP TABLE indicator_metadata;
ALTER TABLE indicator_metadata_baru RENAME TO indicator_metadata;

-- Paket serah data yang pernah dibuat. Terikat pada persetujuan, bukan hanya versi, karena data
-- yang dikembalikan ke draf lalu disetujui lagi bisa bernomor versi sama. Tambah-saja.
CREATE TABLE data_package (
    id                     INTEGER PRIMARY KEY,
    dataset_period_id      INTEGER NOT NULL REFERENCES dataset_period(id),
    approval_transition_id INTEGER NOT NULL REFERENCES dataset_period_transition(id),
    data_version           INTEGER NOT NULL,
    folder                 TEXT NOT NULL,
    data_hash              TEXT NOT NULL,       -- SHA-256 data.csv
    manifest_json          TEXT NOT NULL,
    created_by             TEXT NOT NULL,
    created_at             TEXT NOT NULL
) STRICT;
CREATE INDEX ix_package_period ON data_package(dataset_period_id);

CREATE TRIGGER data_package_tolak_update BEFORE UPDATE ON data_package
BEGIN SELECT RAISE(ABORT, 'Riwayat paket tidak dapat diubah.'); END;
CREATE TRIGGER data_package_tolak_delete BEFORE DELETE ON data_package
BEGIN SELECT RAISE(ABORT, 'Riwayat paket tidak dapat dihapus.'); END;
