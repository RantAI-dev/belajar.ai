//! `tanya`: the page preview and the figure behind a source. The upstream's signed URLs are stored
//! with the message and fetched by our server on demand, so the browser only ever talks to `/v1`.

use axum::Extension;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use belajar_ports::upstream::Source;
use uuid::Uuid;

use super::tanya::not_found;
use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody};
use crate::current_student::CurrentStudent;
use crate::error_codes::ErrorCode;
use crate::state::AppState;
use crate::store_errors;
use crate::upstream_errors;

/// How long a browser may keep a page image. The pages are book pages, but the URL is only
/// reachable with the student's session, so the cache stays private.
const PAGE_CACHE_CONTROL: &str = "private, max-age=3600";

/// Which signed URL of a source an endpoint serves.
type Pick = fn(&Source) -> Option<&str>;

fn page_of(source: &Source) -> Option<&str> {
    source.page_url.as_deref()
}

fn figure_of(source: &Source) -> Option<&str> {
    source.figure_url.as_deref()
}

/// The book page one source cites, with the upstream's own content type.
#[utoipa::path(
    get,
    path = "/v1/messages/{messageId}/sources/{number}/page",
    params(
        ("messageId" = Uuid, Path, description = "The message the source belongs to"),
        ("number" = u32, Path, description = "The source's citation number"),
    ),
    responses(
        (status = 200, description = "The page image bytes", content_type = "image/*"),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 502, body = ErrorBody),
        (status = 503, body = ErrorBody),
        (status = 504, body = ErrorBody),
    )
)]
pub(crate) async fn message_source_page(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    student: CurrentStudent,
    Path((raw_message_id, raw_number)): Path<(String, String)>,
) -> Response {
    serve(&state, &id, &student, &raw_message_id, &raw_number, page_of).await
}

/// The figure (a diagram or photo from the book) one source is, with the upstream's content type.
#[utoipa::path(
    get,
    path = "/v1/messages/{messageId}/sources/{number}/figure",
    params(
        ("messageId" = Uuid, Path, description = "The message the source belongs to"),
        ("number" = u32, Path, description = "The source's citation number"),
    ),
    responses(
        (status = 200, description = "The figure image bytes", content_type = "image/*"),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 502, body = ErrorBody),
        (status = 503, body = ErrorBody),
        (status = 504, body = ErrorBody),
    )
)]
pub(crate) async fn message_source_figure(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    student: CurrentStudent,
    Path((raw_message_id, raw_number)): Path<(String, String)>,
) -> Response {
    serve(
        &state,
        &id,
        &student,
        &raw_message_id,
        &raw_number,
        figure_of,
    )
    .await
}

/// Proxies an inline book figure served by Elise at `/widget/asset/{path}` (with its query string)
/// behind the student's session so the browser never talks directly to the upstream origin.
#[utoipa::path(
    get,
    path = "/v1/widget/asset/{path}",
    params(
        ("path" = String, Path, description = "Asset path under upstream /widget/asset/"),
    ),
    responses(
        (status = 200, description = "The figure asset bytes", content_type = "image/*"),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 502, body = ErrorBody),
        (status = 503, body = ErrorBody),
        (status = 504, body = ErrorBody),
    )
)]
pub(crate) async fn widget_asset(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    _student: CurrentStudent,
    Path(path): Path<String>,
    uri: Uri,
) -> Response {
    let trimmed = path.trim_start_matches('/');
    if trimmed.is_empty()
        || trimmed.contains("..")
        || trimmed.contains('\\')
        || trimmed.starts_with('/')
    {
        return not_found(&id);
    }
    let upstream_path = match uri.query() {
        Some(query) if !query.is_empty() => format!("/widget/asset/{trimmed}?{query}"),
        _ => format!("/widget/asset/{trimmed}"),
    };
    stream_page(&state, &id, &upstream_path).await
}

async fn serve(
    state: &AppState,
    id: &RequestId,
    student: &CurrentStudent,
    raw_message_id: &str,
    raw_number: &str,
    pick: Pick,
) -> Response {
    // A path that is not even the right shape answers the same as a missing row.
    let Some(message_id) = Uuid::parse_str(raw_message_id).ok() else {
        return not_found(id);
    };
    let Ok(number) = raw_number.parse::<u32>() else {
        return not_found(id);
    };
    let message = match state
        .conversations
        .get_message(student.student_id, message_id)
        .await
    {
        Ok(message) => message,
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    // An unknown number, or a source without this image: the same 404 as a missing message.
    let Some(page_url) = message
        .sources
        .iter()
        .find(|source| source.number == number)
        .and_then(pick)
    else {
        return not_found(id);
    };
    stream_page(state, id, page_url).await
}

async fn stream_page(state: &AppState, id: &RequestId, page_url: &str) -> Response {
    let page = match state.upstream.page(page_url).await {
        Ok(page) => page,
        Err(err) => return upstream_errors::into_response(&err, &id.0),
    };
    let content_type = match HeaderValue::from_str(&page.content_type) {
        Ok(value) => value,
        Err(err) => {
            tracing::error!(
                request_id = %id.0,
                code = "internal",
                error = %err,
                "the page image content type is not a valid header"
            );
            return ApiError::new(ErrorCode::Internal).into_response(&id.0);
        }
    };
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, content_type),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static(PAGE_CACHE_CONTROL),
            ),
        ],
        page.bytes,
    )
        .into_response()
}
