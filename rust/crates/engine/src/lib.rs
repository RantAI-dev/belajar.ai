//! A small upstream for belajar-server built from parts: a knowledge base (rantai-kb) for the
//! books, a reranker, and an OpenAI-compatible model. It speaks the same wire protocol as the
//! upstream learning API (see `belajar-upstream`'s `wire` module and `belajar-fake-upstream`), so
//! belajar-server needs no change to use it: point `BELAJAR_UPSTREAM_URL` here.

mod admin;
pub mod catalog;
mod chapters;
mod chat;
pub mod config;
pub mod kb;
pub mod key_store;
pub mod keys;
pub mod llm;
mod pages;
mod practice;
pub mod prompt;
pub mod rag;
mod ready;
pub mod rerank;

use std::collections::HashMap;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use bytes::Bytes;
use hmac::{Hmac, Mac};
use serde_json::json;
use sha2::Sha256;
use tokio::sync::{RwLock, mpsc};

use crate::catalog::Catalog;
use crate::config::Config;
use crate::kb::{Chunk, Kb};
use crate::key_store::KeyStore;
use crate::keys::{Grant, Use};
use crate::llm::Llm;
use crate::rag::Retrieval;
use crate::rerank::Reranker;

pub struct App {
    pub config: Config,
    pub kb: Kb,
    pub llm: Llm,
    pub reranker: Option<Reranker>,
    /// Present only when `PILOT_DATABASE_URL` is set: tenants and API keys managed at runtime.
    pub keys: Option<KeyStore>,
    pub catalog: RwLock<Catalog>,
    pub chapters_cache: RwLock<HashMap<(u8, String), Vec<chapters::ChapterOut>>>,
}

pub type AppState = Arc<App>;

/// The grade the request's key belongs to.
#[derive(Clone, Copy)]
pub(crate) struct Grade(pub u8);

impl App {
    /// The engine without a database: only `PILOT_CLIENT_KEYS` authenticate.
    pub fn new(config: Config) -> Result<Self, String> {
        Self::with_keys(config, None)
    }

    /// The engine with, or without, the optional key store. `main` builds that store from
    /// `PILOT_DATABASE_URL`; tests pass one over their own database.
    pub fn with_keys(config: Config, keys: Option<KeyStore>) -> Result<Self, String> {
        let kb = Kb::new(
            &config.kb_url,
            &config.kb_key,
            &config.cache_dir,
            config.timeout,
        )
        .map_err(|e| e.to_string())?;
        let llm = Llm::new(&config.llm_url, &config.llm_model, config.timeout)?;
        let reranker = config
            .rerank_url
            .as_deref()
            .map(|url| Reranker::new(url, config.timeout))
            .transpose()?;
        Ok(Self {
            config,
            kb,
            llm,
            reranker,
            keys,
            catalog: RwLock::new(Catalog::default()),
            chapters_cache: RwLock::new(HashMap::new()),
        })
    }

    /// Reads the list of bases; kept for the life of the process, re-read when it was empty.
    pub async fn catalog(&self) -> Result<Catalog, String> {
        {
            let catalog = self.catalog.read().await;
            if !catalog.is_empty() {
                return Ok(catalog.clone());
            }
        }
        let bases = self.kb.bases().await.map_err(|e| e.to_string())?;
        let catalog = Catalog::new(bases);
        *self.catalog.write().await = catalog.clone();
        Ok(catalog)
    }

    /// Search the grade's (or the mapel's) books, rerank, and keep what fits the model.
    pub(crate) async fn retrieve(
        &self,
        grade: u8,
        mapel: Option<&str>,
        query: &str,
        figures: Figures,
    ) -> Retrieval {
        let bases = match self.catalog().await {
            Ok(catalog) => catalog.bases_for(grade, mapel),
            Err(error) => {
                return Retrieval::Unavailable(format!(
                    "the knowledge bases could not be listed: {error}"
                ));
            }
        };
        if bases.is_empty() {
            return Retrieval::Insufficient { best: None };
        }
        let chunks = match self.kb.search(query, &bases, rag::SEARCH_CHUNKS).await {
            Ok(chunks) => chunks,
            Err(error) => {
                return Retrieval::Unavailable(format!("the books could not be searched: {error}"));
            }
        };
        let chunks = rag::dedup_candidates(chunks, figures != Figures::Skip);
        let scores = match self.scores(query, &chunks).await {
            Ok(scores) => scores,
            Err(error) => return Retrieval::Unavailable(error),
        };
        let passages = rag::select(chunks, &scores, figures == Figures::Lead);
        let best = passages.iter().map(|p| p.score).reduce(f64::max);
        if best.is_none_or(|b| b < rag::GROUNDED_MIN) {
            return Retrieval::Insufficient { best };
        }
        Retrieval::Grounded(passages)
    }

