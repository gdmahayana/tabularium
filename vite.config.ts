import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig({
	plugins: [
		tailwindcss(),
		// Tauri membuka berkas statis tanpa server, jadi semua rute dilayani satu halaman cadangan.
		sveltekit({ adapter: adapter({ pages: 'dist', assets: 'dist', fallback: 'index.html' }) })
	]
});
