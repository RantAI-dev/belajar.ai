//! Accounts over HTTP: the four roles, first-run setup, one-time codes and the admin API. The
//! store's transactions are covered in `belajar-store-pg`'s tests; these drive the router.
#![allow(clippy::unwrap_used, reason = "tests")]
#![allow(clippy::expect_used, reason = "tests")]
#![allow(clippy::indexing_slicing, reason = "tests")]

mod support;

use axum::http::StatusCode;
use belajar_store_pg::Db;
use serde_json::{Value, json};
use sqlx::PgPool;
use support::{TestApp, TestResponse};

const PASSWORD: &str = "rahasia-123";

/// Runs the startup step the real binary runs, and returns the one-time token it would log.
async fn bootstrap_token(pool: &PgPool) -> String {
    let db = Db::from_pool(pool.clone());
    belajar_server::bootstrap::ensure_bootstrap_token(&db)
        .await
        .expect("the token is written on a fresh database")
        .expect("no superadmin exists yet")
}

fn setup_body(token: &str) -> Value {
    json!({
        "setupToken": token,
        "username": "owner",
        "email": "Owner@Example.com",
        "nickname": "Pemilik",
        "password": PASSWORD,
    })
}

/// Creates the first superadmin and returns its session cookie and id.
async fn setup_superadmin(app: &TestApp, pool: &PgPool) -> (String, String) {
    let token = bootstrap_token(pool).await;
    let res = app.post("/v1/setup", setup_body(&token), None).await;
    assert_eq!(res.status, StatusCode::CREATED, "setup: {}", res.text);
    let cookie = res.cookie().expect("setup signs the superadmin in");
    let id = res.body["id"].as_str().unwrap().to_owned();
    (cookie, id)
}

struct Created {
    id: String,
    code: String,
}

/// One `audit_log` row, flattened to text where the test compares it.
#[derive(sqlx::FromRow)]
struct AuditRow {
    actor_id: Option<String>,
    action: String,
    target_user_id: Option<uuid::Uuid>,
    detail: String,
    request_id: Option<String>,
}

/// `POST /v1/admin/users` as `cookie`, asserting the account was created.
async fn create_account(
    app: &TestApp,
    cookie: &str,
    role: &str,
    username: &str,
    email: Option<&str>,
) -> Created {
    let mut body = json!({
        "role": role,
        "username": username,
        "nickname": username,
        "grade": 7,
    });
    if let Some(email) = email {
        body["email"] = json!(email);
    }
    let res = app.post("/v1/admin/users", body, Some(cookie)).await;
    assert_eq!(
        res.status,
        StatusCode::CREATED,
        "create {username}: {}",
        res.text
    );
    Created {
        id: res.body["user"]["id"].as_str().unwrap().to_owned(),
        code: res.body["code"].as_str().unwrap().to_owned(),
    }
}

async fn activate(app: &TestApp, username: &str, code: &str) -> TestResponse {
    app.post(
        "/v1/auth/activate",
        json!({ "username": username, "code": code, "newPassword": PASSWORD }),
        None,
    )
    .await
}

async fn login(app: &TestApp, identifier: &str, password: &str) -> TestResponse {
    app.post(
        "/v1/auth/login",
        json!({ "username": identifier, "password": password }),
        None,
    )
    .await
}

