//! `GET/POST /v1/admin/users`, `PATCH /v1/admin/users/{id}` and `POST /v1/admin/users/{id}/codes`.
//! The handler validates names and decodes enums; whether the caller may touch the account is one
//! question for `belajar_core::roles`; the store writes the change and its audit row together.

use axum::Extension;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use belajar_core::grade::Grade;
use belajar_core::roles::{
    AccountStatus, Role, may_assign_role, may_change_role, may_change_status, may_manage,
};
use belajar_ports::admin::{CodePurpose, NewCode, NewUser, UserChanges, UserFilter};
use belajar_ports::conversations::PageCursor;
use belajar_ports::store::StoreError;
use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody, FieldError};
use crate::current_user::AdminActor;
use crate::error_codes::ErrorCode;
use crate::routes::admin::dto::{
    AdminUserDto, AdminUserListDto, CodePurposeDto, CreateUserRequest, CreatedUserDto,
    IssuedCodeDto, ListUsersQuery, PatchUserRequest,
};
use crate::routes::auth::{validate_email, validate_grade, validate_nickname, validate_username};
use crate::state::AppState;
use crate::store_errors;
use crate::tokens;
use crate::wire::cursor::{decode, encode, parse_limit};
use crate::wire::extract::{ApiJson, ApiQuery};
use crate::wire::fields;

const DEFAULT_LIMIT: u32 = 50;
const MAX_LIMIT: u32 = 100;
/// An `activate` code waits for its owner to open the app; a `reset` one is used the same minute.
pub(crate) const ACTIVATE_CODE_DAYS: i64 = 7;
pub(crate) const RESET_CODE_HOURS: i64 = 24;

fn permission_denied(id: &RequestId) -> Response {
    ApiError::new(ErrorCode::PermissionDenied).into_response(&id.0)
}

fn parse_role(raw: &str, field: &str) -> Result<Role, FieldError> {
    Role::parse(raw)
        .ok_or_else(|| fields::invalid_format(field, "one of student, teacher, admin, superadmin"))
}

/// The role picker is case-sensitive on purpose: these names are the database's and the API's.
fn parse_status(raw: &str) -> Result<AccountStatus, FieldError> {
    AccountStatus::parse(raw)
        .filter(|status| *status != AccountStatus::PendingSetup)
        .ok_or_else(|| fields::invalid_format("status", "one of active, disabled"))
}

fn parse_cursor(raw: Option<&str>) -> Result<Option<PageCursor>, FieldError> {
    match raw.map(decode) {
        None => Ok(None),
        Some(Some(cursor)) => Ok(Some(cursor)),
        Some(None) => Err(fields::invalid_format(
            "cursor",
            "a cursor this API returned",
        )),
    }
}

