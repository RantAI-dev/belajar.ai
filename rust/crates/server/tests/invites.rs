//! Teacher invitations over HTTP: an admin makes one, a teacher redeems it for their own account,
//! and a used, revoked or wrong code never makes a second.
#![allow(clippy::unwrap_used, reason = "tests")]
#![allow(clippy::expect_used, reason = "tests")]
#![allow(clippy::indexing_slicing, reason = "tests")]

mod support;

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use support::{PASSWORD, TestApp, setup_superadmin};

fn signup(code: &str, username: &str) -> Value {
    json!({
        "code": code, "username": username, "nickname": "Bu Ani",
        "email": format!("{username}@example.com"), "grade": 8, "password": PASSWORD,
    })
}

async fn invite(app: &TestApp, admin: &str, note: &str) -> (String, String) {
    let res = app
        .post("/v1/admin/invites", json!({ "note": note }), Some(admin))
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    assert_eq!(res.body["invite"]["status"], "pending");
    (
        res.body["invite"]["id"].as_str().unwrap().to_owned(),
        res.body["code"].as_str().unwrap().to_owned(),
    )
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_invited_teacher_makes_their_own_account_once(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (owner, _) = setup_superadmin(&app, &pool).await;
    let (invite_id, code) = invite(&app, &owner, "Bu Ani, SMPN 3").await;

    // Typed any way, it works once and signs the teacher in.
    let typed = code.replace('-', "").to_lowercase();
    let res = app
        .post("/v1/auth/teacher-signup", signup(&typed, "bu.ani"), None)
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    assert_eq!(res.body["role"], "teacher");
    assert_eq!(res.body["grade"], 8);
    let session = res.cookie().unwrap();
    let classes = app.get("/v1/teacher/classes", Some(&session)).await;
    assert_eq!(classes.status, StatusCode::OK);

    let again = app
        .post("/v1/auth/teacher-signup", signup(&code, "pak.budi"), None)
        .await;
    assert_eq!(again.status, StatusCode::UNAUTHORIZED);
    assert_eq!(again.body["error"]["code"], "unauthenticated");

    let list = app.get("/v1/admin/invites", Some(&owner)).await;
    assert_eq!(list.status, StatusCode::OK);
    let row = &list.body["data"][0];
    assert_eq!(row["id"], invite_id.as_str());
    assert_eq!(row["status"], "used");
    assert_eq!(row["usedBy"], "bu.ani");
    assert_eq!(row["note"], "Bu Ani, SMPN 3");
    assert!(row.get("code").is_none(), "the code is never listed");

    let revoke = app
        .post(
            &format!("/v1/admin/invites/{invite_id}/revoke"),
            json!({}),
            Some(&owner),
        )
        .await;
    assert_eq!(revoke.status, StatusCode::CONFLICT);

    let audit = app.get("/v1/admin/audit", Some(&owner)).await;
    let actions: Vec<&str> = audit.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["action"].as_str())
        .collect();
    assert!(actions.contains(&"invite.created"));
    assert!(actions.contains(&"invite.used"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_taken_name_keeps_the_code_and_a_revoked_or_expired_code_makes_nothing(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (owner, _) = setup_superadmin(&app, &pool).await;
    app.student("rani").await;
    let (_, code) = invite(&app, &owner, "").await;

    let taken = app
        .post("/v1/auth/teacher-signup", signup(&code, "rani"), None)
        .await;
    assert_eq!(taken.status, StatusCode::CONFLICT, "{}", taken.text);
    let retry = app
        .post("/v1/auth/teacher-signup", signup(&code, "bu.rani"), None)
        .await;
    assert_eq!(
        retry.status,
        StatusCode::CREATED,
        "the code survived: {}",
        retry.text
    );

    let (revoked_id, revoked) = invite(&app, &owner, "salah kirim").await;
    let res = app
        .post(
            &format!("/v1/admin/invites/{revoked_id}/revoke"),
            json!({}),
            Some(&owner),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["status"], "revoked");
    let res = app
        .post(
            "/v1/auth/teacher-signup",
            signup(&revoked, "pak.dodi"),
            None,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);

    let (expired_id, expired) = invite(&app, &owner, "lama").await;
    sqlx::query(
        "UPDATE teacher_invites SET expires_at = now() - interval '1 minute' WHERE id = $1::uuid",
    )
    .bind(&expired_id)
    .execute(&pool)
    .await
    .unwrap();
    let res = app
        .post(
            "/v1/auth/teacher-signup",
            signup(&expired, "pak.dodi"),
            None,
        )
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let list = app.get("/v1/admin/invites", Some(&owner)).await;
    assert_eq!(list.body["data"][0]["status"], "expired");

    let teachers: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE role = 'teacher'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(teachers, 1);

    // Only admins make or read invitations.
    let student = app.student("budi").await;
    let res = app
        .post("/v1/admin/invites", json!({ "note": "x" }), Some(&student))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app.get("/v1/admin/invites", Some(&student)).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
}
