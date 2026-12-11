use std::error::Error;
use std::net::TcpListener;
use std::path::{Path, PathBuf};

use quark_core::http::secure::{
    SecurityConfig, desktop_origins, generate_token, is_app_origin, secure,
};
use quark_core::http::serve::{HEADER_READ_TIMEOUT, raise_open_file_limit, serve};
use quark_core::router;
use quark_core::runtime::AppState;
use quark_core::runtime::dirs::Dirs;
use tauri::utils::config::Csp;
use tauri::webview::PageLoadEvent;
use tauri::{App, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{Builder, Rotation};

mod csp;
mod downloads;
mod self_test;

use self_test::SelfTest;

type SetupResult<T = ()> = Result<T, Box<dyn Error>>;

/// Builds and runs the Tauri app: starts the guarded local API, then opens the main window.
#[allow(
    clippy::expect_used,
    reason = "a failed Tauri startup is unrecoverable"
)]
pub fn run() {
    // Bound first, so the CSP can name the port (SEC-4).
    let listener = TcpListener::bind("127.0.0.1:0").expect("could not bind the local API port");
    let port = listener
        .local_addr()
        .expect("could not read the local API port")
        .port();
    let mut context = tauri::generate_context!();
    let security = &mut context.config_mut().app.security;
    let base = security
        .csp
        .as_ref()
        .map(Csp::to_string)
        .unwrap_or_default();
    security.csp = Some(Csp::Policy(csp::desktop_csp(&base, port)));
    tauri::Builder::default()
        .setup(move |app| start(app, listener))
        .build(context)
        .expect("error while building the Quark desktop app")
        .run(|handle, event| {
            if let RunEvent::Exit = event
                && let Some(state) = handle.try_state::<AppState>()
            {
                state.shutdown();
            }
        });
}

fn start(app: &mut App, listener: TcpListener) -> SetupResult {
    let paths = app.path();
    let data = match std::env::var_os("QUARK_DATA_DIR") {
        Some(folder) => PathBuf::from(folder),
        None => paths.app_local_data_dir()?,
    };
    let cache = paths.app_cache_dir()?;
    let log_guard = init_logging(&paths.app_log_dir()?)?;
    app.manage(log_guard);
    raise_open_file_limit();

    let state = AppState::load(Dirs { data, cache })?;
    app.manage(state.clone());

    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    let token = generate_token()?;
    let self_test = SelfTest::from_env()?;
    let mut api = router(state);
    if let Some(test) = &self_test {
        api = test.mount(api);
    }
    let api = secure(
        api,
        SecurityConfig {
            port,
            token: token.clone(),
            allowed_origins: desktop_origins(cfg!(debug_assertions)),
        },
    );
    tauri::async_runtime::spawn(async move {
        let served = async {
            let listener = tokio::net::TcpListener::from_std(listener)?;
            serve(listener, api, HEADER_READ_TIMEOUT, std::future::pending()).await
        };
        if let Err(error) = served.await {
            tracing::error!(%error, "the local API stopped");
        }
    });

    open_window(app, port, &token, self_test.as_ref())?;
    if let Some(test) = self_test {
        test.watch(app.handle().clone());
    }
    tracing::info!("listening on 127.0.0.1:{port}");
    Ok(())
}

/// Writes `quark.log.<date>` files, keeping the newest three. The guard flushes on drop.
fn init_logging(folder: &Path) -> SetupResult<WorkerGuard> {
    // The appender prunes old logs before it creates the folder, and prints "Error reading the
    // log directory/files" on a first launch when the folder is missing.
    std::fs::create_dir_all(folder)?;
    let appender = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix("quark.log")
        .max_log_files(3)
        .build(folder)?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    // A subscriber installed earlier in the process keeps working, so the error is ignorable.
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .try_init()
        .ok();
    Ok(guard)
}

fn open_window(app: &App, port: u16, token: &str, self_test: Option<&SelfTest>) -> SetupResult {
    let download_name = self_test.map(|test| test.download_name.clone());
    let page_download_name = download_name.clone();
    let script = format!(
        "window.__QUARK_API__ = Object.freeze({{ base: {}, token: {} }});",
        serde_json::json!(format!("http://127.0.0.1:{port}")),
        serde_json::json!(token),
    );
    WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Quark")
        .inner_size(1440.0, 900.0)
        .min_inner_size(1024.0, 680.0)
        .initialization_script(script)
        .on_page_load(move |window, payload| {
            if let Some(filename) = &page_download_name
                && payload.event() == PageLoadEvent::Finished
            {
                self_test::run_in(&window, filename);
            }
        })
        .on_navigation(|url| is_app_origin(url.as_str(), cfg!(debug_assertions)))
        .on_download(downloads::handler(download_name))
        .build()?;
    Ok(())
}
