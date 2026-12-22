// SPDX-License-Identifier: AGPL-3.0-only
// Logika tampilan dataset baris bebas (docs/spec/baris-bebas.md): tipe kolom, usulan pemetaan
// berkas, dan nama rekap. Penyimpanan dan pemeriksaannya dijaga di Rust.
import type { BarisData, DaftarAcuan, Kolom, KolomInput } from './api.ts';
import { formatAngka } from './format.ts';
import { petakanOtomatis, type BarisBerkas } from './impor-bantu.ts';

const TIPE = [
	{ nilai: 'text', label: 'Teks' },
	{ nilai: 'integer', label: 'Bilangan bulat' },
	{ nilai: 'decimal', label: 'Bilangan desimal' },
	{ nilai: 'date', label: 'Tanggal' },
	{ nilai: 'boolean', label: 'Ya/Tidak' }
];

/** Pilihan tipe kolom. Daftar acuan ditulis "list:<id>:<tingkat>". */
export function pilihanTipe(daftar: DaftarAcuan[]): { nilai: string; label: string }[] {
	const dari = daftar
		.filter((d) => d.jumlah > 0 && d.kind !== 'tunggal')
		.flatMap((d) =>
			d.kind === 'wilayah'
				? [
						{ nilai: `list:${d.id}:desa`, label: `Pilihan dari ${d.name}: desa/kelurahan` },
						{ nilai: `list:${d.id}:kecamatan`, label: `Pilihan dari ${d.name}: kecamatan` }
					]
				: [{ nilai: `list:${d.id}:item`, label: `Pilihan dari daftar ${d.name}` }]
		);
	return [...TIPE, ...dari];
}

export function uraiTipe(nilai: string): Pick<KolomInput, 'data_type' | 'list_id' | 'list_level'> {
	const [data_type, id, level] = nilai.split(':');
	return { data_type, list_id: id ? Number(id) : null, list_level: level ?? null };
}

export const kodeTipe = (k: Pick<Kolom, 'data_type' | 'list_id' | 'list_level'>): string =>
	k.data_type === 'list' ? `list:${k.list_id}:${k.list_level}` : k.data_type;

export const numerik = (k: Pick<Kolom, 'data_type'>): boolean =>
	k.data_type === 'integer' || k.data_type === 'decimal';

const adalahTahun = (nama: string) => /\btahun\b/i.test(nama);

/** Isi satu sel. Tahun ditulis 2019, bukan 2.019. */
export function tampilSel(k: Pick<Kolom, 'data_type' | 'name'>, v: BarisData['sel'][0]): string {
	if (typeof v === 'number' && k.data_type === 'integer' && adalahTahun(k.name)) return String(v);
	return formatAngka(v);
}

/** Teks nilai dari backend, ditulis seperti di tabel. */
export function tampilTeks(
	k: Pick<Kolom, 'data_type' | 'name'> | undefined,
	t: string | null
): string {
	if (t === null) return 'kosong';
	return k && numerik(k) && t !== '' && !Number.isNaN(Number(t)) ? tampilSel(k, Number(t)) : t;
}

/** "Nilai Perolehan (Rp)" menjadi nama dan satuannya. Hanya untuk kolom angka. */
export function pisahSatuan(judul: string, tipe: string): { name: string; unit: string | null } {
	const m = /^(.+?)\s*\(([^()]{1,20})\)$/.exec(judul.trim());
	return m && numerik({ data_type: tipe as Kolom['data_type'] })
		? { name: m[1], unit: m[2].trim() }
		: { name: judul, unit: null };
}

const kata = (judul: string) => judul.replace(/_/g, ' ');

/** Berkasnya berisi satu orang per baris, dilihat dari judul kolom lainnya. */
const perOrang = (semua: string[]) =>
	semua.some((s) =>
		/\b(nip|nik)\b|^nama (lengkap|pegawai|penduduk|peserta|penerima|kader)\b/i.test(kata(s).trim())
	);

/**
 * Data pribadi yang jarang perlu untuk rekap, jadi sebaiknya tidak ikut disimpan. Alamat dan
 * sejenisnya hanya dihitung bila berkasnya per orang, karena gedung juga punya alamat.
 */
export function sebaiknyaTidakDisimpan(judul: string, semua: string[] = []): boolean {
	const j = kata(judul);
	if (
		/\b(nik|ktp|npwp|no(mor)?\.? (kk|hp|telepon|telp|rekening)|tanggal lahir|tgl\.? lahir|tempat lahir|agama)\b/i.test(
			j
		)
	)
		return true;
	return perOrang(semua) && /\b(alamat|e-?mail|gaji)\b/i.test(j);
}

