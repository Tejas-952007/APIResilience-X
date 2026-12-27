//! Phase 2A HTTP streaming, body-limit, timeout, and connection-drop
//! integration tests exercising real HTTP requests against a local Axum server.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{header, StatusCode};
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use arx_core::{ArxConfig, ArxError, HttpMethod, HttpTransport, ProbeRequest};
use arx_probe::BoundedHttpClient;

async fn spawn_mock_server(app: Router) -> (std::net::SocketAddr, oneshot::Sender<()>) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind loopback");
    let addr = listener.local_addr().expect("local addr");
    let (tx, rx) = oneshot::channel::<()>();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app)
            .with_graceful_shutdown(async {
                let _ = rx.await;
            })
            .await;
    });
    (addr, tx)
}

fn test_client(max_bytes: usize, timeout_ms: u64) -> BoundedHttpClient {
    let cfg = ArxConfig {
        http_timeout_ms: timeout_ms,
        max_probe_body_bytes: max_bytes,
        max_proxy_body_bytes: max_bytes,
        allow_insecure_http_local: true,
        ..ArxConfig::default()
    };
    BoundedHttpClient::from_config(&cfg).expect("build client")
}

fn get_req(url: String) -> ProbeRequest {
    ProbeRequest {
        url,
        method: HttpMethod::Get,
        headers: BTreeMap::new(),
        body: None,
    }
}

#[tokio::test]
async fn streaming_body_limits_timeout_truncation_and_cleanup() {
    let chunks_sent = Arc::new(AtomicUsize::new(0));
    let chunks_sent_clone = Arc::clone(&chunks_sent);

    let app = Router::new()
        .route("/ok", get(|| async { r#"{"status":"ok"}"# }))
        .route(
            "/oversized-cl",
            get(|| async {
                let big = "x".repeat(2048);
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_LENGTH, "2048")
                    .body(Body::from(big))
                    .expect("resp")
            }),
        )
        .route(
            "/oversized-chunked",
            get(move || {
                let counter = Arc::clone(&chunks_sent_clone);
                async move {
                    // Stream 20 chunks of 256 bytes (5120 bytes total) without Content-Length.
                    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Vec<u8>, std::io::Error>>(4);
                    tokio::spawn(async move {
                        for _ in 0..20 {
                            if tx.send(Ok(vec![b'a'; 256])).await.is_err() {
                                break;
                            }
                            counter.fetch_add(1, Ordering::SeqCst);
                            tokio::time::sleep(Duration::from_millis(5)).await;
                        }
                    });
                    let stream = async_stream_from_rx(rx);
                    Response::builder()
                        .status(StatusCode::OK)
                        .body(Body::from_stream(stream))
                        .expect("chunked resp")
                }
            }),
        )
        .route(
            "/slow",
            get(|| async {
                tokio::time::sleep(Duration::from_millis(400)).await;
                "too late"
            }),
        )
        .route(
            "/redirect-ssrf",
            get(|| async {
                Response::builder()
                    .status(StatusCode::FOUND)
                    .header(header::LOCATION, "http://169.254.169.254/latest/meta-data")
                    .body(Body::empty())
                    .expect("redirect resp")
            }),
        )
        .route(
            "/redirect-loop",
            get(|| async {
                Response::builder()
                    .status(StatusCode::FOUND)
                    .header(header::LOCATION, "/redirect-loop")
                    .body(Body::empty())
                    .expect("loop resp")
            }),
        );

    let (addr, shutdown_tx) = spawn_mock_server(app).await;
    let client = test_client(1024, 150);

    // 1. Response within configured body limit succeeds.
    let ok_resp = client
        .execute(get_req(format!("http://{addr}/ok")))
        .await
        .expect("within limit");
    assert_eq!(ok_resp.status_code, 200);
    assert_eq!(ok_resp.body, br#"{"status":"ok"}"#);

    // 2. Response exceeding body limit via Content-Length is rejected.
    let cl_err = client
        .execute(get_req(format!("http://{addr}/oversized-cl")))
        .await;
    assert!(matches!(cl_err, Err(ArxError::PayloadTooLarge(_))));

    // 3. Chunked response exceeding body limit aborts mid-stream.
    let chunked_err = client
        .execute(get_req(format!("http://{addr}/oversized-chunked")))
        .await;
    assert!(matches!(chunked_err, Err(ArxError::PayloadTooLarge(_))));
    assert!(
        chunks_sent.load(Ordering::SeqCst) < 20,
        "client must stop consuming stream before all 20 chunks"
    );

    // 4. Slow response triggers structured Timeout error.
    let timeout_err = client.execute(get_req(format!("http://{addr}/slow"))).await;
    assert!(matches!(timeout_err, Err(ArxError::Timeout(_))));

    // 5. Connection termination mid-stream returns structured Network error.
    let raw_listener = TcpListener::bind("127.0.0.1:0").await.expect("raw bind");
    let raw_addr = raw_listener.local_addr().expect("raw addr");
    tokio::spawn(async move {
        use tokio::io::AsyncWriteExt;
        if let Ok((mut sock, _)) = raw_listener.accept().await {
            let _ = sock
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 500\r\n\r\n{\"partial\":")
                .await;
            drop(sock); // Abruptly close socket mid-body.
        }
    });
    let drop_err = client
        .execute(get_req(format!("http://{raw_addr}/drop")))
        .await;
    assert!(matches!(drop_err, Err(ArxError::Network(_))));

    // 6. Redirects to prohibited destinations and redirect loops are NOT followed.
    let redir_ssrf = client
        .execute(get_req(format!("http://{addr}/redirect-ssrf")))
        .await
        .expect("redirect should return 302 without following");
    assert_eq!(redir_ssrf.status_code, 302);

    let redir_loop = client
        .execute(get_req(format!("http://{addr}/redirect-loop")))
        .await
        .expect("redirect loop should return 302 without following");
    assert_eq!(redir_loop.status_code, 302);

    // 7. Client remains healthy and executes subsequent valid request cleanly.
    let recovered = client
        .execute(get_req(format!("http://{addr}/ok")))
        .await
        .expect("cleanup after failures");
    assert_eq!(recovered.status_code, 200);

    let _ = shutdown_tx.send(());
}

fn async_stream_from_rx(
    rx: tokio::sync::mpsc::Receiver<Result<Vec<u8>, std::io::Error>>,
) -> impl futures_core::Stream<Item = Result<Vec<u8>, std::io::Error>> {
    struct RxStream(tokio::sync::mpsc::Receiver<Result<Vec<u8>, std::io::Error>>);
    impl futures_core::Stream for RxStream {
        type Item = Result<Vec<u8>, std::io::Error>;
        fn poll_next(
            mut self: std::pin::Pin<&mut Self>,
            cx: &mut std::task::Context<'_>,
        ) -> std::task::Poll<Option<Self::Item>> {
            self.0.poll_recv(cx)
        }
    }
    RxStream(rx)
}
