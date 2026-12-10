//! `/v1/admin/eval/*`: answer-quality runs for admins. An admin queues a run, the eval worker
//! (`eval/worker.ts`) claims and executes it, and the pages read the results and record a person's
//! verdict on each failing case.

use axum::Extension;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use belajar_ports::conversations::PageCursor;
use belajar_ports::store::StoreError;
use uuid::Uuid;

use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody};
use crate::current_user::AdminActor;
use crate::error_codes::ErrorCode;
use crate::routes::admin::eval_dto::{
    EvalCaseDto, EvalReviewDto, EvalRunDetailDto, EvalRunDto, EvalRunListDto, ListEvalRunsQuery,
    QueueEvalRunRequest, ReviewCaseRequest,
};
use crate::state::AppState;
use crate::store_errors;
use crate::wire::cursor::{decode, encode, parse_limit};
use crate::wire::extract::{ApiJson, ApiQuery};
use crate::wire::fields;

const DEFAULT_LIMIT: u32 = 20;
const MAX_LIMIT: u32 = 100;
const NOTE_MAX: usize = 1000;
const CASE_ID_MAX: usize = 200;

/// How long a run may stay queued or running before it counts as abandoned: well over the
/// longest golden run, so a slow run is never failed under the worker.
pub(crate) fn stale_after() -> chrono::Duration {
    chrono::Duration::minutes(90)
}

#[utoipa::path(
    get,
    operation_id = "admin_list_eval_runs",
    path = "/v1/admin/eval/runs",
    params(
        ("cursor" = Option<String>, Query, description = "The nextCursor of the previous page"),
        ("limit" = Option<u32>, Query, description = "Page size; default 20, at most 100"),
    ),
    responses(
        (status = 200, body = EvalRunListDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
    )
)]
pub(crate) async fn list_runs(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    _actor: AdminActor,
    ApiQuery(params): ApiQuery<ListEvalRunsQuery>,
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
    let rows = match state.eval.list_runs(after, limit + 1).await {
        Ok(rows) => rows,
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    let has_more = rows.len() > limit as usize;
    let data: Vec<EvalRunDto> = rows
        .into_iter()
        .take(limit as usize)
        .map(EvalRunDto::from)
        .collect();
    let next_cursor = if has_more {
        data.last().map(|run| {
            encode(PageCursor {
                at: run.created_at,
                id: run.id,
            })
        })
    } else {
        None
    };
    Json(EvalRunListDto {
        data,
        next_cursor,
        can_run: state.config.eval_worker_token.is_some(),
    })
    .into_response()
}

#[utoipa::path(
    post,
    operation_id = "admin_queue_eval_run",
    path = "/v1/admin/eval/runs",
    request_body = QueueEvalRunRequest,
    responses(
        (status = 201, body = EvalRunDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, description = "eval_disabled: no eval worker on this server", body = ErrorBody),
        (status = 409, description = "eval_run_active: a run is already queued or running", body = ErrorBody),
    )
)]
pub(crate) async fn queue_run(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: AdminActor,
    ApiJson(req): ApiJson<QueueEvalRunRequest>,
) -> Response {
    if state.config.eval_worker_token.is_none() {
        return ApiError::new(ErrorCode::EvalDisabled).into_response(&id.0);
    }
    let now = state.clock.now();
    match state
        .eval
        .queue_run(req.kind.into(), actor.0.user_id, &id.0, now, stale_after())
        .await
    {
        Ok(run) => (StatusCode::CREATED, Json(EvalRunDto::from(run))).into_response(),
        Err(StoreError::Conflict) => ApiError::new(ErrorCode::EvalRunActive).into_response(&id.0),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

#[utoipa::path(
    get,
    operation_id = "admin_get_eval_run",
    path = "/v1/admin/eval/runs/{id}",
    params(("id" = Uuid, Path, description = "The run")),
    responses(
        (status = 200, body = EvalRunDetailDto),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub(crate) async fn get_run(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    _actor: AdminActor,
    Path(run_id): Path<Uuid>,
) -> Response {
    match state.eval.run_detail(run_id).await {
        Ok((run, cases)) => Json(EvalRunDetailDto {
            run: run.into(),
            cases: cases.into_iter().map(EvalCaseDto::from).collect(),
        })
        .into_response(),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

fn check_case_id(case_id: &str, id: &RequestId) -> Option<Response> {
    let mut errors = Vec::new();
    fields::check_length(
        &mut errors,
        "caseId",
        case_id.chars().count(),
        1,
        CASE_ID_MAX,
    );
    (!errors.is_empty()).then(|| ApiError::invalid(errors).into_response(&id.0))
}

#[utoipa::path(
    put,
    operation_id = "admin_review_eval_case",
    path = "/v1/admin/eval/runs/{id}/cases/{caseId}/review",
    params(
        ("id" = Uuid, Path, description = "The run"),
        ("caseId" = String, Path, description = "The golden case id"),
    ),
    request_body = ReviewCaseRequest,
    responses(
        (status = 200, body = EvalReviewDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub(crate) async fn review_case(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: AdminActor,
    Path((run_id, case_id)): Path<(Uuid, String)>,
    ApiJson(req): ApiJson<ReviewCaseRequest>,
) -> Response {
    if let Some(rejection) = check_case_id(&case_id, &id) {
        return rejection;
    }
    let note = req.note.trim();
    let mut errors = Vec::new();
    fields::check_length(&mut errors, "/note", note.chars().count(), 0, NOTE_MAX);
    if !errors.is_empty() {
        return ApiError::invalid(errors).into_response(&id.0);
    }
    let now = state.clock.now();
    match state
        .eval
        .review_case(
            run_id,
            &case_id,
            req.verdict.into(),
            note,
            actor.0.user_id,
            &id.0,
            now,
        )
        .await
    {
        Ok(review) => Json(EvalReviewDto::from(review)).into_response(),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

#[utoipa::path(
    delete,
    operation_id = "admin_clear_eval_review",
    path = "/v1/admin/eval/runs/{id}/cases/{caseId}/review",
    params(
        ("id" = Uuid, Path, description = "The run"),
        ("caseId" = String, Path, description = "The golden case id"),
    ),
    responses(
        (status = 204, description = "The review is gone, or there was none"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub(crate) async fn clear_review(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: AdminActor,
    Path((run_id, case_id)): Path<(Uuid, String)>,
) -> Response {
    if let Some(rejection) = check_case_id(&case_id, &id) {
        return rejection;
    }
    match state
        .eval
        .clear_review(run_id, &case_id, actor.0.user_id, &id.0)
        .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}