#[sqlx::test(migrations = "../../migrations")]
async fn setup_is_needed_until_the_first_superadmin_exists(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;

    let needed = app.get("/v1/setup", None).await;
    assert_eq!(needed.status, StatusCode::OK);
    assert_eq!(needed.body["needed"], true);

    let token = bootstrap_token(&pool).await;
    let res = app.post("/v1/setup", setup_body(&token), None).await;
    assert_eq!(res.status, StatusCode::CREATED, "setup: {}", res.text);
    let cookie = res.cookie().expect("setup signs the superadmin in");
    let me = app.get("/v1/me", Some(&cookie)).await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["role"], "superadmin");
    assert_eq!(me.body["status"], "active");
    assert_eq!(me.body["mustChangePassword"], false);
    assert_eq!(me.body["email"], Value::Null, "email is not on /v1/me yet");

    // A superadmin exists: both endpoints are 404 for good, even with the token that just worked.
    assert_eq!(
        app.get("/v1/setup", None).await.status,
        StatusCode::NOT_FOUND
    );
    let again = app.post("/v1/setup", setup_body(&token), None).await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);
    assert_eq!(again.body["error"]["code"], "not_found");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_wrong_setup_token_is_rejected_and_setup_stays_open(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let _real = bootstrap_token(&pool).await;

    let res = app
        .post("/v1/setup", setup_body("AAAA-BBBB-CCCC-DDDD"), None)
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.body["error"]["code"], "unauthenticated");
    assert!(res.cookie().is_none());
    assert_eq!(
        app.get("/v1/setup", None).await.status,
        StatusCode::OK,
        "a failed attempt does not close setup"
    );

    // The stored token still works after the rejected one.
    let token = bootstrap_token(&pool).await;
    let ok = app.post("/v1/setup", setup_body(&token), None).await;
    assert_eq!(ok.status, StatusCode::CREATED);
}

