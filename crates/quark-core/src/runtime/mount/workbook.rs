//! Workbook sources: the typed cache each one reads, and how nodes and workspaces open it.

use std::path::{Path, PathBuf};

use duckdb::Connection;

use super::datasets::sheet_datasets;
use super::{ViewInfo, attach_alias, mount_dataset};
use crate::relation::describe::SHEET_VIEW;
use crate::runtime::cache::columnar_key::ColumnarKey;
use crate::runtime::cache::workbook::sheet_names;
use crate::runtime::cache::workbook_import::{import_workbook, workbook_key};
use crate::runtime::dirs::{
    Dirs, EngineSpill, configure_engine_spill, duckdb_config, lock_down_dirs,
};
use crate::runtime::registry::{ProjectRecord, SourceRecord};
use crate::shared::sql::{quote_ident, sql_string};

pub(crate) fn is_workbook(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("xlsx"))
}

/// The sheets the user picked, or every sheet of the workbook.
fn sheets_of(source: &SourceRecord) -> anyhow::Result<Vec<String>> {
    match &source.sheets {
        Some(sheets) => Ok(sheets.clone()),
        None => sheet_names(&source.source),
    }
}

/// The source's cache file and key, importing the workbook first when the cache is missing or evicted.
fn ready_cache(
    source: &SourceRecord,
    cache_dir: &Path,
) -> anyhow::Result<(ColumnarKey, PathBuf, Vec<String>)> {
    let sheets = sheets_of(source)?;
    let file = import_workbook(&source.source, &sheets, cache_dir)?;
    let key = workbook_key(&source.source, &sheets)?;
    key.touch(cache_dir);
    Ok((key, file, sheets))
}

/// The workbook's cache key, without importing it or opening an engine.
pub(crate) fn cache_key(source: &SourceRecord) -> Option<ColumnarKey> {
    if !is_workbook(&source.source) {
        return None;
    }
    sheets_of(source)
        .ok()
        .and_then(|sheets| workbook_key(&source.source, &sheets).ok())
}

/// Opens a workbook node: each sheet a view in `main` over the cache, attached read-only through
/// a link in the engine's own spill folder (SPL-24 T10), so no sheet is copied into memory.
pub(crate) fn open_node(
    source: &SourceRecord,
    dirs: &Dirs,
) -> anyhow::Result<(Connection, EngineSpill)> {
    let (key, file, sheets) = ready_cache(source, &dirs.cache)?;
    let conn = Connection::open_in_memory_with_flags(duckdb_config()?)?;
    let spill = configure_engine_spill(&conn, dirs)?;
    let alias = attach_alias(&conn, &key, &file, spill.path())?;
    for sheet in &sheets {
        let table = quote_ident(sheet);
        conn.execute_batch(&format!(
            "CREATE VIEW main.{table} AS SELECT * FROM {alias}.main.{table}; \
             COMMENT ON VIEW main.{table} IS {}",
            sql_string(&format!("{SHEET_VIEW}{alias}"))
        ))?;
    }
    // SEC-5: the node reads only the cache it attached above, through its private link. The
    // link is sealed like the cache (ledger L122), so the list stays empty.
    lock_down_dirs(&conn, &[])?;
    Ok((conn, spill))
}

/// Attaches the workbook's typed cache through a link in `spill` and returns the quoted origin
/// of `sheet` in it, with the cache file.
pub(crate) fn attach_sheet(
    conn: &Connection,
    source: &SourceRecord,
    sheet: &str,
    cache_dir: &Path,
    spill: &Path,
) -> anyhow::Result<(String, PathBuf)> {
    let (key, file, _) = ready_cache(source, cache_dir)?;
    let alias = attach_alias(conn, &key, &file, spill)?;
    Ok((format!("{alias}.main.{}", quote_ident(sheet)), file))
}

/// Mounts each sheet as a view in its own schema over the attached cache.
pub(super) fn mount(
    conn: &Connection,
    project: &ProjectRecord,
    source: &SourceRecord,
    cache_dir: &Path,
    spill: &Path,
) -> anyhow::Result<Vec<ViewInfo>> {
    let (key, file, sheets) = ready_cache(source, cache_dir)?;
    let alias = attach_alias(conn, &key, &file, spill)?;
    sheet_datasets(&sheets)
        .iter()
        .map(|item| {
            let origin = format!("{alias}.main.{}", quote_ident(&item.name));
            mount_dataset(conn, project, source, item, &origin)
        })
        .collect()
}
