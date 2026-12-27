// SPDX-License-Identifier: AGPL-3.0-only
// Wrapper tipir untuk semua Tauri Commands.
// Seluruh akses ke backend melewati file ini.

import { invoke } from '@tauri-apps/api/core';

// ---- Tipe data (cermin dari models.rs) ----

export interface Dataset {
  id: number;
  name: string;
  description: string | null;
  domain: string | null;
  grain_desc: string | null;
  period_type: string;
  owner: string | null;
  source: string | null;
  status: string;
  created_at: string;
  updated_at: string;
  /** Daftar acuan barisnya: 0 = tanpa acuan, 1 = wilayah, lainnya buatan pengguna. */
  list_id: number;
  list_name: string;
  list_kind: JenisAcuan;
  row_level: 'desa' | 'kecamatan' | 'item' | 'total';
  /** bebas: satu baris satu barang atau kegiatan; daftar acuannya menentukan rincian rekap. */
  row_kind: 'acuan' | 'bebas';
  archived_at: string | null;
}

/** Identitas instansi pemakai aplikasi; isian yang kosong berupa teks kosong. */
export interface ProfilInstansi {
  name: string;
  short_name: string;
  region: string;
  approver_position: string;
  address: string;
  /** Gambar sebagai data URL. */
  logo: string;
  /** Tulisan kop khusus; kosong = disusun dari nama dan daerah. */
  letterhead_1: string;
  letterhead_2: string;
  publisher: string;
}

/** `is_saved` false: belum pernah diisi, `region` hanya usulan dari daftar wilayah. */
export interface ProfilTersimpan extends ProfilInstansi { is_saved: boolean }

export interface ItemArsip { id: number; name: string; archived_at: string }

/** Akibat mengarsipkan, ditunjukkan sebelum operator menyetujui. */
export interface DampakArsip { indikator: string[]; kolom_sdi: string[] }

export type TipeKolom = 'integer' | 'decimal' | 'text' | 'date' | 'boolean' | 'list';

/** Kolom dataset baris bebas. */
export interface Kolom {
  id: number;
  code: string;
  name: string;
  definition: string | null;
  data_type: TipeKolom;
  unit: string | null;
  list_id: number | null;
  list_level: string | null;
  list_name: string | null;
  role: 'key' | 'group' | null;
  is_required: boolean;
  /** Mengenali orang. Isinya tidak masuk riwayat dan tidak keluar aplikasi. */
  is_personal: boolean;
}

export interface KolomInput {
  id?: number;
  dataset_id: number;
  name: string;
  /** Nama kolom di berkas; bawaannya dari nama. */
  code?: string;
  definition?: string | null;
  data_type: string;
  unit?: string | null;
  list_id?: number | null;
  list_level?: string | null;
  is_required?: boolean;
  is_key?: boolean;
  is_personal?: boolean;
}

/** Isi satu periode dari berkas: `peta` memasangkan kolom berkas dengan id kolom dataset. */
export interface BerkasBaris {
  dataset_id: number;
  period_value: string;
  peta: [string, number][];
  rows: Record<string, unknown>[];
  nomor: number[];
}

export interface HasilBanding {
  baru: number;
  sama: number;
  jumlah_berubah: number;
  berubah: { sebutan: string; beda: { kolom: string; lama: string | null; baru: string | null }[] }[];
  jumlah_hilang: number;
  hilang: string[];
  jumlah_galat: number;
  galat: string[];
  nama_baru: { list_id: number; list_name: string; list_kind: JenisAcuan; nama: string[] }[];
  status: string | null;
}

export interface PilihanImpor {
  perbarui: boolean;
  hapus_hilang: boolean;
  alasan: string;
  buka_revisi: boolean;
}

export interface BarisData {
  id: number;
  sel: (string | number | null)[];
  isi: Record<string, string | number>;
  /** Data pribadinya sudah dihapus; tinggal bagian yang dihitung rekap. */
  terhapus: boolean;
}

export interface HalamanBaris {
  kolom: Kolom[];
  baris: BarisData[];
  cocok: number;
  total: number;
}

export interface RekapInput {
  dataset_id: number;
  name: string;
  unit?: string | null;
  measure: 'count' | 'sum';
  column_id?: number | null;
  filter_column_id?: number | null;
  filter_value?: string | null;
}

export interface Rekap extends Omit<RekapInput, 'dataset_id'> {
  variable_id: number;
  keterangan: string;
}

export type JenisAcuan = 'wilayah' | 'tunggal' | 'umum';

export interface DaftarAcuan {
  id: number;
  name: string;
  kind: JenisAcuan;
  jumlah: number;
  kecamatan: number;
  link_list_id: number | null;
  link_level: 'kecamatan' | 'desa' | 'item' | null;
  belum_terhubung: number;
  /** Banyaknya dataset yang memakai daftar ini. */
  dataset: number;
}

export interface BarisKelola {
  id: number;
  kode: string | null;
  nama: string;
  jenis: 'kecamatan' | 'desa' | 'kelurahan' | 'item';
  kecamatan: string | null;
  hubungan_id: number | null;
  hubungan: string | null;
  valid_to: string | null;
}

export interface BarisAcuanInput {
  list_id: number;
  id: number | null;
  kode: string;
  nama: string;
  hubungan_id: number | null;
  alasan: string;
}

export interface BedaAcuan {
  kunci: string;
  jenis: 'baru' | 'ubah' | 'aktif' | 'hilang';
  level: string;
  kode: string | null;
  nama: string;
  hubungan: string | null;
  kode_lama: string | null;
  nama_lama: string | null;
  hubungan_lama: string | null;
  punya_data: boolean;
}

export interface PilihanRujukan {
  kode: string;
  nama: string;
  kecamatan: number;
  desa: number;
  kelurahan: number;
}

