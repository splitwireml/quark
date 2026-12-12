// SPL-18 desktop polish: count formatting and the Chart canvas draft kept across relaunches.
import test from 'node:test';
import assert from 'node:assert/strict';
import { formatTick } from '../src/lib/visualize.ts';
import * as formatting from '../src/lib/format.ts';
import { formatCount } from '../src/lib/format.ts';
import { CHART_DRAFTS_STORAGE_KEY, readChartDrafts, restoreChartColumns } from '../src/lib/chart-drafts.ts';

test('a row count groups its thousands', () => {
  assert.equal(formatCount(2000000, 'en-US'), '2,000,000');
  assert.equal(formatCount(999, 'en-US'), '999');
  assert.equal(formatCount(0, 'en-US'), '0');
  assert.equal(formatCount(2000000, 'de-DE'), '2.000.000');
});

// A webview whose default locale is POSIX formats 2000000 as "2000000": the "2000000 rows" in SPL-18.
test('a count still groups its thousands when the locale is POSIX', () => {
  assert.equal(formatCount(2000000, 'en-US-u-va-posix'), '2,000,000');
  assert.equal(formatCount(12345, 'en-US-u-va-posix'), '12,345');
});

// Counts past 2^53 arrive as digit strings (shared/encode/scalar.rs) and must group the same way.
test('a count that arrives as a digit string groups its thousands', () => {
  assert.equal(formatCount('12345678901234567890', 'en-US'), '12,345,678,901,234,567,890');
  assert.equal(formatCount('9007199254740993', 'en-US-u-va-posix'), '9,007,199,254,740,993');
  assert.equal(formatCount('-9007199254740993', 'en-US'), '-9,007,199,254,740,993');
  assert.equal(formatCount('n/a', 'en-US'), 'n/a', 'text that is not a count is shown as it came');
});

const column = (name, extra = {}) => ({ name, type: 'VARCHAR', numeric: false, null_fraction: 0, profile_kind: 'categorical', ...extra });
const columns = [column('city'), column('amount', { type: 'DOUBLE', numeric: true, profile_kind: 'numeric' }), column('day', { type: 'DATE', profile_kind: 'date' })];

test('chart drafts are stored under their own versioned key', () => {
  assert.equal(CHART_DRAFTS_STORAGE_KEY, 'quark.chart-drafts.v1');
});

test('saved chart drafts read back by View id', () => {
  const raw = JSON.stringify({ view1: { columns: ['day', 'amount'], chart: 'line' }, view2: { columns: ['city'], chart: null } });
  assert.deepEqual(readChartDrafts(raw), { view1: { columns: ['day', 'amount'], chart: 'line' }, view2: { columns: ['city'], chart: null } });
});

test('unreadable chart drafts are dropped, readable ones kept', () => {
  for (const raw of [null, '', 'not json', '[]', '42', 'null']) assert.deepEqual(readChartDrafts(raw), {}, String(raw));
  const raw = JSON.stringify({
    good: { columns: ['city'], chart: 'bar' },
    noColumns: { chart: 'bar' },
    badColumns: { columns: 'city', chart: 'bar' },
    badColumn: { columns: ['city', 3], chart: 'bar' },
    badChart: { columns: ['city'], chart: 'radar' },
    notObject: 'city'
  });
  assert.deepEqual(readChartDrafts(raw), { good: { columns: ['city'], chart: 'bar' } });
});

test('a saved choice restores its columns in the saved order', () => {
  const restored = restoreChartColumns({ columns: ['day', 'amount'], chart: 'line' }, columns);
  assert.deepEqual(restored.map((item) => item.name), ['day', 'amount']);
  assert.equal(restored[1], columns[1], 'the View column itself, with its current type');
});

// Ledger L79: a missing column falls back to the normal empty state.
test('a saved choice naming a column the View no longer has restores nothing', () => {
  assert.deepEqual(restoreChartColumns({ columns: ['city', 'gone'], chart: 'bar' }, columns), []);
  assert.deepEqual(restoreChartColumns({ columns: [], chart: null }, columns), []);
  assert.deepEqual(restoreChartColumns(undefined, columns), []);
});

test('chart draft siblings survive storage and invalid options are dropped', () => {
  const draft = { columns: ['day', 'amount'], chart: 'line', metric: 'median', roles: { day: 'x', amount: 'y' },
    layout: 'stacked100', grain: 'month', formula: { expression: 'sum(amount)', label: 'Total' }, card: { align: 'end', font: 'mono', size: 'fit' } };
  assert.deepEqual(readChartDrafts(JSON.stringify({ view: draft })), { view: draft });
  for (const patch of [{ metric: 'bad' }, { roles: [] }, { roles: { day: 'bad' } }, { layout: 'bad' }, { grain: 'bad' },
    { formula: { expression: 2, label: 'Total' } }, { card: { align: 'bad' } }, { card: { font: 'bad' } }, { card: { size: 'bad' } }, { chart: 'toString' }]) {
    assert.deepEqual(readChartDrafts(JSON.stringify({ good: draft, bad: { ...draft, ...patch } })), { good: draft });
  }
});


test('the page box fits the page count with a five digit minimum', () => {
  assert.equal(typeof formatting.pageInputWidth, 'function');
  assert.equal(formatting.pageInputWidth(1), 'calc(5ch + 18px)');
  assert.equal(formatting.pageInputWidth(99999), 'calc(5ch + 18px)');
  assert.equal(formatting.pageInputWidth(100000), 'calc(6ch + 18px)');
  assert.equal(formatting.pageInputWidth(1000000), 'calc(7ch + 18px)');
});


test('chart values group four digits when the default locale is POSIX', () => {
  const NumberFormat = Intl.NumberFormat;
  try {
    Intl.NumberFormat = function (locale, options) { return new NumberFormat(locale ?? 'en-US-u-va-posix', options); };
    assert.equal(formatTick(1234), '1,234');
    assert.equal(formatTick(-9876), '-9,876');
  } finally { Intl.NumberFormat = NumberFormat; }
});
