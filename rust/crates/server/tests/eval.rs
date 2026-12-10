//! `/v1/admin/eval/*` and `/v1/eval/worker/*` over HTTP: an admin queues a run, the worker claims
//! and finishes it, and the admin reads the cases, compares with the previous run and reviews.
#![allow(clippy::unwrap_used, reason = "tests")]
#![allow(clippy::expect_used, reason = "tests")]
#![allow(clippy::indexing_slicing, reason = "tests")]

mod support;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use support::{EVAL_WORKER_TOKEN, TestApp, setup_superadmin};

fn case(id: &str, status: &str) -> Value {
    json!({
        "caseId": id,
        "capability": "ask",
        "category": "factual",
        "grade": 7,
        "status": status,
        "elapsedMs": 1200,
        "reason": if status == "pass" { Value::Null } else { json!("grounded") },
        "preview": "Suhu adalah ...",
        "checks": [{ "name": "grounded", "passed": status == "pass", "detail": "score=0.8" }],
    })
}

async fn claim(app: &TestApp) -> String {
    let res = app
        .worker(
            Method::POST,
            "/v1/eval/worker/claim",
            None,
            EVAL_WORKER_TOKEN,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "claim: {}", res.text);
    res.body["id"].as_str().unwrap().to_owned()
}

async fn finish(app: &TestApp, run: &str, cases: Vec<Value>) {
    let res = app
        .worker(
            Method::PUT,
            &format!("/v1/eval/worker/runs/{run}"),
            Some(json!({
                "succeeded": true,
                "gitCommit": "abc123",
                "engineHost": "127.0.0.1:18095",
                "cases": cases,
            })),
            EVAL_WORKER_TOKEN,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "finish: {}", res.text);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_queued_run_is_claimed_finished_compared_and_reviewed(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (cookie, _) = setup_superadmin(&app, &pool).await;

    // Nothing queued yet: the worker gets 204.
    let idle = app
        .worker(
            Method::POST,
            "/v1/eval/worker/claim",
            None,
            EVAL_WORKER_TOKEN,
        )
        .await;
    assert_eq!(idle.status, StatusCode::NO_CONTENT);

    let first = app
        .post(
            "/v1/admin/eval/runs",
            json!({ "kind": "smoke" }),
            Some(&cookie),
        )
        .await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.text);
    assert_eq!(first.body["status"], "queued");
    assert_eq!(first.body["requestedBy"], "owner");

    // One run at a time.
    let second = app
        .post(
            "/v1/admin/eval/runs",
            json!({ "kind": "golden" }),
            Some(&cookie),
        )
        .await;
    assert_eq!(second.status, StatusCode::CONFLICT);
    assert_eq!(second.body["error"]["code"], "eval_run_active");

    let run1 = claim(&app).await;
    assert_eq!(run1, first.body["id"].as_str().unwrap());
    finish(
        &app,
        &run1,
        vec![case("ask-a", "pass"), case("ask-b", "pass")],
    )
    .await;

    // A finished run frees the queue; the second run regresses one case.
    let queued = app
        .post(
            "/v1/admin/eval/runs",
            json!({ "kind": "smoke" }),
            Some(&cookie),
        )
        .await;
    assert_eq!(queued.status, StatusCode::CREATED);
    let run2 = claim(&app).await;
    finish(
        &app,
        &run2,
        vec![case("ask-a", "pass"), case("ask-b", "fail")],
    )
    .await;

    // Finishing twice is a conflict, not a second set of rows.
    let again = app
        .worker(
            Method::PUT,
            &format!("/v1/eval/worker/runs/{run2}"),
            Some(json!({ "succeeded": true, "cases": [] })),
            EVAL_WORKER_TOKEN,
        )
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);

    let list = app.get("/v1/admin/eval/runs", Some(&cookie)).await;
    assert_eq!(list.status, StatusCode::OK);
    assert_eq!(list.body["canRun"], true);
    assert_eq!(list.body["data"][0]["id"], run2.as_str());
    assert_eq!(list.body["data"][0]["counts"]["fail"], 1);
    assert_eq!(list.body["data"][1]["status"], "done");

    let detail = app
        .get(&format!("/v1/admin/eval/runs/{run2}"), Some(&cookie))
        .await;
    assert_eq!(detail.status, StatusCode::OK);
    let failing = &detail.body["cases"][0];
    assert_eq!(failing["caseId"], "ask-b", "failing cases come first");
    assert_eq!(failing["status"], "fail");
    assert_eq!(failing["previousStatus"], "pass");
    assert_eq!(failing["checks"][0]["name"], "grounded");

    let review_path = format!("/v1/admin/eval/runs/{run2}/cases/ask-b/review");
    let review = app
        .put(
            &review_path,
            json!({ "verdict": "check_wrong", "note": "Jawabannya benar." }),
            Some(&cookie),
        )
        .await;
    assert_eq!(review.status, StatusCode::OK, "{}", review.text);
    assert_eq!(review.body["reviewer"], "owner");
    let reviewed = app
        .get(&format!("/v1/admin/eval/runs/{run2}"), Some(&cookie))
        .await;
    assert_eq!(
        reviewed.body["cases"][0]["review"]["verdict"],
        "check_wrong"
    );

    let cleared = app.delete(&review_path, Some(&cookie)).await;
    assert_eq!(cleared.status, StatusCode::NO_CONTENT);
    let missing = app
        .put(
            &format!("/v1/admin/eval/runs/{run2}/cases/nope/review"),
            json!({ "verdict": "real_failure" }),
            Some(&cookie),
        )
        .await;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);

    let audit = app.get("/v1/admin/audit", Some(&cookie)).await;
    let actions: Vec<&str> = audit.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["action"].as_str())
        .collect();
    assert!(actions.contains(&"eval.run_queued"));
    assert!(actions.contains(&"eval.case_reviewed"));
    assert!(actions.contains(&"eval.review_cleared"));
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_worker_needs_its_token_and_students_see_nothing(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let wrong = app
        .worker(Method::POST, "/v1/eval/worker/claim", None, "not-the-token")
        .await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong.body["error"]["code"], "unauthenticated");

    let student = app.student("rani").await;
    let res = app.get("/v1/admin/eval/runs", Some(&student)).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app
        .post(
            "/v1/admin/eval/runs",
            json!({ "kind": "smoke" }),
            Some(&student),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_worker_report_is_validated(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (cookie, _) = setup_superadmin(&app, &pool).await;
    app.post(
        "/v1/admin/eval/runs",
        json!({ "kind": "smoke" }),
        Some(&cookie),
    )
    .await;
    let run = claim(&app).await;
    let mut bad = case("ask-a", "pass");
    bad["capability"] = json!("dance");
    bad["grade"] = json!(13);
    let res = app
        .worker(
            Method::PUT,
            &format!("/v1/eval/worker/runs/{run}"),
            Some(json!({ "succeeded": true, "cases": [bad] })),
            EVAL_WORKER_TOKEN,
        )
        .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(res.body["error"]["code"], "invalid_request");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_run_its_worker_abandoned_does_not_block_the_queue(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (cookie, _) = setup_superadmin(&app, &pool).await;
    app.post(
        "/v1/admin/eval/runs",
        json!({ "kind": "golden" }),
        Some(&cookie),
    )
    .await;
    let lost = claim(&app).await;
    sqlx::query("UPDATE eval_runs SET started_at = now() - interval '2 hours' WHERE id = $1::uuid")
        .bind(&lost)
        .execute(&pool)
        .await
        .unwrap();

    let next = app
        .post(
            "/v1/admin/eval/runs",
            json!({ "kind": "smoke" }),
            Some(&cookie),
        )
        .await;
    assert_eq!(next.status, StatusCode::CREATED, "{}", next.text);
    let old = app
        .get(&format!("/v1/admin/eval/runs/{lost}"), Some(&cookie))
        .await;
    assert_eq!(old.body["run"]["status"], "failed");
    assert_eq!(old.body["run"]["error"], "worker_lost");

    // The worker that comes back late is told the run is over.
    let late = app
        .worker(
            Method::PUT,
            &format!("/v1/eval/worker/runs/{lost}"),
            Some(json!({ "succeeded": true, "cases": [] })),
            EVAL_WORKER_TOKEN,
        )
        .await;
    assert_eq!(late.status, StatusCode::CONFLICT);
}
