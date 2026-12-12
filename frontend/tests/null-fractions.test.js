// SPL-22 T4: a deduped page over a large cached target sends `null_fraction: null` for columns it
// has not measured yet; a follow-up request fills them (plan option 3b, ledger L83(b)).
import test from 'node:test';
import assert from 'node:assert/strict';
import { columnsAtNullFraction, isNullFractionPending, mergeNullFractions, nullFractionsKey } from '../src/lib/null-fractions.ts';

const column = (name, null_fraction) => ({ name, type: 'BIGINT', numeric: true, null_fraction, profile_kind: 'numeric' });
const page = () => ({
  columns: [column('id', 0), column('n', null), column('note', null)],
  rows: [{ id: 1, n: null, note: 'a' }],
  total_rows: 1000,
  total_pages: 10,
  page: 1,
  page_size: 100,
  elapsed_ms: 12,
  sql: 'SELECT * FROM t'
});
const followUp = () => ({ columns: [column('id', 0), column('n', 0.25), column('note', 0.5)], total_rows: 1000 });
const request = { sql: 'SELECT * FROM t', filters: [], sorts: [], dedupe_columns: ['k'], page: 1, page_size: 100 };

test('a null fraction is pending only when it is null', () => {
  assert.equal(isNullFractionPending(column('n', null)), true);
  assert.equal(isNullFractionPending(column('n', 0)), false);
  assert.equal(isNullFractionPending(column('n', 0.4)), false);
});

test('a follow-up merges its fractions into the page it was asked for', () => {
  const key = nullFractionsKey(request);
  const merged = mergeNullFractions(page(), followUp(), key, key);
  assert.deepEqual(merged.columns.map((c) => [c.name, c.null_fraction]), [['id', 0], ['n', 0.25], ['note', 0.5]]);
  assert.deepEqual(merged.rows, page().rows, 'rows are kept');
  assert.equal(merged.total_rows, 1000);
  assert.equal(merged.sql, 'SELECT * FROM t');
});

test('a follow-up fills columns by name and leaves measured ones alone', () => {
  const key = nullFractionsKey(request);
  const current = page();
  current.columns[0] = column('id', 0.1);
  const reordered = { columns: [column('note', 0.5), column('n', 0.25), column('id', 0.9)], total_rows: 1000 };
  const merged = mergeNullFractions(current, reordered, key, key);
  assert.deepEqual(merged.columns.map((c) => [c.name, c.null_fraction]), [['id', 0.1], ['n', 0.25], ['note', 0.5]]);
});

test('a stale follow-up is dropped', () => {
  const asked = nullFractionsKey(request);
  const now = nullFractionsKey({ ...request, filters: [{ column: 'id', operator: '>', value: 3 }] });
  assert.notEqual(asked, now);
  const current = page();
  assert.equal(mergeNullFractions(current, followUp(), asked, now), current, 'the page is returned unchanged');
  assert.equal(current.columns[1].null_fraction, null);
});

test('the follow-up key ignores paging, so the next page still takes it', () => {
  assert.equal(nullFractionsKey(request), nullFractionsKey({ ...request, page: 2 }));
  assert.equal(nullFractionsKey(request), nullFractionsKey({ ...request, page_size: 500 }));
  assert.notEqual(nullFractionsKey(request), nullFractionsKey({ ...request, dedupe_columns: ['n'] }));
  assert.notEqual(nullFractionsKey(request), nullFractionsKey({ ...request, sql: 'SELECT 1' }));
});

test('hide-by-null skips pending columns', () => {
  const columns = [column('id', 0), column('n', null), column('note', 0.5), column('empty', 1)];
  assert.deepEqual(columnsAtNullFraction(columns, 0.5).map((c) => c.name), ['note', 'empty']);
  assert.deepEqual(columnsAtNullFraction(columns, 0).map((c) => c.name), ['id', 'note', 'empty'], 'null >= 0 is true in JS; pending must still be skipped');
  assert.deepEqual(columnsAtNullFraction(columns, 1).map((c) => c.name), ['empty']);
});

test('fraction request identity includes the target node', () => {
  assert.notEqual(nullFractionsKey({ ...request, targetNodeId: 'left' }), nullFractionsKey({ ...request, targetNodeId: 'right' }));
});
