//! Reading a sealed file (a cache, or an upload) through a hard link in one of the engine's own
//! folders.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context;
use duckdb::{Connection, OptionalExt};

use crate::runtime::cache::columnar_key::ColumnarKey;
use crate::runtime::files::seal;
use crate::runtime::registry::SourceRecord;
use crate::shared::sql::{quote_ident, sql_string};

/// Attaches a cache file read-only and returns the relation that reads its table.
/// Two sources over the same file share one cache, so a repeated attach is a no-op.
pub(crate) fn attach_cache(
    conn: &Connection,
    key: &ColumnarKey,
    file: &Path,
    spill: &Path,
) -> anyhow::Result<String> {
    Ok(format!(
        "{}.main.data",
        attach_alias(conn, key, file, spill)?
    ))
}

/// Like `attach_cache`, but returns the quoted alias of the attached cache file.
///
/// SEC-5 (ledger L120): the engine attaches a link to the cache in `spill` (`link_private`),
/// never the shared file. A cache already attached under its alias is reused as it is, so a
/// same-key mount after the cache was evicted still reads it (ledger L124, R-1).
pub(super) fn attach_alias(
    conn: &Connection,
    key: &ColumnarKey,
    file: &Path,
    spill: &Path,
) -> anyhow::Result<String> {
    let name = format!("cache_{}", &key.as_str()[..16]);
    let alias = quote_ident(&name);
    let attached = conn
        .query_row(
            "SELECT 1 FROM duckdb_databases() WHERE database_name = ?",
            [&name],
            |_| Ok(()),
        )
        .optional()?
        .is_some();
    if !attached {
        let link = spill.join(format!("{}.duckdb", key.as_str()));
        link_private(file, &link).context("could not link the cache")?;
        conn.execute_batch(&format!(
            "ATTACH {} AS {alias} (READ_ONLY)",
            sql_string(&link.to_string_lossy())
        ))?;
    }
    Ok(alias)
}

/// The path an engine reads `source`'s file at, which its allowlist names (with `<path>.wal` for
/// a database). An upload is read through a link in `links`, the engine's own folder on the
/// uploads' volume, so no allowlist names the upload itself (ledger L123, L126). Any other file
/// is the user's own, read in place (PRE-1).
pub(crate) fn read_path(source: &SourceRecord, links: &Path) -> anyhow::Result<PathBuf> {
    if source.kind != "upload" {
        return Ok(source.source.clone());
    }
    let name = source
        .source
        .file_name()
        .context("an upload has no file name")?;
    Ok(links.join(name))
}

/// Like `read_path`, but links an upload there first, sealing it if it isn't yet (an upload
/// the startup seal missed, ledger L126 P3-4). Fails closed: an upload is never read in place.
pub(crate) fn source_file(source: &SourceRecord, links: &Path) -> anyhow::Result<PathBuf> {
    let path = read_path(source, links)?;
    if path != source.source {
        seal(&source.source).context("could not seal the upload")?;
        link_private(&source.source, &path).context(
            "could not link the upload: the data folder's file system must support hard links",
        )?;
    }
    Ok(path)
}

/// Hard-links the sealed `file` at `link`, in an engine's own folder. DuckDB allows
/// `<attached path>.wal` for good, even after DETACH, and a scanned path takes writes too, so
/// whatever the engine's SQL plants lands there, private to it and gone with the folder; the
/// seal refuses a write through the link itself. `link` and `file` must share a volume: cache
/// links go in the spill folder under the cache folder, and upload links in `links/` under the
/// data folder.
///
/// The link replaces the name by rename, so on Unix a link a query is reading is never missing.
/// On Windows, std's rename can't replace a read-only file, and every link shares its sealed
/// file's read-only attribute: replacing an existing link fails closed there (ledger L126 P3-3).
fn link_private(file: &Path, link: &Path) -> std::io::Result<()> {
    let mut partial = link.as_os_str().to_owned();
    partial.push(".linking");
    let _ = fs::remove_file(&partial);
    fs::hard_link(file, &partial)?;
    fs::rename(&partial, link)
}
