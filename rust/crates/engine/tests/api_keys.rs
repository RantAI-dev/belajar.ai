//! The engine's own API keys: a database becomes optional, an env-key-only deployment keeps
//! working, and the admin API manages tenants and keys without ever showing a hash or plaintext.

#![allow(clippy::unwrap_used, reason = "tests")]
#![allow(clippy::expect_used, reason = "tests")]
#![allow(clippy::indexing_slicing, reason = "tests")]

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use belajar_engine::config::Config;
use belajar_engine::key_store::KeyStore;
use belajar_engine::keys::{self, Capability, Grant};
use belajar_engine::{App, AppState, router};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

const ADMIN: &str = "admin-secret-admin-secret-0001";
/// Short enough that a test waits a moment for it; the real default is 30 seconds.
const TEST_TTL: Duration = Duration::from_millis(100);

struct Reply {
    status: StatusCode,
    body: Value,
}

impl Reply {
    fn code(&self) -> &str {
        self.body["error"]["code"].as_str().unwrap_or_default()
    }
}

/// Environment keys as `(key, grade)`, each an ask key: these tests are about authentication, and
/// [`a_key_is_held_to_its_own_assistant`] covers the capabilities.
fn config(client_keys: &[(&str, u8)], admin_key: Option<&str>) -> Config {
    Config {
        addr: "127.0.0.1:0".into(),
        public_url: "http://127.0.0.1:18095".into(),
        kb_url: "http://127.0.0.1:1".into(),
        kb_key: "k".into(),
        llm_url: "http://127.0.0.1:2".into(),
        llm_model: "base".into(),
        rerank_url: None,
        client_keys: client_keys
            .iter()
            .map(|(key, grade)| {
                let grant = Grant {
                    grade: *grade,
                    capability: Capability::Ask,
                };
                ((*key).to_owned(), grant)
            })
            .collect::<HashMap<_, _>>(),
        database_url: None,
        admin_key: admin_key.map(str::to_owned),
        url_secret: "test-secret-test-secret-test-secret".into(),
        cache_dir: std::env::temp_dir().join("belajar-engine-api-key-tests"),
        timeout: Duration::from_secs(2),
    }
}

fn app_without_database(client_keys: &[(&str, u8)], admin_key: Option<&str>) -> AppState {
    Arc::new(App::new(config(client_keys, admin_key)).expect("the engine builds"))
}

fn app_with_store(
    pool: PgPool,
    client_keys: &[(&str, u8)],
    admin_key: Option<&str>,
    ttl: Duration,
) -> AppState {
    let store = KeyStore::from_pool(pool).with_cache_ttl(ttl);
    Arc::new(
        App::with_keys(config(client_keys, admin_key), Some(store)).expect("the engine builds"),
    )
}

fn request(method: Method, path: &str, bearer: Option<&str>, body: Option<Value>) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(bearer) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {bearer}"));
    }
    match body {
        Some(body) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .expect("a request"),
        None => builder.body(Body::empty()).expect("a request"),
    }
}

async fn send(app: &AppState, request: Request<Body>) -> Reply {
    let response = router(app.clone());
    let response = response.oneshot(request).await.expect("the router answers");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("a response body")
        .to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Reply { status, body }
}

async fn admin(app: &AppState, method: Method, path: &str, body: Option<Value>) -> Reply {
    send(app, request(method, path, Some(ADMIN), body)).await
}

async fn create_tenant(app: &AppState, slug: &str) -> Value {
    let reply = admin(
        app,
        Method::POST,
        "/admin/v1/tenants",
        Some(json!({ "slug": slug, "name": "Sekolah A" })),
    )
    .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    reply.body
}

/// Creates a key and returns the whole response: the record with `key` alongside it.
async fn create_key(app: &AppState, slug: &str, grade: u8, capability: &str) -> Value {
    let reply = admin(
        app,
        Method::POST,
        "/admin/v1/keys",
        Some(json!({
            "tenantSlug": slug,
            "label": "kelas",
            "grade": grade,
            "capability": capability,
        })),
    )
    .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{:?}", reply.body);
    reply.body
}

fn plaintext_of(created: &Value) -> String {
    created["key"]
        .as_str()
        .expect("the creation response carries the plaintext once")
        .to_owned()
}

/// Hitting a versioned route proves the key passed the middleware: the handler then fails on the
/// knowledge base, which no test here stands up.
async fn key_is_accepted(app: &AppState, key: &str) -> bool {
    let reply = send(app, request(Method::GET, "/api/v1/mapel", Some(key), None)).await;
    reply.status != StatusCode::UNAUTHORIZED
}

