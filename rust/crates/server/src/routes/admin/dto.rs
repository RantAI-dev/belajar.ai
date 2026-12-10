//! What the admin API puts on the wire. A user in a response carries no password material, and a
//! code appears in exactly one response: the one that created it.

use belajar_ports::admin::{AdminUser, AuditEntry, CodePurpose};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::wire::account::{AccountStatusDto, RoleDto};
use crate::wire::instant;

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdminUserDto {
    pub id: Uuid,
    pub username: String,
    pub nickname: String,
    pub grade: u8,
    pub email: Option<String>,
    pub role: RoleDto,
    pub status: AccountStatusDto,
    #[serde(with = "instant")]
    #[schema(format = DateTime)]
    pub created_at: DateTime<Utc>,
}

impl From<AdminUser> for AdminUserDto {
    fn from(user: AdminUser) -> Self {
        Self {
            id: user.id,
            username: user.username,
            nickname: user.nickname,
            grade: user.grade.get(),
            email: user.email,
            role: user.role.into(),
            status: user.status.into(),
            created_at: user.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AdminUserListDto {
    pub data: Vec<AdminUserDto>,
    pub next_cursor: Option<String>,
}

/// The account an admin just created, plus the one code that lets its owner choose a password.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatedUserDto {
    pub user: AdminUserDto,
    pub code: String,
    #[serde(with = "instant")]
    #[schema(format = DateTime)]
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CodePurposeDto {
    Activate,
    Reset,
}

impl From<CodePurpose> for CodePurposeDto {
    fn from(purpose: CodePurpose) -> Self {
        match purpose {
            CodePurpose::Activate => Self::Activate,
            CodePurpose::Reset => Self::Reset,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct IssuedCodeDto {
    pub code: String,
    pub purpose: CodePurposeDto,
    #[serde(with = "instant")]
    #[schema(format = DateTime)]
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AuditEntryDto {
    pub id: Uuid,
    pub actor_id: Option<Uuid>,
    pub actor_username: Option<String>,
    pub action: String,
    pub target_user_id: Option<Uuid>,
    pub target_username: Option<String>,
    #[schema(value_type = Object)]
    pub detail: serde_json::Value,
    pub request_id: Option<String>,
    #[serde(with = "instant")]
    #[schema(format = DateTime)]
    pub created_at: DateTime<Utc>,
}

impl From<AuditEntry> for AuditEntryDto {
    fn from(entry: AuditEntry) -> Self {
        Self {
            id: entry.id,
            actor_id: entry.actor_id,
            actor_username: entry.actor_username,
            action: entry.action,
            target_user_id: entry.target_user_id,
            target_username: entry.target_username,
            detail: entry.detail,
            request_id: entry.request_id,
            created_at: entry.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AuditListDto {
    pub data: Vec<AuditEntryDto>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateUserRequest {
    /// `student`, `teacher`, `admin` or `superadmin`; only a superadmin may pick the last two.
    pub role: String,
    pub username: String,
    pub nickname: String,
    pub grade: u8,
    pub email: Option<String>,
}

/// A field left out is unchanged. `"email": ""` clears the email; a value replaces it. `role` and
/// `status` follow the role rules, and nobody changes their own.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PatchUserRequest {
    pub nickname: Option<String>,
    pub grade: Option<u8>,
    pub email: Option<String>,
    /// `student`, `teacher`, `admin` or `superadmin`.
    pub role: Option<String>,
    /// `active` or `disabled`; a pending account activates through its code, not here.
    pub status: Option<String>,
}

/// A list of users: `q` matches username, nickname or email; `cursor` is the previous `nextCursor`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListUsersQuery {
    pub q: Option<String>,
    pub role: Option<String>,
    pub status: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<String>,
}

/// One page of the audit trail.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListAuditQuery {
    pub cursor: Option<String>,
    pub limit: Option<String>,
}
