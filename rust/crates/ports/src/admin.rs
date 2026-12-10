//! The admin slice: managing accounts, issuing one-time codes, and reading the audit trail. Every
//! mutating method writes its audit row in the same transaction as the change, so the log can never
//! disagree with the data.

use async_trait::async_trait;
use belajar_core::grade::Grade;
use belajar_core::roles::{AccountStatus, Role};
use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

use crate::conversations::PageCursor;
use crate::store::StoreError;

/// One account as the admin API lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminUser {
    pub id: Uuid,
    pub username: String,
    pub nickname: String,
    pub grade: Grade,
    pub email: Option<String>,
    pub role: Role,
    pub status: AccountStatus,
    pub created_at: DateTime<Utc>,
}

/// The filters of `GET /v1/admin/users`. `query` is plain text: it is matched, not interpreted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserFilter {
    pub query: Option<String>,
    pub role: Option<Role>,
    pub status: Option<AccountStatus>,
}

/// The fields an admin chooses when creating an account. No password: the account starts in
/// `pending_setup` and its owner chooses one with the `activate` code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewUser<'a> {
    pub username: &'a str,
    pub nickname: &'a str,
    pub grade: Grade,
    pub email: Option<&'a str>,
    pub role: Role,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodePurpose {
    Activate,
    Reset,
}

impl CodePurpose {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Activate => "activate",
            Self::Reset => "reset",
        }
    }
}

/// A code to store: the hash of its plaintext, never the plaintext itself.
#[derive(Debug, Clone)]
pub struct NewCode<'a> {
    pub code_hash: &'a [u8],
    pub purpose: CodePurpose,
    pub expires_at: DateTime<Utc>,
    pub created_by: Uuid,
}

/// What `PATCH /v1/admin/users/{id}` may change. `None` leaves the field alone. An email of `""`
/// clears it; any other value replaces it (already lowercased by the caller).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserChanges {
    pub nickname: Option<String>,
    pub grade: Option<Grade>,
    pub email: Option<String>,
    pub role: Option<Role>,
    pub status: Option<AccountStatus>,
}

impl UserChanges {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nickname.is_none()
            && self.grade.is_none()
            && self.email.is_none()
            && self.role.is_none()
            && self.status.is_none()
    }
}

/// One audit row.
#[derive(Debug, Clone, PartialEq)]
pub struct AuditEntry {
    pub id: Uuid,
    pub actor_id: Option<Uuid>,
    /// The actor's username now, so a reader sees a name; `None` when nobody acted.
    pub actor_username: Option<String>,
    pub action: String,
    pub target_user_id: Option<Uuid>,
    pub target_username: Option<String>,
    pub detail: Value,
    pub request_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[async_trait]
pub trait AdminStore: Send + Sync {
    /// Newest first, at most `limit` rows after `after`.
    async fn list_users(
        &self,
        filter: &UserFilter,
        after: Option<PageCursor>,
        limit: u32,
    ) -> Result<Vec<AdminUser>, StoreError>;

    /// One account, or `NotFound`.
    async fn admin_user(&self, id: Uuid) -> Result<AdminUser, StoreError>;

    /// Creates the account, its profile, its `activate` code and the audit row, in one transaction.
    async fn create_user(
        &self,
        new: &NewUser<'_>,
        code: &NewCode<'_>,
        actor: Uuid,
        request_id: &str,
    ) -> Result<AdminUser, StoreError>;

    /// Invalidates every unused code of the account, stores the new one and writes the audit row.
    async fn issue_code(
        &self,
        target: Uuid,
        code: &NewCode<'_>,
        actor: Uuid,
        request_id: &str,
    ) -> Result<(), StoreError>;

    /// Applies the change, ends every session when the account becomes disabled, and writes the
    /// audit row, all in one transaction. The last active superadmin guard answers `Conflict`.
    async fn update_user(
        &self,
        target: Uuid,
        changes: &UserChanges,
        actor: Uuid,
        request_id: &str,
    ) -> Result<AdminUser, StoreError>;

    /// One audit row for an action that changes no account here, such as an engine key issued
    /// through the admin pages. `detail` must hold no secret.
    async fn record_audit(
        &self,
        actor: Uuid,
        action: &str,
        detail: Value,
        request_id: &str,
    ) -> Result<(), StoreError>;

    /// Newest first, at most `limit` rows after `after`.
    async fn list_audit(
        &self,
        after: Option<PageCursor>,
        limit: u32,
    ) -> Result<Vec<AuditEntry>, StoreError>;
}
