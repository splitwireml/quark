import assert from 'node:assert/strict';
import test, { afterEach, beforeEach, mock } from 'node:test';
import { REVOKE_FALLBACK_MS, downloadBlob } from '../src/lib/downloads.ts';

const realCreate = URL.createObjectURL;
const realRevoke = URL.revokeObjectURL;
let created;
let revoked;
let clicks;
const click = (url, filename) => clicks.push({ url, filename });
const blob = new Blob(['a,b\n1,2\n'], { type: 'text/csv' });

beforeEach(() => {
  created = 0;
  revoked = [];
  clicks = [];
  URL.createObjectURL = () => `blob:tauri://localhost/export-${++created}`;
  URL.revokeObjectURL = (url) => revoked.push(url);
  mock.timers.enable({ apis: ['setTimeout'] });
});

afterEach(() => {
  mock.timers.reset();
  URL.createObjectURL = realCreate;
  URL.revokeObjectURL = realRevoke;
  delete globalThis.__QUARK_API__;
  delete globalThis.__quarkDownloadFinished;
});

function desktop() {
  globalThis.__QUARK_API__ = { base: 'http://127.0.0.1:4321', token: 'secret' };
}

test('download_desktop_success_says_saved_to_downloads', async () => {
  desktop();
  const saving = downloadBlob(blob, 'cars.csv', click);
  assert.deepEqual(clicks, [{ url: 'blob:tauri://localhost/export-1', filename: 'cars.csv' }]);
  globalThis.__quarkDownloadFinished({
    url: 'blob:tauri://localhost/export-1',
    filename: 'cars (1).csv',
    success: true
  });
  assert.equal(await saving, 'Saved to Downloads/cars (1).csv');
});

test('download_desktop_success_without_filename_uses_offered_name', async () => {
  desktop();
  const saving = downloadBlob(blob, 'cars.csv', click);
  globalThis.__quarkDownloadFinished({ url: 'blob:tauri://localhost/export-1', filename: null, success: true });
  assert.equal(await saving, 'Saved to Downloads/cars.csv');
});

test('download_desktop_failure_rejects_with_error', async () => {
  desktop();
  const saving = downloadBlob(blob, 'cars.csv', click);
  globalThis.__quarkDownloadFinished({ url: 'blob:tauri://localhost/export-1', filename: null, success: false });
  await assert.rejects(saving, { message: 'Could not save cars.csv' });
});

test('download_browser_says_downloaded_at_once', async () => {
  const saving = downloadBlob(blob, 'cars.csv', click);
  assert.equal(clicks.length, 1);
  assert.equal(await saving, 'Downloaded cars.csv');
  assert.deepEqual(revoked, []);
  mock.timers.tick(REVOKE_FALLBACK_MS);
  assert.deepEqual(revoked, ['blob:tauri://localhost/export-1']);
});

test('download_desktop_revokes_only_on_its_finished_event', async () => {
  desktop();
  const saving = downloadBlob(blob, 'cars.csv', click);
  mock.timers.tick(REVOKE_FALLBACK_MS - 1);
  globalThis.__quarkDownloadFinished({ url: 'blob:tauri://localhost/other', filename: null, success: true });
  assert.deepEqual(revoked, []);
  globalThis.__quarkDownloadFinished({ url: 'blob:tauri://localhost/export-1', filename: null, success: true });
  assert.deepEqual(revoked, ['blob:tauri://localhost/export-1']);
  await saving;
  mock.timers.tick(REVOKE_FALLBACK_MS);
  assert.deepEqual(revoked, ['blob:tauri://localhost/export-1']);
});

test('download_desktop_revokes_after_fallback_without_finished', () => {
  desktop();
  downloadBlob(blob, 'cars.csv', click).catch(() => {});
  assert.equal(REVOKE_FALLBACK_MS, 60_000);
  mock.timers.tick(REVOKE_FALLBACK_MS - 1);
  assert.deepEqual(revoked, []);
  mock.timers.tick(1);
  assert.deepEqual(revoked, ['blob:tauri://localhost/export-1']);
});
