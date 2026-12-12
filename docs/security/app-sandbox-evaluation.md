# App Sandbox evaluation (SEC-13)

Status: evaluation only, for Ali to decide (ledger L74 item 4). Nothing here is enabled.

## Why consider it

Quark parses untrusted files in its own process: DuckDB reads CSV, JSON, Parquet and `.duckdb` files, and calamine reads XLSX. DuckDB treats data files as trusted, so a crafted file could crash Quark or, with a memory-corruption bug, run code as the user. SPL-27 turns on the hardened runtime, which stops code injection from outside, but a parser bug runs inside the process and can still read anything the user can. The App Sandbox (`com.apple.security.app-sandbox`) caps that to the app's container and the files the user picked.

## What the sandbox would break or need

| Area | Today | Under the sandbox |
|---|---|---|
| **Attach by path** | The user types a `.duckdb`/`.db` path; the backend opens it (`features/sources/attach.rs`). | A typed path is denied. Needs a native open panel (`tauri-plugin-dialog`, which brings NSOpenPanel) and `com.apple.security.files.user-selected.read-only`. The typed-path field goes away on macOS. |
| **Remembered sources** | Attached databases are reopened after a restart from `registry.json`. | The grant from the open panel ends when the app quits. Each attached path needs a security-scoped bookmark (`com.apple.security.files.bookmarks.app-scope`), stored in the registry and resolved at startup, with `startAccessingSecurityScopedResource` held while DuckDB has the file open. Tauri has no API for this; it's custom Objective-C/Swift glue. |
| **Attached databases that point elsewhere** | A `.duckdb` file may hold views over CSV/Parquet files beside it. | Only the picked file is readable; those views fail. Picking the folder instead works but widens the grant. |
| **Uploads** | The webview's file input sends the file to the local API, which copies it under the data folder. | Works with `user-selected.read-only`: WebKit's picker grants the read. |
| **Exports to Downloads** | Saved to `~/Downloads` (`src-tauri/src/downloads.rs`). | Needs `com.apple.security.files.downloads.read-write`. Otherwise unchanged. |
| **Data, DuckDB spill and caches** | `~/Library/Application Support/ml.splitwire.quark`, `~/Library/Caches/ml.splitwire.quark` (`duckdb-tmp`, `columnar`, `exports`). | Tauri's paths move into `~/Library/Containers/ml.splitwire.quark/`. Spill and cache keep working. Existing data is **not** visible there: upgrading users would lose their projects unless the first sandboxed build moves them, with Apple's container migration manifest (`container-migration.plist`). Shipping the sandbox early keeps that migration small. |
| **Loopback API** | The backend listens on `127.0.0.1`; the webview calls it. | Needs `com.apple.security.network.server` and `com.apple.security.network.client`. Still loopback only. |
| **DuckDB extensions** | Bundled build; autoload and autoinstall are off, external access is locked down. | No change. |
| **Logs** | `~/Library/Logs/ml.splitwire.quark`. | Move into the container. The release notes' path would change. |

The sandbox needs a real signing identity to be useful in practice: with ad-hoc signing every build has a new identity, so each update fails the container's recorded signature, and macOS may prompt for or block access to the user's data. That ties it to SEC-14 (Developer ID).

## Options

1. **No sandbox; hardened runtime only (today).** Nothing breaks. A parser bug reaches all the user's files.
2. **Sandbox with user-selected files and bookmarks.** Roughly: a dialog plugin, bookmark glue and registry change, five entitlements, and a container migration (or ship it first). Strong containment for the common case. Typed paths and cross-file views in attached databases are lost.
3. **Parse in a helper process.** Run DuckDB and calamine in a sandboxed XPC or child process with no file access beyond what the main app hands it. The best containment and no UX change, but it's a redesign of the runtime, not a loop task.

## Recommendation

Choose option 2, scheduled with Developer ID signing (SEC-14) and before many users have data outside a container, so there's no migration. Until then, stay on option 1: the hardened runtime and the CI entitlement check (SEC-16) are in place. Treat option 3 as the long-term direction if Quark starts opening files from strangers routinely.
