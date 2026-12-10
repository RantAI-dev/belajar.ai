//! `GET /health/ready`: is every dependency this service needs actually answering? `/health`
//! stays a liveness check that looks at nothing else.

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
    let (kb, llm, rerank) = tokio::join!(
        state.kb.healthy(CHECK_TIMEOUT),
        state.llm.healthy(CHECK_TIMEOUT),
        async {
            match &state.reranker {
                Some(reranker) => Some(reranker.healthy(CHECK_TIMEOUT).await),
                None => None,
            }
        },
    );
    let (status, body) = readiness(kb, llm, rerank);
    (status, Json(body)).into_response()
}

/// `{"ready":...,"checks":{"kb":"ok","llm":"ok",...}}`; the reranker appears only when configured.
/// Names and states only: a URL or a key never reaches the body.
fn readiness(kb: bool, llm: bool, rerank: Option<bool>) -> (StatusCode, Value) {
    let state = |up: bool| json!(if up { "ok" } else { "down" });
    let mut checks = Map::new();
    checks.insert("kb".into(), state(kb));
    checks.insert("llm".into(), state(llm));
    if let Some(rerank) = rerank {
        checks.insert("rerank".into(), state(rerank));
    }
    let ready = kb && llm && rerank.unwrap_or(true);
    let status = if ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (status, json!({ "ready": ready, "checks": checks }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, reason = "tests")]

    use super::*;
    use axum::routing::get;

    #[test]
    fn the_body_names_each_dependency_and_never_a_url() {
        let (status, body) = readiness(true, true, Some(false));
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["ready"], json!(false));
        assert_eq!(body["checks"]["kb"], json!("ok"));
        assert_eq!(body["checks"]["llm"], json!("ok"));
        assert_eq!(body["checks"]["rerank"], json!("down"));
        assert!(!body.to_string().contains("http"));

        let (status, body) = readiness(true, true, None);
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["ready"], json!(true));
        assert!(body["checks"].get("rerank").is_none());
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
}
