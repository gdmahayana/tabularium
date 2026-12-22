// SPDX-License-Identifier: AGPL-3.0-only
// Status pemeriksaan per dataset-periode (docs/spec/status-dataset-periode.md).
// Aturan yang sah dijaga di Rust; berkas ini hanya menentukan tombol yang ditawarkan.

export type Isian = 'peninjau' | 'tanggal' | 'bukti';

export interface Langkah {
	ke: string;
	label: string;
	/** Penjelasan singkat di dialog. */
	keterangan: string;
	isian: Isian[];
	/** Langkah mundur ditampilkan sebagai tombol sekunder. */
	mundur?: boolean;
}

const LANGKAH: Record<string, Langkah[]> = {
	draf: [
		{
			ke: 'diperiksa',
			label: 'Tandai diperiksa',
			keterangan:
				'Hanya bisa bila tidak ada galat, setiap peringatan sudah diberi catatan, dan metadatanya lengkap.',
			isian: []
		}
	],
	diperiksa: [
		{
			ke: 'disetujui',
			label: 'Catat persetujuan',
			keterangan:
				'Sekretaris instansi sebagai Walidata Pendukung menyetujui data ini. Catat nama, jabatan, tanggal, dan rujukan buktinya.',
			isian: ['peninjau', 'tanggal', 'bukti']
		},
		{
			ke: 'draf',
			label: 'Kembalikan ke draf',
			keterangan: 'Data perlu diperbaiki dulu.',
			isian: [],
			mundur: true
		}
	],
	disetujui: [
		{
			ke: 'diserahkan',
			label: 'Tandai diserahkan',
			keterangan:
				'Paket serah data sudah dibuat dan isinya sudah diinput ke portal Satu Data. Setelah ini periode terkunci dan tidak bisa diubah tanpa buka revisi.',
			isian: ['bukti']
		},
		{
			ke: 'draf',
			label: 'Kembalikan ke draf',
			keterangan: 'Data perlu diperbaiki setelah disetujui.',
			isian: [],
			mundur: true
		}
	],
	diserahkan: [
		{
			ke: 'diterima',
			label: 'Catat diterima',
			keterangan: 'Walidata (Diskominfo) sudah menerima data ini.',
			isian: ['tanggal', 'bukti']
		},
		{
			ke: 'draf',
			label: 'Buka revisi',
			keterangan:
				'Dikembalikan Walidata atau perlu diperbaiki. Status kembali ke draf dan versi naik satu.',
			isian: [],
			mundur: true
		}
	],
	diterima: [
		{
			ke: 'draf',
			label: 'Buka revisi',
			keterangan: 'Data perlu diperbaiki. Status kembali ke draf dan versi naik satu.',
			isian: [],
			mundur: true
		}
	]
};

/** Langkah yang bisa diambil dari `status`. */
export function langkahDari(status: string): Langkah[] {
	return LANGKAH[status] ?? [];
}

/** True bila data berstatus ini boleh dipublikasikan atau diekspor ke website. */
export function bolehPublikasi(status: string | null | undefined): boolean {
	return status === 'disetujui' || status === 'diserahkan' || status === 'diterima';
}
