//! [`HttpEngineAdmin`]: belajar-engine's `/admin/v1` over HTTP, with the server-to-server admin
//! key. The wire shapes are private to this module; callers see `belajar_ports::engine_admin`.

use std::time::Duration;

use async_trait::async_trait;
use belajar_ports::engine_admin::{
    EngineAdmin, EngineAdminError, EngineKey, IssuedEngineKey, KeyPage, NewEngineKey, Tenant,
};
use belajar_ports::upstream::Assistant;
use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The admin key is a secret: Debug never prints it.
pub struct HttpEngineAdmin {
    client: reqwest::Client,
    base_url: String,
    admin_key: String,
    timeout: Duration,
}

impl std::fmt::Debug for HttpEngineAdmin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HttpEngineAdmin")
            .field("base_url", &self.base_url)
            .field("admin_key", &"[redacted]")
            .finish()
    }
}

impl HttpEngineAdmin {
    /// `base_url` is the engine's origin (the same one the upstream client calls).
    pub fn new(
        base_url: &str,
        admin_key: String,
        timeout: Duration,
    ) -> Result<Self, EngineAdminError> {
        let base_url = base_url.trim_end_matches('/').to_owned();
        if reqwest::Url::parse(&base_url).is_err() {
            return Err(EngineAdminError::Failed(format!(
                "the engine URL is not valid: {base_url}"
            )));
        }
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(timeout)
            .build()
            .map_err(|error| EngineAdminError::Unavailable(format!("HTTP client: {error}")))?;
        Ok(Self {
            client,
            base_url,
            admin_key,
            timeout,
        })
    }

    fn url(&self, path: &str) -> String {
        format!("{}/admin/v1{path}", self.base_url)
    }

