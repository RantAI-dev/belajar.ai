//! The authenticated caller: a session cookie that still points at a live session of an active
//! account. This is also where `must_change_password` is enforced: every `/v1` route except the
//! three that let the account see itself, change its password and sign out answers 403
//! `password_change_required` until the flag clears.
//!
//! `AdminActor` and `SuperadminActor` wrap this extractor so an admin route never re-implements the
//! role check. A rejection is the standard 401/403 body, with `WWW-Authenticate` on 401.

use axum::extract::{FromRequestParts, OriginalUri};
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use belajar_core::roles::{AccountStatus, Role};
use uuid::Uuid;

use crate::RequestId;
use crate::api_error::ApiError;
use crate::cookies;
use crate::error_codes::ErrorCode;
use crate::state::AppState;
use crate::store_errors;
use crate::tokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrentUser {
    pub user_id: Uuid,
    pub session_id: Uuid,
    pub role: Role,
    pub status: AccountStatus,
    pub must_change_password: bool,
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let id = request_id(parts);
        let unauthorized = || ApiError::new(ErrorCode::Unauthenticated).into_response(&id.0);
        let Some(token) = cookies::token_from_headers(&parts.headers) else {
            return Err(unauthorized());
        };
        let now = state.clock.now();
        let record = match state
            .accounts
            .find_session(&tokens::hash_token(&token), now)
            .await
        {
            Ok(Some(record)) => record,
            Ok(None) => return Err(unauthorized()),
            Err(err) => return Err(store_errors::into_response(err, &id.0)),
        };
        let user = Self {
            user_id: record.student_id,
            session_id: record.session_id,
            role: record.role,
            status: record.status,
            must_change_password: record.must_change_password,
        };
        if user.must_change_password && !exempt(parts) {
            return Err(ApiError::new(ErrorCode::PasswordChangeRequired).into_response(&id.0));
        }
        Ok(user)
    }
}

/// An admin route's caller: an authenticated admin or superadmin. A student or teacher gets the
/// standard 403 `permission_denied`.
pub struct AdminActor(pub CurrentUser);

impl FromRequestParts<AppState> for AdminActor {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let id = request_id(parts);
        let user = CurrentUser::from_request_parts(parts, state).await?;
        if !user.role.at_least(Role::Admin) {
            return Err(ApiError::new(ErrorCode::PermissionDenied).into_response(&id.0));
        }
        Ok(Self(user))
    }
}

/// A teacher-area caller: a teacher, or an admin or superadmin who teaches too. A student gets the
/// standard 403 `permission_denied`.
pub struct TeacherActor(pub CurrentUser);

impl FromRequestParts<AppState> for TeacherActor {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let id = request_id(parts);
        let user = CurrentUser::from_request_parts(parts, state).await?;
        if !user.role.at_least(Role::Teacher) {
            return Err(ApiError::new(ErrorCode::PermissionDenied).into_response(&id.0));
        }
        Ok(Self(user))
    }
}

/// A superadmin-only route's caller (`GET /v1/admin/audit`).
pub struct SuperadminActor(pub CurrentUser);

impl FromRequestParts<AppState> for SuperadminActor {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let id = request_id(parts);
        let user = CurrentUser::from_request_parts(parts, state).await?;
        if user.role != Role::Superadmin {
            return Err(ApiError::new(ErrorCode::PermissionDenied).into_response(&id.0));
        }
        Ok(Self(user))
    }
}

fn request_id(parts: &Parts) -> RequestId {
    parts
        .extensions
        .get::<RequestId>()
        .map_or_else(|| RequestId(Uuid::now_v7().to_string()), Clone::clone)
}

/// The three routes a `must_change_password` account may still call.
fn exempt(parts: &Parts) -> bool {
    let path = parts
        .extensions
        .get::<OriginalUri>()
        .map_or_else(|| parts.uri.path(), |original| original.0.path());
    match parts.method {
        Method::GET => path == "/v1/me",
        Method::POST => path == "/v1/auth/password" || path == "/v1/auth/logout",
        _ => false,
    }
}
