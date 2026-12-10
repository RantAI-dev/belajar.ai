//! `POST /v1/auth/activate`: the account chooses its password with the one-time code an admin gave
//! it. A wrong, used or expired code, an unknown username and a code that belongs to someone else
//! all answer exactly like a wrong password, so the endpoint enumerates nothing.

use axum::Extension;
use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use belajar_ports::store::StoreError;
use serde::Deserialize;
use utoipa::ToSchema;

use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody};
use crate::error_codes::ErrorCode;
use crate::passwords;
use crate::routes::auth::{StudentDto, required, start_session};
use crate::state::AppState;
use crate::store_errors;
use crate::tokens;
use crate::wire::extract::ApiJson;
use crate::wire::fields::check_length;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ActivateRequest {
    pub username: String,
    /// `XXXX-XXXX`, in either case and with or without the dash.
    pub code: String,
    pub new_password: String,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/auth/activate", post(activate))
}

fn internal(id: &RequestId, cause: &str) -> Response {
    tracing::error!(request_id = %id.0, code = "internal", error = %cause, "activation failed");
    ApiError::new(ErrorCode::Internal).into_response(&id.0)
}

/// Sets the password with an admin-issued code, then signs the account in.
#[utoipa::path(
    post,
    operation_id = "activate_account",
    path = "/v1/auth/activate",
    request_body = ActivateRequest,
    responses(
        (status = 200, description = "The account, signed in with a session cookie", body = StudentDto),
        (status = 400, body = ErrorBody),
        (status = 401, description = "Unknown username, or a code that is wrong, used or expired", body = ErrorBody),
        (status = 429, description = "Too many failed attempts; see Retry-After", body = ErrorBody),
    )
)]
pub(crate) async fn activate(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    ApiJson(req): ApiJson<ActivateRequest>,
) -> Response {
    let mut errors = Vec::new();
    if req.username.is_empty() {
        errors.push(required("/username"));
    }
    if req.code.trim().is_empty() {
        errors.push(required("/code"));
    }
    check_length(
        &mut errors,
        "/newPassword",
        req.new_password.chars().count(),
        8,
        128,
    );
    if !errors.is_empty() {
        return ApiError::invalid(errors).into_response(&id.0);
    }
    let username = req.username.to_lowercase();
    // Its own namespace: failed activations must not lock the same account out of signing in.
    let limiter_key = format!("activate:{username}");
    if let Some(seconds) = state.limiter.locked_remaining(&limiter_key) {
        return ApiError::new(ErrorCode::RateLimited)
            .retry_after(seconds)
            .into_response(&id.0);
    }
    // Hashing happens before the lookup, so an unknown username costs the same argon2 work.
    let password_hash = match passwords::hash(req.new_password.clone()).await {
        Ok(hash) => hash,
        Err(err) => return internal(&id, &format!("{err:?}")),
    };
    let code = tokens::normalize_code(&req.code);
    let account = match state
        .setup
        .activate(
            &username,
            &tokens::hash_token(&code),
            &password_hash,
            state.clock.now(),
        )
        .await
    {
        Ok(account) => account,
        Err(StoreError::NotFound) => {
            state.limiter.record_failure(&limiter_key);
            return ApiError::new(ErrorCode::Unauthenticated).into_response(&id.0);
        }
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    state.limiter.clear(&limiter_key);
    let cookie = match start_session(&state, account.id).await {
        Ok(cookie) => cookie,
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    (
        StatusCode::OK,
        [(header::SET_COOKIE, cookie)],
        Json(StudentDto::from(account)),
    )
        .into_response()
}