#[sqlx::test(migrations = "./migrations")]
async fn a_stored_key_authenticates_with_its_grade_and_capability(pool: PgPool) {
    let app = app_with_store(pool.clone(), &[], Some(ADMIN), TEST_TTL);
    create_tenant(&app, "sekolah-a").await;
    let created = create_key(&app, "sekolah-a", 7, "learn").await;

    let plaintext = plaintext_of(&created);
    let prefix = created["keyPrefix"].as_str().unwrap();
    assert!(plaintext.starts_with("bek_"));
    assert_eq!(plaintext.len(), 4 + 43);
    assert_eq!(prefix, &plaintext[4..12]);
    assert_eq!(created["tenantSlug"], "sekolah-a");
    assert_eq!(created["grade"], 7);
    assert_eq!(created["capability"], "learn");
    assert!(created.get("keyHash").is_none());
    assert!(created["revokedAt"].is_null());

    assert_eq!(
        app.keys
            .as_ref()
            .unwrap()
            .resolve(&plaintext)
            .await
            .unwrap(),
        Some(Grant {
            grade: 7,
            capability: Capability::Learn,
        })
    );
    assert!(key_is_accepted(&app, &plaintext).await);

    // Only the SHA-256 is stored: the row can be found by hashing the plaintext.
    let hash = keys::hash_key(&plaintext);
    let found: i64 = sqlx::query_scalar("SELECT count(*) FROM api_keys WHERE key_hash = $1")
        .bind(&hash)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(found, 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_revoked_key_stops_working_within_the_cache_window(pool: PgPool) {
    // Longer than TEST_TTL: the revoke and the second request must both land inside the window,
    // and 100 ms was too short on a busy machine running the whole gate.
    let window = Duration::from_secs(1);
    let app = app_with_store(pool.clone(), &[], Some(ADMIN), window);
    create_tenant(&app, "sekolah-a").await;
    let created = create_key(&app, "sekolah-a", 8, "ask").await;
    let plaintext = plaintext_of(&created);
    let id = created["id"].as_str().unwrap().to_owned();

    // A request caches the key in this instance.
    assert!(key_is_accepted(&app, &plaintext).await);

    // Revoked from elsewhere (a second instance, or a psql session), so this instance's cache is
    // not cleared: the window is what protects it.
    let elsewhere = KeyStore::from_pool(pool.clone());
    let revoked = elsewhere
        .revoke_key(id.parse().unwrap())
        .await
        .unwrap()
        .expect("the key exists");
    assert!(revoked.revoked_at.is_some());

    assert!(
        key_is_accepted(&app, &plaintext).await,
        "still inside the cache window"
    );
    tokio::time::sleep(window + Duration::from_millis(300)).await;
    let reply = send(
        &app,
        request(Method::GET, "/api/v1/mapel", Some(&plaintext), None),
    )
    .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.code(), "invalid_api_key");
    assert_eq!(
        app.keys
            .as_ref()
            .unwrap()
            .resolve(&plaintext)
            .await
            .unwrap(),
        None
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn a_revoke_through_the_admin_api_takes_effect_at_once(pool: PgPool) {
    let app = app_with_store(pool, &[], Some(ADMIN), TEST_TTL);
    create_tenant(&app, "sekolah-a").await;
    let created = create_key(&app, "sekolah-a", 9, "practice").await;
    let plaintext = plaintext_of(&created);
    let id = created["id"].as_str().unwrap();
    assert!(key_is_accepted(&app, &plaintext).await);

    let reply = admin(
        &app,
        Method::POST,
        &format!("/admin/v1/keys/{id}/revoke"),
        None,
    )
    .await;
    assert_eq!(reply.status, StatusCode::OK);
    assert!(!reply.body["revokedAt"].is_null());

    assert!(
        !key_is_accepted(&app, &plaintext).await,
        "this instance clears the cache entry when it revokes"
    );
}

#[sqlx::test(migrations = "./migrations")]
async fn an_environment_key_works_without_and_with_a_database(pool: PgPool) {
    let env_key = "7.ask-env-key";

    let without = app_without_database(&[(env_key, 7)], None);
    assert!(key_is_accepted(&without, env_key).await);
    let rejected = send(
        &without,
        request(Method::GET, "/api/v1/mapel", Some("nope"), None),
    )
    .await;
    assert_eq!(rejected.status, StatusCode::UNAUTHORIZED);

    let with = app_with_store(pool, &[(env_key, 7)], None, TEST_TTL);
    assert!(key_is_accepted(&with, env_key).await);
}

#[sqlx::test(migrations = "./migrations")]
async fn a_database_that_is_down_refuses_stored_keys_and_keeps_environment_keys(pool: PgPool) {
    let down = KeyStore::connect("postgres://postgres:postgres@127.0.0.1:1/postgres")
        .expect("the URL parses without connecting");
    let app = Arc::new(
        App::with_keys(config(&[("7.ask-env-key", 7)], None), Some(down))
            .expect("the engine builds"),
    );
    assert!(key_is_accepted(&app, "7.ask-env-key").await);

    // Well-formed, therefore worth a lookup, and the lookup fails closed.
    let stored = format!("bek_{}", "a".repeat(43));
    let reply = send(
        &app,
        request(Method::GET, "/api/v1/mapel", Some(&stored), None),
    )
    .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.code(), "invalid_api_key");

    // The next lookup fails without waiting for the database again.
    let started = std::time::Instant::now();
    let again = send(
        &app,
        request(Method::GET, "/api/v1/mapel", Some(&stored), None),
    )
    .await;
    assert_eq!(again.status, StatusCode::UNAUTHORIZED);
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "an outage costs one wait per backoff window, not one per request"
    );

    let _ = pool;
}

#[sqlx::test(migrations = "./migrations")]
async fn the_admin_routes_do_not_exist_without_an_admin_key(pool: PgPool) {
    let app = app_with_store(pool, &[], None, TEST_TTL);
    let reply = send(&app, request(Method::GET, "/admin/v1/tenants", None, None)).await;
    assert_eq!(
        reply.status,
        StatusCode::NOT_FOUND,
        "not mounted, not just refused"
    );
    let reply = admin(&app, Method::GET, "/admin/v1/tenants", None).await;
    assert_eq!(reply.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "./migrations")]
async fn the_admin_api_refuses_a_missing_or_wrong_secret(pool: PgPool) {
    let app = app_with_store(pool, &[], Some(ADMIN), TEST_TTL);

    let missing = send(&app, request(Method::GET, "/admin/v1/tenants", None, None)).await;
    assert_eq!(missing.status, StatusCode::UNAUTHORIZED);
    assert_eq!(missing.code(), "invalid_api_key");

    let wrong = send(
        &app,
        request(
            Method::GET,
            "/admin/v1/tenants",
            Some("admin-secret-admin-secret-9999"),
            None,
        ),
    )
    .await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong.code(), "invalid_api_key");

    // An admin token is not a client key: the versioned API still refuses it.
    let as_client = send(
        &app,
        request(Method::GET, "/api/v1/mapel", Some(ADMIN), None),
    )
    .await;
    assert_eq!(as_client.status, StatusCode::UNAUTHORIZED);

    let listed = admin(&app, Method::GET, "/admin/v1/tenants", None).await;
    assert_eq!(listed.status, StatusCode::OK);
}

