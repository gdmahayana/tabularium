# Spesifikasi: status pemeriksaan per dataset-periode

- **PRD:** KF-01 sampai KF-06
- **ADR:** `docs/adr/0003-status-per-dataset-periode.md`
- **Status:** Diterapkan sebagian (migrasi 0010; gerbang validasi migrasi 0012; gerbang metadata dan paket migrasi 0013). Peninjau = Sekretaris DPMD (Walidata Pendukung); serah data = input ke portal (keputusan pengguna 17 Des 2026)

## Masalah sebelum migrasi 0010

- `dataset.status` ada (draft, diperiksa, terverifikasi, dipublikasikan), tetapi tidak ada perintah yang
  mengubahnya; `ubah_dataset` tidak menyentuh kolom itu. Status selalu `draft`.
- Status melekat pada dataset, padahal yang diperiksa dan diserahkan adalah data satu periode.
- `sdi_submission` menyimpan status kedua (disiapkan, diinput_draft, diajukan, diterima) per profil-periode.

## Status dan perpindahan

| Dari        | Ke         | Pelaku dicatat                       | Syarat                                                                                                                                          |
| ----------- | ---------- | ------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| (belum ada) | draf       | operator                             | Observasi pertama periode itu tersimpan, atau dibuat manual                                                                                     |
| draf        | diperiksa  | operator                             | Validasi terakhir tanpa galat; setiap peringatan punya catatan; metadata lengkap                                                                |
| diperiksa   | draf       | operator                             | Alasan wajib (ditolak peninjau / perlu perbaikan)                                                                                               |
| diperiksa   | disetujui  | Walidata Pendukung, dicatat operator | Nama, jabatan, tanggal, rujukan bukti                                                                                                           |
| disetujui   | diserahkan | operator                             | Paket serah data sudah dibuat untuk persetujuan terakhir; data sudah diinput ke portal; bukti input (tangkapan layar atau nomor laporan portal) |
| diserahkan  | diterima   | Walidata, dicatat operator           | Tanggal dan rujukan (tautan portal atau surat)                                                                                                  |
| diserahkan  | draf       | operator                             | Dikembalikan Walidata; alasan wajib; versi naik                                                                                                 |
| diterima    | draf       | operator                             | "Buka revisi"; alasan wajib; versi naik                                                                                                         |

Perpindahan lain ditolak dengan pesan berbahasa Indonesia yang menyebut langkah yang terlewat.

## Model data (migrasi 0010)

```sql
CREATE TABLE dataset_period (
    id            INTEGER PRIMARY KEY,
    dataset_id    INTEGER NOT NULL REFERENCES dataset(id),
    period_value  TEXT NOT NULL,
    version       INTEGER NOT NULL DEFAULT 1,
    status        TEXT NOT NULL DEFAULT 'draf'
                  CHECK (status IN ('draf','diperiksa','disetujui','diserahkan','diterima')),
    locked        INTEGER NOT NULL DEFAULT 0 CHECK (locked IN (0,1)),
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL,
    UNIQUE (dataset_id, period_value)
) STRICT;

CREATE TABLE dataset_period_transition (
    id                INTEGER PRIMARY KEY,
    dataset_period_id INTEGER NOT NULL REFERENCES dataset_period(id),
    version           INTEGER NOT NULL,
    from_status       TEXT,
    to_status         TEXT NOT NULL,
    reason            TEXT NOT NULL,
    actor_name        TEXT NOT NULL,
    actor_role        TEXT NOT NULL,   -- operator | walidata_pendukung | walidata
    actor_position    TEXT,            -- jabatan
    decided_at        TEXT NOT NULL,   -- tanggal keputusan (bukan tanggal dicatat)
    evidence_ref      TEXT,            -- nomor nota dinas, surat, tautan portal, atau path berkas
    batch_id          INTEGER REFERENCES batch(id),
    recorded_at       TEXT NOT NULL
) STRICT;
```

- Tabel transisi bersifat tambah-saja (trigger seperti `0002_audit_triggers.sql`) dan tetap menulis ke `audit_log`.
- Kunci (`locked = 1`) mulai `diserahkan`. Penulisan observasi untuk periode terkunci ditolak di Rust
  dan dijaga trigger.
- Versi: nilai versi lama dibaca dari `audit_log` per `batch_id`; snapshot penuh per versi dibahas di ADR-0003.

## Migrasi dari skema lama

- Untuk setiap pasangan (dataset, period_value) yang punya observasi, buat baris `dataset_period` berstatus `draf`.
- `dataset.status` dibiarkan untuk kompatibilitas, ditandai usang, lalu diganti `dataset.lifecycle`
  (`aktif`/`diarsipkan`) di migrasi berikutnya.
- `sdi_submission` dipetakan: `diajukan` → transisi `diserahkan`, `diterima` → `diterima`; status lain diabaikan.

## Antarmuka

- Lencana status di Katalog (per periode terakhir) dan di detail dataset (per periode).
- Tombol aksi sesuai status: "Tandai diperiksa", "Catat persetujuan", "Tandai diserahkan", "Catat diterima", "Buka revisi".
- Setiap aksi membuka dialog yang meminta alasan dan isian wajib.

Persetujuan memuat semua dataset dalam satu tabel. Tiap baris menyebut syarat langkah berikutnya
(`readiness_service`: galat, peringatan tanpa catatan, metadata, paket), dan tombolnya aktif setelah
semuanya terpenuhi. Daftar syarat ini hanya laporan; penolakan tetap di `pindah_tx`.

## Tes

- Property test: dari status mana pun, hanya perpindahan pada tabel di atas yang berhasil.
- Penulisan observasi periode terkunci gagal, baik lewat impor, input manual, maupun koreksi.
- Migrasi dari basis data contoh lama menghasilkan satu `dataset_period` per pasangan yang punya observasi.
