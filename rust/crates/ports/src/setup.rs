//! First-run setup and one-time codes. The token and code tables only ever hold a SHA-256; the
//! plaintext exists in one response or one log line and nowhere else.

use async_trait::async_trait;
use belajar_core::grade::Grade;
use chrono::{DateTime, Utc};

use crate::accounts::StudentAccount;
use crate::store::StoreError;

/// The first superadmin's own fields. `email` is required here: the operator has one, and it lets
/// them sign in with it afterwards.
#[derive(Debug, Clone)]
pub struct NewSuperadmin<'a> {
    pub username: &'a str,
    pub nickname: &'a str,
    pub email: &'a str,
    pub grade: Grade,
    pub password_hash: &'a str,
}

#[async_trait]
pub trait SetupStore: Send + Sync {
    /// Whether any superadmin exists. From then on both setup endpoints answer 404 forever.
    async fn has_superadmin(&self) -> Result<bool, StoreError>;

    /// Replaces the single bootstrap token row, unless a superadmin exists. `false` when nothing
    /// was written, so startup logs no token that could never be used.
    async fn prepare_bootstrap_token(&self, token_hash: &[u8]) -> Result<bool, StoreError>;

    /// Consumes the bootstrap token, creates the first superadmin and its audit row, and returns
    /// the account. `NotFound` when there is no token, it does not match, or a superadmin already
    /// exists. Only one concurrent call can consume the row.
    async fn complete_bootstrap(
        &self,
        presented_hash: &[u8],
        new: &NewSuperadmin<'_>,
        request_id: &str,
    ) -> Result<StudentAccount, StoreError>;

    /// Consumes the account's unused, unexpired code (`activate` or `reset`), sets the password,
    /// makes the account active, ends every session and returns the account. `NotFound` when the
    /// username or code does not match, or the code is used or expired.
    async fn activate(
        &self,
        username: &str,
        code_hash: &[u8],
        password_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<StudentAccount, StoreError>;
}
