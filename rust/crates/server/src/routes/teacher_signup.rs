//! `POST /v1/auth/teacher-signup`: a teacher makes their own account with an admin's invitation
//! code, then is signed in. A wrong, used, revoked or expired code all answer the same 401.

use axum::Extension;
use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use belajar_core::grade::Grade;
use belajar_ports::invites::NewTeacher;
use belajar_ports::store::StoreError;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody};
use crate::error_codes::ErrorCode;
use crate::passwords;
use crate::routes::auth::{
    StudentDto, required, start_session, validate_email, validate_grade, validate_nickname,
    validate_password, validate_username,
};
use crate::state::AppState;
use crate::store_errors;
use crate::tokens;
use crate::wire::extract::ApiJson;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TeacherSignupRequest {
    /// The invitation code, `XXXX-XXXX`, in either case and with or without the dash.
    pub code: String,
    pub username: String,
    pub nickname: String,
    /// Optional; when given it is a second way to sign in.
    pub email: Option<String>,
    /// The grade the teacher mostly teaches: the first choice when they make a class.
    pub grade: u8,
    pub password: String,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/auth/teacher-signup", post(signup))
}

#[utoipa::path(
    post,
    operation_id = "teacher_signup",
    path = "/v1/auth/teacher-signup",
    request_body = TeacherSignupRequest,
    responses(
        (status = 201, description = "The teacher, signed in with a session cookie", body = StudentDto),
        (status = 400, body = ErrorBody),
        (status = 401, description = "The code is unknown, used, revoked or expired", body = ErrorBody),
        (status = 409, description = "The username or email is taken; the code stays unused", body = ErrorBody),
        (status = 429, description = "Too many wrong codes for this username; see Retry-After", body = ErrorBody),
    )
)]
pub(crate) async fn signup(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    ApiJson(req): ApiJson<TeacherSignupRequest>,
) -> Response {
    let email = req
        .email
        .as_deref()
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .map(str::to_lowercase);
    let mut errors = Vec::new();
    if req.code.trim().is_empty() {
        errors.push(required("/code"));
    }
    validate_username(&mut errors, &req.username);
    validate_nickname(&mut errors, &req.nickname);
    validate_grade(&mut errors, req.grade);
    validate_password(&mut errors, &req.password);
    if let Some(email) = email.as_deref() {
        validate_email(&mut errors, email);
    }
    if !errors.is_empty() {
        return ApiError::invalid(errors).into_response(&id.0);
    }
    let Ok(grade) = Grade::new(req.grade) else {
        return internal(&id, "grade out of range after validation");
    };
    let username = req.username.to_lowercase();
    // Per username, like activation: a code is 40 random bits and each try costs an argon2 hash,
    // so the lock is a brake on one person's typos, not the only thing between a guesser and it.
    let limiter_key = format!("teacher-signup:{username}");
    if let Some(seconds) = state.limiter.locked_remaining(&limiter_key) {
        return ApiError::new(ErrorCode::RateLimited)
            .retry_after(seconds)
            .into_response(&id.0);
    }
    let password_hash = match passwords::hash(req.password.clone()).await {
        Ok(hash) => hash,
        Err(err) => return internal(&id, &format!("{err:?}")),
    };
    let new = NewTeacher {
        username: &username,
        nickname: req.nickname.trim(),
        email: email.as_deref(),
        grade,
        password_hash: &password_hash,
    };
    let code_hash = tokens::hash_token(&tokens::normalize_code(&req.code));
    let account = match state
        .invites
        .redeem_invite(&code_hash, &new, state.clock.now(), &id.0)
        .await
    {
        Ok(account) => account,
        Err(StoreError::NotFound) => {
            state.limiter.record_failure(&limiter_key);
            return ApiError::new(ErrorCode::Unauthenticated).into_response(&id.0);
        }
        Err(StoreError::Conflict) => {
            return ApiError::new(ErrorCode::Conflict)
                .message("That username or email is already taken.")
                .into_response(&id.0);
        }
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    state.limiter.clear(&limiter_key);
    let cookie = match start_session(&state, account.id).await {
        Ok(cookie) => cookie,
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    (
        StatusCode::CREATED,
        [(header::SET_COOKIE, cookie)],
        Json(StudentDto::from(account)),
    )
        .into_response()
}

fn internal(id: &RequestId, cause: &str) -> Response {
    tracing::error!(request_id = %id.0, code = "internal", error = %cause, "teacher signup failed");
    ApiError::new(ErrorCode::Internal).into_response(&id.0)
}
