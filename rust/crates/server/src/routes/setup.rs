//! First-run setup: the operator takes the one-time token from the log and creates the first
//! superadmin. Both endpoints answer 404 forever once any superadmin exists, so the route cannot
//! be used to add a second one without signing in.

use axum::Extension;
use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use belajar_core::grade::Grade;
use belajar_ports::setup::NewSuperadmin;
use belajar_ports::store::StoreError;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody, FieldError};
use crate::error_codes::ErrorCode;
use crate::passwords;
use crate::routes::auth::{
    required, start_session, validate_email, validate_nickname, validate_password,
    validate_username,
};
use crate::state::AppState;
use crate::store_errors;
use crate::tokens;
use crate::wire::extract::ApiJson;

/// The first superadmin's grade until the account changes it: the app is for SMP students, and the
/// operator is an adult using the same profile screen.
const SETUP_GRADE: u8 = 7;

/// The limiter key for the one unauthenticated secret-typing screen besides login.
const LIMITER_KEY: &str = "setup";

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SetupStatusDto {
    /// Always true on 200: once a superadmin exists the endpoint answers 404 instead.
    pub needed: bool,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetupRequest {
    pub setup_token: String,
    pub username: String,
    pub email: String,
    pub nickname: String,
    pub password: String,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/setup", get(get_status).post(complete))
}

fn not_found(id: &RequestId) -> Response {
    ApiError::new(ErrorCode::NotFound).into_response(&id.0)
}

fn internal(id: &RequestId, cause: &str) -> Response {
    tracing::error!(request_id = %id.0, code = "internal", error = %cause, "setup failed");
    ApiError::new(ErrorCode::Internal).into_response(&id.0)
}

/// Whether the very first superadmin still has to be created.
#[utoipa::path(
    get,
    operation_id = "setup_status",
    path = "/v1/setup",
    responses(
        (status = 200, body = SetupStatusDto),
        (status = 404, description = "Setup is finished: a superadmin exists", body = ErrorBody),
    )
)]
pub(crate) async fn get_status(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
) -> Response {
    match state.setup.has_superadmin().await {
        Ok(true) => not_found(&id),
        Ok(false) => Json(SetupStatusDto { needed: true }).into_response(),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

/// Consumes the setup token and creates the first superadmin, signed in like a login.
#[utoipa::path(
    post,
    operation_id = "complete_setup",
    path = "/v1/setup",
    request_body = SetupRequest,
    responses(
        (status = 201, description = "The first superadmin, signed in with a session cookie", body = crate::routes::auth::StudentDto),
        (status = 400, body = ErrorBody),
        (status = 401, description = "Wrong or already used setup token", body = ErrorBody),
        (status = 404, description = "Setup is finished: a superadmin exists", body = ErrorBody),
        (status = 429, description = "Too many failed setup attempts; see Retry-After", body = ErrorBody),
    )
)]
pub(crate) async fn complete(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    ApiJson(req): ApiJson<SetupRequest>,
) -> Response {
    match state.setup.has_superadmin().await {
        Ok(true) => return not_found(&id),
        Ok(false) => {}
        Err(err) => return store_errors::into_response(err, &id.0),
    }
    let errors = validate_setup(&req);
    if !errors.is_empty() {
        return ApiError::invalid(errors).into_response(&id.0);
    }
    if let Some(seconds) = state.limiter.locked_remaining(LIMITER_KEY) {
        return ApiError::new(ErrorCode::RateLimited)
            .retry_after(seconds)
            .into_response(&id.0);
    }
    // The type is bounded by `validate_setup`; this arm only keeps the type honest.
    let Ok(grade) = Grade::new(SETUP_GRADE) else {
        return internal(&id, "the setup grade is out of range");
    };
    let password_hash = match passwords::hash(req.password.clone()).await {
        Ok(hash) => hash,
        Err(err) => return internal(&id, &format!("{err:?}")),
    };
    let email = req.email.trim().to_lowercase();
    let new = NewSuperadmin {
        username: &req.username.to_lowercase(),
        nickname: req.nickname.trim(),
        email: &email,
        grade,
        password_hash: &password_hash,
    };
    let token = tokens::normalize_code(&req.setup_token);
    let account = match state
        .setup
        .complete_bootstrap(&tokens::hash_token(&token), &new, &id.0)
        .await
    {
        Ok(account) => account,
        Err(StoreError::NotFound) => {
            // A wrong or already consumed token, and a finished setup the check above raced with,
            // all answer here; the caller learns nothing about which one it was.
            state.limiter.record_failure(LIMITER_KEY);
            return ApiError::new(ErrorCode::Unauthenticated).into_response(&id.0);
        }
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    state.limiter.clear(LIMITER_KEY);
    let cookie = match start_session(&state, account.id).await {
        Ok(cookie) => cookie,
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    (
        StatusCode::CREATED,
        [(header::SET_COOKIE, cookie)],
        Json(crate::routes::auth::StudentDto::from(account)),
    )
        .into_response()
}

fn validate_setup(req: &SetupRequest) -> Vec<FieldError> {
    let mut errors = Vec::new();
    if req.setup_token.trim().is_empty() {
        errors.push(required("/setupToken"));
    }
    validate_username(&mut errors, &req.username);
    validate_email(&mut errors, &req.email);
    validate_nickname(&mut errors, &req.nickname);
    validate_password(&mut errors, &req.password);
    errors
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::*;

    fn request() -> SetupRequest {
        SetupRequest {
            setup_token: "ABCD-EFGH-JKMN-PQRS-TUVW-XYZ2-34".into(),
            username: "owner".into(),
            email: "Owner@Example.com".into(),
            nickname: "Pemilik".into(),
            password: "rahasia-123".into(),
        }
    }

    #[test]
    fn a_complete_request_has_no_field_errors() {
        assert!(validate_setup(&request()).is_empty());
    }

    #[test]
    fn every_missing_or_malformed_field_is_reported() {
        let req = SetupRequest {
            setup_token: "  ".into(),
            username: "a".into(),
            email: "not-an-address".into(),
            nickname: "".into(),
            password: "short".into(),
        };
        let errors = validate_setup(&req);
        let mut fields: Vec<&str> = errors.iter().map(|e| e.field.as_str()).collect();
        fields.sort_unstable();
        assert_eq!(
            fields,
            vec![
                "/email",
                "/nickname",
                "/password",
                "/setupToken",
                "/username"
            ]
        );
    }

    #[test]
    fn an_email_needs_an_at_sign_and_a_dotted_domain() {
        let mut errors = Vec::new();
        validate_email(&mut errors, "owner@example.com");
        assert!(errors.is_empty());
        for bad in [
            "owner",
            "@example.com",
            "owner@",
            "owner@com",
            "o w@example.com",
        ] {
            let mut errors = Vec::new();
            validate_email(&mut errors, bad);
            assert!(!errors.is_empty(), "{bad} was accepted");
        }
    }
}
