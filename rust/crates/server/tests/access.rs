//! `/v1/admin/access/*` over HTTP: superadmins manage belajar-engine's tenants and keys through
//! the server. The engine is an in-memory fake here; its HTTP client is tested in
//! `belajar-upstream`.
#![allow(clippy::unwrap_used, reason = "tests")]
#![allow(clippy::expect_used, reason = "tests")]
#![allow(clippy::indexing_slicing, reason = "tests")]

mod support;

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::http::StatusCode;
use belajar_ports::engine_admin::{
    EngineAdmin, EngineAdminError, EngineKey, IssuedEngineKey, KeyPage, NewEngineKey, Tenant,
};
use chrono::Utc;
use serde_json::json;
use sqlx::PgPool;
use support::{TestApp, setup_superadmin};
use uuid::Uuid;

#[derive(Default)]
struct FakeEngine {
    tenants: Mutex<Vec<Tenant>>,
    keys: Mutex<Vec<EngineKey>>,
}

#[async_trait]
impl EngineAdmin for FakeEngine {
    async fn list_tenants(&self) -> Result<Vec<Tenant>, EngineAdminError> {
        Ok(self.tenants.lock().unwrap().clone())
    }

    async fn create_tenant(&self, slug: &str, name: &str) -> Result<Tenant, EngineAdminError> {
        let mut tenants = self.tenants.lock().unwrap();
        if tenants.iter().any(|t| t.slug == slug) {
            return Err(EngineAdminError::Conflict);
        }
        let tenant = Tenant {
            id: Uuid::now_v7(),
            slug: slug.to_owned(),
            name: name.to_owned(),
            created_at: Utc::now(),
        };
        tenants.push(tenant.clone());
        Ok(tenant)
    }

    async fn list_keys(
        &self,
        tenant: Option<&str>,
        _cursor: Option<&str>,
        _limit: u32,
    ) -> Result<KeyPage, EngineAdminError> {
        let keys = self.keys.lock().unwrap();
        Ok(KeyPage {
            keys: keys
                .iter()
                .filter(|k| tenant.is_none_or(|t| k.tenant_slug == t))
                .cloned()
                .collect(),
            next_cursor: None,
        })
    }

    async fn create_key(
        &self,
        new: &NewEngineKey<'_>,
    ) -> Result<IssuedEngineKey, EngineAdminError> {
        if !self
            .tenants
            .lock()
            .unwrap()
            .iter()
            .any(|t| t.slug == new.tenant_slug)
        {
            return Err(EngineAdminError::NotFound);
        }
        let key = EngineKey {
            id: Uuid::now_v7(),
            tenant_slug: new.tenant_slug.to_owned(),
            label: new.label.to_owned(),
            key_prefix: "abcdefgh".into(),
            grade: new.grade,
            capability: new.capability,
            created_at: Utc::now(),
            revoked_at: None,
            last_used_at: None,
        };
        self.keys.lock().unwrap().push(key.clone());
        Ok(IssuedEngineKey {
            key,
            plaintext: "bek_abcdefgh-the-secret".into(),
        })
    }