/// Accounts, newest first, optionally filtered.
#[utoipa::path(
    get,
    operation_id = "admin_list_users",
    path = "/v1/admin/users",
    params(
        ("q" = Option<String>, Query, description = "Match username, nickname or email"),
        ("role" = Option<String>, Query, description = "student, teacher, admin or superadmin"),
        ("status" = Option<String>, Query, description = "active, pending_setup or disabled"),
        ("cursor" = Option<String>, Query, description = "The nextCursor of the previous page"),
        ("limit" = Option<u32>, Query, description = "Page size; default 50, at most 100"),
    ),
    responses(
        (status = 200, body = AdminUserListDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
    )
)]
pub(crate) async fn list(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    _actor: AdminActor,
    ApiQuery(params): ApiQuery<ListUsersQuery>,
) -> Response {
    let mut errors = Vec::new();
    let role = match params.role.as_deref().map(|raw| parse_role(raw, "role")) {
        Some(Ok(role)) => Some(role),
        Some(Err(error)) => {
            errors.push(error);
            None
        }
        None => None,
    };
    let status = match params.status.as_deref().map(AccountStatus::parse) {
        None => None,
        Some(Some(status)) => Some(status),
        Some(None) => {
            errors.push(fields::invalid_format(
                "status",
                "one of active, pending_setup, disabled",
            ));
            None
        }
    };
    let after = match parse_cursor(params.cursor.as_deref()) {
        Ok(after) => after,
        Err(error) => {
            errors.push(error);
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
    let filter = UserFilter {
        query: params
            .q
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(str::to_owned),
        role,
        status,
    };
    // One extra row tells the client whether another page follows.
    let rows = match state.admin.list_users(&filter, after, limit + 1).await {
        Ok(rows) => rows,
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    let has_more = rows.len() > limit as usize;
    let data: Vec<AdminUserDto> = rows
        .into_iter()
        .take(limit as usize)
        .map(AdminUserDto::from)
        .collect();
    let next_cursor = next_cursor(has_more, data.last().map(|user| (user.created_at, user.id)));
    (StatusCode::OK, Json(AdminUserListDto { data, next_cursor })).into_response()
}

fn next_cursor(has_more: bool, last: Option<(DateTime<Utc>, Uuid)>) -> Option<String> {
    if !has_more {
        return None;
    }
    last.map(|(at, id)| encode(PageCursor { at, id }))
}

/// Creates an account in `pending_setup` with the code that lets its owner choose a password.
#[utoipa::path(
    post,
    operation_id = "admin_create_user",
    path = "/v1/admin/users",
    request_body = CreateUserRequest,
    responses(
        (status = 201, description = "The account and its one-time activate code", body = CreatedUserDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 409, description = "The username or email is taken", body = ErrorBody),
    )
)]
pub(crate) async fn create(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: AdminActor,
    ApiJson(req): ApiJson<CreateUserRequest>,
) -> Response {
    let mut errors = Vec::new();
    let role = match parse_role(&req.role, "/role") {
        Ok(role) => Some(role),
        Err(error) => {
            errors.push(error);
            None
        }
    };
    validate_username(&mut errors, &req.username);
    validate_nickname(&mut errors, &req.nickname);
    validate_grade(&mut errors, req.grade);
    let email = req
        .email
        .as_deref()
        .map(str::trim)
        .filter(|email| !email.is_empty())
        .map(str::to_lowercase);
    if let Some(email) = &email {
        validate_email(&mut errors, email);
    }
    if !errors.is_empty() {
        return ApiError::invalid(errors).into_response(&id.0);
    }
    // Validation already bounded the grade; this arm only keeps the type honest.
    let grade = match Grade::new(req.grade) {
        Ok(grade) => grade,
        Err(_) => {
            return ApiError::invalid(vec![fields::out_of_range("/grade", Grade::MIN, Grade::MAX)])
                .into_response(&id.0);
        }
    };
    let Some(role) = role else {
        return ApiError::invalid(vec![fields::invalid_format(
            "/role",
            "one of student, teacher, admin, superadmin",
        )])
        .into_response(&id.0);
    };
    if !may_assign_role(actor.0.role, role) || !may_manage(actor.0.role, role) {
        return permission_denied(&id);
    }
    let code = tokens::new_code();
    let expires_at = state.clock.now() + Duration::days(ACTIVATE_CODE_DAYS);
    let code_hash = tokens::hash_token(&tokens::normalize_code(&code));
    let username = req.username.to_lowercase();
    let new = NewUser {
        username: &username,
        nickname: req.nickname.trim(),
        grade,
        email: email.as_deref(),
        role,
    };
    let issued = NewCode {
        code_hash: &code_hash,
        purpose: CodePurpose::Activate,
        expires_at,
        created_by: actor.0.user_id,
    };
    match state
        .admin
        .create_user(&new, &issued, actor.0.user_id, &id.0)
        .await
    {
        Ok(user) => (
            StatusCode::CREATED,
            Json(CreatedUserDto {
                user: user.into(),
                code,
                expires_at,
            }),
        )
            .into_response(),
        Err(StoreError::Conflict) => ApiError::new(ErrorCode::Conflict)
            .message("That username or email is already taken.")
            .into_response(&id.0),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

/// Changes what an account shows, its role, or whether it may sign in.
#[utoipa::path(
    patch,
    operation_id = "admin_patch_user",
    path = "/v1/admin/users/{id}",
    params(("id" = Uuid, Path, description = "The account")),
    request_body = PatchUserRequest,
    responses(
        (status = 200, body = AdminUserDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, description = "Only one active superadmin would remain", body = ErrorBody),
    )
)]
pub(crate) async fn patch(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: AdminActor,
    Path(target_id): Path<Uuid>,
    ApiJson(req): ApiJson<PatchUserRequest>,
) -> Response {
    let mut errors = Vec::new();
    let role = match req.role.as_deref().map(|raw| parse_role(raw, "/role")) {
        Some(Ok(role)) => Some(role),
        Some(Err(error)) => {
            errors.push(error);
            None
        }
        None => None,
    };
    let status = match req.status.as_deref().map(parse_status) {
        Some(Ok(status)) => Some(status),
        Some(Err(error)) => {
            errors.push(error);
            None
        }
        None => None,
    };
    if let Some(nickname) = &req.nickname {
        validate_nickname(&mut errors, nickname);
    }
    if let Some(grade) = req.grade {
        validate_grade(&mut errors, grade);
    }
    let email = req.email.as_deref().map(str::trim).map(str::to_lowercase);
    if let Some(email) = email.as_deref().filter(|email| !email.is_empty()) {
        validate_email(&mut errors, email);
    }
    if !errors.is_empty() {
        return ApiError::invalid(errors).into_response(&id.0);
    }
    let is_self = target_id == actor.0.user_id;
    if is_self && (role.is_some() || status.is_some()) {
        return permission_denied(&id);
    }
    let target = match state.admin.admin_user(target_id).await {
        Ok(target) => target,
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    if !may_manage(actor.0.role, target.role) {
        return permission_denied(&id);
    }
    if let Some(new_role) = role
        && !may_change_role(actor.0.role, target.role, new_role, is_self)
    {
        return permission_denied(&id);
    }
    if status.is_some() && !may_change_status(actor.0.role, target.role, is_self) {
        return permission_denied(&id);
    }
    let changes = UserChanges {
        nickname: req.nickname.as_deref().map(str::trim).map(str::to_owned),
        grade: req.grade.and_then(|grade| Grade::new(grade).ok()),
        // An empty email clears it; the store reads the empty string that way.
        email,
        role,
        status,
    };
    if changes.is_empty() {
        return (StatusCode::OK, Json(AdminUserDto::from(target))).into_response();
    }
    match state
        .admin
        .update_user(target_id, &changes, actor.0.user_id, &id.0)
        .await
    {
        Ok(user) => (StatusCode::OK, Json(AdminUserDto::from(user))).into_response(),
        Err(StoreError::Conflict) => ApiError::new(ErrorCode::Conflict)
            .message("The last active superadmin cannot be demoted or disabled.")
            .into_response(&id.0),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

/// Issues a new code: `activate` for an account waiting for setup, `reset` otherwise. The newest
/// code is the only one that works.
#[utoipa::path(
    post,
    operation_id = "admin_issue_code",
    path = "/v1/admin/users/{id}/codes",
    params(("id" = Uuid, Path, description = "The account")),
    responses(
        (status = 201, description = "The plaintext code; it appears in no other response", body = IssuedCodeDto),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub(crate) async fn issue_code(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: AdminActor,
    Path(target_id): Path<Uuid>,
) -> Response {
    let target = match state.admin.admin_user(target_id).await {
        Ok(target) => target,
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    if !may_manage(actor.0.role, target.role) {
        return permission_denied(&id);
    }
    let (purpose, expires_at) = if target.status == AccountStatus::PendingSetup {
        (
            CodePurpose::Activate,
            state.clock.now() + Duration::days(ACTIVATE_CODE_DAYS),
        )
    } else {
        (
            CodePurpose::Reset,
            state.clock.now() + Duration::hours(RESET_CODE_HOURS),
        )
    };
    let code = tokens::new_code();
    let code_hash = tokens::hash_token(&tokens::normalize_code(&code));
    let issued = NewCode {
        code_hash: &code_hash,
        purpose,
        expires_at,
        created_by: actor.0.user_id,
    };
    match state
        .admin
        .issue_code(target_id, &issued, actor.0.user_id, &id.0)
        .await
    {
        Ok(()) => (
            StatusCode::CREATED,
            Json(IssuedCodeDto {
                code,
                purpose: CodePurposeDto::from(purpose),
                expires_at,
            }),
        )
            .into_response(),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::*;

    #[test]
    fn the_role_and_status_filters_accept_only_their_own_words() {
        assert_eq!(parse_role("admin", "role").unwrap(), Role::Admin);
        assert_eq!(
            parse_role("Admin", "role").unwrap_err().field,
            "role",
            "the wire values are lower case"
        );
        assert_eq!(parse_status("active").unwrap(), AccountStatus::Active);
        assert_eq!(parse_status("disabled").unwrap(), AccountStatus::Disabled);
        assert!(
            parse_status("pending_setup").is_err(),
            "activation goes through the code, not the admin form"
        );
    }

    #[test]
    fn a_limit_is_bounded_and_a_bad_cursor_is_a_field_error() {
        assert_eq!(parse_limit(None, 50, 100).unwrap(), 50);
        assert_eq!(parse_limit(Some("7"), 50, 100).unwrap(), 7);
        assert_eq!(parse_limit(Some("500"), 50, 100).unwrap(), 100);
        assert!(parse_limit(Some("0"), 50, 100).is_err());
        assert!(parse_limit(Some("ten"), 50, 100).is_err());
        assert_eq!(parse_cursor(None).unwrap(), None);
        assert!(parse_cursor(Some("not-a-cursor")).is_err());
    }

    #[test]
    fn a_cursor_round_trips_through_the_list_entry() {
        let at = chrono::Utc::now();
        let id = Uuid::now_v7();
        let wire = next_cursor(true, Some((at, id))).unwrap();
        let decoded = decode(&wire).unwrap();
        assert_eq!(decoded.id, id);
        assert_eq!(next_cursor(false, Some((at, id))), None);
    }
}
