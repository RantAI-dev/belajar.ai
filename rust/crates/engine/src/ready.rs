//! `GET /ready` (and its older path `/health/ready`): is every dependency this service needs
//! actually answering? `/health` stays a liveness check that looks at nothing else. Both bodies
//! follow `docs/conventions.md`.

use std::time::Duration;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Map, Value, json};

use crate::AppState;

/// Each dependency gets this long to answer; a slower one counts as down.
const CHECK_TIMEOUT: Duration = Duration::from_secs(3);

pub(crate) async fn ready(State(state): State<AppState>) -> Response {
    let (kb, llm, rerank, db) = tokio::join!(
        state.kb.healthy(CHECK_TIMEOUT),
        state.llm.healthy(CHECK_TIMEOUT),
        async {
            match &state.reranker {
                Some(reranker) => Some(reranker.healthy(CHECK_TIMEOUT).await),
                None => None,
            }
        },
        async {
            match &state.keys {
                Some(store) => Some(store.healthy(CHECK_TIMEOUT).await),
                None => None,
            }
        },
    );
    let (status, body) = readiness(kb, llm, rerank, db);
    (status, Json(body)).into_response()
}

/// `{"status":"ok"|"degraded","checks":{"kb":"ok","llm":"failed",...}}`; the reranker and the key
/// database appear only when configured. Names and states only: a URL or a key never reaches the
/// body.
fn readiness(kb: bool, llm: bool, rerank: Option<bool>, db: Option<bool>) -> (StatusCode, Value) {
    let state = |up: bool| json!(if up { "ok" } else { "failed" });
    let mut checks = Map::new();
    checks.insert("kb".into(), state(kb));
    checks.insert("llm".into(), state(llm));
    if let Some(rerank) = rerank {
        checks.insert("rerank".into(), state(rerank));
    }
    if let Some(db) = db {
        checks.insert("db".into(), state(db));
    }
    // A down key database still lets environment keys through, but stored keys fail: not ready.
    let ready = kb && llm && rerank.unwrap_or(true) && db.unwrap_or(true);
    let status = if ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    let summary = if ready { "ok" } else { "degraded" };
    (status, json!({ "status": summary, "checks": checks }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]

    use super::*;
    use axum::routing::get;

    #[test]
    fn the_body_names_each_dependency_and_never_a_url() {
        let (status, body) = readiness(true, true, Some(false), None);
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["status"], json!("degraded"));
        assert_eq!(body["checks"]["kb"], json!("ok"));
        assert_eq!(body["checks"]["llm"], json!("ok"));
        assert_eq!(body["checks"]["rerank"], json!("failed"));
        assert!(!body.to_string().contains("http"));

        let (status, body) = readiness(true, true, None, None);
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["status"], json!("ok"));
        assert!(body["checks"].get("rerank").is_none());
        assert!(body["checks"].get("db").is_none());

        let (status, body) = readiness(true, true, None, Some(false));
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["checks"]["db"], json!("failed"));
        let (status, _) = readiness(true, true, None, Some(true));
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn the_ready_endpoint_follows_the_dependencies() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = axum::Router::new().route("/health", get(|| async { StatusCode::OK }));
        tokio::spawn(async move {
            let _ = axum::serve(listener, server).await;
        });
        let url = format!("http://{addr}");

        let up = crate::test_support::app_with(&url, &url, None);
        assert_eq!(ready(State(up)).await.status(), StatusCode::OK);

        let down = crate::test_support::app_with("http://127.0.0.1:1", &url, None);
        assert_eq!(
            ready(State(down)).await.status(),
            StatusCode::SERVICE_UNAVAILABLE
        );
    }

    #[tokio::test]
    async fn ready_answers_on_both_paths_and_health_reads_as_the_convention_says() {
        use http_body_util::BodyExt;
        use tower::ServiceExt;

        let app = crate::test_support::app_with("http://127.0.0.1:1", "http://127.0.0.1:1", None);
        let get = |path: &'static str| {
            let router = crate::router(app.clone());
            async move {
                let request = axum::http::Request::get(path)
                    .body(axum::body::Body::empty())
                    .unwrap();
                let response = router.oneshot(request).await.unwrap();
                let status = response.status();
                let bytes = response.into_body().collect().await.unwrap().to_bytes();
                (status, serde_json::from_slice::<Value>(&bytes).unwrap())
            }
        };
        for path in ["/ready", "/health/ready"] {
            let (status, body) = get(path).await;
            assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}");
            assert_eq!(body["status"], json!("degraded"), "{path}");
            assert_eq!(body["checks"]["kb"], json!("failed"), "{path}");
        }
        let (status, body) = get("/health").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({ "status": "ok" }));
    }
}
