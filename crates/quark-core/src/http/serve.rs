//! Serving the loopback API: closes connections that send no request head, and raises the open-file limit.

use std::future::Future;
use std::io::ErrorKind;
use std::time::Duration;

use axum::Router;
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use tokio::net::TcpListener;

/// How long a connection may take to send its request head (ledger L33).
pub const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(10);

/// Serves `app` on `listener` until `shutdown` resolves. A connection that has not sent a full
/// request head within `header_read_timeout` is closed (SEC-8).
// ponytail: HTTP/1 only, as axum serves here today; hyper-util's `auto` builder would sniff the
// version before the header timer starts, so an idle socket would never time out.
pub async fn serve(
    listener: TcpListener,
    app: Router,
    header_read_timeout: Duration,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    let mut builder = http1::Builder::new();
    builder
        .timer(TokioTimer::new())
        .header_read_timeout(header_read_timeout);
    let service = TowerToHyperService::new(app);
    let mut shutdown = std::pin::pin!(shutdown);
    loop {
        let stream = tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => stream,
                // The peer gave up before the accept: nothing to wait for.
                Err(error) if is_connection_error(&error) => continue,
                // Such as EMFILE: keep serving once descriptors free up, as axum does.
                Err(error) => {
                    tracing::error!(%error, "accept error");
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    continue;
                }
            },
            () = &mut shutdown => return Ok(()),
        };
        let connection = builder.serve_connection(TokioIo::new(stream), service.clone());
        tokio::spawn(async move {
            if let Err(error) = connection.await {
                tracing::debug!(%error, "connection closed");
            }
        });
    }
}

fn is_connection_error(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::ConnectionRefused | ErrorKind::ConnectionAborted | ErrorKind::ConnectionReset
    )
}

/// The soft `RLIMIT_NOFILE` to set: the hard limit, capped at `os_cap` (macOS refuses more than
/// `kern.maxfilesperproc`). `None` when that would not raise the current soft limit.
pub fn open_file_target(soft: u64, hard: u64, os_cap: u64) -> Option<u64> {
    let target = hard.min(os_cap);
    (target > soft).then_some(target)
}

/// Raises the soft open-file limit to the hard one (SEC-8): macOS starts GUI apps at 256.
/// A failure only logs a warning.
pub fn raise_open_file_limit() {
    #[cfg(unix)]
    {
        use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
        // `OPEN_MAX`: macOS rejects a higher soft limit.
        let os_cap = if cfg!(target_os = "macos") {
            10_240
        } else {
            u64::MAX
        };
        let limit = getrlimit(Resource::Nofile);
        let soft = limit.current.unwrap_or(u64::MAX);
        let hard = limit.maximum.unwrap_or(u64::MAX);
        if let Some(target) = open_file_target(soft, hard, os_cap) {
            let raised = Rlimit {
                current: Some(target),
                maximum: limit.maximum,
            };
            match setrlimit(Resource::Nofile, raised) {
                Ok(()) => tracing::info!(soft, target, "raised the open-file limit"),
                Err(error) => {
                    tracing::warn!(%error, soft, target, "could not raise the open-file limit")
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
