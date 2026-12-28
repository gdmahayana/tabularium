# Spesifikasi

Satu berkas singkat per modul/keputusan teknis. Kebutuhan produk ada di `docs/PRD.md`.

- `status-dataset-periode.md`: status pemeriksaan per dataset-periode, transisi, kunci, versi (PRD KF-01 sampai KF-06)
- `validasi-silang.md`: aturan validasi tersimpan, validasi silang, halaman Kualitas Data (KF-07 sampai KF-10)
- `dataset-umum.md`: apa yang diwakili satu baris (wilayah, daftar buatan, tanpa acuan), impor, dan isi langsung
- `daftar-acuan.md`: mengelola daftar, memperbarui dari berkas, menghubungkan daftar, dan rujukan wilayah nasional
- `impor-isian.md`: mengimpor dataset, variabel, indikator, aturan, widget, dan isian formulir lain dari satu berkas
- `baris-bebas.md`: data per barang atau kegiatan, impor ulang, rekap otomatis, dan pemeriksaannya
- `data-pribadi.md`: kolom pribadi, daftar pegawai, menghapus data seseorang, dan kelompok kecil
- `indikator-lintas-dataset.md`: variabel dari beberapa dataset, jumlah baris daftar acuan, dan mengganti cara hitung
- `perbaikan-data.md`: mengubah nilai tersimpan dengan alasan, jejak nilai lama, dan pembukaan revisi
- `metadata.md`: MS-Keg, MS-Var, MS-Ind, kaidah nama, rujukan Daftar Data (KF-11 sampai KF-14)
- `paket-serah-data.md`: isi paket, reprodusibilitas, profil isian portal DPMD (KF-05, KF-15, KF-16)
- `riwayat-perubahan.md`: daftar perubahan semua data, saringan, PDF, dan perlindungan data pribadi (KF-18)
- `arsip.md`: mengarsipkan dan memulihkan dataset serta indikator, ganti nama dataset, urutan variabel
- `navigasi-dan-tampilan.md`: susunan menu per siklus SDD dan fondasi komponen
- `indeks-desa.md`: dataset bawaan Indeks Desa, ambang status desa, Persentase Desa Mandiri
- `dasbor-dan-publikasi.md`: Beranda berwidget, halaman Indikator, publikasi PDF/PNG/CSV/HTML/XLSX untuk website
- `profil-instansi.md`: nama, daerah, jabatan penyetuju, dan kop instansi pemakai
- `pemasang.md`: membuat, memasang, dan memperbarui paket CachyOS/Arch dan Windows, menerbitkan versi, dan letak data pengguna

Rencana awal yang belum ditulis:

- `data-model-v0.md` (keputusannya ada di ADR-0001, ADR-0004, dan ADR-0005)
- `sidecar-protocol.md` (JSON-RPC via stdio, berversi)
- `expression-language.md` (bahasa formula indikator; ringkasannya di ADR-0002)
- `portal-profile.md` (skema Profil Portal)
