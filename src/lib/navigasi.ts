// SPDX-License-Identifier: AGPL-3.0-only
// Susunan menu per tahap siklus Satu Data Daerah (docs/spec/navigasi-dan-tampilan.md).
// Item tanpa `href` belum punya halaman; ditampilkan redup dengan tahap rilisnya.

export interface ItemMenu {
	label: string;
	href?: string;
	tahap?: string;
}

export interface KelompokMenu {
	judul?: string;
	item: ItemMenu[];
}

export const MENU_UTAMA: KelompokMenu[] = [
	{ item: [{ label: 'Beranda', href: '/' }] },
	{
		judul: 'Perencanaan',
		item: [
			{ label: 'Katalog', href: '/katalog' },
			{ label: 'Kegiatan statistik', href: '/kegiatan' },
			{ label: 'Indikator', href: '/intelijen' }
		]
	},
	{
		judul: 'Pengumpulan',
		item: [{ label: 'Templat dan impor', href: '/pengumpulan' }]
	},
	{
		judul: 'Pemeriksaan',
		item: [
			{ label: 'Kualitas Data', href: '/kualitas' },
			{ label: 'Persetujuan', href: '/persetujuan' }
		]
	},
	{
		judul: 'Penyebarluasan',
		item: [
			{ label: 'Paket serah data', href: '/paket' },
			{ label: 'Lembar Input SDI', href: '/lembar-sdi' }
		]
	}
];

export const MENU_BAWAH: ItemMenu[] = [
	{ label: 'Riwayat perubahan', href: '/riwayat' },
	{ label: 'Profil instansi', href: '/profil-instansi' },
	{ label: 'Cadangan dan pengaturan', href: '/pengaturan' }
];

/** True bila `href` adalah halaman yang sedang dibuka (atau induknya). */
export function menuAktif(href: string, pathname: string): boolean {
	if (href === '/') return pathname === '/';
	return pathname === href || pathname.startsWith(href + '/');
}