    /// The relevance of each chunk, or why it could not be scored. The knowledge base's own
    /// scores are a fallback only when it gave a finite one for every chunk: a missing score is
    /// not a low score, and inventing `0.0` would deny a book that is right there.
    async fn scores(&self, query: &str, chunks: &[Chunk]) -> Result<Vec<f64>, String> {
        let Some(reranker) = &self.reranker else {
            return kb_scores(chunks);
        };
        let documents: Vec<String> = chunks.iter().map(rag::rerank_text).collect();
        match reranker.scores(query, &documents).await {
            Ok(scores) => Ok(scores),
            Err(error) => {
                tracing::warn!(%error, "the reranker failed; trying the knowledge base's own scores");
                kb_scores(chunks)
                    .map_err(|reason| format!("the reranker failed ({error}): {reason}"))
            }
        }
    }

    /// Where belajar-server fetches a figure's image: signed, like every file link.
    pub(crate) fn figure_url(&self, document_id: &str, asset_key: &str) -> String {
        let sig = self.signature(&figure_canonical(document_id, asset_key));
        format!(
            "{}/figures/{document_id}?key={}&sig={sig}",
            self.config.public_url,
            percent_encode(asset_key)
        )
    }

    /// Where belajar-server fetches a cited page: the whole book, opened at the page. The
    /// fragment stays after the query string, where a browser reads it.
    pub(crate) fn page_url(&self, document_id: &str, page: Option<u32>) -> String {
        let sig = self.signature(&document_canonical(document_id));
        let fragment = page.map(|p| format!("#page={p}")).unwrap_or_default();
        format!(
            "{}/documents/{document_id}?sig={sig}{fragment}",
            self.config.public_url
        )
    }

    /// HMAC-SHA256 over the canonical string, base64url without padding.
    fn signature(&self, canonical: &str) -> String {
        let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(self.config.url_secret.as_bytes()) else {
            // HMAC accepts every key length; an empty signature simply verifies never.
            return String::new();
        };
        mac.update(canonical.as_bytes());
        URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
    }

    pub(crate) fn verify_document(&self, document_id: &str, sig: Option<&str>) -> bool {
        self.verify(&document_canonical(document_id), sig)
    }

    pub(crate) fn verify_figure(
        &self,
        document_id: &str,
        asset_key: &str,
        sig: Option<&str>,
    ) -> bool {
        self.verify(&figure_canonical(document_id, asset_key), sig)
    }

    /// Constant-time comparison, and never before the caller has a signature to compare.
    fn verify(&self, canonical: &str, sig: Option<&str>) -> bool {
        let Some(sig) = sig else {
            return false;
        };
        let Ok(provided) = URL_SAFE_NO_PAD.decode(sig) else {
            return false;
        };
        let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(self.config.url_secret.as_bytes()) else {
            return false;
        };
        mac.update(canonical.as_bytes());
        mac.verify_slice(&provided).is_ok()
    }
}

/// What a book's signature covers.
fn document_canonical(document_id: &str) -> String {
    format!("documents\n{document_id}")
}

/// What a figure's signature covers.
fn figure_canonical(document_id: &str, asset_key: &str) -> String {
    format!("figures\n{document_id}\n{asset_key}")
}

