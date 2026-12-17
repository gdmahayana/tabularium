// SPDX-License-Identifier: AGPL-3.0-only
// Jalankan: node --experimental-strip-types --test tests/frontend/
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { periksaPeriode, contohPeriode } from '../../src/lib/periode.ts';

test('periode sesuai tipe diterima', () => {
  assert.equal(periksaPeriode('tahunan', '2026'), null);
  assert.equal(periksaPeriode('tahunan', ' 2026 '), null);
  assert.equal(periksaPeriode('semesteran', '2026-S2'), null);
  assert.equal(periksaPeriode('triwulanan', '2026-Q4'), null);
  assert.equal(periksaPeriode('bulanan', '2026-12'), null);
  assert.equal(periksaPeriode('tanggal', '2026-03-15'), null);
  assert.equal(periksaPeriode('tanpa_periode', ''), null);
});

test('periode tidak sesuai tipe ditolak dengan contoh', () => {
  assert.match(periksaPeriode('tahunan', '26') ?? '', /2026/);
  assert.match(periksaPeriode('tahunan', '') ?? '', /wajib/);
  assert.notEqual(periksaPeriode('semesteran', '2026-S3'), null);
  assert.notEqual(periksaPeriode('triwulanan', '2026-Q5'), null);
  assert.notEqual(periksaPeriode('bulanan', '2026-13'), null);
  assert.notEqual(periksaPeriode('tanggal', '2026-02-32'), null);
  assert.notEqual(periksaPeriode('tanpa_periode', '2026'), null);
});

test('tipe tidak dikenal diserahkan ke backend', () => {
  assert.equal(periksaPeriode('lainnya', 'apa saja'), null);
  assert.equal(contohPeriode('lainnya'), '');
});
