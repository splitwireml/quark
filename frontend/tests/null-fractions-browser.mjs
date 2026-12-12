// Mocked real-App regressions: no backend or user data is touched.
import test, { before, after } from 'node:test';
import assert from 'node:assert/strict';
import { createServer } from 'vite';
import * as playwright from 'playwright';
let server, browser;
before(async () => {
  server = await createServer({ root: new URL('..', import.meta.url).pathname, server: { host: '127.0.0.1', port: 0 } });
  await server.listen();
  // QUARK_LIVE_BROWSER picks the engine, as in tests/live/harness.mjs; this file defaults to chromium.
  browser = await playwright[process.env.QUARK_LIVE_BROWSER || 'chromium'].launch({ headless: true, ...(process.env.PLAYWRIGHT_EXECUTABLE_PATH ? { executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH } : {}) });
});
after(async () => { await browser?.close(); await server?.close(); });
const NEW_QUERY_ROW = 1_000_000;
const deferred = () => { let resolve; const promise = new Promise(r => resolve = r); return { promise, resolve }; };
async function openGrid({ extraView = false } = {}) {
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  const fractions = [], joins = [], queries = [], errors = [];
  page.on('pageerror', error => errors.push(error.message));
  const join = { left: { node_id: 'node', sql: 'SELECT * FROM t' }, right: { node_id: 'node', sql: 'SELECT * FROM t' }, left_keys: ['id'], right_keys: ['id'] };
  const version = { id: 'v1', number: 1, nodeId: 'node', dataset: 't', sql: 'SELECT * FROM t', columns: ['id', 'n'], hiddenColumns: [], timestamp: '2026-12-12T00:00:00Z', changes: [], join, controls: { sql: 'SELECT * FROM t', filters: [], sorts: [], dedupeColumns: [] } };
  const histories = [{
    id: 'view', projectId: 'test', name: 'Pending View', kind: 'derived', nodeId: 'node', dataset: 't', activeVersionId: 'v2', pendingParentId: null, pendingChanges: [],
    versions: [version, { ...version, id: 'v2', number: 2, parentId: 'v1', join: undefined, controls: { ...version.controls, dedupeColumns: ['id'] } }],
  }];
  // A second View whose only Version replays a join, with no dedupe keys.
  if (extraView) histories.push({ id: 'joined', projectId: 'test', name: 'Joined View', kind: 'derived', nodeId: 'node', dataset: 't', activeVersionId: 'v1', pendingParentId: null, pendingChanges: [], versions: [version] });
  await page.addInitScript(list => localStorage.setItem('quark.versioning.v2', JSON.stringify(list)), histories);
  const column = (name, fraction) => ({ name, type: 'BIGINT', numeric: true, null_fraction: fraction, profile_kind: 'numeric' });
  await page.route('**/api/**', async route => {
    const path = new URL(route.request().url()).pathname;
    let body;
    if (path === '/api/projects') body = [{ id: 'test', name: 'Fraction test', node_id: 'node', source_count: 0 }];
    else if (path.endsWith('/sources') || path.endsWith('/views')) body = [];
    else if (path === '/api/join-workspaces') {
      const gate = deferred(); joins.push(gate); await gate.promise;
      await route.fulfill({ status: 503, json: { detail: 'Join preview failed' } }).catch(() => {}); return;
    } else if (path.endsWith('/sql/null-fractions')) {
      const q = route.request().postDataJSON(), gate = deferred();
      fractions.push({ q, gate });
      if (q.dedupe_columns.length) await gate.promise;
      body = { columns: [column('id', 0), column('n', q.dedupe_columns.length ? 0.25 : 0.9)], total_rows: 1000 };
    } else if (path.endsWith('/sql')) {
      const q = route.request().postDataJSON();
      queries.push(q);
      // Rows of an undeduped query start at NEW_QUERY_ROW, so they are recognisable under the old page.
      const base = q.dedupe_columns.length ? 0 : NEW_QUERY_ROW;
      body = { columns: [column('id', 0), column('n', null)], rows: Array.from({ length: q.page_size }, (_, i) => ({ id: base + (q.page - 1) * q.page_size + i, n: null })), page: q.page, page_size: q.page_size, total_rows: 1000, total_pages: Math.ceil(1000 / q.page_size), elapsed_ms: 1, sql: q.sql };
    } else throw new Error(`Unexpected API: ${path}`);
    await route.fulfill({ json: body }).catch(() => {});
  });
  await page.goto(server.resolvedUrls.local[0]);
  await page.getByRole('button', { name: 'Fraction test 0 sources' }).click();
  await page.getByRole('button', { name: /Pending View/ }).first().click();
  await page.locator('tbody td[data-column]').first().waitFor();
  await page.waitForFunction(() => document.querySelector('th .gauge-row[aria-label="Null fraction pending"]'));
  return { page, fractions, joins, queries, errors, async close() { fractions.forEach(f => f.gate.resolve()); joins.forEach(j => j.resolve()); await page.close(); } };
}