/** Judul kolom yang mengenali orang, jadi diusulkan bertanda pribadi. */
export function mengenaliOrang(judul: string, semua: string[] = []): boolean {
	const j = kata(judul).trim();
	return (
		sebaiknyaTidakDisimpan(j, semua) || perOrang([j]) || (perOrang(semua) && /^nama$/i.test(j))
	);
}

/** Tujuan satu kolom berkas: 'abaikan', 'baru', atau id kolom dataset. */
export interface Tujuan {
	kolom: string;
	judul: string;
	ke: string;
	nama: string;
	tipe: string;
	/** Kolom baru ditandai pribadi. */
	pribadi: boolean;
}

/**
 * Usulan pemetaan. Pada impor pertama semua kolom berkas dibuatkan kolom, kecuali nomor urut dan
 * data pribadi yang jarang perlu. Sesudahnya kolom yang tidak dikenal diabaikan sampai dipilih operator.
 */
export function usulkanTujuan(
	kolomBerkas: string[],
	judul: Record<string, string>,
	tipe: string[],
	kolom: Kolom[]
): Tujuan[] {
	const terpeta = petakanOtomatis(kolomBerkas, kolom);
	// Judul seperti "OPD Pemilik" cukup untuk mengusulkan kolom rincian OPD.
	const rincian = kolom.find((k) => k.role === 'group');
	if (rincian && !Object.values(terpeta).includes(rincian.id)) {
		const sebutan = rincian.name.toLowerCase().split(' atau ');
		const mirip = kolomBerkas.find(
			(k) =>
				!terpeta[k] &&
				sebutan.some((n) => ` ${(judul[k] ?? k).toLowerCase()} `.includes(` ${n.trim()} `))
		);
		if (mirip) terpeta[mirip] = rincian.id;
	}
	const pertama = kolom.every((k) => k.role === 'group');
	const semua = kolomBerkas.map((k) => judul[k] ?? k);
	return kolomBerkas.map((k, i) => {
		const nama = judul[k] ?? k;
		const lewati =
			!pertama ||
			sebaiknyaTidakDisimpan(nama, semua) ||
			/^(no|nomor|nomor urut|no\.? urut)\.?$/i.test(nama);
		return {
			kolom: k,
			judul: nama,
			ke: terpeta[k] ? String(terpeta[k]) : lewati ? 'abaikan' : 'baru',
			nama,
			// NIP dan nomor sejenis disimpan sebagai teks supaya angkanya tidak dibulatkan.
			tipe: /\b(nip|nik)\b/i.test(kata(nama)) ? 'text' : (tipe[i] ?? 'text'),
			pribadi: mengenaliOrang(nama, semua)
		};
	});
}

/** Kolom berkas yang terisi di semua baris dan tidak pernah kembar, jadi bisa menjadi pengenal. */
export function bisaPengenal(baris: BarisBerkas[], kolom: string, periode = ''): boolean {
	const ada = new Set<string>();
	for (const b of baris) {
		const t = String(b[kolom] ?? '')
			.trim()
			.toLowerCase();
		const kunci = `${periode ? b[periode] : ''}|${t}`;
		if (!t || ada.has(kunci)) return false;
		ada.add(kunci);
	}
	return ada.size > 0;
}

export const miripPengenal = (judul: string): boolean =>
	/\b(register|kode|nomor|no|id|nip)\b/i.test(judul);

/** Yang belum benar pada pemetaan, atau null bila sudah bisa dilanjutkan. */
export function periksaTujuan(tujuan: Tujuan[], kolom: Kolom[]): string | null {
	const dipakai = tujuan.filter((t) => t.ke !== 'abaikan');
	if (!dipakai.length) return 'Pilih minimal satu kolom untuk disimpan.';
	const id = dipakai.filter((t) => t.ke !== 'baru').map((t) => t.ke);
	const ganda = id.find((x, i) => id.indexOf(x) !== i);
	if (ganda) {
		const nama = kolom.find((k) => String(k.id) === ganda)?.name;
		return `${nama} dipilih untuk lebih dari satu kolom berkas.`;
	}
	const wajib = kolom.find((k) => k.role && !id.includes(String(k.id)));
	if (wajib)
		return wajib.role === 'group'
			? `Pilih kolom berkas yang berisi ${wajib.name}. Rekap dirinci menurut kolom itu.`
			: `Pilih kolom berkas yang berisi ${wajib.name}, karena menjadi pengenal baris.`;
	return null;
}

/** "Jumlah barang" dan "Kondisi: Rusak berat" menjadi "Jumlah barang, kondisi rusak berat". */
export function namaRekap(dasar: string, saringan?: { kolom: string; isi: string }): string {
	return saringan ? `${dasar}, ${saringan.kolom.toLowerCase()} ${saringan.isi}` : dasar;
}