/// The knowledge base's rerank scores. It reranks only its strongest hits: hits outside that
/// window, figures, and the page and neighbour context it adds are returned without a score and
/// rank lowest. Not one scored hit means its reranker is down, and that is an error, never a
/// page of zeros that reads as "not in the book".
fn kb_scores(chunks: &[Chunk]) -> Result<Vec<f64>, String> {
    let scores: Vec<Option<f64>> = chunks
        .iter()
        .map(|c| {
            c.retrieval
                .as_ref()
                .and_then(|r| r.rerank_score)
                .filter(|score| score.is_finite())
        })
        .collect();
    if !chunks.is_empty() && scores.iter().all(Option::is_none) {
        return Err("the knowledge base scored none of its search hits".to_owned());
    }
    Ok(scores
        .into_iter()
        .map(|score| score.unwrap_or(f64::NEG_INFINITY))
        .collect())
}

pub fn router(state: AppState) -> Router {
    let chat = Router::new()
        .route("/api/v1/chat/completions", post(chat::chat))
        .route_layer(axum::middleware::from_fn(|request, next| {
            require_use(Use::Chat, request, next)
        }));
    let practice = Router::new()
        .route("/api/v1/practice/generate", post(practice::generate))
        .route("/api/v1/practice/grade", post(practice::grade))
        .route_layer(axum::middleware::from_fn(|request, next| {
            require_use(Use::Practice, request, next)
        }));
    let api = Router::new()
        .route("/api/v1/mapel", get(mapel))
        .route("/api/v1/mapel/chapters", get(chapters::list))
        .merge(chat)
        .merge(practice)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            require_key,
        ))
        .with_state(state.clone());
    // Book files: no key, like the upstream's pre-signed page links. Bind to loopback.
    let files = Router::new()
        .route("/documents/{document_id}", get(pages::original))
        .route("/figures/{document_id}", get(pages::figure))
        .with_state(state.clone());
    Router::new()
        .route("/health", get(health))
        .route("/ready", get(ready::ready))
        // The first path this check had; kept so a monitor pointed at it keeps working.
        .route("/health/ready", get(ready::ready))
        .merge(api)
        .merge(files)
        .merge(admin_router(&state))
        .with_state(state)
}

/// The admin API, or an empty router when `PILOT_ADMIN_KEY` is unset: with no secret to check,
/// there is nothing to mount. A set secret without a database still mounts it, so a
/// misconfiguration answers 503 instead of looking like a missing feature.
fn admin_router(state: &AppState) -> Router<AppState> {
    if state.config.admin_key.is_some() {
        admin::router(state.clone())
    } else {
        Router::new()
    }
}

/// Whether figures from the books take part in a retrieval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Figures {
    /// Practice questions are written from text.
    Skip,
    /// An answer may show a figure when it ranks among the best passages.
    Allow,
    /// The student asked to see something: the best figure comes first.
    Lead,
}

/// A query-string value: everything but unreserved characters escaped.
fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

/// The bearer value of an `Authorization` header, trimmed; `None` when there is no usable one.
pub(crate) fn bearer_key(headers: &axum::http::HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|key| !key.is_empty())
}

/// A request is accepted with an environment key first, as it always was, and then, when there is
/// a database, with a stored key. An unreachable database refuses its keys and says so in the log;
/// it never refuses an environment key.
async fn require_key(State(state): State<AppState>, mut request: Request, next: Next) -> Response {
    let presented = bearer_key(request.headers());
    let mut grant = presented.and_then(|key| state.config.client_keys.get(key).copied());
    if grant.is_none()
        && let (Some(store), Some(key)) = (state.keys.as_ref(), presented)
        && keys::is_well_formed(key)
    {
        match store.resolve(key).await {
            Ok(Some(stored)) => grant = Some(stored),
            Ok(None) => {}
            Err(error) => {
                tracing::error!(
                    %error,
                    "the api key database is unreachable; stored keys are refused"
                );
            }
        }
    }
    let Some(grant) = grant else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            "invalid api key",
            "invalid_api_key",
        );
    };
    request.extensions_mut().insert(Grade(grant.grade));
    request.extensions_mut().insert(grant);
    next.run(request).await
}