test('restoring a join Version while its preview waits keeps fractions tied to the displayed query', async () => {
  const grid = await openGrid();
  try {
    const { page, fractions, joins } = grid;
    await page.getByRole('button', { name: /v2.*2 saved/i }).click();
    await page.getByRole('group', { name: 'Versions', exact: true }).getByRole('button', { name: /v1/i }).click();
    await page.waitForTimeout(150);
    assert.equal(joins.length, 1, 'the join preview is still awaiting its response');
    fractions[0].gate.resolve();
    await page.locator('th .gauge-row[aria-label="25% null"]').waitFor({ timeout: 1500 });
    assert.equal(fractions.length, 1, 'changed controls must not ask for another relation while the old page is displayed');
    assert.deepEqual(fractions[0].q, grid.queries[0], 'the follow-up sends the exact displayed-page request');
    joins[0].resolve();
    await page.getByText('Join preview failed', { exact: true }).waitFor();
    assert.equal(await page.locator('th .gauge-row[aria-label="25% null"]').count(), 1, 'failed restore preserves the correct measured fraction');
    assert.deepEqual(grid.errors, []);
  } finally { await grid.close(); }
});

test('promoting another page does not abort or restart an in-flight fraction scan', async () => {
  const grid = await openGrid();
  try {
    const { page, fractions } = grid;
    await page.locator('.table-scroll').evaluate(el => { el.scrollTop = 120 * 34; });
    await page.waitForFunction(() => [...document.querySelectorAll('td[data-column="id"]')].some(cell => Number(cell.textContent) >= 100));
    await page.waitForTimeout(150);
    assert.equal(fractions.length, 1, 'a page promotion must retain the first follow-up');
    fractions[0].gate.resolve();
    await page.locator('th .gauge-row[aria-label="25% null"]').waitFor({ timeout: 1500 });
    assert.ok(await page.locator('td[data-column="id"]').evaluateAll(cells => cells.some(cell => Number(cell.textContent) >= 100)), 'the merged fractions keep the promoted rows');
    assert.deepEqual(grid.errors, []);
  } finally { await grid.close(); }
});

test('the columns menu retains its gauge when pending fractions settle, including reduced motion', async () => {
  for (const reducedMotion of ['no-preference', 'reduce']) {
    const grid = await openGrid();
    try {
      const { page, fractions } = grid;
      await page.emulateMedia({ reducedMotion });
      await page.locator('summary').filter({ hasText: 'Columns' }).click();
      const gauge = await page.locator('.row[data-column="n"] .gauge-row').elementHandle();
      assert.ok(gauge, 'pending state uses the shared gauge');
      fractions[0].gate.resolve();
      await page.locator('th .gauge-row[aria-label="25% null"]').waitFor();
      assert.equal(await gauge.evaluate(el => el.isConnected), true, 'measured state retains the pending gauge element');
      assert.equal(await gauge.getAttribute('aria-label'), '25% null');
      const duration = await gauge.evaluate(el => getComputedStyle(el.querySelector('.fill')).transitionDuration);
      if (reducedMotion === 'reduce') assert.ok(duration.split(',').every(value => parseFloat(value) <= 0.001), duration);
      else assert.equal(duration, '0.18s, 0.18s');
      if (process.env.QUARK_SCREENSHOTS) {
        await page.waitForTimeout(250);
        await page.screenshot({ path: `${process.env.QUARK_SCREENSHOTS}/menu-${reducedMotion}-light.png` });
        await page.evaluate(() => { document.documentElement.dataset.theme = 'dark'; });
        await page.screenshot({ path: `${process.env.QUARK_SCREENSHOTS}/menu-${reducedMotion}-dark.png` });
      }
    } finally { await grid.close(); }
  }
});