#[tokio::test]
async fn the_admin_api_answers_503_without_a_database() {
    let app = app_without_database(&[], Some(ADMIN));
    let reply = admin(&app, Method::GET, "/admin/v1/tenants", None).await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(reply.code(), "unavailable");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_list_never_shows_the_hash_or_the_plaintext(pool: PgPool) {
    let app = app_with_store(pool, &[], Some(ADMIN), TEST_TTL);
    create_tenant(&app, "sekolah-a").await;
    let created = create_key(&app, "sekolah-a", 10, "ask").await;
    let plaintext = plaintext_of(&created);

    let reply = admin(&app, Method::GET, "/admin/v1/keys?tenant=sekolah-a", None).await;
    assert_eq!(reply.status, StatusCode::OK);
    let data = reply.body["data"].as_array().unwrap();
    assert_eq!(data.len(), 1);
    let row = &data[0];
    assert_eq!(row["tenantSlug"], "sekolah-a");
    assert_eq!(row["label"], "kelas");
    assert_eq!(row["grade"], 10);
    assert_eq!(row["capability"], "ask");
    assert_eq!(row["keyPrefix"].as_str().unwrap().len(), 8);
    assert!(row.get("keyHash").is_none());
    assert!(row.get("key").is_none());
    assert!(!reply.body.to_string().contains(&plaintext));
    assert!(reply.body["nextCursor"].is_null());
    for field in ["createdAt", "id", "label"] {
        assert!(row.get(field).is_some(), "{field} is part of the record");
    }
}

#[sqlx::test(migrations = "./migrations")]
async fn a_tenant_is_created_once_and_a_duplicate_is_a_conflict(pool: PgPool) {
    let app = app_with_store(pool, &[], Some(ADMIN), TEST_TTL);
    let tenant = create_tenant(&app, "sekolah-a").await;
    assert_eq!(tenant["slug"], "sekolah-a");
    assert_eq!(tenant["name"], "Sekolah A");
    let created_at = tenant["createdAt"].as_str().unwrap();
    assert!(created_at.ends_with('Z'), "UTC with a Z: {created_at}");
    assert_eq!(created_at.len(), 24, "three decimals: {created_at}");

    let duplicate = admin(
        &app,
        Method::POST,
        "/admin/v1/tenants",
        Some(json!({ "slug": "sekolah-a", "name": "Sekolah B" })),
    )
    .await;
    assert_eq!(duplicate.status, StatusCode::CONFLICT);
    assert_eq!(duplicate.code(), "conflict");

    let listed = admin(&app, Method::GET, "/admin/v1/tenants", None).await;
    assert_eq!(listed.status, StatusCode::OK);
    assert_eq!(listed.body["data"].as_array().unwrap().len(), 1);
}

#[sqlx::test(migrations = "./migrations")]
async fn an_unknown_tenant_or_key_answers_not_found(pool: PgPool) {
    let app = app_with_store(pool, &[], Some(ADMIN), TEST_TTL);
    create_tenant(&app, "sekolah-a").await;

    let key = admin(
        &app,
        Method::POST,
        "/admin/v1/keys",
        Some(json!({
            "tenantSlug": "sekolah-b",
            "label": "kelas",
            "grade": 7,
            "capability": "ask",
        })),
    )
    .await;
    assert_eq!(key.status, StatusCode::NOT_FOUND);
    assert_eq!(key.code(), "not_found");

    let filtered = admin(&app, Method::GET, "/admin/v1/keys?tenant=sekolah-b", None).await;
    assert_eq!(filtered.status, StatusCode::NOT_FOUND);

    let unknown_id = uuid::Uuid::now_v7();
    let revoked = admin(
        &app,
        Method::POST,
        &format!("/admin/v1/keys/{unknown_id}/revoke"),
        None,
    )
    .await;
    assert_eq!(revoked.status, StatusCode::NOT_FOUND);
    assert_eq!(revoked.code(), "not_found");
}

#[sqlx::test(migrations = "./migrations")]
async fn a_bad_request_names_what_is_wrong(pool: PgPool) {
    let app = app_with_store(pool, &[], Some(ADMIN), TEST_TTL);
    create_tenant(&app, "sekolah-a").await;

    for body in [
        json!({ "tenantSlug": "sekolah-a", "label": "x", "grade": 13, "capability": "ask" }),
        json!({ "tenantSlug": "sekolah-a", "label": "x", "grade": 0, "capability": "ask" }),
        json!({ "tenantSlug": "sekolah-a", "label": "x", "grade": 7, "capability": "admin" }),
        json!({ "tenantSlug": "sekolah-a", "label": "", "grade": 7, "capability": "ask" }),
        json!({ "tenantSlug": "sekolah-a", "label": "x", "grade": 7, "capability": "ask", "x": 1 }),
    ] {
        let reply = admin(&app, Method::POST, "/admin/v1/keys", Some(body.clone())).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(reply.code(), "invalid_request");
    }

    let negative_limit = admin(&app, Method::GET, "/admin/v1/keys?limit=-1", None).await;
    assert_eq!(negative_limit.status, StatusCode::BAD_REQUEST);
    let bad_cursor = admin(&app, Method::GET, "/admin/v1/keys?cursor=nope", None).await;
    assert_eq!(bad_cursor.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "./migrations")]
async fn keys_paginate_with_an_opaque_cursor(pool: PgPool) {
    let app = app_with_store(pool, &[], Some(ADMIN), TEST_TTL);
    create_tenant(&app, "sekolah-a").await;
    let mut issued = Vec::new();
    for _ in 0..3 {
        issued.push(create_key(&app, "sekolah-a", 7, "ask").await["id"].clone());
    }

    let first = admin(&app, Method::GET, "/admin/v1/keys?limit=2", None).await;
    assert_eq!(first.status, StatusCode::OK);
    assert_eq!(first.body["data"].as_array().unwrap().len(), 2);
    let cursor = first.body["nextCursor"].as_str().unwrap().to_owned();

    let second = admin(
        &app,
        Method::GET,
        &format!("/admin/v1/keys?limit=2&cursor={cursor}"),
        None,
    )
    .await;
    assert_eq!(second.status, StatusCode::OK);
    let data = second.body["data"].as_array().unwrap();
    assert_eq!(data.len(), 1);
    assert!(second.body["nextCursor"].is_null());

    let mut seen: Vec<Value> = first.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .chain(data.iter())
        .map(|row| row["id"].clone())
        .collect();
    seen.sort_by_key(|id| id.to_string());
    let mut expected = issued;
    expected.sort_by_key(|id| id.to_string());
    assert_eq!(seen, expected);
}

#[sqlx::test(migrations = "./migrations")]
async fn last_used_at_is_written_after_a_key_is_used(pool: PgPool) {
    let app = app_with_store(pool, &[], Some(ADMIN), TEST_TTL);
    create_tenant(&app, "sekolah-a").await;
    let created = create_key(&app, "sekolah-a", 7, "ask").await;
    let plaintext = plaintext_of(&created);
    assert!(created["lastUsedAt"].is_null());

    assert!(key_is_accepted(&app, &plaintext).await);

    // The write happens off the request path, so the test waits for it rather than assuming it.
    let mut last_used = Value::Null;
    for _ in 0..100 {
        let reply = admin(&app, Method::GET, "/admin/v1/keys?tenant=sekolah-a", None).await;
        last_used = reply.body["data"][0]["lastUsedAt"].clone();
        if !last_used.is_null() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(
        last_used.as_str().is_some_and(|at| at.ends_with('Z')),
        "lastUsedAt is written in the background: {last_used}"
    );
}

/// Whether `key` gets past authentication and capability on `path`. What the handler answers
/// after that (its dependencies are not running here) does not matter.
async fn passes_the_gate(app: &AppState, key: &str, path: &str) -> bool {
    let reply = send(app, request(Method::POST, path, Some(key), Some(json!({})))).await;
    assert_ne!(
        reply.status,
        StatusCode::UNAUTHORIZED,
        "{path}: the key itself is valid"
    );
    if reply.status == StatusCode::FORBIDDEN {
        assert_eq!(reply.body["error"]["code"], "capability_not_allowed");
        return false;
    }
    true
}

#[sqlx::test(migrations = "./migrations")]
async fn a_key_is_held_to_its_own_assistant(pool: PgPool) {
    let app = app_with_store(pool, &[], Some(ADMIN), TEST_TTL);
    create_tenant(&app, "sekolah-a").await;
    let ask = plaintext_of(&create_key(&app, "sekolah-a", 7, "ask").await);
    let learn = plaintext_of(&create_key(&app, "sekolah-a", 7, "learn").await);
    let practice = plaintext_of(&create_key(&app, "sekolah-a", 7, "practice").await);
    const CHAT: &str = "/api/v1/chat/completions";
    const GENERATE: &str = "/api/v1/practice/generate";
    const GRADE: &str = "/api/v1/practice/grade";

    assert!(passes_the_gate(&app, &ask, CHAT).await);
    assert!(passes_the_gate(&app, &learn, CHAT).await);
    assert!(!passes_the_gate(&app, &practice, CHAT).await);
    for path in [GENERATE, GRADE] {
        assert!(passes_the_gate(&app, &practice, path).await);
        assert!(!passes_the_gate(&app, &ask, path).await);
        assert!(!passes_the_gate(&app, &learn, path).await);
    }
    // Every assistant lists the books it works from.
    for key in [&ask, &learn, &practice] {
        assert!(key_is_accepted(&app, key).await);
    }

    // An environment key carries its assistant too: `7.practice=...` cannot chat.
    let mut config = config(&[], None);
    config.client_keys = belajar_engine::config::parse_client_keys("7.practice=env-p, 7.ask=env-a")
        .expect("valid keys");
    let env_app: AppState = Arc::new(App::new(config).expect("the engine builds"));
    assert!(!passes_the_gate(&env_app, "env-p", CHAT).await);
    assert!(passes_the_gate(&env_app, "env-p", GENERATE).await);
    assert!(passes_the_gate(&env_app, "env-a", CHAT).await);
    assert!(!passes_the_gate(&env_app, "env-a", GRADE).await);
}
