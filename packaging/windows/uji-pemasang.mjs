// SPDX-License-Identifier: AGPL-3.0-only
// Memasang, membuka, memperbarui, dan mencopot aplikasi di Windows kosong, lewat pemasang asli.
// Hanya untuk mesin uji: menulis ke folder data aplikasi pengguna yang menjalankannya.
// Pakai: node packaging/windows/uji-pemasang.mjs <Tabularium_x64-setup.exe>
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { setTimeout as tunggu } from 'node:timers/promises';

const pemasang = resolve(process.argv[2]);
const folder = join(process.env.LOCALAPPDATA, 'Tabularium');
const db = join(process.env.APPDATA, 'io.github.gdmahayana.tabularium', 'tabularium.sqlite');
const PORT = 9333;

if (existsSync(db)) throw new Error(`Sudah ada data di ${db}. Jalankan hanya di mesin uji.`);

async function sampai(periksa, pesan, detik = 60) {
	for (let i = 0; i < detik * 2; i++) {
		const hasil = await periksa();
		if (hasil) return hasil;
		await tunggu(500);
	}
	throw new Error(pesan);
}

const berjalan = (nama) =>
	execFileSync('tasklist', ['/FI', `IMAGENAME eq ${nama}`], { encoding: 'utf8' }).includes(nama);

async function buka() {
	const app = spawn(join(folder, 'tabularium.exe'), {
		stdio: ['ignore', 'inherit', 'inherit']
	});
	let keluar = null;
	app.on('exit', (kode, sinyal) => (keluar = `kode ${kode}, sinyal ${sinyal}`));
	const target = await sampai(() => {
		if (keluar) throw new Error(`Aplikasi menutup sendiri saat dibuka: ${keluar}.`);
		return fetch(`http://127.0.0.1:${PORT}/json`)
			.then((r) => r.json())
			.then((t) => t.find((x) => x.type === 'page' && x.url.includes('tauri.localhost')))
			.catch(() => null);
	}, 'Jendela aplikasi tidak terbuka.');
	const ws = new WebSocket(target.webSocketDebuggerUrl);
	await new Promise((ok, gagal) => ((ws.onopen = ok), (ws.onerror = gagal)));
	const menunggu = new Map();
	let id = 0;
	ws.onmessage = (e) => {
		const p = JSON.parse(e.data);
		menunggu.get(p.id)?.(p);
	};
	const kirim = (method, params = {}) =>
		new Promise((ok) => {
			menunggu.set(++id, ok);
			ws.send(JSON.stringify({ id, method, params }));
		});
	const jalankan = async (expression) => {
		const { result, error } = await kirim('Runtime.evaluate', {
			expression,
			awaitPromise: true,
			returnByValue: true
		});
		if (error) throw new Error(error.message);
		if (result.exceptionDetails) {
			const x = result.exceptionDetails.exception;
			throw new Error(x?.value ?? x?.description);
		}
		return result.result.value;
	};
	// Halaman masih dimuat saat pertama ditanya: body bisa belum ada, atau konteksnya berganti.
	await sampai(
		() => jalankan(`document.body?.innerText.includes('Katalog') ?? false`).catch(() => false),
		'Halaman awal kosong.'
	);
	return {
		panggil: (perintah, isi = {}) =>
			jalankan(
				`window.__TAURI_INTERNALS__.invoke(${JSON.stringify(perintah)}, ${JSON.stringify(isi)})`
			),
		async gambar(path) {
			const { result } = await kirim('Page.captureScreenshot');
			writeFileSync(path, Buffer.from(result.data, 'base64'));
		},
		async tutup() {
			// Seperti menekan tombol X; tanpa /F supaya jalur keluar biasa yang diuji.
			execFileSync('taskkill', ['/PID', String(app.pid)]);
			await sampai(
				() => !berjalan('tabularium.exe') && !berjalan('tabularium-sidecar.exe'),
				'Aplikasi atau pembaca Excel masih berjalan sesudah ditutup.',
				20
			);
		}
	};
}

// Lewat kebijakan HKLM: WebView2 mengabaikan variabel lingkungan bila aplikasi berjalan sebagai administrator,
// dan mesin GitHub Actions selalu begitu.
execFileSync('reg', [
	'add',
	'HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments',
	...['/v', 'tabularium.exe', '/t', 'REG_SZ', '/d', `--remote-debugging-port=${PORT}`, '/f']
]);

console.log('Memasang');
execFileSync(pemasang, ['/S']);
let app = await buka().catch((e) => {
	// Keadaan mesin saat gagal, karena mesin uji tidak bisa dibuka sesudahnya.
	const catat = (...perintah) => {
		try {
			console.log(execFileSync(perintah[0], perintah.slice(1), { encoding: 'utf8' }));
		} catch (x) {
			console.log(String(x));
		}
	};
	catat(
		'powershell',
		'-Command',
		`Get-CimInstance Win32_Process | Where-Object Name -match 'tabularium|webview' | Format-List Name, CommandLine`
	);
	console.log('Database dibuat:', existsSync(db));
	throw e;
});

console.log('Data, Excel, dan cadangan');
const wilayah = await app.panggil('cmd_impor_wilayah_csv', {
	isiCsv: 'code,name,level,parent_id\r\n99,Kabupaten Contoh,kabupaten,\r\n'
});
assert.equal(wilayah, 1);
const ds = await app.panggil('cmd_buat_dataset', {
	input: { name: 'Uji Pemasang é', period_type: 'tahunan' }
});
// Spasi dan huruf di luar ASCII di jalur berkas lazim pada nama pengguna Windows.
const kerja = mkdtempSync(join(tmpdir(), 'uji tabularium é '));
const templat = join(kerja, 'templat é.xlsx');
await app.panggil('cmd_generate_template', {
	datasetId: ds.id,
	periodValue: '2026',
	path: templat
});
assert.ok(existsSync(templat));

const contoh = resolve('examples/pkk_2024_dummy.xlsx');
const lembar = Object.keys(await app.panggil('cmd_inspeksi_file', { path: contoh }));
assert.ok(lembar.length > 0);
const tabel = await app.panggil('cmd_baca_tabel', {
	path: contoh,
	sheet: lembar[0],
	outDir: kerja
});
assert.ok(tabel.row_count > 0);
assert.equal(
	(await app.panggil('cmd_baca_jsonl', { path: tabel.out_path })).length,
	tabel.row_count
);

const cadangan = await app.panggil('cmd_buat_backup');
await app.panggil('cmd_restore_backup', { backupPath: cadangan });
await app.gambar('uji-windows.png');
await app.tutup();

console.log('Memperbarui: data harus tetap ada');
execFileSync(pemasang, ['/S']);
app = await buka();
const nama = (await app.panggil('cmd_daftar_dataset')).map((d) => d.name);
assert.ok(nama.includes('Uji Pemasang é'), nama.join(', '));
await app.tutup();

console.log('Mencopot: program hilang, data tetap');
execFileSync(join(folder, 'uninstall.exe'), ['/S']);
await sampai(
	() => !existsSync(join(folder, 'tabularium.exe')),
	'Program masih ada sesudah dicopot.'
);
assert.ok(existsSync(db));
console.log('Lulus');
process.exit(0);
