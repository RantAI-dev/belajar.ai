//! `/v1/admin/access/*`: belajar-engine's tenants and API keys, for superadmins. The server is a
//! thin proxy: the engine stores the keys; the server checks the role, validates the fields, and
//! writes the audit row. A key's plaintext passes through once, in the response that created it.

use axum::Extension;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use belajar_ports::engine_admin::{
    EngineAdminError, EngineKey, IssuedEngineKey, NewEngineKey, Tenant,
};
use belajar_ports::upstream::Assistant;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody, FieldError};
use crate::current_user::SuperadminActor;
use crate::error_codes::ErrorCode;
use crate::state::AppState;
use crate::wire::extract::{ApiJson, ApiQuery};
use crate::wire::fields;
use crate::wire::instant;

const DEFAULT_LIMIT: u32 = 50;
const MAX_LIMIT: u32 = 100;
const SLUG_MAX: usize = 64;
const NAME_MAX: usize = 200;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum EngineCapabilityDto {
    Ask,
    Learn,
    Practice,
}

impl From<Assistant> for EngineCapabilityDto {
    fn from(a: Assistant) -> Self {
        match a {
            Assistant::Ask => Self::Ask,
            Assistant::Learn => Self::Learn,
            Assistant::Practice => Self::Practice,
        }
    }
}

