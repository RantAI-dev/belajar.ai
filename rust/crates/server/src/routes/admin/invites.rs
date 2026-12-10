//! `/v1/admin/invites*`: teacher invitations. An admin makes one (the code appears in that one
//! response), lists them, and revokes one that is no longer wanted. Every change is audited.

use axum::Extension;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use belajar_ports::conversations::PageCursor;
use belajar_ports::invites::{InviteStatus, TeacherInvite};
use belajar_ports::store::StoreError;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody};
use crate::current_user::AdminActor;
use crate::error_codes::ErrorCode;
use crate::routes::admin::users::ACTIVATE_CODE_DAYS;
use crate::state::AppState;
use crate::store_errors;
use crate::tokens;
use crate::wire::cursor::{decode, encode, parse_limit};
use crate::wire::extract::{ApiJson, ApiQuery};
use crate::wire::fields;
use crate::wire::instant;

const DEFAULT_LIMIT: u32 = 50;
const MAX_LIMIT: u32 = 100;
const NOTE_MAX: usize = 120;

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum InviteStatusDto {
    Pending,
    Used,
    Revoked,
    Expired,
}

impl From<InviteStatus> for InviteStatusDto {
    fn from(status: InviteStatus) -> Self {
        match status {
            InviteStatus::Pending => Self::Pending,
            InviteStatus::Used => Self::Used,
            InviteStatus::Revoked => Self::Revoked,
            InviteStatus::Expired => Self::Expired,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeacherInviteDto {
    pub id: Uuid,
    pub note: String,
    pub status: InviteStatusDto,
    pub created_by: Option<String>,
    #[serde(with = "instant")]
    #[schema(format = DateTime)]
    pub created_at: DateTime<Utc>,
    #[serde(with = "instant")]
    #[schema(format = DateTime)]
    pub expires_at: DateTime<Utc>,
    #[serde(with = "instant::option")]
    #[schema(format = DateTime)]
    pub used_at: Option<DateTime<Utc>>,
    /// The username of the account made with it.
    pub used_by: Option<String>,
}

impl TeacherInviteDto {
    fn of(invite: TeacherInvite, now: DateTime<Utc>) -> Self {
        Self {
            status: invite.status(now).into(),
            id: invite.id,
            note: invite.note,
            created_by: invite.created_by_username,
            created_at: invite.created_at,
            expires_at: invite.expires_at,
            used_at: invite.used_at,
            used_by: invite.used_by_username,
        }
    }
}

/// The only response that carries an invitation's code.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct IssuedInviteDto {
    pub invite: TeacherInviteDto,
    /// `XXXX-XXXX`: shown once, stored only as a hash.
    pub code: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeacherInviteListDto {
    pub data: Vec<TeacherInviteDto>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateInviteRequest {
    /// Who it is for, for the admin's own list ("Bu Ani, SMPN 3"). May be empty.
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Deserialize)]
pub struct ListInvitesQuery {
    pub cursor: Option<String>,
    pub limit: Option<String>,
}

#[utoipa::path(
    post,
    operation_id = "admin_create_invite",
    path = "/v1/admin/invites",
    request_body = CreateInviteRequest,
    responses(
        (status = 201, description = "The invitation and its code, shown this once", body = IssuedInviteDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
    )
)]
pub(crate) async fn create(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: AdminActor,
    ApiJson(req): ApiJson<CreateInviteRequest>,
) -> Response {
    let note = req.note.trim();
    let mut errors = Vec::new();
    fields::check_length(&mut errors, "/note", note.chars().count(), 0, NOTE_MAX);
    if !errors.is_empty() {
        return ApiError::invalid(errors).into_response(&id.0);
    }
    let code = tokens::new_code();
    let code_hash = tokens::hash_token(&tokens::normalize_code(&code));
    let now = state.clock.now();
    let expires_at = now + Duration::days(ACTIVATE_CODE_DAYS);
    match state
        .invites
        .create_invite(actor.0.user_id, note, &code_hash, expires_at, &id.0)
        .await
    {
        Ok(invite) => (
            StatusCode::CREATED,
            Json(IssuedInviteDto {
                invite: TeacherInviteDto::of(invite, now),
                code,
            }),
        )
            .into_response(),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

#[utoipa::path(
    get,
    operation_id = "admin_list_invites",
    path = "/v1/admin/invites",
    params(
        ("cursor" = Option<String>, Query, description = "The nextCursor of the previous page"),
        ("limit" = Option<u32>, Query, description = "Page size; default 50, at most 100"),
    ),
    responses(
        (status = 200, description = "Invitations, newest first", body = TeacherInviteListDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
    )
)]
pub(crate) async fn list(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    _actor: AdminActor,
    ApiQuery(params): ApiQuery<ListInvitesQuery>,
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
    let rows = match state.invites.list_invites(after, limit + 1).await {
        Ok(rows) => rows,
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    let has_more = rows.len() > limit as usize;
    let page: Vec<TeacherInvite> = rows.into_iter().take(limit as usize).collect();
    let next_cursor = if has_more {
        page.last().map(|invite| {
            encode(PageCursor {
                at: invite.created_at,
                id: invite.id,
            })
        })
    } else {
        None
    };
    let now = state.clock.now();
    Json(TeacherInviteListDto {
        data: page
            .into_iter()
            .map(|invite| TeacherInviteDto::of(invite, now))
            .collect(),
        next_cursor,
    })
    .into_response()
}

#[utoipa::path(
    post,
    operation_id = "admin_revoke_invite",
    path = "/v1/admin/invites/{id}/revoke",
    params(("id" = Uuid, Path, description = "The invitation")),
    responses(
        (status = 200, description = "The invitation, revoked; revoking twice changes nothing", body = TeacherInviteDto),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, description = "Already used: the account it made stays", body = ErrorBody),
    )
)]
pub(crate) async fn revoke(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: AdminActor,
    Path(invite_id): Path<Uuid>,
) -> Response {
    match state
        .invites
        .revoke_invite(actor.0.user_id, invite_id, &id.0)
        .await
    {
        Ok(invite) => Json(TeacherInviteDto::of(invite, state.clock.now())).into_response(),
        Err(StoreError::Conflict) => ApiError::new(ErrorCode::Conflict)
            .message("This invitation was already used.")
            .into_response(&id.0),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}
