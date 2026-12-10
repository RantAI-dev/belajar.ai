//! `GET /v1/admin/audit`: the whole trail, newest first, for a superadmin only. Entries never hold
//! a password or a code; the store writes the detail with those fields left out.

use axum::Extension;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use belajar_ports::conversations::PageCursor;

use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody};
use crate::current_user::SuperadminActor;
use crate::routes::admin::dto::{AuditEntryDto, AuditListDto, ListAuditQuery};
use crate::state::AppState;
use crate::store_errors;
use crate::wire::cursor::{decode, encode, parse_limit};
use crate::wire::extract::ApiQuery;
use crate::wire::fields;

const DEFAULT_LIMIT: u32 = 50;
const MAX_LIMIT: u32 = 100;

#[utoipa::path(
    get,
    operation_id = "admin_list_audit",
    path = "/v1/admin/audit",
    params(
        ("cursor" = Option<String>, Query, description = "The nextCursor of the previous page"),
        ("limit" = Option<u32>, Query, description = "Page size; default 50, at most 100"),
    ),
    responses(
        (status = 200, body = AuditListDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, description = "Only a superadmin reads the audit trail", body = ErrorBody),
    )
)]
pub(crate) async fn list(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    _actor: SuperadminActor,
    ApiQuery(params): ApiQuery<ListAuditQuery>,
) -> Response {
    let mut errors = Vec::new();
    let after: Option<PageCursor> = match params.cursor.as_deref().map(decode) {
        None => None,
        Some(Some(cursor)) => Some(cursor),
        Some(None) => {
            errors.push(fields::invalid_format(
                "cursor",
                "a cursor this API returned",
            ));
            None
        }
    };
    let limit = match parse_limit(params.limit.as_deref(), DEFAULT_LIMIT, MAX_LIMIT) {
        Ok(limit) => limit,
        Err(error) => {
            errors.push(error);
            DEFAULT_LIMIT
        }
    };
    if !errors.is_empty() {
        return ApiError::invalid(errors).into_response(&id.0);
    }
    let rows = match state.admin.list_audit(after, limit + 1).await {
        Ok(rows) => rows,
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    let has_more = rows.len() > limit as usize;
    let data: Vec<AuditEntryDto> = rows
        .into_iter()
        .take(limit as usize)
        .map(AuditEntryDto::from)
        .collect();
    let next_cursor = if has_more {
        data.last().map(|entry| {
            encode(PageCursor {
                at: entry.created_at,
                id: entry.id,
            })
        })
    } else {
        None
    };
    (StatusCode::OK, Json(AuditListDto { data, next_cursor })).into_response()
}
