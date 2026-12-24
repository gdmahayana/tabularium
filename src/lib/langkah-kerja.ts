// SPDX-License-Identifier: AGPL-3.0-only
// Langkah yang belum selesai per dataset-periode, untuk daftar "Perlu dikerjakan" di Beranda dan
// kolom syarat di Persetujuan (docs/spec/navigasi-dan-tampilan.md). Syaratnya dihitung di Rust.
import type { KekuranganMetadata, SyaratPeriode } from './api.ts';
import { tautanKualitas } from './format-kualitas.ts';
import { langkahDari, type Langkah } from './status.ts';

export interface Syarat {
	terpenuhi: boolean;
	/** Kalimat pendek untuk tabel Persetujuan. */
	teks: string;
	/** Judul, penjelasan, dan tombol bila tampil sebagai langkah di Beranda. */
	judul: string;
	keterangan: string;
	tombol: string;
	href: string;
}

export interface Tugas {
	judul: string;
	keterangan: string;
	siap: boolean;
	tombol: string;
	/** Halaman tempat mengerjakannya; kosong bila langkahnya memindahkan status. */
	href?: string;
	langkah?: Langkah;
}

function gabung(kata: string[]): string {
	const akhir = kata[kata.length - 1] ?? '';
	if (kata.length < 2) return akhir;
	return `${kata.slice(0, -1).join(', ')}${kata.length > 2 ? ',' : ''} dan ${akhir}`;
}

/** Contoh: "klaster dan klasifikasi; 3 variabel; 1 indikator". */
export function ringkasMetadata(kurang: KekuranganMetadata[]): string {
	const isian = kurang.filter((k) => k.bagian === 'dataset').flatMap((k) => k.isian);
	const banyak = (b: string) => kurang.filter((k) => k.bagian === b).length;
	return [
		gabung(isian),
		banyak('kegiatan') ? 'rincian kegiatan statistik' : '',
		banyak('variabel') ? `${banyak('variabel')} variabel` : '',
		banyak('indikator') ? `${banyak('indikator')} indikator` : ''
	]
		.filter(Boolean)
		.join('; ');
}

/** Syarat sebelum langkah maju berikutnya bisa diambil. Kosong bila tidak ada yang disyaratkan. */
export function syaratPeriode(s: SyaratPeriode): Syarat[] {
	const { dataset_id, period_value, status } = s.periode;
	const kualitas = tautanKualitas(dataset_id, period_value);
	if (status === 'disetujui') {
		return [
			{
				terpenuhi: s.paket_ada,
				teks: s.paket_ada ? 'Paket serah data sudah dibuat' : 'Paket serah data belum dibuat',
				judul: 'Buat paket serah data',
				keterangan: 'Isi paket ini yang diinput ke portal Satu Data.',
				tombol: 'Buat paket',
				href: '/paket'
			}
		];
	}
	if (status !== 'draf') return [];
	if (!s.ada_data) return [imporData(dataset_id)];
	return [
		{
			terpenuhi: s.galat === 0,
			teks: s.galat ? `${s.galat} galat belum diperbaiki` : 'Tidak ada galat',
			judul: `Perbaiki ${s.galat} galat`,
			keterangan: 'Ada data yang salah atau belum terisi.',
			tombol: 'Buka galat',
			href: kualitas
		},
		{
			terpenuhi: s.tanpa_catatan === 0,
			teks: s.tanpa_catatan
				? `${s.tanpa_catatan} peringatan belum diberi catatan`
				: 'Tidak ada peringatan tanpa catatan',
			judul: `Beri catatan pada ${s.tanpa_catatan} peringatan`,
			keterangan: 'Betulkan datanya, atau jelaskan mengapa nilainya memang benar.',
			tombol: 'Buka peringatan',
			href: kualitas
		},
		{
			terpenuhi: s.metadata.length === 0,
			teks: s.metadata.length
				? `Metadata belum lengkap: ${ringkasMetadata(s.metadata)}`
				: 'Metadata lengkap',
			judul: 'Lengkapi metadata',
			keterangan: `Belum lengkap: ${ringkasMetadata(s.metadata)}.`,
			tombol: 'Lengkapi metadata',
			href: `/katalog/${dataset_id}?tab=metadata`
		}
	];
}

function imporData(datasetId: number): Syarat {
	return {
		terpenuhi: false,
		teks: 'Belum ada data',
		judul: 'Impor data',
		keterangan: 'Dari berkas Excel atau CSV, atau diketik langsung.',
		tombol: 'Impor data',
		href: `/pengumpulan?dataset=${datasetId}`
	};
}

const KETERANGAN: Record<string, string> = {
	diperiksa: 'Semua syarat sudah terpenuhi.',
	disetujui: 'Setelah Walidata Pendukung menyetujui data ini.',
	diserahkan: 'Setelah isi paketnya diinput ke portal Satu Data.',
	diterima: 'Setelah Walidata menerima data ini.'
};

/** Langkah maju berikutnya dari status sekarang; `null` bila sudah selesai. */
export function langkahMaju(status: string): Langkah | null {
	return langkahDari(status).find((l) => !l.mundur) ?? null;
}

/** Yang masih perlu dikerjakan, berurutan. `s` kosong berarti dataset belum punya data. */
export function tugasPeriode(s: SyaratPeriode | null, datasetId: number): Tugas[] {
	const belum = (s ? syaratPeriode(s) : [imporData(datasetId)]).filter((x) => !x.terpenuhi);
	const tugas: Tugas[] = belum.map(({ judul, keterangan, tombol, href }) => ({
		judul,
		keterangan,
		tombol,
		href,
		siap: true
	}));
	const maju = s?.ada_data ? langkahMaju(s.periode.status) : null;
	if (maju) {
		tugas.push({
			judul: maju.label,
			keterangan: belum.length
				? 'Bisa dilakukan setelah langkah di atas selesai.'
				: (KETERANGAN[maju.ke] ?? ''),
			tombol: maju.label,
			langkah: maju,
			siap: belum.length === 0
		});
	}
	return tugas;
}

/** Tujuan daftar langkah, menurut status sekarang. */
export function tujuanTugas(s: SyaratPeriode | null): string {
	if (!s) return 'Dataset ini belum punya data';
	const data = s.periode.period_value ? `data ${s.periode.period_value}` : 'data ini';
	const tujuan: Record<string, string> = {
		draf: `Agar ${data} siap disetujui`,
		diperiksa: `Agar ${data} bisa dipublikasikan`,
		disetujui: `Agar ${data} diserahkan ke Walidata`,
		diserahkan: `Menunggu Walidata menerima ${data}`
	};
	return tujuan[s.periode.status] ?? '';
}
