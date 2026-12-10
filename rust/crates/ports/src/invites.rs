//! Teacher invitations: an admin makes a one-time code, a teacher redeems it for their own account.
//! Only the code's SHA-256 is stored; the plaintext exists in one response and nowhere else.

use async_trait::async_trait;
use belajar_core::grade::Grade;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::accounts::StudentAccount;
use crate::conversations::PageCursor;
use crate::store::StoreError;

/// One invitation as the admin pages list it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeacherInvite {
    pub id: Uuid,
    pub note: String,
    pub created_by_username: Option<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
    /// The account made with it, by its username now.
    pub used_by_username: Option<String>,
    pub revoked_at: Option<DateTime<Utc>>,
}

/// Where an invitation stands at `now`. Used and revoked are final; expiry is only time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteStatus {
    Pending,
    Used,
    Revoked,
    Expired,
}

impl TeacherInvite {
    #[must_use]
    pub fn status(&self, now: DateTime<Utc>) -> InviteStatus {
        if self.used_at.is_some() {
            InviteStatus::Used
        } else if self.revoked_at.is_some() {
            InviteStatus::Revoked
        } else if self.expires_at <= now {
            InviteStatus::Expired
        } else {
            InviteStatus::Pending
        }
    }
}

/// The account a teacher makes with an invitation: they choose every field, password included.
#[derive(Debug, Clone)]
pub struct NewTeacher<'a> {
    pub username: &'a str,
    pub nickname: &'a str,
    pub email: Option<&'a str>,
    pub grade: Grade,
    pub password_hash: &'a str,
}

#[async_trait]
pub trait InviteStore: Send + Sync {
    /// Stores a new invitation and its `invite.created` audit row.
    async fn create_invite(
        &self,
        actor: Uuid,
        note: &str,
        code_hash: &[u8],
        expires_at: DateTime<Utc>,
        request_id: &str,
    ) -> Result<TeacherInvite, StoreError>;

    /// Newest first, at most `limit` rows after `after`.
    async fn list_invites(
        &self,
        after: Option<PageCursor>,
        limit: u32,
    ) -> Result<Vec<TeacherInvite>, StoreError>;

    /// Revokes an unused invitation and writes `invite.revoked`. Revoking a revoked one changes
    /// nothing. `NotFound` for no such invitation, `Conflict` for one already used.
    async fn revoke_invite(
        &self,
        actor: Uuid,
        invite: Uuid,
        request_id: &str,
    ) -> Result<TeacherInvite, StoreError>;

    /// Consumes a pending invitation and makes an active teacher account with it, with its
    /// `invite.used` audit row. `NotFound` for a code that is unknown, used, revoked or expired;
    /// `Conflict` when the username or email is taken, and then the code stays unused.
    async fn redeem_invite(
        &self,
        code_hash: &[u8],
        new: &NewTeacher<'_>,
        now: DateTime<Utc>,
        request_id: &str,
    ) -> Result<StudentAccount, StoreError>;
}