impl From<EngineCapabilityDto> for Assistant {
    fn from(c: EngineCapabilityDto) -> Self {
        match c {
            EngineCapabilityDto::Ask => Self::Ask,
            EngineCapabilityDto::Learn => Self::Learn,
            EngineCapabilityDto::Practice => Self::Practice,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TenantDto {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    #[serde(with = "instant")]
    #[schema(format = DateTime)]
    pub created_at: DateTime<Utc>,
}

impl From<Tenant> for TenantDto {
    fn from(t: Tenant) -> Self {
        Self {
            id: t.id,
            slug: t.slug,
            name: t.name,
            created_at: t.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TenantListDto {
    pub data: Vec<TenantDto>,
    pub next_cursor: Option<String>,
}

/// A key as listed: its first characters, never the secret.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EngineKeyDto {
    pub id: Uuid,
    pub tenant_slug: String,
    pub label: String,
    pub key_prefix: String,
    pub grade: u8,
    pub capability: EngineCapabilityDto,
    #[serde(with = "instant")]
    #[schema(format = DateTime)]
    pub created_at: DateTime<Utc>,
    #[serde(with = "instant::option")]
    #[schema(format = DateTime)]
    pub revoked_at: Option<DateTime<Utc>>,
    #[serde(with = "instant::option")]
    #[schema(format = DateTime)]
    pub last_used_at: Option<DateTime<Utc>>,
}

impl From<EngineKey> for EngineKeyDto {
    fn from(k: EngineKey) -> Self {
        Self {
            id: k.id,
            tenant_slug: k.tenant_slug,
            label: k.label,
            key_prefix: k.key_prefix,
            grade: k.grade,
            capability: k.capability.into(),
            created_at: k.created_at,
            revoked_at: k.revoked_at,
            last_used_at: k.last_used_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EngineKeyListDto {
    pub data: Vec<EngineKeyDto>,
    pub next_cursor: Option<String>,
}

/// The only response that carries a key's plaintext.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct IssuedEngineKeyDto {
    #[serde(flatten)]
    pub record: EngineKeyDto,
    /// `bek_...`: shown once, never stored by this server.
    pub key: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateTenantRequest {
    /// Lowercase letters, digits and hyphens.
    pub slug: String,
    pub name: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateEngineKeyRequest {
    pub tenant_slug: String,
    pub label: String,
    pub grade: u8,
    pub capability: EngineCapabilityDto,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListEngineKeysQuery {
    pub tenant: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<String>,
}

/// No engine admin key on this server: the feature is absent, like Google sign-in without its
/// settings, so the page can say how to turn it on instead of "try again".
fn not_configured(id: &RequestId) -> Response {
    ApiError::new(ErrorCode::EngineAccessDisabled).into_response(&id.0)
}

fn engine_error(err: EngineAdminError, id: &RequestId) -> Response {
    let code = match &err {
        EngineAdminError::NotFound => ErrorCode::NotFound,
        EngineAdminError::Conflict => ErrorCode::Conflict,
        EngineAdminError::Invalid(_) => ErrorCode::InvalidRequest,
        EngineAdminError::Unavailable(_) => ErrorCode::Unavailable,
        EngineAdminError::Failed(_) => ErrorCode::UpstreamFailed,
    };
    if !matches!(err, EngineAdminError::NotFound | EngineAdminError::Conflict) {
        tracing::warn!(request_id = %id.0, error = %err, "engine admin call failed");
    }
    ApiError::new(code).into_response(&id.0)
}

/// The row is written after the engine acted. If it fails, the change stands and the log says so:
/// answering an error would hide a key that now exists.
async fn audit(
    state: &AppState,
    actor: Uuid,
    action: &str,
    detail: serde_json::Value,
    id: &RequestId,
) {
    if let Err(err) = state.admin.record_audit(actor, action, detail, &id.0).await {
        tracing::error!(request_id = %id.0, action, error = %err, "audit row not written");
    }
}

fn validate_slug(errors: &mut Vec<FieldError>, field: &str, slug: &str) {
    fields::check_length(errors, field, slug.len(), 1, SLUG_MAX);
    if !slug
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        errors.push(fields::invalid_format(
            field,
            "lowercase letters, digits and hyphens",
        ));
    }
}

#[utoipa::path(
    get,
    operation_id = "admin_list_engine_tenants",
    path = "/v1/admin/access/tenants",
    responses(
        (status = 200, body = TenantListDto),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, description = "engine_access_disabled: no engine admin key on this server", body = ErrorBody),
        (status = 503, description = "The engine or its key database is down", body = ErrorBody),
    )
)]
pub(crate) async fn list_tenants(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    _actor: SuperadminActor,
) -> Response {
    let Some(engine) = state.engine_admin.clone() else {
        return not_configured(&id);
    };
    match engine.list_tenants().await {
        Ok(tenants) => Json(TenantListDto {
            data: tenants.into_iter().map(TenantDto::from).collect(),
            next_cursor: None,
        })
        .into_response(),
        Err(err) => engine_error(err, &id),
    }
}

#[utoipa::path(
    post,
    operation_id = "admin_create_engine_tenant",
    path = "/v1/admin/access/tenants",
    request_body = CreateTenantRequest,
    responses(
        (status = 201, body = TenantDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 409, description = "The slug is taken", body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub(crate) async fn create_tenant(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: SuperadminActor,
    ApiJson(req): ApiJson<CreateTenantRequest>,
) -> Response {
    let slug = req.slug.trim();
    let name = req.name.trim();
    let mut errors = Vec::new();
    validate_slug(&mut errors, "/slug", slug);
    fields::check_length(&mut errors, "/name", name.chars().count(), 1, NAME_MAX);
    if !errors.is_empty() {
        return ApiError::invalid(errors).into_response(&id.0);
    }
    let Some(engine) = state.engine_admin.clone() else {
        return not_configured(&id);
    };
    match engine.create_tenant(slug, name).await {
        Ok(tenant) => {
            let detail = json!({ "tenant": tenant.slug });
            audit(
                &state,
                actor.0.user_id,
                "engine.tenant_created",
                detail,
                &id,
            )
            .await;
            (StatusCode::CREATED, Json(TenantDto::from(tenant))).into_response()
        }
        Err(err) => engine_error(err, &id),
    }
}

#[utoipa::path(
    get,
    operation_id = "admin_list_engine_keys",
    path = "/v1/admin/access/keys",
    params(
        ("tenant" = Option<String>, Query, description = "Only this tenant's keys"),
        ("cursor" = Option<String>, Query, description = "The nextCursor of the previous page"),
        ("limit" = Option<u32>, Query, description = "Page size; default 50, at most 100"),
    ),
    responses(
        (status = 200, body = EngineKeyListDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub(crate) async fn list_keys(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    _actor: SuperadminActor,
    ApiQuery(params): ApiQuery<ListEngineKeysQuery>,
) -> Response {
    let limit =
        match crate::wire::cursor::parse_limit(params.limit.as_deref(), DEFAULT_LIMIT, MAX_LIMIT) {
            Ok(limit) => limit,
            Err(error) => return ApiError::invalid(vec![error]).into_response(&id.0),
        };
    let Some(engine) = state.engine_admin.clone() else {
        return not_configured(&id);
    };
    let tenant = params.tenant.as_deref().filter(|t| !t.is_empty());
    match engine
        .list_keys(tenant, params.cursor.as_deref(), limit)
        .await
    {
        Ok(page) => Json(EngineKeyListDto {
            data: page.keys.into_iter().map(EngineKeyDto::from).collect(),
            next_cursor: page.next_cursor,
        })
        .into_response(),
        Err(err) => engine_error(err, &id),
    }
}

#[utoipa::path(
    post,
    operation_id = "admin_create_engine_key",
    path = "/v1/admin/access/keys",
    request_body = CreateEngineKeyRequest,
    responses(
        (status = 201, description = "The key, with its plaintext shown this once", body = IssuedEngineKeyDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, description = "No such tenant", body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub(crate) async fn create_key(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: SuperadminActor,
    ApiJson(req): ApiJson<CreateEngineKeyRequest>,
) -> Response {
    let tenant = req.tenant_slug.trim();
    let label = req.label.trim();
    let mut errors = Vec::new();
    validate_slug(&mut errors, "/tenantSlug", tenant);
    fields::check_length(&mut errors, "/label", label.chars().count(), 1, NAME_MAX);
    if !(1..=12).contains(&req.grade) {
        errors.push(fields::out_of_range("/grade", 1, 12));
    }
    if !errors.is_empty() {
        return ApiError::invalid(errors).into_response(&id.0);
    }
    let Some(engine) = state.engine_admin.clone() else {
        return not_configured(&id);
    };
    let new = NewEngineKey {
        tenant_slug: tenant,
        label,
        grade: req.grade,
        capability: req.capability.into(),
    };
    match engine.create_key(&new).await {
        Ok(IssuedEngineKey { key, plaintext }) => {
            let detail = key_detail(&key);
            audit(&state, actor.0.user_id, "engine.key_created", detail, &id).await;
            let body = IssuedEngineKeyDto {
                record: key.into(),
                key: plaintext,
            };
            (StatusCode::CREATED, Json(body)).into_response()
        }
        Err(err) => engine_error(err, &id),
    }
}

#[utoipa::path(
    post,
    operation_id = "admin_revoke_engine_key",
    path = "/v1/admin/access/keys/{id}/revoke",
    params(("id" = Uuid, Path, description = "The key's id")),
    responses(
        (status = 200, body = EngineKeyDto),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub(crate) async fn revoke_key(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: SuperadminActor,
    Path(key_id): Path<Uuid>,
) -> Response {
    let Some(engine) = state.engine_admin.clone() else {
        return not_configured(&id);
    };
    match engine.revoke_key(key_id).await {
        Ok(key) => {
            let detail = key_detail(&key);
            audit(&state, actor.0.user_id, "engine.key_revoked", detail, &id).await;
            Json(EngineKeyDto::from(key)).into_response()
        }
        Err(err) => engine_error(err, &id),
    }
}

/// What the audit keeps about a key: enough to find it, nothing that unlocks it.
fn key_detail(key: &EngineKey) -> serde_json::Value {
    json!({
        "tenant": key.tenant_slug,
        "label": key.label,
        "keyPrefix": key.key_prefix,
        "grade": key.grade,
        "capability": EngineCapabilityDto::from(key.capability),
    })
}