#[sqlx::test(migrations = "../../migrations")]
async fn two_setups_at_once_have_exactly_one_winner(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let token = bootstrap_token(&pool).await;
    let body = setup_body(&token);

    let (first, second) = tokio::join!(
        app.post("/v1/setup", body.clone(), None),
        app.post("/v1/setup", body, None),
    );
    let statuses = [first.status, second.status];
    assert_eq!(
        statuses
            .iter()
            .filter(|status| **status == StatusCode::CREATED)
            .count(),
        1,
        "exactly one call creates the superadmin: {statuses:?}"
    );
    for status in statuses {
        assert!(
            status == StatusCode::CREATED
                || status == StatusCode::UNAUTHORIZED
                || status == StatusCode::NOT_FOUND,
            "the loser answers 401 or 404, not {status}"
        );
    }
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE role = 'superadmin'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_admin_created_student_activates_and_signs_in(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (owner, _) = setup_superadmin(&app, &pool).await;

    // A superadmin creates an admin, who activates with the code and is signed in by it.
    let admin = create_account(&app, &owner, "admin", "kepala", Some("Kepala@Example.com")).await;
    let activated = activate(&app, "kepala", &admin.code).await;
    assert_eq!(activated.status, StatusCode::OK, "{}", activated.text);
    assert_eq!(activated.body["role"], "admin");
    let admin_cookie = activated.cookie().expect("activation signs in");

    // The admin creates a pending student and hands over the code.
    let student = create_account(
        &app,
        &admin_cookie,
        "student",
        "budi",
        Some("Budi@Example.com"),
    )
    .await;
    let pending = app.get("/v1/me", None).await;
    assert_eq!(pending.status, StatusCode::UNAUTHORIZED);
    let pending_login = login(&app, "budi", PASSWORD).await;
    assert_eq!(
        pending_login.status,
        StatusCode::UNAUTHORIZED,
        "a pending account answers like a wrong password"
    );
    assert_eq!(pending_login.body["error"]["code"], "unauthenticated");

    // The code works in lower case and without the dash, and signs the student in.
    let loose = student.code.to_lowercase().replace('-', "");
    let activated = activate(&app, "Budi", &loose).await;
    assert_eq!(activated.status, StatusCode::OK, "{}", activated.text);
    assert_eq!(activated.body["status"], "active");
    assert_eq!(activated.body["role"], "student");
    assert!(activated.cookie().is_some());

    // The same code can never be used twice.
    let reused = activate(&app, "budi", &student.code).await;
    assert_eq!(reused.status, StatusCode::UNAUTHORIZED);

    // Login by username and by email, in any case.
    assert_eq!(login(&app, "budi", PASSWORD).await.status, StatusCode::OK);
    let by_email = login(&app, "BUDI@EXAMPLE.COM", PASSWORD).await;
    assert_eq!(by_email.status, StatusCode::OK, "login by email");
    assert_eq!(by_email.body["email"], Value::Null);
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_expired_or_foreign_code_is_refused(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (owner, _) = setup_superadmin(&app, &pool).await;
    let budi = create_account(&app, &owner, "student", "budi", None).await;
    let siti = create_account(&app, &owner, "student", "siti", None).await;

    // Someone else's code does not unlock budi.
    let foreign = activate(&app, "budi", &siti.code).await;
    assert_eq!(foreign.status, StatusCode::UNAUTHORIZED);
    assert_eq!(foreign.body["error"]["code"], "unauthenticated");

    // An expired code is the same answer.
    sqlx::query("UPDATE setup_codes SET expires_at = now() - interval '1 hour' WHERE user_id = $1")
        .bind(uuid::Uuid::parse_str(&budi.id).unwrap())
        .execute(&pool)
        .await
        .unwrap();
    let expired = activate(&app, "budi", &budi.code).await;
    assert_eq!(expired.status, StatusCode::UNAUTHORIZED);
    assert_eq!(expired.body["error"]["code"], "unauthenticated");

    // And an unknown username is indistinguishable from both.
    let unknown = activate(&app, "tidak-ada", &budi.code).await;
    assert_eq!(unknown.status, StatusCode::UNAUTHORIZED);
    assert_eq!(unknown.body["error"]["code"], "unauthenticated");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_admin_cannot_create_an_admin_but_a_superadmin_can(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (owner, _) = setup_superadmin(&app, &pool).await;
    let admin = create_account(&app, &owner, "admin", "kepala", None).await;
    let admin_cookie = activate(&app, "kepala", &admin.code)
        .await
        .cookie()
        .unwrap();

    for role in ["admin", "superadmin"] {
        let res = app
            .post(
                "/v1/admin/users",
                json!({ "role": role, "username": "naik", "nickname": "Naik", "grade": 7 }),
                Some(&admin_cookie),
            )
            .await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "admin creating {role}");
        assert_eq!(res.body["error"]["code"], "permission_denied");
    }
    // Students and teachers stay within an admin's reach.
    create_account(&app, &admin_cookie, "teacher", "bu_guru", None).await;
    create_account(&app, &admin_cookie, "student", "murid", None).await;

    // A superadmin may create either.
    create_account(&app, &owner, "admin", "admin_dua", None).await;
    create_account(&app, &owner, "superadmin", "super_dua", None).await;
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_admin_cannot_touch_a_superadmin_and_missing_ids_are_not_found(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (owner, owner_id) = setup_superadmin(&app, &pool).await;
    let admin = create_account(&app, &owner, "admin", "kepala", None).await;
    let admin_cookie = activate(&app, "kepala", &admin.code)
        .await
        .cookie()
        .unwrap();
    let student = create_account(&app, &admin_cookie, "student", "budi", None).await;

    let res = app
        .patch(
            &format!("/v1/admin/users/{owner_id}"),
            json!({ "nickname": "Bukan" }),
            Some(&admin_cookie),
        )
        .await;
    assert_eq!(
        res.status,
        StatusCode::FORBIDDEN,
        "admin touching a superadmin"
    );
    assert_eq!(res.body["error"]["code"], "permission_denied");

    let res = app
        .patch(
            &format!("/v1/admin/users/{}", student.id),
            json!({ "role": "admin" }),
            Some(&admin_cookie),
        )
        .await;
    assert_eq!(
        res.status,
        StatusCode::FORBIDDEN,
        "admin promoting to admin"
    );

    let ok = app
        .patch(
            &format!("/v1/admin/users/{}", student.id),
            json!({ "nickname": "Budi Kecil", "email": "new@example.com" }),
            Some(&admin_cookie),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK);
    assert_eq!(ok.body["nickname"], "Budi Kecil");
    assert_eq!(ok.body["email"], "new@example.com");

    let missing = app
        .patch(
            &format!("/v1/admin/users/{}", uuid::Uuid::now_v7()),
            json!({ "nickname": "Siapa" }),
            Some(&admin_cookie),
        )
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);
    assert_eq!(missing.body["error"]["code"], "not_found");
}

#[sqlx::test(migrations = "../../migrations")]
async fn nobody_changes_their_own_role_or_status(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (owner, owner_id) = setup_superadmin(&app, &pool).await;

    for body in [
        json!({ "role": "teacher" }),
        json!({ "status": "disabled" }),
    ] {
        let res = app
            .patch(&format!("/v1/admin/users/{owner_id}"), body, Some(&owner))
            .await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{}", res.text);
        assert_eq!(res.body["error"]["code"], "permission_denied");
    }
    // A superadmin may still edit its own profile.
    let ok = app
        .patch(
            &format!("/v1/admin/users/{owner_id}"),
            json!({ "nickname": "Pemilik Baru" }),
            Some(&owner),
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK);
    assert_eq!(ok.body["nickname"], "Pemilik Baru");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_superadmin_can_demote_another_but_not_the_last_one(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (owner, owner_id) = setup_superadmin(&app, &pool).await;
    let second = create_account(&app, &owner, "superadmin", "dua", None).await;
    activate(&app, "dua", &second.code).await;

    // Two active superadmins: demoting one is allowed.
    let res = app
        .patch(
            &format!("/v1/admin/users/{}", second.id),
            json!({ "role": "admin" }),
            Some(&owner),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["role"], "admin");

    // The last one cannot remove itself; the self rule answers before the count is even read.
    let res = app
        .patch(
            &format!("/v1/admin/users/{owner_id}"),
            json!({ "status": "disabled" }),
            Some(&owner),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let me = app.get("/v1/me", Some(&owner)).await;
    assert_eq!(me.body["status"], "active");
}

#[sqlx::test(migrations = "../../migrations")]
async fn disabling_an_account_ends_its_session_and_login_looks_like_a_wrong_password(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (owner, _) = setup_superadmin(&app, &pool).await;
    let student_cookie = app.student("budi").await;
    let me = app.get("/v1/me", Some(&student_cookie)).await;
    let student_id = me.body["id"].as_str().unwrap().to_owned();

    let res = app
        .patch(
            &format!("/v1/admin/users/{student_id}"),
            json!({ "status": "disabled" }),
            Some(&owner),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["status"], "disabled");

    let ended = app.get("/v1/me", Some(&student_cookie)).await;
    assert_eq!(ended.status, StatusCode::UNAUTHORIZED);

    let right_password = login(&app, "budi", PASSWORD).await;
    let wrong_password = login(&app, "budi", "salah-sekali").await;
    assert_eq!(right_password.status, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong_password.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        right_password.body["error"]["code"],
        wrong_password.body["error"]["code"]
    );
    assert_eq!(
        right_password.body["error"]["message"],
        wrong_password.body["error"]["message"]
    );
    assert!(right_password.cookie().is_none());
}

#[sqlx::test(migrations = "../../migrations")]
async fn must_change_password_blocks_every_other_route_until_it_changes(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let cookie = app.student("budi").await;
    sqlx::query("UPDATE users SET must_change_password = true WHERE username = 'budi'")
        .execute(&pool)
        .await
        .unwrap();

    let me = app.get("/v1/me", Some(&cookie)).await;
    assert_eq!(me.status, StatusCode::OK, "seeing yourself is allowed");
    assert_eq!(me.body["mustChangePassword"], true);

    for res in [
        app.get("/v1/home", Some(&cookie)).await,
        app.patch("/v1/me", json!({ "nickname": "Budi Kecil" }), Some(&cookie))
            .await,
    ] {
        assert_eq!(res.status, StatusCode::FORBIDDEN);
        assert_eq!(res.body["error"]["code"], "password_change_required");
    }

    // The one write that is allowed: changing the password.
    let changed = app
        .post(
            "/v1/auth/password",
            json!({ "currentPassword": PASSWORD, "newPassword": "baru-sekali-1" }),
            Some(&cookie),
        )
        .await;
    assert_eq!(changed.status, StatusCode::NO_CONTENT, "{}", changed.text);
    let after = app.get("/v1/me", Some(&cookie)).await;
    assert_eq!(after.body["mustChangePassword"], false);
    assert_eq!(
        app.get("/v1/home", Some(&cookie)).await.status,
        StatusCode::OK
    );

    // Logging out stays possible while the flag is on.
    let again = app.student("siti").await;
    sqlx::query("UPDATE users SET must_change_password = true WHERE username = 'siti'")
        .execute(&pool)
        .await
        .unwrap();
    let res = app.post("/v1/auth/logout", json!({}), Some(&again)).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_student_gets_permission_denied_and_only_a_superadmin_reads_the_audit(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let student = app.student("budi").await;
    for path in ["/v1/admin/users", "/v1/admin/audit"] {
        let res = app.get(path, Some(&student)).await;
        assert_eq!(res.status, StatusCode::FORBIDDEN, "{path}");
        assert_eq!(res.body["error"]["code"], "permission_denied");
    }
    let res = app
        .post(
            "/v1/admin/users",
            json!({ "role": "student", "username": "baru", "nickname": "Baru", "grade": 7 }),
            Some(&student),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    let (owner, _) = setup_superadmin(&app, &pool).await;
    let admin = create_account(&app, &owner, "admin", "kepala", None).await;
    let admin_cookie = activate(&app, "kepala", &admin.code)
        .await
        .cookie()
        .unwrap();
    assert_eq!(
        app.get("/v1/admin/audit", Some(&admin_cookie)).await.status,
        StatusCode::FORBIDDEN,
        "the audit trail is superadmin-only"
    );
    let audit = app.get("/v1/admin/audit", Some(&owner)).await;
    assert_eq!(audit.status, StatusCode::OK);
    assert!(audit.body["data"].is_array());
}

#[sqlx::test(migrations = "../../migrations")]
async fn every_admin_change_writes_an_audit_row_without_codes_or_passwords(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (owner, owner_id) = setup_superadmin(&app, &pool).await;
    let student = create_account(&app, &owner, "student", "budi", None).await;
    let issued = app
        .post(
            &format!("/v1/admin/users/{}/codes", student.id),
            json!({}),
            Some(&owner),
        )
        .await;
    assert_eq!(issued.status, StatusCode::CREATED);
    let reset_code = issued.body["code"].as_str().unwrap().to_owned();
    assert_eq!(issued.body["purpose"], "activate");
    app.patch(
        &format!("/v1/admin/users/{}", student.id),
        json!({ "nickname": "Budi K" }),
        Some(&owner),
    )
    .await;

    let rows: Vec<AuditRow> = sqlx::query_as(
        "SELECT actor_id::text AS actor_id, action, target_user_id, detail::text AS detail, \
             request_id FROM audit_log ORDER BY created_at, id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let actions: Vec<&str> = rows.iter().map(|row| row.action.as_str()).collect();
    for expected in [
        "setup.completed",
        "user.created",
        "user.code_issued",
        "user.updated",
    ] {
        assert!(
            actions.contains(&expected),
            "audit lacks {expected}: {actions:?}"
        );
    }
    for row in &rows {
        assert!(
            row.request_id.is_some(),
            "every admin row names its request"
        );
        assert!(
            !row.detail.contains(&reset_code) && !row.detail.contains(&student.code),
            "an audit detail holds a code: {}",
            row.detail
        );
        assert!(
            !row.detail.to_lowercase().contains("password"),
            "{}",
            row.detail
        );
        if row.actor_id.is_some() {
            assert!(row.target_user_id.is_some());
        }
    }
    // The setup row has no actor, and every later one names the superadmin who acted.
    let setup_row = rows
        .iter()
        .find(|row| row.action == "setup.completed")
        .unwrap();
    assert!(
        setup_row.actor_id.is_none(),
        "nobody acted: the operator had no account"
    );
    assert_eq!(
        setup_row.target_user_id.map(|id| id.to_string()).as_deref(),
        Some(owner_id.as_str()),
        "the row names the superadmin it created"
    );
    let created = rows
        .iter()
        .find(|row| row.action == "user.created")
        .unwrap();
    assert_eq!(created.actor_id.as_deref(), Some(owner_id.as_str()));
    assert_eq!(
        created.target_user_id.map(|id| id.to_string()).as_deref(),
        Some(student.id.as_str())
    );

    // The superadmin reads the same rows through the API, camelCased.
    let audit = app.get("/v1/admin/audit", Some(&owner)).await;
    assert_eq!(audit.status, StatusCode::OK);
    assert!(!audit.body["data"].as_array().unwrap().is_empty());
    assert!(audit.body["data"][0].get("createdAt").is_some());
    assert!(audit.body["data"][0].get("requestId").is_some());
    // Each row names its people, so the page shows "@owner", not an id.
    let entries = audit.body["data"].as_array().unwrap();
    let created = entries
        .iter()
        .find(|row| row["action"] == "user.created")
        .unwrap();
    assert_eq!(created["actorUsername"], "owner");
    assert_eq!(created["targetUsername"], "budi");
    let setup = entries
        .iter()
        .find(|row| row["action"] == "setup.completed")
        .unwrap();
    assert!(setup["actorUsername"].is_null());
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_admin_list_searches_filters_and_paginates(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (owner, _) = setup_superadmin(&app, &pool).await;
    for (username, email) in [
        ("budi", Some("budi@example.com")),
        ("siti", Some("siti@example.com")),
        ("joko", None),
    ] {
        create_account(&app, &owner, "student", username, email).await;
    }

    let all = app.get("/v1/admin/users?limit=2", Some(&owner)).await;
    assert_eq!(all.status, StatusCode::OK);
    assert_eq!(all.body["data"].as_array().unwrap().len(), 2);
    let next = all.body["nextCursor"]
        .as_str()
        .expect("a second page exists");
    let second_page = app
        .get(
            &format!("/v1/admin/users?limit=2&cursor={next}"),
            Some(&owner),
        )
        .await;
    assert_eq!(second_page.status, StatusCode::OK);
    assert_eq!(second_page.body["data"].as_array().unwrap().len(), 2);

    let search = app.get("/v1/admin/users?q=siti", Some(&owner)).await;
    assert_eq!(search.body["data"].as_array().unwrap().len(), 1);
    assert_eq!(search.body["data"][0]["username"], "siti");

    let by_email = app
        .get("/v1/admin/users?q=BUDI@EXAMPLE.COM", Some(&owner))
        .await;
    assert_eq!(by_email.body["data"].as_array().unwrap().len(), 1);

    let pending = app
        .get("/v1/admin/users?status=pending_setup", Some(&owner))
        .await;
    assert_eq!(pending.body["data"].as_array().unwrap().len(), 3);
    let admins = app
        .get("/v1/admin/users?role=superadmin", Some(&owner))
        .await;
    assert_eq!(admins.body["data"].as_array().unwrap().len(), 1);

    let bad = app.get("/v1/admin/users?role=owner", Some(&owner)).await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    assert_eq!(bad.body["error"]["code"], "invalid_request");
}
