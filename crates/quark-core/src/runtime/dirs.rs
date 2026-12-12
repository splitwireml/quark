//! Data and cache folders, spill configuration and DuckDB lockdown.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use duckdb::{Config, Connection};
use uuid::Uuid;

use crate::shared::sql::sql_string;

// Match request validation's private MAX_PAGE_SIZE so rowid filters stay dynamic for a full page.
const DYNAMIC_OR_FILTER_THRESHOLD: &str = "1000";

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("filesystem error: {0}")]
    Io(#[from] io::Error),
    #[error("DuckDB error: {0}")]
    Duckdb(#[from] duckdb::Error),
}

/// The app's two roots: durable data and disposable cache.
#[derive(Debug, Clone)]
pub struct Dirs {
    pub data: PathBuf,
    pub cache: PathBuf,
}

impl Dirs {
    pub fn uploads(&self) -> PathBuf {
        self.data.join("uploads")
    }

    pub fn spill(&self) -> PathBuf {
        self.cache.join("duckdb-tmp")
    }

    /// Engines' private links to uploads, on the uploads' own volume; emptied at startup.
    pub fn links(&self) -> PathBuf {
        self.data.join("links")
    }

    pub fn columnar(&self) -> PathBuf {
        self.cache.join("columnar")
    }

    /// Holds the files an export is writing or streaming; emptied at startup.
    pub fn exports(&self) -> PathBuf {
        self.cache.join("exports")
    }

    pub fn projects_file(&self) -> PathBuf {
        self.data.join("projects.json")
    }

    pub fn registry_file(&self) -> PathBuf {
        self.data.join("registry.json")
    }
}

/// The configuration every connection opens with: no extension is installed, autoloaded or taken
/// from the community repository (SEC-6). The ones Quark uses are compiled in.
pub fn duckdb_config() -> duckdb::Result<Config> {
    Config::default()
        .with("autoinstall_known_extensions", "false")?
        .with("autoload_known_extensions", "false")?
        .with("allow_community_extensions", "false")?
        .with("dynamic_or_filter_threshold", DYNAMIC_OR_FILTER_THRESHOLD)
}

/// Creates the spill folder and points DuckDB's `temp_directory` at it.
pub fn configure_spill(conn: &Connection, dirs: &Dirs) -> Result<(), EngineError> {
    let spill = dirs.spill();
    fs::create_dir_all(&spill)?;
    set_temp_directory(conn, &spill)
}

/// An engine's own folders, removed when this drops (SEC-5): its spill folder,
/// `duckdb-tmp/<uuid>`, which also holds its links to caches, and its links folder,
/// `links/<uuid>` under the data folder, which holds its links to uploads.
#[derive(Debug)]
pub(crate) struct EngineSpill {
    spill: PathBuf,
    links: PathBuf,
}

impl EngineSpill {
    /// New, empty folders of the engine's own: one pair per instance, so a reopened engine never
    /// shares a folder with the one it replaces (ledger L59). Start-up empties `duckdb-tmp` and
    /// `links`, which sweeps the folders a crash leaves behind.
    pub(crate) fn create(dirs: &Dirs) -> io::Result<Self> {
        let id = Uuid::new_v4().simple().to_string();
        let folders = Self {
            spill: dirs.spill().join(&id),
            links: dirs.links().join(&id),
        };
        fs::create_dir_all(&folders.spill)?;
        fs::create_dir_all(&folders.links)?;
        Ok(folders)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.spill
    }

    /// Where the engine links uploads: a hard link can't cross volumes, so this sits on the
    /// uploads' volume, outside every allowed directory (ledger L126).
    pub(crate) fn links(&self) -> &Path {
        &self.links
    }

    /// Makes `links/` and removes the folders a crash left there: only `<32-hex>` folders, the
    /// names `create` gives, so anything else a user keeps there survives (ledger L128).
    pub(crate) fn sweep_links(dirs: &Dirs) -> io::Result<()> {
        let links = dirs.links();
        fs::create_dir_all(&links)?;
        for entry in fs::read_dir(&links)?.flatten() {
            let name = entry.file_name();
            let ours = name.len() == 32
                && name
                    .to_str()
                    .is_some_and(|name| name.bytes().all(|b| b.is_ascii_hexdigit()));
            if ours
                && entry.file_type().is_ok_and(|kind| kind.is_dir())
                && let Err(error) = fs::remove_dir_all(entry.path())
            {
                tracing::warn!(%error, folder = %entry.path().display(), "could not remove stale links");
            }
        }
        Ok(())
    }

    /// Points `conn`'s `temp_directory` at the spill folder.
    pub(crate) fn serve(&self, conn: &Connection) -> Result<(), EngineError> {
        set_temp_directory(conn, &self.spill)
    }
}

impl Drop for EngineSpill {
    fn drop(&mut self) {
        for folder in [&self.spill, &self.links] {
            if let Err(error) = fs::remove_dir_all(folder)
                && error.kind() != io::ErrorKind::NotFound
            {
                tracing::warn!(%error, folder = %folder.display(), "could not remove an engine folder");
            }
        }
    }
}

/// Points `temp_directory` at a new folder of the engine's own (`EngineSpill::create`).
pub(crate) fn configure_engine_spill(
    conn: &Connection,
    dirs: &Dirs,
) -> Result<EngineSpill, EngineError> {
    let spill = EngineSpill::create(dirs)?;
    spill.serve(conn)?;
    Ok(spill)
}

fn set_temp_directory(conn: &Connection, folder: &Path) -> Result<(), EngineError> {
    let path = folder.to_string_lossy();
    conn.execute_batch(&format!("SET temp_directory = {}", sql_string(&path)))?;
    Ok(())
}

/// Restricts file access to `paths`, then turns external access off and locks the configuration.
pub fn lock_down_paths(conn: &Connection, paths: &[String]) -> Result<(), EngineError> {
    lock_down(conn, "allowed_paths", paths)
}

/// Restricts file access to everything under `dirs`, then turns external access off and locks the
/// configuration.
pub fn lock_down_dirs(conn: &Connection, dirs: &[String]) -> Result<(), EngineError> {
    lock_down(conn, "allowed_directories", dirs)
}

/// Ends setup for good: after this no `SET` succeeds (SEC-6), so nothing may follow it.
fn lock_down(conn: &Connection, setting: &str, allowed: &[String]) -> Result<(), EngineError> {
    // Ledger L33: spill at most 32 GiB, not DuckDB's 90% of the free disk.
    conn.execute_batch("SET max_temp_directory_size = '32GiB'")?;
    if !allowed.is_empty() {
        let list = allowed
            .iter()
            .map(|item| sql_string(item))
            .collect::<Vec<_>>()
            .join(", ");
        conn.execute_batch(&format!("SET {setting} = [{list}]"))?;
    }
    conn.execute_batch("SET enable_external_access = false")?;
    conn.execute_batch("SET lock_configuration = true")?;
    Ok(())
}

#[cfg(test)]
mod tests;
