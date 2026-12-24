// SPDX-License-Identifier: AGPL-3.0-only
// Tempelan beberapa sel dari Excel ke tabel isian.

/**
 * Baris dan sel dari teks yang disalin di Excel, atau null bila hanya satu sel sehingga cukup
 * ditempel seperti biasa. Excel mengapit sel yang berisi baris baru atau tab dengan tanda kutip.
 */
export function selTempelan(teks: string): string[][] | null {
	const baris: string[][] = [[]];
	let sel = '';
	let kutip = false;
	const isi = teks.replace(/\r\n?/g, '\n').replace(/\n$/, '');
	if (!/[\t\n]/.test(isi)) return null;
	for (let i = 0; i < isi.length; i++) {
		const c = isi[i];
		if (kutip) {
			if (c !== '"') sel += c;
			else if (isi[i + 1] === '"') {
				sel += '"';
				i++;
			} else kutip = false;
		} else if (c === '"' && sel === '' && tertutup(isi, i)) kutip = true;
		else if (c === '\t' || c === '\n') {
			baris.at(-1)!.push(sel);
			sel = '';
			if (c === '\n') baris.push([]);
		} else sel += c;
	}
	baris.at(-1)!.push(sel);
	const bersih = baris.map((b) => b.map((s) => s.replace(/\s*\n\s*/g, ' ').trim()));
	return bersih.length === 1 && bersih[0].length === 1 ? null : bersih;
}

/** True bila kutip pembuka di `awal` punya penutup tepat di ujung sel. */
function tertutup(isi: string, awal: number): boolean {
	return /^"(?:[^"]|"")*"(?=[\t\n]|$)/.test(isi.slice(awal));
}

export interface HasilTempel {
	/** Jumlah sel yang terisi dari tempelan. */
	terisi: number;
	/** Sel tujuan yang tidak bisa diisi, misalnya karena nilainya sudah tersimpan. */
	dilewati: number;
	/** Sel berisi yang jatuh di luar tabel. */
	diLuar: number;
}

/**
 * Sebarkan tempelan ke kanan dan ke bawah mulai dari satu sel. `isi` mengisi satu sel dan
 * mengembalikan false bila sel itu tidak boleh diubah.
 */
export function sebarkan(
	sel: string[][],
	mulai: { baris: number; kolom: number },
	ukuran: { baris: number; kolom: number },
	isi: (baris: number, kolom: number, teks: string) => boolean
): HasilTempel {
	const hasil: HasilTempel = { terisi: 0, dilewati: 0, diLuar: 0 };
	for (const [i, b] of sel.entries())
		for (const [j, teks] of b.entries()) {
			const r = mulai.baris + i;
			const k = mulai.kolom + j;
			if (r >= ukuran.baris || k >= ukuran.kolom) {
				if (teks !== '') hasil.diLuar++;
			} else if (isi(r, k, teks)) {
				if (teks !== '') hasil.terisi++;
			} else if (teks !== '') hasil.dilewati++;
		}
	return hasil;
}

/** Kabar untuk operator sesudah menempel. */
export function pesanTempel(h: HasilTempel): string {
	return [
		`${h.terisi} sel terisi dari tempelan.`,
		h.dilewati ? `${h.dilewati} sel dilewati karena nilainya sudah tersimpan.` : '',
		h.diLuar ? `${h.diLuar} sel tidak muat di tabel.` : ''
	]
		.filter(Boolean)
		.join(' ');
}
