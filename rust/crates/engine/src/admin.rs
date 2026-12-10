//! `/admin/v1`: tenants and API keys, for another service (belajar-server today, UGM's backend
//! later) to manage. Mounted only when `PILOT_ADMIN_KEY` is set; the caller sends it as a bearer
//! key. Nothing here is reachable with a student's client key.

use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::extract::{Path, Query, Request, State};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::AppState;
use crate::error_response;
use crate::key_store::{KeyStore, StoredKey, Tenant, is_unique_violation};
use crate::keys::{self, Capability};

/// Default and largest page of keys. A larger `limit` is lowered, never refused.
const DEFAULT_LIMIT: i64 = 50;
const MAX_LIMIT: i64 = 200;

pub(crate) fn router(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/admin/v1/tenants", get(list_tenants).post(create_tenant))
        .route("/admin/v1/keys", get(list_keys).post(create_key))
        .route("/admin/v1/keys/{id}/revoke", post(revoke_key))
        .layer(axum::middleware::from_fn_with_state(state, require_admin))
}

async fn require_admin(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let allowed = match (
        state.config.admin_key.as_deref(),
        crate::bearer_key(request.headers()),
    ) {
        (Some(expected), Some(provided)) => keys::secrets_equal(provided, expected),
        _ => false,
    };
    if !allowed {
        return error_response(
            StatusCode::UNAUTHORIZED,
            "invalid api key",
            "invalid_api_key",
        );
    }
    next.run(request).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TenantBody {
    id: Uuid,
    slug: String,
    name: String,
    created_at: String,
}

impl From<Tenant> for TenantBody {
    fn from(tenant: Tenant) -> Self {
        Self {
            id: tenant.id,
            slug: tenant.slug,
            name: tenant.name,
            created_at: timestamp(tenant.created_at),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TenantList {
    data: Vec<TenantBody>,
    next_cursor: Option<String>,
}

/// A key as the admin API shows it: never the hash, never the plaintext.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyBody {
    id: Uuid,
    tenant_slug: String,
    label: String,
    key_prefix: String,
    grade: u8,
    capability: Capability,
    created_at: String,
    revoked_at: Option<String>,
    last_used_at: Option<String>,
}

impl From<StoredKey> for KeyBody {
    fn from(key: StoredKey) -> Self {
        Self {
            id: key.id,
            tenant_slug: key.tenant_slug,
            label: key.label,
            key_prefix: key.key_prefix,
            grade: key.grade,
            capability: key.capability,
            created_at: timestamp(key.created_at),
            revoked_at: key.revoked_at.map(timestamp),
            last_used_at: key.last_used_at.map(timestamp),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyList {
    data: Vec<KeyBody>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct IssuedKeyBody {
    #[serde(flatten)]
    record: KeyBody,
    /// The only response that carries the plaintext.
    #[serde(rename = "key")]
    plaintext: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateTenantBody {
    slug: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ListKeysQuery {
    #[serde(default)]
    tenant: Option<String>,
    #[serde(default)]
    cursor: Option<String>,
    #[serde(default)]
    limit: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreateKeyBody {
    tenant_slug: String,
    label: String,
    grade: i64,
    capability: String,
}

async fn list_tenants(State(state): State<AppState>) -> Response {
    let store = match key_store(&state) {
        Ok(store) => store,
        Err(refusal) => return refusal.into_response(),
    };
    match store.list_tenants().await {
        Ok(tenants) => {
            let body = TenantList {
                data: tenants.into_iter().map(TenantBody::from).collect(),
                next_cursor: None,
            };
            Json(body).into_response()
        }
        Err(error) => {
            tracing::error!(%error, "cannot list tenants");
            internal()
        }
    }
}

async fn create_tenant(
    State(state): State<AppState>,
    body: Result<Json<CreateTenantBody>, JsonRejection>,
) -> Response {
    let store = match key_store(&state) {
        Ok(store) => store,
        Err(refusal) => return refusal.into_response(),
    };
    let Json(body) = match body {
        Ok(body) => body,
        Err(rejection) => return invalid_body(&rejection),
    };
    let slug = match non_empty(&body.slug, "slug", 64) {
        Ok(slug) => slug,
        Err(refusal) => return refusal.into_response(),
    };
    if !slug
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return bad_request("The slug may only contain lowercase letters, digits and hyphens.");
    }
    let name = match non_empty(&body.name, "name", 200) {
        Ok(name) => name,
        Err(refusal) => return refusal.into_response(),
    };
    match store.create_tenant(&slug, &name).await {
        Ok(tenant) => (StatusCode::CREATED, Json(TenantBody::from(tenant))).into_response(),
        Err(error) if is_unique_violation(&error) => error_response(
            StatusCode::CONFLICT,
            "A tenant with this slug already exists.",
            "conflict",
        ),
        Err(error) => {
            tracing::error!(%error, "cannot create a tenant");
            internal()
        }
    }
}

async fn list_keys(
    State(state): State<AppState>,
    query: Result<Query<ListKeysQuery>, QueryRejection>,
) -> Response {
    let store = match key_store(&state) {
        Ok(store) => store,
        Err(refusal) => return refusal.into_response(),
    };
    let Query(query) = match query {
        Ok(query) => query,
        Err(rejection) => {
            return bad_request(&format!("The query is not valid: {rejection}"));
        }
    };
    let limit = match limit_of(query.limit) {
        Ok(limit) => limit,
        Err(refusal) => return refusal.into_response(),
    };
    let cursor = match query.cursor.as_deref().map(Uuid::parse_str).transpose() {
        Ok(cursor) => cursor,
        Err(_) => return bad_request("The cursor is not valid."),
    };
    if let Some(tenant) = query.tenant.as_deref() {
        match store.tenant_exists(tenant).await {
            Ok(true) => {}
            Ok(false) => {
                return error_response(StatusCode::NOT_FOUND, "Tenant not found.", "not_found");
            }
            Err(error) => {
                tracing::error!(%error, "cannot look up a tenant");
                return internal();
            }
        }
    }
    match store
        .list_keys(query.tenant.as_deref(), cursor, limit)
        .await
    {
        Ok((keys, next)) => Json(KeyList {
            data: keys.into_iter().map(KeyBody::from).collect(),
            next_cursor: next.map(|id| id.to_string()),
        })
        .into_response(),
        Err(error) => {
            tracing::error!(%error, "cannot list api keys");
            internal()
        }
    }
}

async fn create_key(
    State(state): State<AppState>,
    body: Result<Json<CreateKeyBody>, JsonRejection>,
) -> Response {
    let store = match key_store(&state) {
        Ok(store) => store,
        Err(refusal) => return refusal.into_response(),
    };
    let Json(body) = match body {
        Ok(body) => body,
        Err(rejection) => return invalid_body(&rejection),
    };
    let tenant_slug = match non_empty(&body.tenant_slug, "tenantSlug", 64) {
        Ok(slug) => slug,
        Err(refusal) => return refusal.into_response(),
    };
    let label = match non_empty(&body.label, "label", 200) {
        Ok(label) => label,
        Err(refusal) => return refusal.into_response(),
    };
    let grade = match u8::try_from(body.grade)
        .ok()
        .filter(|g| (1..=12).contains(g))
    {
        Some(grade) => grade,
        None => return bad_request("Grade must be between 1 and 12."),
    };
    let Some(capability) = Capability::parse(&body.capability) else {
        return bad_request("Capability must be ask, learn or practice.");
    };
    match store
        .create_key(&tenant_slug, &label, grade, capability)
        .await
    {
        Ok(Some(issued)) => (
            StatusCode::CREATED,
            Json(IssuedKeyBody {
                record: KeyBody::from(issued.record),
                plaintext: issued.plaintext,
            }),
        )
            .into_response(),
        Ok(None) => error_response(StatusCode::NOT_FOUND, "Tenant not found.", "not_found"),
        Err(error) => {
            tracing::error!(%error, "cannot issue an api key");
            internal()
        }
    }
}

async fn revoke_key(
    State(state): State<AppState>,
    id: Result<Path<String>, PathRejection>,
) -> Response {
    let store = match key_store(&state) {
        Ok(store) => store,
        Err(refusal) => return refusal.into_response(),
    };
    let Ok(Path(id)) = id else {
        return bad_request("The key id is not valid.");
    };
    let Ok(id) = Uuid::parse_str(&id) else {
        return bad_request("The key id is not valid.");
    };
    match store.revoke_key(id).await {
        Ok(Some(key)) => Json(KeyBody::from(key)).into_response(),
        Ok(None) => error_response(StatusCode::NOT_FOUND, "Key not found.", "not_found"),
        Err(error) => {
            tracing::error!(%error, "cannot revoke an api key");
            internal()
        }
    }
}

/// A refusal a handler turns into the engine's error body. `Response` is too large for a `Result`
/// error (clippy's `result_large_err`); this carries exactly what building the body needs.
#[derive(Debug)]
struct Refusal {
    status: StatusCode,
    message: String,
    code: &'static str,
}

impl Refusal {
    fn invalid(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
            code: "invalid_request",
        }
    }

    fn into_response(self) -> Response {
        error_response(self.status, &self.message, self.code)
    }
}

/// `503` when the engine was started without `PILOT_DATABASE_URL`: the routes exist, but there is
/// nowhere to keep a key.
fn key_store(state: &AppState) -> Result<&KeyStore, Refusal> {
    state.keys.as_ref().ok_or_else(|| Refusal {
        status: StatusCode::SERVICE_UNAVAILABLE,
        message: "The API key store is not configured.".to_owned(),
        code: "unavailable",
    })
}

fn limit_of(raw: Option<i64>) -> Result<i64, Refusal> {
    match raw {
        None => Ok(DEFAULT_LIMIT),
        Some(limit) if limit < 0 => Err(Refusal::invalid("Limit must be zero or more.")),
        Some(0) => Ok(DEFAULT_LIMIT),
        Some(limit) => Ok(limit.min(MAX_LIMIT)),
    }
}

fn non_empty(value: &str, field: &str, max: usize) -> Result<String, Refusal> {
    let value = value.trim();
    if value.is_empty() {
        return Err(Refusal::invalid(format!("{field} is required.")));
    }
    if value.chars().count() > max {
        return Err(Refusal::invalid(format!(
            "{field} must be at most {max} characters."
        )));
    }
    Ok(value.to_owned())
}

fn invalid_body(rejection: &JsonRejection) -> Response {
    // The rejection's text names the field, which is what the caller has to fix; it carries nothing
    // internal.
    bad_request(&format!("The request is not valid: {rejection}"))
}

fn bad_request(message: &str) -> Response {
    error_response(StatusCode::BAD_REQUEST, message, "invalid_request")
}

fn internal() -> Response {
    error_response(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Something went wrong on our side.",
        "internal",
    )
}

/// `2026-11-11T08:30:00.000Z`: UTC, exactly three decimals.
fn timestamp(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Millis, true)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use super::*;

    #[test]
    fn a_page_of_keys_has_a_default_and_a_maximum() {
        assert_eq!(limit_of(None).unwrap(), DEFAULT_LIMIT);
        assert_eq!(limit_of(Some(0)).unwrap(), DEFAULT_LIMIT);
        assert_eq!(limit_of(Some(10)).unwrap(), 10);
        assert_eq!(limit_of(Some(10_000)).unwrap(), MAX_LIMIT);
        assert_eq!(
            limit_of(Some(-1)).map_err(|refusal| refusal.status),
            Err(StatusCode::BAD_REQUEST)
        );
    }

    #[test]
    fn an_empty_or_overlong_field_is_refused() {
        assert!(non_empty("  ", "slug", 64).is_err());
        assert!(non_empty(&"a".repeat(65), "slug", 64).is_err());
        assert_eq!(non_empty("  acme  ", "slug", 64).unwrap(), "acme");
    }

    #[test]
    fn timestamps_are_utc_with_three_decimals() {
        let at = DateTime::parse_from_rfc3339("2026-11-11T08:30:00.123456Z")
            .unwrap()
            .with_timezone(&Utc);
        assert_eq!(timestamp(at), "2026-11-11T08:30:00.123Z");
    }
}
