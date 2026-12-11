// Saves an export through an anchor click and says where it went. In the desktop app the
// result arrives later: the webview's download handler calls the page global
// `__quarkDownloadFinished` (ledger L30). In the browser dev build it is known at once.

export type DownloadFinished = { url: string; filename?: string | null; success: boolean };

/** Revoke the object URL after this long if the desktop app never reports the download. */
export const REVOKE_FALLBACK_MS = 60_000;

type Waiting = (event: DownloadFinished) => void;
type Global = typeof globalThis & {
  __QUARK_API__?: unknown;
  __quarkDownloadFinished?: Waiting;
};

const host = globalThis as Global;
const waiting = new Map<string, Waiting>();

function dispatch(event: DownloadFinished): void {
  waiting.get(event.url)?.(event);
}

/**
 * Clicks a download link for `blob` and resolves with the message to show where the export
 * started: "Saved to Downloads/<name>" in the desktop app, "Downloaded <name>" in the browser.
 * Rejects with the error to show when the desktop save fails. If the desktop app never reports
 * the download, the URL is revoked after `REVOKE_FALLBACK_MS` and it resolves to the neutral
 * "Download started: <name>" (ledger L31), so the caller never stays busy.
 */
export function downloadBlob(
  blob: Blob,
  filename: string,
  click: (url: string, filename: string) => void = clickAnchor
): Promise<string> {
  const url = URL.createObjectURL(blob);
  if (!host.__QUARK_API__) {
    click(url, filename);
    setTimeout(() => URL.revokeObjectURL(url), REVOKE_FALLBACK_MS);
    return Promise.resolve(`Downloaded ${filename}`);
  }
  return new Promise((resolve, reject) => {
    const settle = (event?: DownloadFinished) => {
      clearTimeout(fallback);
      URL.revokeObjectURL(url);
      waiting.delete(url);
      if (waiting.size === 0 && host.__quarkDownloadFinished === dispatch) {
        delete host.__quarkDownloadFinished;
      }
      if (!event) resolve(`Download started: ${filename}`);
      else if (event.success) resolve(`Saved to Downloads/${event.filename || filename}`);
      else reject(new Error(`Could not save ${filename}`));
    };
    const fallback = setTimeout(() => settle(), REVOKE_FALLBACK_MS);
    waiting.set(url, settle);
    host.__quarkDownloadFinished = dispatch;
    click(url, filename);
  });
}

function clickAnchor(url: string, filename: string): void {
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = filename;
  document.body.append(anchor);
  anchor.click();
  anchor.remove();
}
