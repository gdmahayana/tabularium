// SPDX-License-Identifier: AGPL-3.0-only
// Ubah grafik SVG di layar menjadi PNG tanpa internet (kanvas peramban bawaan aplikasi).

/** Byte PNG dari elemen SVG, diperbesar `skala` kali agar tajam di website. */
export async function svgKePng(svg: SVGSVGElement, skala = 2): Promise<number[]> {
	const lebar = Number(svg.getAttribute('width')) || svg.viewBox.baseVal.width || svg.clientWidth;
	const tinggi =
		Number(svg.getAttribute('height')) || svg.viewBox.baseVal.height || svg.clientHeight;
	const salin = svg.cloneNode(true) as SVGSVGElement;
	salin.setAttribute('xmlns', 'http://www.w3.org/2000/svg');
	salin.setAttribute('width', String(lebar));
	salin.setAttribute('height', String(tinggi));
	salin.removeAttribute('style');
	salin.setAttribute('font-family', 'Arial, Helvetica, sans-serif');
	const teks = new XMLSerializer().serializeToString(salin);
	const url = URL.createObjectURL(new Blob([teks], { type: 'image/svg+xml;charset=utf-8' }));
	try {
		const img = new Image();
		await new Promise<void>((ok, gagal) => {
			img.onload = () => ok();
			img.onerror = () => gagal(new Error('Grafik tidak dapat diubah menjadi gambar.'));
			img.src = url;
		});
		const kanvas = document.createElement('canvas');
		kanvas.width = Math.round(lebar * skala);
		kanvas.height = Math.round(tinggi * skala);
		const ctx = kanvas.getContext('2d');
		if (!ctx) throw new Error('Kanvas gambar tidak tersedia.');
		ctx.fillStyle = '#ffffff';
		ctx.fillRect(0, 0, kanvas.width, kanvas.height);
		ctx.drawImage(img, 0, 0, kanvas.width, kanvas.height);
		const blob = await new Promise<Blob>((ok, gagal) =>
			kanvas.toBlob((b) => (b ? ok(b) : gagal(new Error('Gambar PNG gagal dibuat.'))), 'image/png')
		);
		return Array.from(new Uint8Array(await blob.arrayBuffer()));
	} finally {
		URL.revokeObjectURL(url);
	}
}
