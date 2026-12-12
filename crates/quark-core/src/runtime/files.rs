//! Deleting cache files, uploads and orphans from the data folders, and sealing what stays.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use anyhow::Context;
use serde_json::Value;

use crate::runtime::cache::columnar_key::ColumnarKey;
use crate::runtime::mount::database_paths;
use crate::runtime::registry::RawRecord;

/// Deletes a columnar cache file and its write-ahead log. One that stays behind is evicted later.
pub(crate) fn remove_cache_files(key: &ColumnarKey, cache_dir: &Path) {
    for path in database_paths(&key.final_path(cache_dir)) {
        remove_with_retry(Path::new(&path));
    }
}

/// Makes a cache file read-only on disk (SEC-5, ledger L120). Engines attach it through hard
/// links (`mount/attach.rs`) that share this mode, and DuckDB keeps an attached path allowed even
/// after DETACH; the OS refuses a read-write reopen, as it refuses any write. On Windows this is
/// the read-only attribute. ponytail: a process running as root ignores the mode; the app never does.
pub(crate) fn seal(path: &Path) -> io::Result<()> {
    let mut permissions = fs::metadata(path)?.permissions();
    if !permissions.readonly() {
        permissions.set_readonly(true);
        fs::set_permissions(path, permissions)?;
    }
    Ok(())
}

/// Deletes a file, retrying once after 100 ms because Windows may still hold it.
/// An upload that stays behind is an orphan the next startup deletes; a cache file is evicted.
pub(crate) fn remove_with_retry(path: &Path) {
    // std ≥1.86 deletes read-only files on Windows too (rust-lang/rust#134679), so a sealed
    // cache needs no unseal first.
    let remove = || match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    };
    if remove().is_err() {
        thread::sleep(Duration::from_millis(100));
        if let Err(error) = remove() {
            tracing::warn!(path = %path.display(), %error, "could not delete file; leaving it for later cleanup");
        }
    }
}

/// Deletes files in `uploads` that no registry entry points at, comparing canonical paths, and
/// seals the rest: uploads saved before they were sealed on arrival (SEC-5, ledger L123).
/// A file that can't be deleted or sealed is logged: it must not stop the app from starting.
pub(crate) fn tidy_uploads(uploads: &Path, registry: &[RawRecord]) -> anyhow::Result<()> {
    let referenced: Vec<PathBuf> = registry
        .iter()
        .filter_map(|record| record.get("source").and_then(Value::as_str))
        .map(|source| fs::canonicalize(source).unwrap_or_else(|_| PathBuf::from(source)))
        .collect();
    for entry in fs::read_dir(uploads).context("listing uploads")? {
        let path = entry.context("listing uploads")?.path();
        let Ok(canonical) = fs::canonicalize(&path) else {
            continue;
        };
        if !canonical.is_file() {
            continue;
        }
        if referenced.contains(&canonical) {
            if let Err(error) = seal(&path) {
                tracing::warn!(path = %path.display(), %error, "could not seal an upload");
            }
        } else if let Err(error) = fs::remove_file(&path) {
            tracing::warn!(path = %path.display(), %error, "could not delete orphan upload");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
