//! `/v1/eval/worker/*`: the eval worker's side of the queue. It authenticates with the bearer token
//! in `BELAJAR_EVAL_WORKER_TOKEN`, never a session: it is a service on the same host, not a person.

use axum::Extension;
use axum::Json;
use axum::Router;
use axum::extract::{FromRequestParts, Path, State};
use axum::http::request::Parts;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{post, put};
use belajar_ports::eval::{EvalCheck, EvalOutcome, NewEvalCase};
use uuid::Uuid;

use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody, FieldError};
use crate::error_codes::ErrorCode;
use crate::google::flow::constant_time_eq;
use crate::routes::admin::eval::stale_after;
use crate::routes::admin::eval_dto::{ClaimedEvalRunDto, EvalRunDto, FinishEvalRunRequest};
use crate::state::AppState;
use crate::store_errors;
use crate::wire::extract::ApiJson;
use crate::wire::fields;

const MAX_CASES: usize = 500;
const MAX_CHECKS: usize = 40;
const SHORT_MAX: usize = 200;
const PREVIEW_MAX: usize = 4000;
const DETAIL_MAX: usize = 2000;
const CAPABILITIES: [&str; 3] = ["ask", "learn", "practice"];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/eval/worker/claim", post(claim))
        .route("/eval/worker/runs/{id}", put(finish))
}

/// The eval worker, proven by its bearer token. No token configured is 404 `eval_disabled`.
pub struct EvalWorker;

impl FromRequestParts<AppState> for EvalWorker {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let request_id = parts
            .extensions
            .get::<RequestId>()
            .map_or_else(|| Uuid::now_v7().to_string(), |id| id.0.clone());
        let Some(expected) = &state.config.eval_worker_token else {
            return Err(ApiError::new(ErrorCode::EvalDisabled).into_response(&request_id));
        };
        let given = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "));
        if given.is_some_and(|token| constant_time_eq(token, expected.expose())) {
            Ok(Self)
        } else {
            Err(ApiError::new(ErrorCode::Unauthenticated).into_response(&request_id))
        }
    }
}

#[utoipa::path(
    post,
    operation_id = "eval_worker_claim",
    path = "/v1/eval/worker/claim",
    responses(
        (status = 200, description = "The oldest queued run, now running", body = ClaimedEvalRunDto),
        (status = 204, description = "Nothing is queued"),
        (status = 401, body = ErrorBody),
        (status = 404, description = "eval_disabled", body = ErrorBody),
    )
)]
pub(crate) async fn claim(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    _worker: EvalWorker,
) -> Response {
    let now = state.clock.now();
    match state.eval.claim_run(now, stale_after()).await {
        Ok(Some(run)) => Json(ClaimedEvalRunDto {
            id: run.id,
            kind: run.kind.into(),
        })
        .into_response(),
        Ok(None) => StatusCode::NO_CONTENT.into_response(),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

fn check_text(errors: &mut Vec<FieldError>, field: &str, text: &str, min: usize, max: usize) {
    fields::check_length(errors, field, text.chars().count(), min, max);
}

fn validate(req: &FinishEvalRunRequest) -> Vec<FieldError> {
    let mut errors = Vec::new();
    if req.cases.len() > MAX_CASES {
        errors.push(fields::out_of_count("/cases", 0, Some(MAX_CASES)));
    }
    for (field, value) in [
        ("/gitCommit", &req.git_commit),
        ("/engineHost", &req.engine_host),
        ("/error", &req.error),
    ] {
        if let Some(text) = value {
            check_text(&mut errors, field, text, 1, SHORT_MAX);
        }
    }
    for (i, case) in req.cases.iter().enumerate() {
        let at = format!("/cases/{i}");
        check_text(
            &mut errors,
            &format!("{at}/caseId"),
            &case.case_id,
            1,
            SHORT_MAX,
        );
        check_text(
            &mut errors,
            &format!("{at}/category"),
            &case.category,
            1,
            SHORT_MAX,
        );
        check_text(
            &mut errors,
            &format!("{at}/preview"),
            &case.preview,
            0,
            PREVIEW_MAX,
        );
        if let Some(reason) = &case.reason {
            check_text(&mut errors, &format!("{at}/reason"), reason, 0, DETAIL_MAX);
        }
        if !CAPABILITIES.contains(&case.capability.as_str()) {
            errors.push(fields::invalid_format(
                &format!("{at}/capability"),
                "one of ask, learn, practice",
            ));
        }
        if !(1..=12).contains(&case.grade) {
            errors.push(fields::out_of_range(&format!("{at}/grade"), 1, 12));
        }
        if case.checks.len() > MAX_CHECKS {
            errors.push(fields::out_of_count(
                &format!("{at}/checks"),
                0,
                Some(MAX_CHECKS),
            ));
        }
        for (j, check) in case.checks.iter().enumerate() {
            check_text(
                &mut errors,
                &format!("{at}/checks/{j}/name"),
                &check.name,
                1,
                SHORT_MAX,
            );
            check_text(
                &mut errors,
                &format!("{at}/checks/{j}/detail"),
                &check.detail,
                0,
                DETAIL_MAX,
            );
        }
    }
    errors
}

#[utoipa::path(
    put,
    operation_id = "eval_worker_finish",
    path = "/v1/eval/worker/runs/{id}",
    params(("id" = Uuid, Path, description = "The claimed run")),
    request_body = FinishEvalRunRequest,
    responses(
        (status = 200, body = EvalRunDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, description = "The run is not running any more", body = ErrorBody),
    )
)]
pub(crate) async fn finish(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    _worker: EvalWorker,
    Path(run_id): Path<Uuid>,
    ApiJson(req): ApiJson<FinishEvalRunRequest>,
) -> Response {
    let errors = validate(&req);
    if !errors.is_empty() {
        return ApiError::invalid(errors).into_response(&id.0);
    }
    let outcome = EvalOutcome {
        succeeded: req.succeeded,
        git_commit: req.git_commit,
        engine_host: req.engine_host,
        timed_out: req.timed_out,
        error: req.error,
        cases: req
            .cases
            .into_iter()
            .map(|c| NewEvalCase {
                case_id: c.case_id,
                capability: c.capability,
                category: c.category,
                grade: c.grade,
                status: c.status.into(),
                elapsed_ms: c.elapsed_ms,
                reason: c.reason,
                preview: c.preview,
                checks: c
                    .checks
                    .into_iter()
                    .map(|k| EvalCheck {
                        name: k.name,
                        passed: k.passed,
                        detail: k.detail,
                    })
                    .collect(),
            })
            .collect(),
    };
    let now = state.clock.now();
    match state.eval.finish_run(run_id, &outcome, now).await {
        Ok(run) => Json(EvalRunDto::from(run)).into_response(),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}
