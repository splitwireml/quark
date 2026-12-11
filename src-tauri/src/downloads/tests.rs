use super::Downloads;
use super::allow_download;
use std::collections::HashMap;
use std::path::PathBuf;

struct DownloadFixture(PathBuf);

impl DownloadFixture {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "quark-download-test-{}",
            quark_core::http::secure::generate_token().unwrap()
        ));
        std::fs::create_dir(&directory).unwrap();
        Self(directory)
    }

    fn file(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, "export").unwrap();
        path
    }
}

impl Drop for DownloadFixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn self_test_downloads() -> Downloads {
    Downloads {
        destinations: HashMap::new(),
        self_test_name: Some("quark-self-test-random-run.csv".into()),
    }
}

#[test]
fn download_allows_app_origin_blobs() {
    for url in [
        "blob:tauri://localhost/6f1c2a9e-0b3d-4c55-9a51-1d2e3f405060",
        "blob:http://tauri.localhost/6f1c2a9e-0b3d-4c55-9a51-1d2e3f405060",
    ] {
        assert!(allow_download(url, "cars.csv", false), "{url}");
        assert!(allow_download(url, "cars.csv", true), "{url}");
    }
}

#[test]
fn download_allows_every_export_extension() {
    let url = "blob:tauri://localhost/6f1c2a9e";
    for name in [
        "cars.csv",
        "quark-export.xlsx",
        "cars.parquet",
        "cars.json",
        "cars (1).csv",
    ] {
        assert!(allow_download(url, name, false), "{name}");
    }
}

#[test]
fn download_refuses_blobs_from_other_origins() {
    for url in [
        "blob:https://example.com/6f1c2a9e",
        "blob:http://localhost:8080/6f1c2a9e",
        "blob:tauri://localhost.evil.com/6f1c2a9e",
        "blob:null/6f1c2a9e",
    ] {
        assert!(!allow_download(url, "cars.csv", true), "{url}");
    }
}

#[test]
fn download_refuses_http_and_data_urls() {
    for url in [
        "https://example.com/cars.csv",
        "http://127.0.0.1:4321/api/export",
        "tauri://localhost/cars.csv",
        "data:text/csv;base64,YSxiCg==",
    ] {
        assert!(!allow_download(url, "cars.csv", true), "{url}");
    }
}

#[test]
fn download_refuses_other_extensions() {
    let url = "blob:tauri://localhost/6f1c2a9e";
    for name in [
        "run.sh",
        "Quark.app",
        "cars.csv.command",
        "cars",
        "",
        ".csv.exe",
    ] {
        assert!(!allow_download(url, name, false), "{name:?}");
    }
}

#[test]
fn download_allows_the_dev_server_only_in_debug() {
    let url = "blob:http://localhost:5173/6f1c2a9e";
    assert!(allow_download(url, "cars.csv", true));
    assert!(!allow_download(url, "cars.csv", false));
}

#[test]
fn download_cleanup_only_removes_registered_destination_once_with_collision_suffix() {
    let fixture = DownloadFixture::new();
    let own = fixture.file("quark-self-test-random-run (1).csv");
    let other = fixture.file("other.csv");
    let mut downloads = self_test_downloads();
    downloads.requested("blob:tauri://localhost/self-test", &own);
    // A Finished path cannot redirect cleanup to another export.
    downloads.finished(
        "blob:tauri://localhost/self-test",
        Some(other.clone()),
        true,
    );
    assert!(!own.exists());
    assert!(other.exists());
    std::fs::write(&own, "new export").unwrap();
    downloads.finished("blob:tauri://localhost/self-test", Some(own.clone()), true);
    assert!(own.exists(), "the ownership record must be consumed once");
    downloads.requested("blob:tauri://localhost/later", &own);
    downloads.finished("blob:tauri://localhost/later", None, true);
    assert!(
        own.exists(),
        "the run identifier cannot be claimed a second time"
    );
}

#[test]
fn download_cleanup_preserves_another_successful_export() {
    let fixture = DownloadFixture::new();
    let own = fixture.file("quark-self-test-random-run.csv");
    let other = fixture.file("budget.csv");
    let mut downloads = self_test_downloads();
    downloads.requested("blob:tauri://localhost/self-test", &own);
    downloads.requested("blob:tauri://localhost/other", &other);
    downloads.finished("blob:tauri://localhost/other", Some(other.clone()), true);
    assert!(other.exists());
    assert!(own.exists());
    downloads.finished("blob:tauri://localhost/self-test", None, true);
    assert!(!own.exists());
    assert!(other.exists());
}

#[test]
fn download_cleanup_preserves_similar_prefixes() {
    let fixture = DownloadFixture::new();
    let mut downloads = self_test_downloads();
    for name in [
        "quark-self-test-budget.csv",
        "quark-self-testimony.json",
        "quark-self-test-random-run-extra.csv",
        "quark-self-test-random-run (oops).csv",
    ] {
        let path = fixture.file(name);
        downloads.requested("blob:tauri://localhost/other", &path);
        downloads.finished("blob:tauri://localhost/other", None, true);
        assert!(path.exists(), "must preserve {name}");
    }
}

#[test]
fn download_cleanup_preserves_unregistered_finished_destination() {
    let fixture = DownloadFixture::new();
    let own = fixture.file("quark-self-test-random-run.csv");
    let mut downloads = self_test_downloads();
    downloads.finished(
        "blob:tauri://localhost/unregistered",
        Some(own.clone()),
        true,
    );
    assert!(own.exists());
    downloads.requested("blob:tauri://localhost/self-test", &own);
    downloads.finished("blob:tauri://localhost/wrong-url", Some(own.clone()), true);
    assert!(
        own.exists(),
        "even a registered path needs its matching URL"
    );
    downloads.finished("blob:tauri://localhost/self-test", None, true);
    assert!(!own.exists());
}

#[test]
fn download_cleanup_preserves_failed_export_and_consumes_ownership() {
    let fixture = DownloadFixture::new();
    let own = fixture.file("quark-self-test-random-run.csv");
    let mut downloads = self_test_downloads();
    downloads.requested("blob:tauri://localhost/self-test", &own);
    downloads.finished("blob:tauri://localhost/self-test", None, false);
    downloads.finished("blob:tauri://localhost/self-test", Some(own.clone()), true);
    assert!(own.exists());
}

#[test]
fn download_finished_payload_discloses_filename_only_for_supplied_and_fallback_paths() {
    let fixture = DownloadFixture::new();
    let requested = fixture.file("cars (1).csv");
    let supplied = fixture.file("cars (2).csv");
    let mut downloads = Downloads {
        destinations: HashMap::new(),
        self_test_name: None,
    };
    for (path, expected) in [(Some(supplied), "cars (2).csv"), (None, "cars (1).csv")] {
        let url = "blob:tauri://localhost/export";
        downloads.requested(url, &requested);
        let payload = downloads.finished(url, path, true);
        assert_eq!(
            payload,
            serde_json::json!({"url": url, "filename": expected, "success": true})
        );
        let filename = payload["filename"].as_str().unwrap();
        assert!(!filename.contains(['/', '\\']));
        assert!(!payload.to_string().contains(fixture.0.to_str().unwrap()));
        assert!(payload.get("path").is_none());
    }
}
