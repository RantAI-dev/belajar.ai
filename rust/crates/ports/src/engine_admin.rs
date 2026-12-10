//! The engine's admin API (`/admin/v1` on belajar-engine): the tenants that call the engine and
//! the API keys they call it with. The server proxies it for superadmins; it never stores a key.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::upstream::Assistant;

/// A school or partner that calls the engine with its own keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tenant {
    pub id: Uuid,
    /// Lowercase letters, digits and hyphens; how keys name their tenant.
    pub slug: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
}

/// A key as the engine lists it: its first characters, never the secret or its hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineKey {
    pub id: Uuid,
    pub tenant_slug: String,
    pub label: String,
    pub key_prefix: String,
    pub grade: u8,
    /// The one assistant the key may call.
    pub capability: Assistant,
    pub created_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub last_used_at: Option<DateTime<Utc>>,
}

/// A key just created: the record, and the plaintext the engine shows exactly once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssuedEngineKey {
    pub key: EngineKey,
    pub plaintext: String,
}

pub struct NewEngineKey<'a> {
    pub tenant_slug: &'a str,
    pub label: &'a str,
    pub grade: u8,
    pub capability: Assistant,
}

/// One page of keys and the engine's cursor for the next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPage {
    pub keys: Vec<EngineKey>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum EngineAdminError {
    /// The engine has no key database, or could not be reached. Maps to 503 `unavailable`.
    #[error("engine admin unavailable: {0}")]
    Unavailable(String),
    /// The tenant or key does not exist. Maps to 404 `not_found`.
    #[error("not found")]
    NotFound,
    /// The tenant slug is taken. Maps to 409 `conflict`.
    #[error("conflict")]
    Conflict,
    /// The engine refused the input. Maps to 400 `invalid_request`; the detail is for the log.
    #[error("engine refused the request: {0}")]
    Invalid(String),
    /// Anything else the engine answered, or a body we could not read. Maps to 502.
    #[error("engine admin failed: {0}")]
    Failed(String),
}

#[async_trait]
pub trait EngineAdmin: Send + Sync {
    async fn list_tenants(&self) -> Result<Vec<Tenant>, EngineAdminError>;

    async fn create_tenant(&self, slug: &str, name: &str) -> Result<Tenant, EngineAdminError>;

    /// Newest first; `tenant` narrows to one tenant's keys.
    async fn list_keys(
        &self,
        tenant: Option<&str>,
        cursor: Option<&str>,
        limit: u32,
    ) -> Result<KeyPage, EngineAdminError>;

    async fn create_key(&self, new: &NewEngineKey<'_>)
    -> Result<IssuedEngineKey, EngineAdminError>;

    /// Revoking a revoked key is not an error: the key is returned as it is.
    async fn revoke_key(&self, id: Uuid) -> Result<EngineKey, EngineAdminError>;
}
