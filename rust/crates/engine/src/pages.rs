//! `GET /documents/{id}`: a cited book, whole. belajar-server opens it at the `#page=` of the
//! link it was given. The first request downloads the book; later ones read the local copy.
//! Both routes are capability URLs: the signature is checked before the cache or the knowledge
//! base is touched.

use axum::extract::{Path, Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};

use crate::{AppState, error_response};

#[derive(serde::Deserialize)]
pub(crate) struct DocumentQuery {
    #[serde(default)]
    sig: Option<String>,
}

fn forbidden() -> Response {
    error_response(StatusCode::FORBIDDEN, "this link is not valid", "forbidden")
}

pub(crate) async fn original(
    State(state): State<AppState>,
    Path(document_id): Path<String>,
    Query(query): Query<DocumentQuery>,
) -> Response {
    if !state.verify_document(&document_id, query.sig.as_deref()) {
        return forbidden();
    }
    let (path, content_type) = match state.kb.original(&document_id).await {
        Ok(found) => found,
        Err(error) => {
            tracing::warn!(%error, document_id, "a book could not be fetched");
            return error_response(StatusCode::NOT_FOUND, "no such document", "not_found");
        }
    };
    let file = match tokio::fs::File::open(&path).await {
        Ok(file) => file,
        Err(error) => {
            tracing::error!(%error, "a cached book could not be opened");
            return error_response(StatusCode::NOT_FOUND, "no such document", "not_found");
        }
    };
    let body = axum::body::Body::from_stream(tokio_util_stream(file));
    let mut response = (StatusCode::OK, body).into_response();
    let content_type = HeaderValue::from_str(&content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, content_type);
    response
}

#[derive(serde::Deserialize)]
pub(crate) struct FigureQuery {
    #[serde(default)]
    key: Option<String>,
    #[serde(default)]
    sig: Option<String>,
}

/// `GET /figures/{id}?key=&sig=`: one figure's image, passed through from the knowledge base.
pub(crate) async fn figure(
    State(state): State<AppState>,
    Path(document_id): Path<String>,
    Query(query): Query<FigureQuery>,
) -> Response {
    let Some(key) = query.key else {
        return forbidden();
    };
    if !state.verify_figure(&document_id, &key, query.sig.as_deref()) {
        return forbidden();
    }
    match state.kb.asset(&document_id, &key).await {
        Ok((content_type, bytes)) => {
            let content_type = HeaderValue::from_str(&content_type)
                .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
            (
                StatusCode::OK,
                [(header::CONTENT_TYPE, content_type)],
                bytes,
            )
                .into_response()
        }
        Err(error) => {
            tracing::warn!(%error, document_id, "a figure could not be fetched");
            error_response(StatusCode::NOT_FOUND, "no such figure", "not_found")
        }
    }
}

/// A file as a stream of chunks, without pulling in tokio-util for one call.
fn tokio_util_stream(
    file: tokio::fs::File,
) -> impl futures::Stream<Item = Result<bytes::Bytes, std::io::Error>> {
    futures::stream::unfold(file, |mut file| async move {
        use tokio::io::AsyncReadExt;
        let mut buf = vec![0u8; 256 * 1024];
        match file.read(&mut buf).await {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok(bytes::Bytes::from(buf)), file))
            }
            Err(e) => Some((Err(e), file)),
        }
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use super::*;

    #[tokio::test]
    async fn an_unsigned_or_tampered_link_is_forbidden_before_the_book_is_read() {
        let state = crate::test_support::app();
        let unsigned = original(
            State(state.clone()),
            Path("doc-1".into()),
            Query(DocumentQuery { sig: None }),
        )
        .await;
        assert_eq!(unsigned.status(), StatusCode::FORBIDDEN);

        let bad = original(
            State(state.clone()),
            Path("doc-1".into()),
            Query(DocumentQuery {
                sig: Some("not-a-signature".into()),
            }),
        )
        .await;
        assert_eq!(bad.status(), StatusCode::FORBIDDEN);

        let figure_without_sig = figure(
            State(state.clone()),
            Path("doc-1".into()),
            Query(FigureQuery {
                key: Some("documents/t/doc-1/assets/fig-p1.jpg".into()),
                sig: None,
            }),
        )
        .await;
        assert_eq!(figure_without_sig.status(), StatusCode::FORBIDDEN);

        let sig = state
            .page_url("doc-1", None)
            .split_once("sig=")
            .unwrap()
            .1
            .split('#')
            .next()
            .unwrap()
            .to_owned();
        let signed = original(
            State(state),
            Path("doc-1".into()),
            Query(DocumentQuery { sig: Some(sig) }),
        )
        .await;
        assert_ne!(
            signed.status(),
            StatusCode::FORBIDDEN,
            "a valid signature must reach the book fetch"
        );
    }
}
