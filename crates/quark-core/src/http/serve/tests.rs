//! Tests for the header-read timeout (SEC-8) and the open-file limit target.

use super::*;
use crate::http::secure::{SecurityConfig, desktop_origins, secure};
use axum::routing::get;
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const TOKEN: &str = "secret";

/// Serves the secured router on a fresh loopback port and returns that port.
async fn spawn_secured(header_read_timeout: Duration) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let app = secure(
        Router::new().route("/ping", get(|| async { "pong" })),
        SecurityConfig {
            port,
            token: TOKEN.into(),
            allowed_origins: desktop_origins(false),
        },
    );
    tokio::spawn(serve(
        listener,
        app,
        header_read_timeout,
        std::future::pending(),
    ));
    port
}

#[tokio::test]
async fn serve_closes_a_connection_that_sends_nothing() {
    let timeout = Duration::from_millis(200);
    let port = spawn_secured(timeout).await;
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let started = Instant::now();
    let mut buffer = [0u8; 64];
    let read = tokio::time::timeout(timeout * 10, stream.read(&mut buffer)).await;
    let Ok(read) = read else {
        panic!("an idle connection was still open after {:?}", timeout * 10);
    };
    match read {
        Ok(0) => {}
        Ok(n) => panic!("expected EOF, the server sent {n} bytes"),
        Err(error) => assert_eq!(error.kind(), std::io::ErrorKind::ConnectionReset),
    }
    assert!(
        started.elapsed() >= timeout / 2,
        "closed after {:?}, before the timeout",
        started.elapsed()
    );
}

#[tokio::test]
async fn serve_still_answers_a_prompt_request() {
    let port = spawn_secured(Duration::from_millis(200)).await;
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let request = format!(
        "GET /ping HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {TOKEN}\r\nConnection: close\r\n\r\n"
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    tokio::time::timeout(Duration::from_secs(5), stream.read_to_string(&mut response))
        .await
        .unwrap()
        .unwrap();
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(response.ends_with("pong"), "{response}");
}

#[test]
fn open_file_target_raises_the_soft_limit_to_the_hard_limit() {
    assert_eq!(open_file_target(256, 4096, 10_240), Some(4096));
}

#[test]
fn open_file_target_caps_an_unlimited_hard_limit() {
    assert_eq!(open_file_target(256, u64::MAX, 10_240), Some(10_240));
}

#[test]
fn open_file_target_never_lowers_the_soft_limit() {
    assert_eq!(open_file_target(4096, 4096, 10_240), None);
    assert_eq!(open_file_target(65_536, u64::MAX, 10_240), None);
}
