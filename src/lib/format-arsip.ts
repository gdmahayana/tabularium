// SPDX-License-Identifier: AGPL-3.0-only
// Kalimat konfirmasi pengarsipan dan pemindahan urutan (docs/spec/arsip.md).
import type { DampakArsip } from './api.ts';

const sebut = (nama: string[]): string =>
	nama.length > 5
		? `${nama.slice(0, 5).join(', ')}, dan ${nama.length - 5} lainnya`
		: nama.join(', ');

/** Akibat mengarsipkan dataset atau indikator, satu paragraf per akibat. */
export function pesanArsip(jenis: 'dataset' | 'indikator', nama: string, d: DampakArsip): string {
	const isi =
		jenis === 'dataset'
			? [
					`"${nama}" tidak tampil lagi di Beranda, impor, dan daftar pilihan. Semua datanya tetap tersimpan dan bisa dipulihkan dari Katalog Data.`
				]
			: [
					`"${nama}" tidak dihitung lagi dan tidak tampil di Beranda serta publikasi. Hasil lamanya tetap tersimpan dan indikator bisa dipulihkan.`
				];
	if (d.indikator.length)
		isi.push(`${d.indikator.length} indikator ikut diarsipkan: ${sebut(d.indikator)}.`);
	if (d.kolom_sdi.length)
		isi.push(
			`Kolom Lembar SDI berikut kehilangan sumbernya, jadi nilainya bisa menjadi kosong: ${sebut(d.kolom_sdi)}.`
		);
	return isi.join('\n\n');
}

/** Salinan daftar dengan butir `dari` dipindah ke posisi `ke`. Posisi di luar daftar diabaikan. */
export function pindahkan<T>(daftar: T[], dari: number, ke: number): T[] {
	if (ke < 0 || ke >= daftar.length || dari === ke) return daftar;
	const hasil = [...daftar];
	hasil.splice(ke, 0, ...hasil.splice(dari, 1));
	return hasil;
}