    async fn revoke_key(&self, id: Uuid) -> Result<EngineKey, EngineAdminError> {
        let mut keys = self.keys.lock().unwrap();
        let key = keys
            .iter_mut()
            .find(|k| k.id == id)
            .ok_or(EngineAdminError::NotFound)?;
        key.revoked_at.get_or_insert_with(Utc::now);
        Ok(key.clone())
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_a_superadmin_reaches_engine_access(pool: PgPool) {
    let app = TestApp::with_engine_admin(pool.clone(), Arc::new(FakeEngine::default())).await;
    let student = app.student("budi").await;
    let path = "/v1/admin/access/tenants";
    assert_eq!(app.get(path, None).await.status, StatusCode::UNAUTHORIZED);
    let res = app.get(path, Some(&student)).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.body["error"]["code"], "permission_denied");
}

#[sqlx::test(migrations = "../../migrations")]
async fn without_an_engine_admin_key_access_is_switched_off(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (owner, _) = setup_superadmin(&app, &pool).await;
    let res = app.get("/v1/admin/access/tenants", Some(&owner)).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.body["error"]["code"], "engine_access_disabled");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_superadmin_issues_and_revokes_a_key_and_the_audit_keeps_no_secret(pool: PgPool) {
    let app = TestApp::with_engine_admin(pool.clone(), Arc::new(FakeEngine::default())).await;
    let (owner, owner_id) = setup_superadmin(&app, &pool).await;

    let bad = app
        .post(
            "/v1/admin/access/tenants",
            json!({ "slug": "Sekolah A", "name": "" }),
            Some(&owner),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    let fields: Vec<&str> = bad.body["error"]["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["field"].as_str().unwrap())
        .collect();
    assert!(
        fields.contains(&"/slug") && fields.contains(&"/name"),
        "{fields:?}"
    );

    let tenant = json!({ "slug": "sekolah-a", "name": "Sekolah A" });
    let created = app
        .post("/v1/admin/access/tenants", tenant.clone(), Some(&owner))
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    assert_eq!(created.body["slug"], "sekolah-a");
    let again = app
        .post("/v1/admin/access/tenants", tenant, Some(&owner))
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);

    let missing = app
        .post(
            "/v1/admin/access/keys",
            json!({ "tenantSlug": "tidak-ada", "label": "x", "grade": 7, "capability": "ask" }),
            Some(&owner),
        )
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);

    let issued = app
        .post(
            "/v1/admin/access/keys",
            json!({ "tenantSlug": "sekolah-a", "label": "Kelas 7", "grade": 7, "capability": "practice" }),
            Some(&owner),
        )
        .await;
    assert_eq!(issued.status, StatusCode::CREATED, "{}", issued.text);
    let secret = issued.body["key"].as_str().unwrap().to_owned();
    assert!(secret.starts_with("bek_"));
    assert_eq!(issued.body["capability"], "practice");
    let key_id = issued.body["id"].as_str().unwrap().to_owned();

    let list = app
        .get("/v1/admin/access/keys?tenant=sekolah-a", Some(&owner))
        .await;
    assert_eq!(list.status, StatusCode::OK);
    assert_eq!(list.body["data"].as_array().unwrap().len(), 1);
    assert!(
        list.body["data"][0].get("key").is_none(),
        "a list never carries the secret"
    );
    assert!(list.body["data"][0]["revokedAt"].is_null());

    let revoked = app
        .post(
            &format!("/v1/admin/access/keys/{key_id}/revoke"),
            json!({}),
            Some(&owner),
        )
        .await;
    assert_eq!(revoked.status, StatusCode::OK, "{}", revoked.text);
    assert!(revoked.body["revokedAt"].is_string());
    let unknown = app
        .post(
            &format!("/v1/admin/access/keys/{}/revoke", Uuid::now_v7()),
            json!({}),
            Some(&owner),
        )
        .await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);

    let rows: Vec<(String, Option<Uuid>, String)> = sqlx::query_as(
        "SELECT action, actor_id, detail::text FROM audit_log \
         WHERE action LIKE 'engine.%' ORDER BY created_at, id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let actions: Vec<&str> = rows.iter().map(|(a, _, _)| a.as_str()).collect();
    assert_eq!(
        actions,
        [
            "engine.tenant_created",
            "engine.key_created",
            "engine.key_revoked"
        ]
    );
    for (_, actor, detail) in &rows {
        assert_eq!(
            actor.map(|a| a.to_string()).as_deref(),
            Some(owner_id.as_str())
        );
        assert!(
            !detail.contains(&secret),
            "an audit row holds the key: {detail}"
        );
    }
    assert!(
        rows[1].2.contains("abcdefgh"),
        "the prefix identifies the key"
    );
}