export interface CocokAcuan {
  source_name: string;
  unit_id: number | null;
  unit_name: string | null;
  match_kind: 'persis' | 'normalisasi' | 'tidak_cocok';
}

export interface BuatDatasetInput {
  name: string;
  description?: string;
  domain?: string;
  grain_desc?: string;
  period_type: string;
  owner?: string;
  source?: string;
  list_id?: number;
  row_level?: string;
  row_kind?: 'acuan' | 'bebas';
  /** Sebutan satu baris bebas, misalnya "barang". */
  row_noun?: string;
  /** Susunan kolom siap pakai. */
  row_preset?: 'pegawai';
}

/** Satu lembar berkas sebelum diimpor. */
export interface InfoSheet {
  /** Urutan lembar di berkas. */
  index: number;
  columns: string[];
  row_count: number;
  preview: Record<string, unknown>[];
  /** Judul kolom seperti tertulis di berkas. */
  labels: Record<string, string>;
  /** Baris jumlah dan catatan kaki yang tidak ikut dibaca. */
  skipped: string[];
}

export interface UbahDatasetInput {
  name?: string;
  description?: string;
  domain?: string;
  grain_desc?: string;
  period_type?: string;
  owner?: string;
  source?: string;
  reason?: string;
}

export interface Variable {
  id: number;
  dataset_id: number;
  name: string;
  code: string;
  concept: string | null;
  definition: string | null;
  data_type: string;
  unit: string | null;
  is_required: boolean;
  sort_order: number;
  archived_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface BuatVariableInput {
  dataset_id: number;
  name: string;
  code: string;
  concept?: string;
  definition?: string;
  data_type: string;
  unit?: string;
  is_required?: boolean;
}

export interface SaringanRiwayat {
  dataset_id: number | null;
  jenis: '' | 'data' | 'status' | 'struktur' | 'acuan';
  /** Batas waktu UTC; `sampai` tidak termasuk. */
  dari: string | null;
  sampai: string | null;
}

/** Satu kejadian, misalnya satu impor, yang bisa terdiri dari ratusan catatan. */
export interface Peristiwa {
  id: number;
  id_awal: number;
  kunci: string;
  waktu: string;
  judul: string;
  objek: string | null;
  periode: string | null;
  jumlah: string | null;
  alasan: string | null;
  oleh: string;
  dibatalkan: boolean;
  isi_ditutup: boolean;
}

export interface BarisRincian {
  objek: string;
  aksi: string;
  kolom: string | null;
  lama: string | null;
  baru: string | null;
}

export interface RincianPeristiwa {
  baris: BarisRincian[];
  sisa: number;
  isi_ditutup: boolean;
  ada_terhapus: boolean;
}

export interface Label {
  id: number;
  name: string;
  description: string | null;
}

export interface RefUnit {
  id: number;
  code: string | null;
  name: string;
  level: string;
  parent_id: number | null;
  /** Hanya untuk level 'desa': 'desa' atau 'kelurahan'. */
  village_type: 'desa' | 'kelurahan' | null;
}


// ---- Tipe impor ----
export interface IsuValidasi {
  row_no: number | null;
  unit_ref: string | null;
  severity: string;
  message: string;
}
export interface HasilValidasi {
  result: string;
  run_id: number;
  issues: IsuValidasi[];
}
export interface NilaiBerbeda {
  variable_id: number;
  unit_id: number;
  unit_name: string;
  lama: string | null;
  value_num: number | null;
  value_text: string | null;
}
export interface HasilKomit {
  batch_id: number;
  inserted: number;
  skipped: number;
  /** Nilai di berkas yang berbeda dari yang tersimpan; tidak ditimpa, ditawarkan sebagai perbaikan. */
  berbeda: NilaiBerbeda[];
  /** Banyaknya pasangan indikator-periode yang dihitung otomatis setelah impor. */
  indikator_dihitung?: number;
}

// ---- Impor ----
// ---- Dataset ----

// ---- Tipe Tahap 3 ----

export interface IndicatorVariabel {
  variable_id: number;
  alias: string;
  /** 'sum' (bawaan), 'count', atau 'count_text'. */
  aggregate?: string;
  /** Teks yang dihitung untuk 'count_text', mis. 'Mandiri'. */
  filter_text?: string | null;
  /** 0 = periode yang dihitung, -1 = tahun sebelumnya. */
  period_offset?: number;
}

/** Metadata Statistik Indikator (MS-Ind), Peraturan BPS 5/2020. */
export interface IndicatorMetadata {
  concept: string | null;
  method_text: string | null;
  measure: string | null;
  presentation_classification: string | null;
  is_composite: boolean;
  builder_indicators: string | null;
  producing_activity: string | null;
  estimation_level: string | null;
  is_public: boolean;
  legal_basis: string | null;
}

/** Banyaknya baris daftar acuan yang dipakai di rumus, misalnya jumlah desa per kecamatan. */
export interface HitungAcuan {
  alias: string;
  list_id: number;
  /** 'desa_kelurahan', 'desa', 'kelurahan', 'kecamatan' (wilayah), atau 'item' (daftar buatan). */
  unit_kind: string;
}

export interface PilihanHitung {
  list_id: number;
  list_name: string;
  unit_kind: string;
  label: string;
  /** Banyaknya baris yang berlaku sekarang di seluruh daftar. */
  jumlah: number;
}

export interface IndicatorInput {
  code: string;
  name: string;
  definition?: string;
  interpretation?: string;
  unit?: string;
  formula: string;
  aggregation_rule?: string;
  variables: IndicatorVariabel[];
  unit_counts: HitungAcuan[];
}

export interface Indicator {
  id: number;
  code: string;
  name: string;
  definition: string | null;
  interpretation: string | null;
  unit: string | null;
  formula: string;
  aggregation_rule: string;
  method_version: number;
  archived_at: string | null;
  created_at: string;
  updated_at: string;
  variables: IndicatorVariabel[];
  unit_counts: HitungAcuan[];
}

export interface HasilIndikator {
  indicator_id: number;
  region_id: number;
  region_name: string;
  region_level: string;
  period_value: string;
  value_num: number | null;
  value_status: string;
  is_stale: boolean;
  method_version: number;
  computed_at: string;
}

export interface LabelItem {
  id: number;
  name: string;
  description: string | null;
}

export interface MappingInput {
  profile_id: string;
  bidang: string;
  sub_bidang: string;
  kategori: string;
  judul_kolom: string;
  satuan_unit: string;
  source_type: string;
  source_ref: string;
  aggregation: string;
  unit_factor?: number;
}

export interface Mapping extends MappingInput {
  id: number;
  unit_factor: number;
  created_at: string;
  updated_at: string;
}

export interface TandaiSelInput {
  profile_id: string;
  period_value: string;
  bidang: string;
  sub_bidang: string;
  kategori: string;
  judul_kolom: string;
  nilai_saat_input?: number;
  catatan?: string;
  operator: string;
}

export interface SelLembar {
  profile_id: string;
  period_value: string;
  bidang: string;
  sub_bidang: string;
  kategori: string;
  judul_kolom: string;
  satuan_unit: string;
  source_type: string;
  source_ref: string;
  aggregation: string;
  unit_factor: number;
  nilai: number | null;
  nilai_tampil: string | null;
  value_status: string;
  is_stale: boolean;
  sudah_diinput: boolean;
  perlu_diperbarui: boolean;
  input_at: string | null;
  catatan: string | null;
}

export interface RingkasanLembar {
  total_sel: number;
  sudah_diinput: number;
  perlu_diperbarui: number;
  belum_diinput: number;
  nilai_kosong: number;
}

export interface SubmissionInput {
  profile_id: string;
  period_value: string;
  status: string;
  catatan?: string;
  bukti_ref?: string;
  operator: string;
}

export interface Submission {
  id: number;
  profile_id: string;
  period_value: string;
  status: string;
  catatan: string | null;
  bukti_ref: string | null;
  operator: string;
  created_at: string;
  updated_at: string;
}

export interface EntitasSektoral {
  dataset_ids: number[];
  variable_ids: number[];
  indicator_ids: number[];
}
// ---- Indeks Desa (cermin dari database/indeks_desa.rs) ----

export interface StatusDesa {
  code: string;
  name: string;
  min_score: number;
  max_score: number;
  sort_order: number;
  legal_basis: string;
}

export interface JumlahStatus {
  code: string;
  name: string;
  jumlah: number;
  persen: number | null;
}

export interface RingkasanStatus {
  period: string;
  region_id: number;
  jumlah_desa: number;
  jumlah_berstatus: number;
  tanpa_status: number;
  status_tidak_dikenal: number;
  per_status: JumlahStatus[];
}

export interface StatusTidakSesuai {
  unit_id: number;
  nama_desa: string;
  skor: number | null;
  status_tercatat: string | null;
  status_menurut_skor: string | null;
  keterangan: string;
}

// ---- Status per dataset-periode (dataset_period_service.rs) ----

export interface DatasetPeriod {
  id: number;
  dataset_id: number;
  period_value: string;
  version: number;
  status: string;
  locked: boolean;
  updated_at: string;
}

export interface Transisi {
  id: number;
  version: number;
  from_status: string | null;
  to_status: string;
  reason: string;
  actor_name: string;
  actor_role: string;
  actor_position: string | null;
  decided_at: string;
  evidence_ref: string | null;
  recorded_at: string;
}

export interface PindahStatusInput {
  dataset_id: number;
  period_value: string;
  to_status: string;
  reason: string;
  actor_name?: string | null;
  actor_position?: string | null;
  decided_at?: string | null;
  evidence_ref?: string | null;
}

// ---- Dasbor Beranda (dashboard_service.rs) ----

export type JenisWidget = 'kartu' | 'batang' | 'tren' | 'tabel';
export type UkuranWidget = 'kecil' | 'sedang' | 'lebar';

export interface WidgetInput {
  kind: JenisWidget;
  title: string | null;
  indicator_ids: number[];
  size: UkuranWidget;
}

export interface Widget extends WidgetInput {
  id: number;
  sort_order: number;
}

export interface IndikatorWidget {
  id: number;
  code: string;
  name: string;
  unit: string | null;
  measure: string | null;
  rpjmd: boolean;
  is_public: boolean;
}

export interface BarisWilayah {
  region_id: number;
  name: string;
  nilai: (number | null)[];
}

export interface DataWidget {
  widget: Widget;
  indikator: IndikatorWidget[];
  /** Nilai seluruh daftar acuan: kabupaten, "Semua OPD", atau satu-satunya nilai. */
  total: BarisWilayah | null;
  /** Sebutan baris rincian ("kecamatan", "OPD"); null bila datanya tanpa acuan. */
  rincian_label: string | null;
  periode_sebelumnya: string | null;
  sebelumnya: BarisWilayah | null;
  rincian: BarisWilayah[];
  tren: { period: string; nilai: number | null }[][];
  status: string | null;
  boleh_publikasi: boolean;
  /** Klasifikasi datanya terbatas atau tertutup. */
  dibatasi: boolean;
  dataset_ids: number[];
  sumber: string[];
  diimpor_pada: string | null;
  usang: boolean;
  belum_dihitung: boolean;
  temuan: string[];
}

export interface KesiapanDataset {
  dataset_id: number;
  name: string;
  status: string | null;
  sumber: string | null;
  diimpor_pada: string | null;
  temuan: string[];
  /** Periode yang punya data di dataset ini, dari yang terlama. */
  periode: string[];
}

export interface DataBeranda {
  periode: string[];
  period: string | null;
  widgets: DataWidget[];
  kesiapan: KesiapanDataset[];
}

export interface BerkasPublikasi {
  nama: string;
  teks?: string;
  bytes?: number[];
}

export interface LembarXlsx {
  name: string;
  title?: string;
  notes?: string[];
  columns: string[];
  rows: (string | number | null)[][];
}

// ---- Kualitas data (quality_service.rs) ----

export type JenisAturan =
  | 'coverage' | 'cross_check' | 'sum_equals' | 'ratio_bound'
  | 'village_status' | 'completeness' | 'validity' | 'period_change';

export interface Aturan {
  id: number;
  dataset_id: number;
  kind: JenisAturan;
  variable_id: number | null;
  params: Record<string, unknown>;
  severity: 'warning' | 'fail';
  version: number;
  active: boolean;
  origin: 'standar' | 'pengguna';
  judul: string;
}

export interface AturanInput {
  id: number | null;
  dataset_id: number;
  kind: JenisAturan;
  variable_id: number | null;
  params: Record<string, unknown>;
  severity: 'warning' | 'fail';
  reason: string | null;
}

export interface Temuan {
  key: string;
  rule_id: number;
  rule_version: number;
  kind: JenisAturan;
  judul_aturan: string;
  severity: 'warning' | 'fail';
  unit_id: number | null;
  unit_name: string | null;
  unit_level: string | null;
  variable_ids: number[];
  message: string;
  note: string | null;
}

export interface HasilPeriksa {
  periode: DatasetPeriod;
  ada_data: boolean;
  galat: number;
  peringatan: number;
  tanpa_catatan: number;
  /** Bagian metadata wajib yang belum lengkap. */
  metadata_kurang: number;
  siap: boolean;
  temuan: Temuan[];
}

// ---- Metadata (metadata_service.rs) ----

export type JenisPilihan =
  | 'klaster' | 'klasifikasi' | 'jenis_data' | 'cara_pengumpulan' | 'ukuran' | 'singkatan';

export interface PilihanMetadata {
  kind: JenisPilihan;
  code: string;
  name: string;
  description: string | null;
  legal_basis: string | null;
}

export interface Kegiatan {
  id: number | null;
  title: string;
  activity_year: string | null;
  collection_way: string | null;
  sector: string | null;
  recommendation_no: string | null;
  organizer: string | null;
  organizer_address: string | null;
  responsible_unit: string | null;
  responsible_person: string | null;
  background: string | null;
  objective: string | null;
  schedule: string | null;
  frequency: string | null;
  coverage_area: string | null;
  collection_method: string | null;
  collection_tool: string | null;
  observation_unit: string | null;
  quality_control: string | null;
  presentation_level: string | null;
  release_plan: string | null;
  datasets: string[];
  kurang: string[];
}

export interface MetadataDataset {
  dataset_id: number;
  activity_id: number | null;
  cluster: string | null;
  access_class: string | null;
  data_kind: string | null;
  primary_producer: string | null;
  compiler: string | null;
  collection_time: string | null;
  update_schedule: string | null;
  data_list_year: string | null;
  data_list_ba_number: string | null;
  data_list_ba_date: string | null;
  source: string | null;
}

export interface MetadataVariabel {
  variable_id: number;
  name: string;
  code: string;
  data_type: string;
  concept: string | null;
  definition: string | null;
  unit: string | null;
  alias: string | null;
  selection_ref: string | null;
  time_ref: string | null;
  value_domain: string | null;
  question_text: string | null;
  is_public: boolean;
}

export interface KekuranganMetadata {
  bagian: 'dataset' | 'kegiatan' | 'variabel' | 'indikator';
  id: number | null;
  nama: string;
  isian: string[];
}

export interface KelengkapanMetadata {
  lengkap: boolean;
  kekurangan: KekuranganMetadata[];
  saran: string[];
}

// ---- Syarat langkah berikutnya (readiness_service.rs) ----

export interface SyaratPeriode {
  periode: DatasetPeriod;
  dataset_name: string;
  /** Galat, catatan, dan metadata hanya diperiksa selama draf. */
  ada_data: boolean;
  galat: number;
  tanpa_catatan: number;
  metadata: KekuranganMetadata[];
  /** Paket serah data untuk persetujuan terakhir sudah dibuat. */
  paket_ada: boolean;
}

// ---- Paket serah data (package_service.rs) ----

export interface PeriodePaket {
  dataset_name: string;
  periode: DatasetPeriod;
  metadata_kurang: number;
  dibatasi: boolean;
  /** Kelompok rekap yang terlalu kecil pada data pribadi. */
  rekap_kecil: string[];
  paket: { folder: string; data_version: number; created_at: string } | null;
}

export interface HasilPaket {
  folder: string;
  berkas: { nama: string; sha256: string; ukuran: number }[];
}

// ---- Perbaikan data (correction_service.rs) ----

export type StatusNilai = 'terisi' | 'kosong' | 'tidak_berlaku' | 'tidak_diketahui';

export interface ItemPerbaikan {
  variable_id: number;
  unit_id: number;
  value_status: StatusNilai;
  value_num: number | null;
  value_text: string | null;
}

export interface PerbaikanInput {
  dataset_id: number;
  period_value: string;
  reason: string;
  evidence_ref: string | null;
  items: ItemPerbaikan[];
  buka_revisi: boolean;
}

export interface HasilPerbaikan {
  diubah: number;
  status_sebelumnya: string;
  version: number;
}

export interface Perbaikan {
  id: number;
  data_version: number;
  from_status: string;
  reason: string;
  evidence_ref: string | null;
  corrected_by: string;
  corrected_at: string;
  items: {
    unit_name: string;
    variable_name: string;
    old_status: string | null;
    old_value: string | null;
    new_status: string;
    new_value: string | null;
  }[];
}

export interface SelTersimpan {
  status: StatusNilai;
  nilai: string | number | null;
}

export interface VariabelTabel {
  id: number;
  name: string;
  data_type: string;
  unit: string | null;
}

export interface BarisTabel {
  unit_id: number;
  unit_name: string;
  unit_level: string;
  induk: string | null;
  /** Kunci = id variabel. Tidak ada kunci = belum ada nilai. */
  nilai: Record<string, SelTersimpan>;
}

export interface TabelPerbaikan {
  variabel: VariabelTabel[];
  baris: BarisTabel[];
}

/** Akibat mengubah indikator (docs/spec/indikator-lintas-dataset.md). */
export interface DampakIndikator {
  metode_berubah: boolean;
  periode: DampakPeriode[];
}
export interface DampakPeriode {
  period: string;
  /** Hasil keseluruhan sebelum dan sesudah. */
  lama: number | null;
  baru: number | null;
  /** Banyaknya wilayah atau baris acuan yang hasilnya berbeda. */
  berubah: number;
  status: string | null;
}

/** Satu isian dari berkas impor (docs/spec/impor-isian.md). */
export interface ItemIsian {
  lembar: string;
  baris: number;
  nama: string;
  status: 'baru' | 'dilengkapi' | 'ada' | 'galat';
  pesan: string | null;
}
export interface HasilIsian {
  items: ItemIsian[];
  catatan: string[];
}

export const api = {
  dataset: {
    buat:   (input: BuatDatasetInput)              => invoke<Dataset>('cmd_buat_dataset', { input }),
    ambil:  (id: number)                           => invoke<Dataset>('cmd_ambil_dataset', { id }),
    daftar: ()                                     => invoke<Dataset[]>('cmd_daftar_dataset'),
    ubah:   (id: number, input: UbahDatasetInput)  => invoke<Dataset>('cmd_ubah_dataset', { id, input }),
    hapus:  (id: number)                           => invoke<void>('cmd_hapus_dataset', { id }),
    /** Ditolak bila dipakai indikator lintas dataset. */
    dampakArsip: (id: number)                      => invoke<DampakArsip>('cmd_dampak_arsip_dataset', { id }),
    arsipkan:  (id: number)                        => invoke<void>('cmd_arsipkan_dataset', { id }),
    pulihkan:  (id: number)                        => invoke<void>('cmd_pulihkan_dataset', { id }),
  },
  arsip: {
    daftar: () => invoke<{ dataset: ItemArsip[]; indikator: ItemArsip[] }>('cmd_daftar_arsip'),
  },
  variable: {
    buat:      (input: BuatVariableInput)          => invoke<Variable>('cmd_buat_variable', { input }),
    daftar:    (datasetId: number)                 => invoke<Variable[]>('cmd_daftar_variable', { datasetId }),
    arsipkan:  (id: number)                        => invoke<void>('cmd_arsipkan_variable', { id }),
    aturUrutan: (datasetId: number, urutanId: number[]) =>
      invoke<void>('cmd_atur_urutan_variable', { datasetId, urutanId }),
  },
  riwayat: {
    daftar: (saringan: SaringanRiwayat, sebelum?: number) =>
      invoke<{ peristiwa: Peristiwa[]; masih_ada: boolean }>('cmd_riwayat_perubahan', { saringan, sebelum }),
    rincian: (p: Peristiwa) =>
      invoke<RincianPeristiwa>('cmd_rincian_perubahan', { idAwal: p.id_awal, id: p.id, kunci: p.kunci }),
    /** Mengembalikan jumlah perubahan yang tercetak. */
    cetak: (saringan: SaringanRiwayat, keterangan: [string, string][], zona: { menit: number; nama: string }, path: string) =>
      invoke<number>('cmd_cetak_riwayat', { saringan, keterangan, zona, path }),
  },
  label: {
    daftar:        ()                              => invoke<Label[]>('cmd_daftar_label'),
    tambahDataset: (dataset_id: number, label_id: number) =>
      invoke<void>('cmd_tambah_label_dataset', { datasetId: dataset_id, labelId: label_id }),
    hapusDataset:  (dataset_id: number, label_id: number) =>
      invoke<void>('cmd_hapus_label_dataset', { datasetId: dataset_id, labelId: label_id }),
    daftarDataset: (datasetId: number)            => invoke<Label[]>('cmd_label_dataset', { datasetId }),
  },
  unit: {
    daftar: (level: string)    => invoke<RefUnit[]>('cmd_daftar_unit', { level }),
    anak:   (parentId: number)  => invoke<RefUnit[]>('cmd_daftar_anak_unit', { parentId }),
  },
  profil: {
    ambil:  ()                      => invoke<ProfilTersimpan>('cmd_profil_instansi'),
    simpan: (input: ProfilInstansi) => invoke<void>('cmd_simpan_profil_instansi', { input }),
  },
  backup: {
    buat:   ()                   => invoke<string>('cmd_buat_backup'),
    daftar: ()                   => invoke<string[]>('cmd_daftar_backup'),
    restore:(backupPath: string)  => invoke<void>('cmd_restore_backup', { backupPath }),
  },

  indicator: {
    buat:          (input: IndicatorInput)           => invoke<number>('cmd_buat_indicator', { input }),
    ambil:         (id: number)                      => invoke<Indicator>('cmd_ambil_indicator', { id }),
    daftar:        ()                                => invoke<Indicator[]>('cmd_daftar_indicator'),
    /** Alasan wajib bila cara hitungnya berubah. */
    ubah:          (id: number, input: IndicatorInput, alasan: string | null) =>
      invoke<void>('cmd_ubah_indicator', { id, input, alasan }),
    /** Periode yang hasilnya akan berubah; belum ada yang tersimpan. */
    dampak:        (id: number, input: IndicatorInput) => invoke<DampakIndikator>('cmd_dampak_indicator', { id, input }),
    arsipkan:      (id: number)                      => invoke<void>('cmd_arsipkan_indicator', { id }),
    dampakArsip:   (id: number)                      => invoke<DampakArsip>('cmd_dampak_arsip_indikator', { id }),
    pulihkan:      (id: number)                      => invoke<void>('cmd_pulihkan_indikator', { id }),
    hitung:        (indicatorId: number, period: string) => invoke<number>('cmd_hitung_indicator', { indicatorId, period }),
    hasil:         (indicatorId: number, period: string) => invoke<HasilIndikator[]>('cmd_hasil_indicator', { indicatorId, period }),
    jumlahUsang:   ()                                => invoke<number>('cmd_jumlah_usang'),
    metadata:      (indicatorId: number)             => invoke<IndicatorMetadata | null>('cmd_ambil_metadata_indicator', { indicatorId }),
    hitungUlang:   ()                                => invoke<number>('cmd_hitung_ulang_usang'),
    hitungSemua:   ()                                => invoke<number>('cmd_hitung_semua_indikator'),
    simpanMetadata:(indicatorId: number, metadata: IndicatorMetadata) =>
      invoke<void>('cmd_simpan_metadata_indicator', { indicatorId, metadata }),
  },
  periode: {
    daftar:  (datasetId: number)          => invoke<DatasetPeriod[]>('cmd_daftar_periode_dataset', { datasetId }),
    /** Syarat langkah berikutnya semua dataset, atau satu dataset. */
    syarat:  (datasetId?: number | null)  => invoke<SyaratPeriode[]>('cmd_syarat_periode', { datasetId: datasetId ?? null }),
    riwayat: (datasetPeriodId: number)    => invoke<Transisi[]>('cmd_riwayat_status_periode', { datasetPeriodId }),
    pindah:  (input: PindahStatusInput)   => invoke<DatasetPeriod>('cmd_pindah_status_periode', { input }),
  },
  kualitas: {
    periksa:       (datasetId: number, periodValue: string) =>
      invoke<HasilPeriksa>('cmd_periksa_kualitas', { datasetId, periodValue }),
    simpanCatatan: (datasetId: number, periodValue: string, keys: string[], note: string) =>
      invoke<void>('cmd_simpan_catatan_temuan', { datasetId, periodValue, keys, note }),
    aturan:        (datasetId: number)              => invoke<Aturan[]>('cmd_daftar_aturan', { datasetId }),
    simpanAturan:  (input: AturanInput)             => invoke<number>('cmd_simpan_aturan', { input }),
    aturAktif:     (id: number, active: boolean, reason: string) =>
      invoke<void>('cmd_atur_aturan_aktif', { id, active, reason }),
    hapusAturan:   (id: number, reason: string)     => invoke<void>('cmd_hapus_aturan', { id, reason }),
  },
  metadata: {
    pilihan:        ()                              => invoke<PilihanMetadata[]>('cmd_pilihan_metadata'),
    kegiatan:       ()                              => invoke<Kegiatan[]>('cmd_daftar_kegiatan'),
    simpanKegiatan: (input: Kegiatan)               => invoke<number>('cmd_simpan_kegiatan', { input }),
    arsipkanKegiatan: (id: number)                  => invoke<void>('cmd_arsipkan_kegiatan', { id }),
    dataset:        (datasetId: number)             => invoke<MetadataDataset>('cmd_ambil_metadata_dataset', { datasetId }),
    simpanDataset:  (input: MetadataDataset)        => invoke<void>('cmd_simpan_metadata_dataset', { input }),
    variabel:       (datasetId: number)             => invoke<MetadataVariabel[]>('cmd_metadata_variabel', { datasetId }),
    simpanVariabel: (input: MetadataVariabel)       => invoke<void>('cmd_simpan_metadata_variabel', { input }),
    kelengkapan:    (datasetId: number)             => invoke<KelengkapanMetadata>('cmd_kelengkapan_metadata', { datasetId }),
  },
  paket: {
    daftar: ()                                      => invoke<PeriodePaket[]>('cmd_daftar_paket'),
    buat:   (datasetId: number, periodValue: string, folder: string) =>
      invoke<HasilPaket>('cmd_buat_paket', { datasetId, periodValue, folder }),
  },
  perbaikan: {
    tabel:   (datasetId: number, periodValue: string) =>
      invoke<TabelPerbaikan>('cmd_tabel_perbaikan', { datasetId, periodValue }),
    simpan:  (input: PerbaikanInput)                => invoke<HasilPerbaikan>('cmd_simpan_perbaikan', { input }),
    riwayat: (datasetId: number, periodValue: string) =>
      invoke<Perbaikan[]>('cmd_riwayat_perbaikan', { datasetId, periodValue }),
  },
  beranda: {
    data:     (period?: string | null)            => invoke<DataBeranda>('cmd_data_beranda', { period: period ?? null }),
    tambah:   (input: WidgetInput)                => invoke<number>('cmd_tambah_widget', { input }),
    ubah:     (id: number, input: WidgetInput)    => invoke<void>('cmd_ubah_widget', { id, input }),
    hapus:    (id: number)                        => invoke<void>('cmd_hapus_widget', { id }),
    urutkan:  (ids: number[])                     => invoke<void>('cmd_urutkan_widget', { ids }),
  },
  publikasi: {
    tulis: (folder: string, namaFolder: string, period: string, widgetIds: number[],
            berkas: BerkasPublikasi[], xlsx: { nama: string; lembar: LembarXlsx[] } | null) =>
      invoke<string>('cmd_tulis_publikasi', { folder, namaFolder, period, widgetIds, berkas, xlsx }),
  },
  labelItem: {
    semua:             ()                            => invoke<LabelItem[]>('cmd_daftar_semua_label'),
    beriVariabel:      (variableId: number, labelName: string) => invoke<void>('cmd_beri_label_variabel', { variableId, labelName }),
    cabutVariabel:     (variableId: number, labelName: string) => invoke<void>('cmd_cabut_label_variabel', { variableId, labelName }),
    daftarVariabel:    (variableId: number)          => invoke<LabelItem[]>('cmd_label_variabel', { variableId }),
    beriIndikator:     (indicatorId: number, labelName: string) => invoke<void>('cmd_beri_label_indikator', { indicatorId, labelName }),
    cabutIndikator:    (indicatorId: number, labelName: string) => invoke<void>('cmd_cabut_label_indikator', { indicatorId, labelName }),
    daftarIndikator:   (indicatorId: number)         => invoke<LabelItem[]>('cmd_label_indikator', { indicatorId }),
    entitasSektoral:   ()                            => invoke<EntitasSektoral>('cmd_entitas_sektoral'),
  },
  mapping: {
    buat:   (input: MappingInput)                    => invoke<number>('cmd_buat_mapping', { input }),
    ubah:   (id: number, input: MappingInput)        => invoke<void>('cmd_ubah_mapping', { id, input }),
    hapus:  (id: number)                             => invoke<void>('cmd_hapus_mapping', { id }),
    daftar: (profileId: string)                      => invoke<Mapping[]>('cmd_daftar_mapping', { profileId }),
  },
  /** Buka folder yang memuat `path` di pengelola berkas. */
  bukaFolder: (path: string) => invoke<void>('cmd_buka_file', { path }),
  template: {
    generate: (datasetId: number, periodValue: string | undefined, path: string) =>
      invoke<void>('cmd_generate_template', { datasetId, periodValue, path }),
  },
  observasi: {
    daftar: (datasetId: number, periodValue?: string, limit?: number) =>
      invoke<{periods: string[]; period: string; variabel: {id:number;name:string;code:string}[]; baris: Record<string,unknown>[]; total: number; ditampilkan: number}>(
        'cmd_daftar_observasi', { datasetId, periodValue, limit }
      ),
  },
  sdi: {
    susunLembar:       (profileId: string, periodValue: string, regionId: number) =>
      invoke<SelLembar[]>('cmd_susun_lembar', { profileId, periodValue, regionId }),
    tandaiSel:         (input: TandaiSelInput)       => invoke<void>('cmd_tandai_sel', { input }),
    batalTandai:       (profileId: string, periodValue: string, bidang: string, subBidang: string, kategori: string, judulKolom: string) =>
      invoke<void>('cmd_batal_tandai_sel', { profileId, periodValue, bidang, subBidang, kategori, judulKolom }),
    ringkasan:         (profileId: string, periodValue: string, regionId: number) =>
      invoke<RingkasanLembar>('cmd_ringkasan_lembar', { profileId, periodValue, regionId }),
    catatSubmission:   (input: SubmissionInput)      => invoke<number>('cmd_catat_submission', { input }),
    daftarSubmission:  (profileId: string, periodValue: string) =>
      invoke<Submission[]>('cmd_daftar_submission', { profileId, periodValue }),
    /** Menyimpan ke `path` dan mengembalikan jumlah kolom portal yang tertulis. */
    eksporCsv:         (profileId: string, periodValue: string, regionId: number, path: string) =>
      invoke<number>('cmd_ekspor_csv', { profileId, periodValue, regionId, path }),
    eksporJson:        (profileId: string, periodValue: string, regionId: number) =>
      invoke<unknown>('cmd_ekspor_json', { profileId, periodValue, regionId }),
  },
  acuan: {
    daftar:      ()                                 => invoke<DaftarAcuan[]>('cmd_daftar_acuan'),
    pilihanHitung: ()                               => invoke<PilihanHitung[]>('cmd_pilihan_hitung_acuan'),
    buat:        (name: string, items: string[])    => invoke<number>('cmd_buat_acuan', { name, items }),
    tambahBaris: (listId: number, items: string[])  => invoke<number>('cmd_tambah_baris_acuan', { listId, items }),
    cocokkan:    (datasetId: number, names: string[]) => invoke<CocokAcuan[]>('cmd_match_units', { datasetId, names }),
    isi:         (listId: number)                   => invoke<BarisKelola[]>('cmd_isi_acuan', { listId }),
    pilihanHubungan: (listId: number)               => invoke<{ id: number; label: string }[]>('cmd_pilihan_hubungan', { listId }),
    simpanBaris: (input: BarisAcuanInput)           => invoke<void>('cmd_simpan_baris_acuan', { input }),
    aturAktif:   (id: number, aktif: boolean, alasan: string) => invoke<void>('cmd_atur_baris_acuan_aktif', { id, aktif, alasan }),
    gantiNama:   (listId: number, name: string)     => invoke<void>('cmd_ganti_nama_acuan', { listId, name }),
    hapus:       (listId: number)                   => invoke<void>('cmd_hapus_acuan', { listId }),
    aturTujuan:  (listId: number, tujuanId: number | null, tingkat: string | null) =>
      invoke<void>('cmd_atur_tujuan_acuan', { listId, tujuanId, tingkat }),
    banding:     (listId: number, berkas: string | null) => invoke<BedaAcuan[]>('cmd_banding_acuan', { listId, berkas }),
    terapkan:    (listId: number, berkas: string | null, pilihan: string[], alasan: string) =>
      invoke<number>('cmd_terapkan_acuan', { listId, berkas, pilihan, alasan }),
    ekspor:      (listId: number, path: string)     => invoke<void>('cmd_ekspor_acuan', { listId, path }),
    pilihanRujukan: (induk: string | null)          => invoke<PilihanRujukan[]>('cmd_pilihan_rujukan', { induk }),
    pasangRujukan:  (kode: string)                  => invoke<number>('cmd_pasang_rujukan', { kode }),
  },
  /** Dataset baris bebas: kolom, baris, dan rekapnya (docs/spec/baris-bebas.md). */
  baris: {
    kolom:         (datasetId: number)       => invoke<Kolom[]>('cmd_daftar_kolom', { datasetId }),
    simpanKolom:   (input: KolomInput[])     => invoke<number[]>('cmd_simpan_kolom', { input }),
    arsipkanKolom: (id: number)              => invoke<void>('cmd_arsipkan_kolom', { id }),
    isiKolom:      (datasetId: number, columnId: number) =>
      invoke<[string, number][]>('cmd_isi_kolom', { datasetId, columnId }),
    tebakTipe:     (rows: Record<string, unknown>[], columns: string[]) =>
      invoke<TipeKolom[]>('cmd_tebak_tipe', { rows, columns }),
    banding:       (input: BerkasBaris)      => invoke<HasilBanding>('cmd_banding_baris', { input }),
    impor:         (input: BerkasBaris, pilihan: PilihanImpor) =>
      invoke<{ batch_id: number; baru: number; berubah: number; dihapus: number }>('cmd_impor_baris', { input, pilihan }),
    batalkan:      (batchId: number)         => invoke<number>('cmd_batalkan_baris', { batchId }),
    halaman:       (datasetId: number, periodValue: string, cari: string, offset: number, limit: number) =>
      invoke<HalamanBaris>('cmd_halaman_baris', { datasetId, periodValue, cari, offset, limit }),
    simpan:        (input: { dataset_id: number; period_value: string; id: number | null; nilai: Record<string, unknown>; alasan: string; buka_revisi: boolean }) =>
      invoke<number>('cmd_simpan_baris', { input }),
    hapus:         (datasetId: number, periodValue: string, id: number, alasan: string, bukaRevisi: boolean) =>
      invoke<void>('cmd_hapus_baris', { datasetId, periodValue, id, alasan, bukaRevisi }),
    /** Hapus data pribadi seseorang dari semua periode; rekapnya tetap. */
    hapusOrang:    (datasetId: number, id: number, alasan: string) =>
      invoke<{ baris: number; periode: string[] }>('cmd_hapus_orang', { datasetId, id, alasan }),
    ekspor:        (datasetId: number, periodValue: string, path: string) =>
      invoke<number>('cmd_ekspor_baris', { datasetId, periodValue, path }),
    rekap:         (datasetId: number)       => invoke<Rekap[]>('cmd_daftar_rekap', { datasetId }),
    /** Mengembalikan periode yang tidak dihitung karena datanya sudah melewati Draf. */
    buatRekap:     (input: RekapInput)       => invoke<string[]>('cmd_buat_rekap', { input }),
    arsipkanRekap: (variableId: number)      => invoke<void>('cmd_arsipkan_rekap', { variableId }),
  },
  /** Nilai baru yang diketik langsung; nilai yang sudah ada diubah lewat perbaikan data. */
  isiLangsung: (dataset_id: number, period_value: string, items: ItemPerbaikan[]) =>
    invoke<number>('cmd_isi_langsung', { input: { dataset_id, period_value, items } }),
  isian: {
    /** Pratinjau impor isian formulir; belum ada yang tersimpan. */
    periksa:  (path: string, datasetId: number | null) =>
      invoke<HasilIsian>('cmd_periksa_isian', { path, datasetId }),
    terapkan: (path: string, datasetId: number | null) =>
      invoke<HasilIsian>('cmd_impor_isian', { path, datasetId }),
    /** Daftar lembar kosong berarti semua lembar. */
    templat:  (path: string, lembar: string[]) => invoke<void>('cmd_templat_isian', { path, lembar }),
  },
  impor: {
    inspeksiFile:   (path: string) =>
      invoke<Record<string, InfoSheet>>('cmd_inspeksi_file', { path }),
    bacaTabel:      (path: string, sheet: string, outDir?: string, semuaBaris = false) =>
      invoke<{ out_path: string; columns: string[]; row_count: number; row_numbers: number[]; skipped: string[] }>(
        'cmd_baca_tabel', { path, sheet, outDir, semuaBaris }),
    buatSesi:       (datasetId: number, sourceName: string, sourceSheet: string|null, periodValue: string) =>
      invoke<number>('cmd_buat_sesi_impor', { datasetId, sourceName, sourceSheet, periodValue }),
    simpanStaging:  (sessionId: number, rows: unknown[]) =>
      invoke<number>('cmd_simpan_staging', { sessionId, rows }),
    simpanUnitMatch:(sessionId: number, matches: unknown[]) =>
      invoke<void>('cmd_simpan_unit_match', { sessionId, matches }),
    validasi:       (sessionId: number, datasetId: number, colVariableMap: [string,number,string][], colUnitWilayah: string, periodValue: string) =>
      invoke<HasilValidasi>('cmd_validasi_impor', { sessionId, datasetId, colVariableMap, colUnitWilayah, periodValue }),
    komit:          (sessionId: number, datasetId: number, periodValue: string, rows: unknown[], colVariableMap: [string,number,number][], colUnitWilayah: string) =>
      invoke<HasilKomit>('cmd_komit_impor', { sessionId, datasetId, periodValue, rows, colVariableMap, colUnitWilayah }),
    undoBatch:      (batchId: number) =>
      invoke<number>('cmd_undo_batch', { batchId }),
  },
  indeksDesa: {
    terpasang: ()               => invoke<boolean>('cmd_indeks_desa_terpasang'),
    pasang:    (listId: number) => invoke<number>('cmd_pasang_indeks_desa', { listId }),
    daftarStatus:   () => invoke<StatusDesa[]>('cmd_daftar_status_desa'),
    siapkanDataset: () => invoke<number>('cmd_siapkan_dataset_indeks_desa'),
    ringkasan:      (datasetId: number, period: string, regionId: number) =>
      invoke<RingkasanStatus>('cmd_ringkasan_status_desa', { datasetId, period, regionId }),
    periksa:        (datasetId: number, period: string, regionId: number) =>
      invoke<StatusTidakSesuai[]>('cmd_periksa_status_desa', { datasetId, period, regionId }),
  },
};
