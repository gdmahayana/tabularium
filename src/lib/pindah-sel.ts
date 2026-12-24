// SPDX-License-Identifier: AGPL-3.0-only
// Tombol Enter di tabel isian: pindah ke sel di bawahnya seperti Excel, Shift+Enter ke atas.
export function enterPindah(e: KeyboardEvent & { currentTarget: HTMLElement }) {
	if (e.key !== 'Enter' || e.isComposing) return;
	const sel = e.currentTarget.closest<HTMLTableCellElement>('td');
	const baris = sel?.closest('tr');
	if (!sel || !baris) return;
	e.preventDefault();
	const kolom = sel.cellIndex;
	const lanjut = (r: Element | null) =>
		(e.shiftKey ? r?.previousElementSibling : r?.nextElementSibling) ?? null;
	// Sel yang nilainya sudah tersimpan tidak punya isian, jadi dilompati.
	for (let r = lanjut(baris); r; r = lanjut(r)) {
		const isian = (r as HTMLTableRowElement).cells[kolom]?.querySelector('input');
		if (isian) {
			isian.focus();
			isian.select();
			return;
		}
	}
}
