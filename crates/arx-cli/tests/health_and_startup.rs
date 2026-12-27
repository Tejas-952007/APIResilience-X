//! Phase 1 integration tests: startup, SQLite migration, `/healthz`,
//! `/readyz`, error handling, and clean shutdown.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpListener;
use tokio::sync::oneshot;

use arx_cli::{bootstrap_storage, build_router, AppState};
use arx_core::ArxConfig;
use arx_store::{JsonlAuditSink, SqliteStore};

#[tokio::test]
async fn startup_health_endpoints_and_clean_shutdown() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_cli_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let cfg = ArxConfig {
        listen_addr: "127.0.0.1:0".parse().expect("valid addr"),
        db_path: tmp_dir.join("arx.db"),
        audit_dir: tmp_dir.join("audit"),
        ..ArxConfig::default()
    };

    let (store, audit) = bootstrap_storage(&cfg).expect("bootstrap storage");
    let state = AppState { store, audit };
    let app = build_router(state);

    let listener = TcpListener::bind(cfg.listen_addr)
        .await
        .expect("bind ephemeral port");
    let addr = listener.local_addr().expect("local addr");

    let (tx, rx) = oneshot::channel::<()>();
    let server_handle = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = rx.await;
            })
            .await
    });

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
        .expect("reqwest client");

    let healthz = client
        .get(format!("http://{addr}/healthz"))
        .send()
        .await
        .expect("GET /healthz");
    assert_eq!(healthz.status(), 200);
    let health_body: serde_json::Value = healthz.json().await.expect("json");
    assert_eq!(health_body["status"], "ok");

    let readyz = client
        .get(format!("http://{addr}/readyz"))
        .send()
        .await
        .expect("GET /readyz");
    assert_eq!(readyz.status(), 200);
    let ready_body: serde_json::Value = readyz.json().await.expect("json");
    assert_eq!(ready_body["status"], "ready");
    assert_eq!(ready_body["sqlite"], "ok");

    // Trigger clean shutdown and verify server exits cleanly.
    let _ = tx.send(());
    let server_res = server_handle.await.expect("join server");
    assert!(server_res.is_ok());

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[tokio::test]
async fn readyz_returns_503_when_sqlite_is_unmigrated() {
    let tmp_dir = std::env::temp_dir().join(format!("arx_cli_unmigrated_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let store = Arc::new(SqliteStore::open(Path::new(":memory:")).expect("open memory db"));
    let audit =
        Arc::new(JsonlAuditSink::open(&tmp_dir.join("audit.jsonl")).expect("open audit sink"));
    let app = build_router(AppState { store, audit });

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    let (tx, rx) = oneshot::channel::<()>();
    let handle = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = rx.await;
            })
            .await
    });

    let client = reqwest::Client::new();
    let resp = client
        .get(format!("http://{addr}/readyz"))
        .send()
        .await
        .expect("GET /readyz");
    assert_eq!(resp.status(), 503);

    let _ = tx.send(());
    let _ = handle.await;
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
