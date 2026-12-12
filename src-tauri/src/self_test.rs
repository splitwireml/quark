//! Transport self-test: with `QUARK_SELF_TEST=1` the page calls the guarded API from inside the
//! webview and saves a blob download, and the process exits 0 once the API saw the final request
//! or 1 after 30 seconds.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use axum::Router;
use axum::http::StatusCode;
use axum::routing::post;
use tauri::{AppHandle, Runtime, WebviewWindow};

const TIMEOUT: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(100);

/// Bundled builds only: `tauri dev` loads `devUrl`, which gets no CSP header, so no violation
/// would ever fire there.
const CSP_STEP: &str = "  const port = Number(new URL(base).port);
  const other = `http://127.0.0.1:${port - 1 || port + 1}`;
  await new Promise((resolve, reject) => {
    const timer = setTimeout(
      () => reject(new Error(`the CSP let a fetch to ${other} through`)),
      3000,
    );
    document.addEventListener('securitypolicyviolation', (event) => {
      if (event.effectiveDirective === 'connect-src' && event.blockedURI.startsWith(other)) {
        clearTimeout(timer);
        resolve();
      }
    });
    fetch(other).catch(() => {});
  });
";

/// Runs in the page: an authenticated read, a fetch to another loopback port that the CSP must
/// block (SEC-4), then a blob export download. Once the download handler reports that download
/// saved, a POST tells the API the whole path works.
const SCRIPT: &str = "(async () => {
  const { base, token } = window.__QUARK_API__;
  const headers = { Authorization: `Bearer ${token}` };
  const projects = await fetch(`${base}/api/projects`, { headers });
  if (!projects.ok) throw new Error(`GET /api/projects answered ${projects.status}`);
  await projects.json();
__CSP_STEP__
  const url = URL.createObjectURL(new Blob(['quark,self-test\\n'], { type: 'text/csv' }));
  window.__quarkDownloadFinished = async (event) => {
    if (event.url !== url || !event.success) return;
    URL.revokeObjectURL(url);
    const done = await fetch(`${base}/api/self-test`, { method: 'POST', headers });
    if (!done.ok) throw new Error(`POST /api/self-test answered ${done.status}`);
  };
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = __SELF_TEST_FILENAME__;
  document.body.append(anchor);
  anchor.click();
  anchor.remove();
})();";

#[derive(Clone)]
pub(crate) struct SelfTest {
    passed: Arc<AtomicBool>,
    pub(crate) download_name: String,
}

impl SelfTest {
    pub(crate) fn from_env() -> crate::SetupResult<Option<Self>> {
        if std::env::var_os("QUARK_SELF_TEST").is_none_or(|value| value != "1") {
            return Ok(None);
        }
        Ok(Some(Self {
            passed: Arc::new(AtomicBool::new(false)),
            download_name: format!(
                "quark-self-test-{}.csv",
                quark_core::http::secure::generate_token()?
            ),
        }))
    }

    /// Adds the route; call before `secure` wraps the router so the same guards apply.
    pub(crate) fn mount(&self, api: Router) -> Router {
        let passed = Arc::clone(&self.passed);
        api.route(
            "/api/self-test",
            post(move || async move {
                passed.store(true, Ordering::SeqCst);
                StatusCode::NO_CONTENT
            }),
        )
    }

    /// Polls on a plain thread, so no async runtime or lock is involved, then exits the app.
    pub(crate) fn watch<R: Runtime>(&self, app: AppHandle<R>) {
        let passed = Arc::clone(&self.passed);
        std::thread::spawn(move || {
            let deadline = Instant::now() + TIMEOUT;
            while !passed.load(Ordering::SeqCst) && Instant::now() < deadline {
                std::thread::sleep(POLL);
            }
            let is_passed = passed.load(Ordering::SeqCst);
            tracing::info!(is_passed, "transport self-test finished");
            app.exit(i32::from(!is_passed));
        });
    }
}

/// Starts the page-side checks once the page has loaded.
pub(crate) fn run_in<R: Runtime>(window: &WebviewWindow<R>, filename: &str) {
    let script = SCRIPT
        .replace("__CSP_STEP__", if tauri::is_dev() { "" } else { CSP_STEP })
        .replace(
            "__SELF_TEST_FILENAME__",
            &serde_json::json!(filename).to_string(),
        );
    if let Err(error) = window.eval(script) {
        tracing::error!(%error, "could not start the transport self-test");
    }
}
