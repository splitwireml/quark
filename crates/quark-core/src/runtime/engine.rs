//! The engines: a DuckDB connection with its mounted views and caches, and how a source opens one.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use anyhow::{Context, bail};
use duckdb::{AccessMode, Connection, InterruptHandle};

use super::cache::columnar_key::ColumnarKey;
use super::cache::numbered::NumberedCache;
use super::cache::responses::{ResponseCache, source_files};
use super::cache::results::ResultCache;
use super::cache::stats::StatsCache;
use super::dirs::{
    Dirs, EngineSpill, configure_engine_spill, duckdb_config, lock_down_dirs, lock_down_paths,
};
use super::mount::workbook::open_node as workbook_node;
use super::mount::{ViewInfo, attach_cache, import_job, mark_cache_view, source_file};
use super::pool::{ReaderPool, reader_count};
use super::registry::{SourceRecord, upload_files};
use crate::shared::sql::{quote_ident, scan_expression};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineKind {
    Workspace { project_id: String, node_id: String },
    Node { node_id: String },
}

/// Work done so far, so tests can tell a cache hit from a recomputation.
#[derive(Debug, Default)]
pub struct Counters {
    pub count_queries: AtomicU64,
}

/// The connection that changes the catalog, and the views mounted through it by source id.
pub struct Primary {
    pub conn: Connection,
    pub mounted: BTreeMap<String, Vec<ViewInfo>>,
}

pub struct Engine {
    pub kind: EngineKind,
    primary: Mutex<Primary>,
    /// Readers cloned from the primary: queries run here, in parallel (see `cancel`).
    pub(crate) pool: ReaderPool,
    pub stats: Mutex<StatsCache>,
    pub results: Mutex<ResultCache>,
    pub(crate) numbered: Mutex<NumberedCache>,
    pub(crate) responses: Mutex<ResponseCache>,
    /// Functions and macros that make a response uncacheable, read from the catalog on first use.
    pub(crate) volatile: OnceLock<HashSet<String>>,
    /// Every file this engine reads, so a response is only reused while none of them changed.
    pub(crate) source_files: Vec<PathBuf>,
    /// Which of `source_files` are uploads, sealed on arrival.
    pub(crate) uploads: HashSet<PathBuf>,
    #[doc(hidden)]
    pub counters: Counters,
    /// Tickets of the queries running now, with the handle that interrupts each one's reader.
    pub(crate) active: Mutex<HashMap<u64, Arc<InterruptHandle>>>,
    pub(crate) next_ticket: AtomicU64,
    /// Cache files that were ready when this workspace opened; each mount attaches a hard link
    /// to one in the engine's own spill folder (T10a), so the allow-list names none of them.
    pub(crate) caches: HashMap<ColumnarKey, PathBuf>,
    /// The cache folder, where a workspace imports a workbook that has no cache yet.
    pub(crate) cache_dir: PathBuf,
    /// The engine's own spill folder; shared with result builds, so it goes after the last
    /// connection that spills into it closes.
    pub(crate) spill: Option<Arc<EngineSpill>>,
}