/// Inside [`require_key`]: the key must have been issued for this kind of call. A valid key for
/// another assistant is a 403, not a 401, so the caller knows the key itself is fine.
async fn require_use(kind: Use, request: Request, next: Next) -> Response {
    let allowed = request
        .extensions()
        .get::<Grant>()
        .is_some_and(|grant| grant.capability.allows(kind));
    if !allowed {
        return error_response(
            StatusCode::FORBIDDEN,
            "this api key is not issued for this endpoint",
            "capability_not_allowed",
        );
    }
    next.run(request).await
}

async fn mapel(State(state): State<AppState>, request: Request) -> Response {
    let Some(Grade(grade)) = request.extensions().get::<Grade>().copied() else {
        return error_response(
            StatusCode::UNAUTHORIZED,
            "invalid api key",
            "invalid_api_key",
        );
    };
    match state.catalog().await {
        Ok(catalog) => Json(
            catalog
                .mapel(grade)
                .into_iter()
                .map(|m| {
                    json!({
                        "mapel": m.name,
                        "knowledge_base_id": m.knowledge_base_ids.first().cloned().unwrap_or_default(),
                        "document_count": m.document_count,
                    })
                })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(error) => {
            tracing::error!(%error, "cannot list the knowledge bases");
            error_response(StatusCode::BAD_GATEWAY, "the knowledge base is unavailable", "kb_unavailable")
        }
    }
}

/// `{"error": ...}` with a status, like the upstream's own error responses.
pub(crate) fn error_response(status: StatusCode, message: &str, code: &str) -> Response {
    (
        status,
        Json(json!({ "error": { "message": message, "type": "belajar_engine", "code": code } })),
    )
        .into_response()
}

/// An SSE stream fed by a channel: the headers leave at once, frames as they are made, and a
/// `: ping` every few seconds while the slow parts (search, model) work.
pub(crate) fn sse_channel() -> (mpsc::Sender<Bytes>, Response) {
    let (tx, rx) = mpsc::channel::<Bytes>(64);
    let (out_tx, out_rx) = mpsc::channel::<Result<Bytes, Infallible>>(64);
    tokio::spawn(async move {
        let mut rx = rx;
        let mut ping = tokio::time::interval(Duration::from_secs(5));
        ping.tick().await;
        loop {
            tokio::select! {
                frame = rx.recv() => match frame {
                    Some(frame) => {
                        if out_tx.send(Ok(frame)).await.is_err() { return; }
                    }
                    None => return,
                },
                _ = ping.tick() => {
                    if out_tx.send(Ok(Bytes::from_static(b": ping\n\n"))).await.is_err() { return; }
                }
            }
        }
    });
    let body = axum::body::Body::from_stream(tokio_stream::wrappers::ReceiverStream::new(out_rx));
    let mut response = Response::new(body);
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/event-stream"),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    (tx, response)
}

pub(crate) fn data_frame(payload: &serde_json::Value) -> Bytes {
    Bytes::from(format!("data: {payload}\n\n"))
}

pub(crate) fn event_frame(name: &str, payload: &serde_json::Value) -> Bytes {
    Bytes::from(format!("event: {name}\ndata: {payload}\n\n"))
}

/// The stream's `event: error`, which belajar reads as an upstream failure.
pub(crate) fn error_frame(message: &str) -> Bytes {
    event_frame(
        "error",
        &json!({ "error": { "message": message, "type": "belajar_engine", "code": "pipeline_failed" }, "status": 502 }),
    )
}

/// The stream's `event: error` when a dependency is down: the student should retry, and must not
/// be told the books have nothing on the topic.
pub(crate) fn error_frame_degraded() -> Bytes {
    event_frame(
        "error",
        &json!({ "error": { "message": "the books are unavailable right now", "type": "belajar_engine", "code": "retrieval_degraded" }, "status": 503 }),
    )
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;

    #[allow(clippy::expect_used, reason = "tests")]
    pub(crate) fn app_with(kb_url: &str, llm_url: &str, rerank_url: Option<&str>) -> AppState {
        let config = Config {
            addr: "127.0.0.1:0".into(),
            public_url: "http://127.0.0.1:18095".into(),
            kb_url: kb_url.into(),
            kb_key: "k".into(),
            llm_url: llm_url.into(),
            llm_model: "base".into(),
            rerank_url: rerank_url.map(str::to_owned),
            client_keys: HashMap::new(),
            database_url: None,
            admin_key: None,
            url_secret: "test-secret-test-secret-test-secret".into(),
            cache_dir: std::path::PathBuf::from("/tmp/pilot-test-cache"),
            timeout: Duration::from_secs(5),
        };
        Arc::new(App::new(config).expect("test app"))
    }

    pub(crate) fn app() -> AppState {
        app_with("http://127.0.0.1:1", "http://127.0.0.1:2", None)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use super::*;
    use crate::kb::Retrieval as KbRetrieval;

    fn chunk_with_score(score: Option<f64>) -> Chunk {
        Chunk {
            content: "isi".into(),
            document_id: "doc-1".into(),
            document_title: "Buku".into(),
            section: None,
            page: Some(1),
            retrieval: Some(KbRetrieval {
                rerank_score: score,
            }),
            chunk_type: None,
            asset_key: None,
            contextual_prefix: None,
        }
    }

    #[tokio::test]
    async fn unscored_hits_rank_lowest_and_never_a_zero() {
        let state = test_support::app();
        // What the knowledge base returns: its top hits reranked, the rest (figures, page and
        // neighbour context) without a score.
        let normal = vec![
            chunk_with_score(Some(0.6)),
            chunk_with_score(None),
            Chunk {
                retrieval: None,
                ..chunk_with_score(None)
            },
            chunk_with_score(Some(f64::NAN)),
        ];
        assert_eq!(
            state.scores("q", &normal).await.unwrap(),
            vec![0.6, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY]
        );
        let scored = vec![chunk_with_score(Some(0.5)), chunk_with_score(Some(0.9))];
        assert_eq!(state.scores("q", &scored).await.unwrap(), vec![0.5, 0.9]);
    }

    #[tokio::test]
    async fn a_knowledge_base_that_scored_nothing_is_an_error() {
        let state = test_support::app();
        // Its reranker is down: every hit comes back without a score.
        let none_scored = vec![chunk_with_score(None), chunk_with_score(Some(f64::NAN))];
        assert!(state.scores("q", &none_scored).await.is_err());
    }

    #[tokio::test]
    async fn a_knowledge_base_that_is_down_is_unavailable_not_empty() {
        let state = test_support::app();
        let retrieval = state.retrieve(7, None, "q", Figures::Skip).await;
        assert!(matches!(retrieval, Retrieval::Unavailable(_)));
    }

    fn sig_of(url: &str) -> &str {
        let query = url
            .split_once('?')
            .map(|(_, rest)| rest)
            .unwrap_or_default();
        let query = query.split('#').next().unwrap_or_default();
        query
            .split('&')
            .find_map(|part| part.strip_prefix("sig="))
            .unwrap_or_default()
    }

    #[test]
    fn signed_links_verify_and_keep_the_page_fragment_last() {
        let state = test_support::app();
        let page = state.page_url("doc-1", Some(7));
        assert!(page.contains("?sig="));
        assert!(page.ends_with("#page=7"));
        let sig = sig_of(&page);
        assert!(state.verify_document("doc-1", Some(sig)));

        let key = "documents/t/doc-1/assets/fig-p3.jpg";
        let figure = state.figure_url("doc-1", key);
        assert!(state.verify_figure("doc-1", key, Some(sig_of(&figure))));
    }

    #[test]
    fn a_tampered_link_is_rejected() {
        let state = test_support::app();
        let page = state.page_url("doc-1", None);
        let sig = sig_of(&page);
        assert!(!state.verify_document("doc-2", Some(sig)));
        let head = if sig.starts_with('A') { "B" } else { "A" };
        let tampered = format!("{head}{}", sig.get(1..).unwrap_or_default());
        assert!(!state.verify_document("doc-1", Some(&tampered)));

        let key = "documents/t/doc-1/assets/fig-p3.jpg";
        let figure = state.figure_url("doc-1", key);
        let fig_sig = sig_of(&figure);
        assert!(!state.verify_figure(
            "doc-1",
            "documents/t/doc-2/assets/fig-p3.jpg",
            Some(fig_sig)
        ));
        assert!(!state.verify_document("doc-1", None));
    }
}