    async fn send<T: DeserializeOwned>(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<T, EngineAdminError> {
        let response = request
            .bearer_auth(&self.admin_key)
            .timeout(self.timeout)
            .send()
            .await
            .map_err(|error| EngineAdminError::Unavailable(error.to_string()))?;
        let status = response.status();
        let body = response
            .bytes()
            .await
            .map_err(|error| EngineAdminError::Unavailable(error.to_string()))?;
        if !status.is_success() {
            return Err(error_from(status, &body));
        }
        serde_json::from_slice(&body)
            .map_err(|error| EngineAdminError::Failed(format!("unreadable body: {error}")))
    }
}

/// The engine's own error body: `{"error":{"message","type","code"}}`.
#[derive(Deserialize)]
struct WireErrorBody {
    error: WireError,
}

#[derive(Deserialize)]
struct WireError {
    #[serde(default)]
    message: String,
}

fn error_from(status: reqwest::StatusCode, body: &[u8]) -> EngineAdminError {
    let message = serde_json::from_slice::<WireErrorBody>(body)
        .map(|b| b.error.message)
        .unwrap_or_default();
    match status.as_u16() {
        400 => EngineAdminError::Invalid(message),
        404 => EngineAdminError::NotFound,
        409 => EngineAdminError::Conflict,
        // 401 means our admin key is wrong: a deployment fault, not the caller's.
        401 => EngineAdminError::Failed("the engine refused the admin key".into()),
        503 => EngineAdminError::Unavailable(message),
        other => EngineAdminError::Failed(format!("status {other}: {message}")),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireTenant {
    id: Uuid,
    slug: String,
    name: String,
    created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct WireList<T> {
    data: Vec<T>,
    #[serde(rename = "nextCursor", default)]
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireKey {
    id: Uuid,
    tenant_slug: String,
    label: String,
    key_prefix: String,
    grade: u8,
    capability: Assistant,
    created_at: DateTime<Utc>,
    #[serde(default)]
    revoked_at: Option<DateTime<Utc>>,
    #[serde(default)]
    last_used_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct WireIssued {
    #[serde(flatten)]
    record: WireKey,
    key: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WireNewTenant<'a> {
    slug: &'a str,
    name: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WireNewKey<'a> {
    tenant_slug: &'a str,
    label: &'a str,
    grade: u8,
    capability: Assistant,
}

impl From<WireTenant> for Tenant {
    fn from(t: WireTenant) -> Self {
        Self {
            id: t.id,
            slug: t.slug,
            name: t.name,
            created_at: t.created_at,
        }
    }
}

impl From<WireKey> for EngineKey {
    fn from(k: WireKey) -> Self {
        Self {
            id: k.id,
            tenant_slug: k.tenant_slug,
            label: k.label,
            key_prefix: k.key_prefix,
            grade: k.grade,
            capability: k.capability,
            created_at: k.created_at,
            revoked_at: k.revoked_at,
            last_used_at: k.last_used_at,
        }
    }
}

#[async_trait]
impl EngineAdmin for HttpEngineAdmin {
    async fn list_tenants(&self) -> Result<Vec<Tenant>, EngineAdminError> {
        let list: WireList<WireTenant> = self.send(self.client.get(self.url("/tenants"))).await?;
        Ok(list.data.into_iter().map(Tenant::from).collect())
    }

    async fn create_tenant(&self, slug: &str, name: &str) -> Result<Tenant, EngineAdminError> {
        let body = WireNewTenant { slug, name };
        let tenant: WireTenant = self
            .send(self.client.post(self.url("/tenants")).json(&body))
            .await?;
        Ok(tenant.into())
    }

    async fn list_keys(
        &self,
        tenant: Option<&str>,
        cursor: Option<&str>,
        limit: u32,
    ) -> Result<KeyPage, EngineAdminError> {
        let mut query: Vec<(&str, String)> = vec![("limit", limit.to_string())];
        if let Some(tenant) = tenant {
            query.push(("tenant", tenant.to_owned()));
        }
        if let Some(cursor) = cursor {
            query.push(("cursor", cursor.to_owned()));
        }
        let list: WireList<WireKey> = self
            .send(self.client.get(self.url("/keys")).query(&query))
            .await?;
        Ok(KeyPage {
            keys: list.data.into_iter().map(EngineKey::from).collect(),
            next_cursor: list.next_cursor,
        })
    }

    async fn create_key(
        &self,
        new: &NewEngineKey<'_>,
    ) -> Result<IssuedEngineKey, EngineAdminError> {
        let body = WireNewKey {
            tenant_slug: new.tenant_slug,
            label: new.label,
            grade: new.grade,
            capability: new.capability,
        };
        let issued: WireIssued = self
            .send(self.client.post(self.url("/keys")).json(&body))
            .await?;
        Ok(IssuedEngineKey {
            key: issued.record.into(),
            plaintext: issued.key,
        })
    }

    async fn revoke_key(&self, id: Uuid) -> Result<EngineKey, EngineAdminError> {
        let key: WireKey = self
            .send(self.client.post(self.url(&format!("/keys/{id}/revoke"))))
            .await?;
        Ok(key.into())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use super::*;

    #[test]
    fn engine_statuses_map_to_what_the_caller_can_act_on() {
        let body = br#"{"error":{"message":"Tenant not found.","type":"belajar_engine","code":"not_found"}}"#;
        assert!(matches!(
            error_from(reqwest::StatusCode::NOT_FOUND, body),
            EngineAdminError::NotFound
        ));
        assert!(matches!(
            error_from(reqwest::StatusCode::CONFLICT, b""),
            EngineAdminError::Conflict
        ));
        assert!(matches!(
            error_from(reqwest::StatusCode::SERVICE_UNAVAILABLE, b"{}"),
            EngineAdminError::Unavailable(_)
        ));
        assert!(matches!(
            error_from(reqwest::StatusCode::UNAUTHORIZED, b""),
            EngineAdminError::Failed(_)
        ));
    }

    #[test]
    fn an_issued_key_reads_with_its_plaintext() {
        let body = r#"{"id":"01935f3c-0000-7000-8000-000000000001","tenantSlug":"sekolah-a",
            "label":"kelas 7","keyPrefix":"abcdefgh","grade":7,"capability":"practice",
            "createdAt":"2026-12-10T08:30:00.000Z","revokedAt":null,"lastUsedAt":null,
            "key":"bek_secret"}"#;
        let issued: WireIssued = serde_json::from_str(body).unwrap();
        assert_eq!(issued.key, "bek_secret");
        let key = EngineKey::from(issued.record);
        assert_eq!(key.capability, Assistant::Practice);
        assert_eq!(key.grade, 7);
    }

    #[test]
    fn debug_never_prints_the_admin_key() {
        let admin = HttpEngineAdmin::new(
            "http://127.0.0.1:1",
            "super-secret".into(),
            Duration::from_secs(1),
        )
        .unwrap();
        assert!(!format!("{admin:?}").contains("super-secret"));
    }
}
