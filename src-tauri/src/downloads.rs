//! Which webview downloads the app saves (only its own blob exports), and how the page learns
//! where each one went.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use quark_core::http::secure::is_app_origin;
use tauri::Webview;
use tauri::webview::DownloadEvent;

const EXPORT_EXTENSIONS: [&str; 4] = ["csv", "xlsx", "parquet", "json"];

/// True when the webview may save `url` as `file_name`: a `blob:` URL from one of the desktop
/// origins, named with an export extension (`.csv`, `.xlsx`, `.parquet`, `.json`).
pub(crate) fn allow_download(url: &str, file_name: &str, is_debug: bool) -> bool {
    let has_export_extension = Path::new(file_name)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| EXPORT_EXTENSIONS.contains(&extension));
    url.starts_with("blob:") && is_app_origin(url, is_debug) && has_export_extension
}

/// The webview's download handler (WebKitGTK writes nothing without one). It saves allowed exports to the Downloads folder under the
/// offered name; the destination already avoids overwrites. When one finishes it calls the page
/// global `__quarkDownloadFinished` (ledger L30). macOS reports no path on Finished, so the
/// destination is kept from Requested. In a self-test run the test's own file is removed.
pub(crate) fn handler(
    self_test_name: Option<String>,
) -> impl Fn(Webview, DownloadEvent<'_>) -> bool + Send + Sync + 'static {
    let downloads = Mutex::new(Downloads {
        destinations: HashMap::new(),
        self_test_name,
    });
    move |webview, event| match event {
        DownloadEvent::Requested { url, destination } => {
            let file_name = destination
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            let is_allowed = allow_download(url.as_str(), file_name, cfg!(debug_assertions));
            if is_allowed {
                tracing::info!(destination = %destination.display(), "saving a download");
                downloads
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .requested(url.as_str(), destination);
            } else {
                tracing::warn!(%url, file_name, "refused a download that is not the app's own export");
            }
            is_allowed
        }
        DownloadEvent::Finished { url, path, success } => {
            let event = downloads
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .finished(url.as_str(), path, success);
            if let Err(error) = webview.eval(format!("window.__quarkDownloadFinished?.({event});"))
            {
                tracing::error!(%error, "could not report a finished download to the page");
            }
            true
        }
        _ => true,
    }
}

struct Requested {
    destination: PathBuf,
    is_self_test: bool,
}

struct Downloads {
    destinations: HashMap<String, Requested>,
    self_test_name: Option<String>,
}

impl Downloads {
    fn requested(&mut self, url: &str, destination: &Path) {
        let is_self_test = self
            .self_test_name
            .as_deref()
            .is_some_and(|name| matches_self_test_name(destination, name));
        if is_self_test {
            // One Requested event can claim this run's random name, including a native suffix.
            self.self_test_name = None;
        }
        self.destinations.insert(
            url.to_owned(),
            Requested {
                destination: destination.to_owned(),
                is_self_test,
            },
        );
    }

    fn finished(&mut self, url: &str, path: Option<PathBuf>, success: bool) -> serde_json::Value {
        let requested = self.destinations.remove(url);
        let path = path.or_else(|| requested.as_ref().map(|record| record.destination.clone()));
        if !success {
            tracing::error!(?path, "a download failed");
        }
        if success && let Some(record) = requested.filter(|record| record.is_self_test) {
            // Only the destination bound on Requested is owned; Finished cannot nominate a file.
            if let Err(error) = std::fs::remove_file(&record.destination) {
                tracing::warn!(%error, path = %record.destination.display(), "could not remove the self-test download");
            }
        }
        let filename = path
            .as_deref()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy());
        serde_json::json!({ "url": url, "filename": filename, "success": success })
    }
}

fn matches_self_test_name(destination: &Path, offered: &str) -> bool {
    let Some(name) = destination.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    if name == offered {
        return true;
    }
    // Wry chooses the collision suffix before Requested (macOS has no Finished path).
    let stem = offered.strip_suffix(".csv").unwrap_or(offered);
    name.strip_prefix(stem)
        .and_then(|suffix| suffix.strip_prefix(" ("))
        .and_then(|suffix| suffix.strip_suffix(").csv"))
        .is_some_and(|number| {
            !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
        })
}

#[cfg(test)]
mod tests;
