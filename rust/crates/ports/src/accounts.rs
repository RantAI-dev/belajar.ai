//! The student's account and session data, as the server sees it. No HTTP, no SQL: those live in
//! `belajar-server` and `belajar-store-pg`.

use async_trait::async_trait;
use belajar_core::grade::Grade;
use belajar_core::roles::{AccountStatus, Role};
use belajar_core::theme::ThemePreference;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::store::StoreError;

/// One account, as a response shows them. `username` is stored and served lowercased.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudentAccount {
    pub id: Uuid,
    pub username: String,
    pub nickname: String,
    pub grade: Grade,
    pub theme: ThemePreference,
    pub email: Option<String>,
    pub role: Role,
    pub status: AccountStatus,
    pub must_change_password: bool,
    pub created_at: DateTime<Utc>,
}

/// What a login attempt needs from the account row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginRecord {
    pub user_id: Uuid,
    pub password_hash: String,
}

/// What a session cookie proves. `session_id` lets the caller end this one session in particular;
/// the role and flag let a route decide without a second query. A disabled or pending account
/// never reaches here: its sessions do not count as live.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionRecord {
    pub session_id: Uuid,
    pub student_id: Uuid,
    pub role: Role,
    pub status: AccountStatus,
    pub must_change_password: bool,
}

#[async_trait]
pub trait AccountStore: Send + Sync {
    /// Creates the user (role student, status active) and their profile. A taken username, in any
    /// case, is `StoreError::Conflict`. `username` arrives already lowercased.
    async fn create_student(
        &self,
        username: &str,
        password_hash: &str,
        nickname: &str,
        grade: Grade,
    ) -> Result<StudentAccount, StoreError>;

    /// The account row for a login attempt. `identifier` arrives already lowercased and matches the
    /// username or the email, in any case. `None` when no such account exists, when it has no
    /// password (Google-only, or not activated yet), or when it is not `active`: the caller answers
    /// exactly like a wrong password in every one of those cases.
    async fn find_login_by_identifier(
        &self,
        identifier: &str,
    ) -> Result<Option<LoginRecord>, StoreError>;

    /// The account's current password hash (checked before a change). `NotFound` when it has no
    /// password (signed up with Google).
    async fn password_hash(&self, student_id: Uuid) -> Result<String, StoreError>;

    /// Replaces the password hash and clears `must_change_password`: choosing a new password is
    /// exactly the change that flag was waiting for.
    async fn set_password_hash(
        &self,
        student_id: Uuid,
        password_hash: &str,
    ) -> Result<(), StoreError>;

    /// Stores a new session. `token_hash` is the SHA-256 of the cookie's token; the token itself
    /// is never stored. `expires_at` comes from the caller's clock.
    async fn create_session(
        &self,
        student_id: Uuid,
        token_hash: &[u8],
        expires_at: DateTime<Utc>,
    ) -> Result<Uuid, StoreError>;

    /// The live session a cookie points at. `None` when the hash is unknown, the session has
    /// expired (expired before `now`), or the account behind it is disabled or pending setup.
    async fn find_session(
        &self,
        token_hash: &[u8],
        now: DateTime<Utc>,
    ) -> Result<Option<SessionRecord>, StoreError>;

    /// Ends one session of this student (logout).
    async fn delete_session(&self, student_id: Uuid, session_id: Uuid) -> Result<(), StoreError>;

    /// Ends every session of this student except `keep` (a password change keeps the current one).
    async fn delete_other_sessions(&self, student_id: Uuid, keep: Uuid) -> Result<(), StoreError>;

    /// The account and profile for `GET /v1/me`.
    async fn get_student(&self, student_id: Uuid) -> Result<StudentAccount, StoreError>;

    /// Updates this student's own profile, in one statement. `None` leaves that column alone.
    async fn update_profile(
        &self,
        student_id: Uuid,
        nickname: Option<&str>,
        grade: Option<Grade>,
        theme: Option<ThemePreference>,
    ) -> Result<StudentAccount, StoreError>;
}
