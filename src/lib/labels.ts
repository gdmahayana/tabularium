// SPDX-License-Identifier: AGPL-3.0-only
// Kamus label berbahasa Indonesia untuk kode teknis yang tampil di antarmuka.
// Kode tetap disimpan apa adanya di basis data; hanya tampilan yang diterjemahkan.

export const LABEL = {
	status_dataset: {
		draft: 'Draf',
		diperiksa: 'Diperiksa',
		terverifikasi: 'Terverifikasi',
		dipublikasikan: 'Dipublikasikan',
		draf: 'Draf',
		disetujui: 'Disetujui Walidata Pendukung',
		diserahkan: 'Diserahkan ke Walidata',
		diterima: 'Diterima Walidata',
		dikembalikan: 'Dikembalikan'
	},
	tipe_periode: {
		tahunan: 'Tahunan',
		semesteran: 'Semesteran',
		triwulanan: 'Triwulanan',
		bulanan: 'Bulanan',
		tanggal: 'Tanggal',
		tanpa_periode: 'Tanpa periode'
	},
	tingkat_wilayah: {
		provinsi: 'Provinsi',
		kabupaten: 'Kabupaten',
		kecamatan: 'Kecamatan',
		desa: 'Desa',
		kelurahan: 'Kelurahan',
		item: 'Baris',
		total: 'Total'
	},
	tipe_data: {
		integer: 'Bilangan bulat',
		decimal: 'Desimal',
		text: 'Teks',
		date: 'Tanggal',
		boolean: 'Ya/tidak',
		category: 'Kategori',
		list: 'Pilihan dari daftar'
	},
	aksi_audit: {
		create: 'Dibuat',
		update: 'Diubah',
		delete: 'Dihapus',
		archive: 'Diarsipkan'
	},
	status_nilai: {
		terisi: 'Terisi',
		kosong: 'Kosong',
		tidak_berlaku: 'Tidak berlaku',
		tidak_diketahui: 'Tidak diketahui'
	},
	kolom_audit: {
		name: 'Nama',
		description: 'Deskripsi',
		domain: 'Domain',
		grain_desc: 'Satu baris mewakili',
		period_type: 'Tipe periode',
		owner: 'Penanggung jawab',
		source: 'Sumber',
		status: 'Status',
		code: 'Kode',
		concept: 'Konsep',
		definition: 'Definisi',
		interpretation: 'Interpretasi',
		formula: 'Rumus',
		sumber: 'Bilangan dalam rumus',
		aggregation_rule: 'Cara menjumlahkan',
		data_type: 'Tipe data',
		unit: 'Satuan',
		is_required: 'Wajib diisi',
		sort_order: 'Urutan',
		value_num: 'Nilai',
		value_text: 'Nilai (teks)',
		value_date: 'Nilai (tanggal)',
		value_status: 'Status nilai',
		value: 'Nilai',
		validation_note: 'Catatan pemeriksaan',
		activity_id: 'Kegiatan statistik',
		cluster: 'Klaster',
		access_class: 'Klasifikasi',
		data_kind: 'Jenis data',
		primary_producer: 'Produsen data',
		compiler: 'Pengompilasi',
		collection_time: 'Waktu pengumpulan',
		update_schedule: 'Jadwal pemutakhiran',
		data_list_year: 'Tahun Daftar Data',
		data_list_ba_number: 'Nomor berita acara',
		data_list_ba_date: 'Tanggal berita acara',
		alias: 'Alias',
		selection_ref: 'Referensi pemilihan',
		time_ref: 'Referensi waktu',
		value_domain: 'Klasifikasi isian',
		question_text: 'Kalimat pertanyaan',
		is_public: 'Dapat diakses umum',
		variable_order: 'Urutan variabel',
		archived_at: 'Keadaan',
		valid_to: 'Berlaku sampai',
		valid_from: 'Berlaku mulai',
		link_unit_id: 'Terhubung ke',
		link_list_id: 'Terhubung ke daftar',
		parent_id: 'Induk',
		level: 'Tingkat',
		village_type: 'Jenis',
		title: 'Judul',
		activity_year: 'Tahun kegiatan',
		collection_way: 'Cara pengumpulan',
		sector: 'Sektor',
		recommendation_no: 'Nomor rekomendasi',
		organizer: 'Penyelenggara',
		organizer_address: 'Alamat penyelenggara',
		responsible_unit: 'Unit penanggung jawab',
		responsible_person: 'Penanggung jawab teknis',
		background: 'Latar belakang',
		objective: 'Tujuan',
		schedule: 'Jadwal',
		frequency: 'Frekuensi',
		coverage_area: 'Cakupan wilayah',
		collection_method: 'Metode pengumpulan',
		collection_tool: 'Sarana pengumpulan',
		observation_unit: 'Unit observasi',
		quality_control: 'Pengendalian mutu',
		presentation_level: 'Tingkat penyajian',
		release_plan: 'Rencana rilis',
		short_name: 'Nama singkat',
		region: 'Daerah',
		approver_position: 'Jabatan penyetuju data',
		address: 'Alamat',
		logo: 'Logo',
		letterhead_1: 'Baris kop 1',
		letterhead_2: 'Baris kop 2',
		publisher: 'Penerbit'
	}
} as const satisfies Record<string, Record<string, string>>;

export type KelompokLabel = keyof typeof LABEL;

/**
 * Label tampilan untuk `kode` dalam `kelompok`. Kode yang belum terdaftar
 * dikembalikan apa adanya agar tidak ada nilai yang hilang dari layar.
 */
export function label(kelompok: KelompokLabel, kode: string | null | undefined): string {
	if (kode === null || kode === undefined || kode === '') return '—';
	const peta = LABEL[kelompok] as Record<string, string>;
	return peta[kode] ?? kode;
}

/** True bila `nilai` adalah kode status nilai selain `terisi`. */
export function adalahStatusNilaiKosong(nilai: unknown): nilai is string {
	return typeof nilai === 'string' && nilai !== 'terisi' && nilai in LABEL.status_nilai;
}
