// SPDX-License-Identifier: AGPL-3.0-only
// Pemeriksaan format periode terhadap tipe periode dataset.
// Format mengikuti komentar kolom observation.period_value di 0001_init.sql.

const POLA: Record<string, { regex: RegExp; contoh: string }> = {
  tahunan: { regex: /^\d{4}$/, contoh: '2026' },
  semesteran: { regex: /^\d{4}-S[12]$/, contoh: '2026-S1' },
  triwulanan: { regex: /^\d{4}-Q[1-4]$/, contoh: '2026-Q1' },
  bulanan: { regex: /^\d{4}-(0[1-9]|1[0-2])$/, contoh: '2026-03' },
  tanggal: { regex: /^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])$/, contoh: '2026-03-15' },
};

/** Contoh penulisan periode untuk tipe tertentu, untuk placeholder isian. */
export function contohPeriode(tipe: string): string {
  return POLA[tipe]?.contoh ?? '';
}

/**
 * Mengembalikan pesan galat berbahasa Indonesia bila `nilai` tidak cocok
 * dengan `tipe`, atau null bila cocok.
 */
export function periksaPeriode(tipe: string, nilai: string): string | null {
  const v = nilai.trim();
  if (tipe === 'tanpa_periode') {
    return v === '' ? null : 'Dataset ini tanpa periode. Kosongkan isian periode.';
  }
  const pola = POLA[tipe];
  if (!pola) return null; // tipe tidak dikenal: biarkan backend yang memutuskan
  if (v === '') return `Periode wajib diisi. Contoh: ${pola.contoh}.`;
  if (!pola.regex.test(v)) {
    return `Periode "${v}" tidak sesuai tipe ${tipe}. Tulis seperti ${pola.contoh}.`;
  }
  return null;
}