/// Locks `mutex`, recovering its data if a panicking thread poisoned it.
pub fn lock_recovering<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Engine {
    pub fn new(kind: EngineKind, conn: Connection) -> duckdb::Result<Self> {
        let pool = ReaderPool::new(&conn, reader_count())?;
        Ok(Self {
            kind,
            primary: Mutex::new(Primary {
                conn,
                mounted: BTreeMap::new(),
            }),
            pool,
            stats: Mutex::new(StatsCache::default()),
            results: Mutex::new(ResultCache::default()),
            numbered: Mutex::new(NumberedCache::default()),
            responses: Mutex::new(ResponseCache::default()),
            volatile: OnceLock::new(),
            source_files: Vec::new(),
            uploads: HashSet::new(),
            counters: Counters::default(),
            active: Mutex::new(HashMap::new()),
            next_ticket: AtomicU64::new(0),
            caches: HashMap::new(),
            cache_dir: PathBuf::new(),
            spill: None,
        })
    }

    /// Keeps the spill folder until this engine and every result build it started are gone.
    pub(crate) fn hold_spill(&mut self, spill: EngineSpill) {
        let spill = Arc::new(spill);
        self.results
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .hold_spill(Arc::clone(&spill));
        self.spill = Some(spill);
    }

    /// The primary connection, for catalog changes only: mounting, attaching, dropping result tables.
    pub fn primary(&self) -> MutexGuard<'_, Primary> {
        lock_recovering(&self.primary)
    }

    /// The count and null cache; hold the guard only to read or write one entry.
    pub fn stats(&self) -> MutexGuard<'_, StatsCache> {
        lock_recovering(&self.stats)
    }

    /// The result cache; hold the guard only to read or write one entry.
    pub fn results(&self) -> MutexGuard<'_, ResultCache> {
        lock_recovering(&self.results)
    }

    /// The numbered tables find searches read; hold the guard only to read or write one entry.
    pub fn numbered(&self) -> MutexGuard<'_, NumberedCache> {
        lock_recovering(&self.numbered)
    }

    /// Opens a source on its own connection: databases read-only, flat files behind one view.
    pub fn open_node(source: &SourceRecord, dirs: &Dirs) -> anyhow::Result<Engine> {
        let extension = source
            .source
            .extension()
            .map(|ext| ext.to_string_lossy().to_ascii_lowercase());
        let (conn, spill) = match extension.as_deref() {
            Some("duckdb" | "db") => {
                // An upload opens through its link, so its `.wal` could only land in the engine's
                // own links folder. DuckDB allows the main file and its logs by itself.
                let spill = EngineSpill::create(dirs)?;
                let file = source_file(source, spill.links())?;
                let config = duckdb_config()?.access_mode(AccessMode::ReadOnly)?;
                let conn = Connection::open_with_flags(&file, config)
                    .context("could not open database")?;
                spill.serve(&conn)?;
                lock_down_dirs(&conn, &[])?;
                (conn, spill)
            }
            Some("xlsx") => workbook_node(source, dirs)?,
            _ => {
                if scan_expression(&source.source.to_string_lossy()).is_none() {
                    bail!("unsupported file type");
                }
                let conn = Connection::open_in_memory_with_flags(duckdb_config()?)?;
                let spill = configure_engine_spill(&conn, dirs)?;
                let name = quote_ident(source.dataset_name.as_deref().unwrap_or("data"));
                // SEC-5: the node lists only the file it scans: a user's own, or its link to an
                // upload. A cache it reads through a link in its spill folder, which needs no entry.
                let mut allowed = Vec::new();
                let origin = match import_job(source).filter(|job| job.key.is_ready(&dirs.cache)) {
                    Some(job) => {
                        let file = job.key.final_path(&dirs.cache);
                        attach_cache(&conn, &job.key, &file, spill.path())
                            .context("could not read cache")?
                    }
                    None => {
                        let file = source_file(source, spill.links())?;
                        let path = file.to_string_lossy().into_owned();
                        let scan = scan_expression(&path).context("unsupported file type")?;
                        allowed.push(path);
                        scan
                    }
                };
                conn.execute_batch(&format!("CREATE VIEW {name} AS SELECT * FROM {origin}"))
                    .context("could not read source")?;
                mark_cache_view(&conn, &name, &origin).context("could not mark cached source")?;
                lock_down_paths(&conn, &allowed)?;
                (conn, spill)
            }
        };
        let kind = EngineKind::Node {
            node_id: source.id.clone(),
        };
        let mut engine = Engine::new(kind, conn)?;
        engine.hold_spill(spill);
        engine.source_files = source_files(std::slice::from_ref(source));
        engine.uploads = upload_files([source]);
        Ok(engine)
    }
}

/// Test seam: dropping a workspace engine closes its connections, a slow step.
#[cfg(test)]
impl Drop for Engine {
    fn drop(&mut self) {
        if matches!(self.kind, EngineKind::Workspace { .. }) {
            super::state::pause_point("workspace_engine_drop");
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
