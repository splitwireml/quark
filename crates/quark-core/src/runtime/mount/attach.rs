//! Attaching a sealed cache file to an engine, through a hard link in the engine's own folder.

use std::fs;
use std::path::Path;

use anyhow::Context;
use duckdb::Connection;

use crate::runtime::cache::columnar_key::ColumnarKey;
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
/// SEC-5 (ledger L120): the engine attaches a hard link to the cache in `spill`, its own folder,
/// never the shared file. DuckDB allows `<attached path>.wal` for good, even after DETACH, so the
/// log anyone could plant is the link's, private to this engine and gone with its folder. The
/// cache is sealed read-only on disk (`files::seal`), so the link can't be reopened for writing.
/// `spill` is on the same volume as the cache: both live under the cache folder.
pub(super) fn attach_alias(
    conn: &Connection,
    key: &ColumnarKey,
    file: &Path,
    spill: &Path,
) -> anyhow::Result<String> {
    let alias = quote_ident(&format!("cache_{}", &key.as_str()[..16]));
    let link = spill.join(format!("{}.duckdb", key.as_str()));
    // Whatever sits at the name (an earlier link, or a file the engine's own SQL planted) goes,
    // so the engine only ever attaches the cache itself.
    let _ = fs::remove_file(&link);
    fs::hard_link(file, &link).context("could not link the cache")?;
    conn.execute_batch(&format!(
        "ATTACH IF NOT EXISTS {} AS {alias} (READ_ONLY)",
        sql_string(&link.to_string_lossy())
    ))?;
    Ok(alias)
}