test('the frontend exposes only the SQL fraction API used by its pages', async () => {
  const api = await server.ssrLoadModule('/src/lib/api.ts');
  assert.equal(typeof api.getSqlNullFractions, 'function');
  assert.equal('getDatasetNullFractions' in api, false);
});

// SPL-22 T4b (ledger L98): while a version restore or openDataset awaits its join preview,
// the controls already describe the new query but the grid still shows the old page.
// Background pages and held-thumb snapshots must not put the new query's rows under it.
async function scrollAndDragOldPage(grid, since) {
  const { page, queries } = grid;
  await page.locator('.table-scroll').evaluate(el => { el.scrollTop = 120 * 34; });
  await page.waitForTimeout(400);
  await page.locator('.table-scroll').evaluate(el => { el.scrollTop = 240 * 34; });
  await page.waitForTimeout(400);
  const track = await page.locator('.row-scrollbar').boundingBox();
  const thumb = await page.getByRole('scrollbar').boundingBox();
  await page.mouse.move(thumb.x + thumb.width / 2, thumb.y + thumb.height / 2);
  await page.mouse.down();
  await page.mouse.move(thumb.x + thumb.width / 2, track.y + track.height * 0.7, { steps: 5 });
  await page.waitForTimeout(400);
  const heldRows = await page.locator('td[data-column="id"]').evaluateAll(cells => cells.map(cell => Number(cell.textContent)));
  await page.mouse.up();
  await page.waitForTimeout(500);
  const rows = await page.locator('td[data-column="id"]').evaluateAll(cells => cells.map(cell => Number(cell.textContent)));
  const during = queries.slice(since);
  return { heldRows, rows, during, background: during.filter(q => q.page_size === queries[0].page_size), snapshots: during.filter(q => q.page_size < queries[0].page_size) };
}
function assertOldPageKept(grid, seen) {
  const shown = ({ sql, filters, sorts, dedupe_columns }) => ({ sql, filters, sorts, dedupe_columns });
  assert.ok(seen.background.length > 0, 'scrolling must fetch background pages');
  assert.ok(seen.snapshots.length > 0, 'holding the thumb must fetch a snapshot');
  for (const q of seen.during) assert.deepEqual(shown(q), shown(grid.queries[0]), `page ${q.page} (size ${q.page_size}) was fetched for the query being restored, not the displayed one`);
  assert.ok(seen.heldRows.every(id => id < NEW_QUERY_ROW), `held snapshot shows rows of the new query: ${seen.heldRows.filter(id => id >= NEW_QUERY_ROW).slice(0, 3)}`);
  assert.ok(seen.rows.every(id => id < NEW_QUERY_ROW), `old page shows rows of the new query: ${seen.rows.filter(id => id >= NEW_QUERY_ROW).slice(0, 3)}`);
}

test('scrolling while a join Version restore waits keeps the old page on its own query', async () => {
  const grid = await openGrid();
  try {
    const { page, joins } = grid;
    grid.fractions[0].gate.resolve();
    await page.getByRole('button', { name: /v2.*2 saved/i }).click();
    await page.getByRole('group', { name: 'Versions', exact: true }).getByRole('button', { name: /v1/i }).click();
    await page.waitForTimeout(150);
    assert.equal(joins.length, 1, 'the join preview is still awaiting its response');
    await page.keyboard.press('Escape');
    const seen = await scrollAndDragOldPage(grid, grid.queries.length);
    assert.equal(joins.length, 1);
    assertOldPageKept(grid, seen);
    assert.deepEqual(grid.errors, []);
  } finally { await grid.close(); }
});

test('scrolling while openDataset waits for a join preview keeps the old page on its own query', async () => {
  const grid = await openGrid({ extraView: true });
  try {
    const { page, joins } = grid;
    grid.fractions[0].gate.resolve();
    await page.getByRole('button', { name: /Joined View/ }).first().click();
    for (let i = 0; i < 20 && !joins.length; i++) await page.waitForTimeout(50);
    assert.equal(joins.length, 1, 'opening the joined View awaits its join preview');
    const seen = await scrollAndDragOldPage(grid, grid.queries.length);
    assert.equal(joins.length, 1);
    assertOldPageKept(grid, seen);
    assert.deepEqual(grid.errors, []);
  } finally { await grid.close(); }
});
