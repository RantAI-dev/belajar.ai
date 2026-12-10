//! The teacher area over HTTP: a teacher's class, its students (made by the teacher or joined with
//! the class code), their progress, and practice assigned to the class.
#![allow(clippy::unwrap_used, reason = "tests")]
#![allow(clippy::expect_used, reason = "tests")]
#![allow(clippy::indexing_slicing, reason = "tests")]

mod support;

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use support::{PASSWORD, TestApp, setup_superadmin};
use uuid::Uuid;

/// Activates a pending account with its code and returns its session cookie.
async fn activate(app: &TestApp, username: &str, code: &str) -> String {
    let res = app
        .post(
            "/v1/auth/activate",
            json!({ "username": username, "code": code, "newPassword": PASSWORD }),
            None,
        )
        .await;
    assert!(res.status.is_success(), "activate {username}: {}", res.text);
    let login = app
        .post(
            "/v1/auth/login",
            json!({ "username": username, "password": PASSWORD }),
            None,
        )
        .await;
    assert_eq!(
        login.status,
        StatusCode::OK,
        "login {username}: {}",
        login.text
    );
    login.cookie().unwrap()
}

async fn teacher(app: &TestApp, owner: &str, username: &str) -> String {
    let res = app
        .post(
            "/v1/admin/users",
            json!({ "role": "teacher", "username": username, "nickname": username, "grade": 7 }),
            Some(owner),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    activate(app, username, res.body["code"].as_str().unwrap()).await
}

fn member<'a>(detail: &'a Value, username: &str) -> &'a Value {
    detail["members"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["username"] == username)
        .expect("the student is a member")
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_teacher_runs_a_class_from_roster_to_assignment(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (owner, _) = setup_superadmin(&app, &pool).await;
    let guru = teacher(&app, &owner, "bu.sari").await;

    let class = app
        .post(
            "/v1/teacher/classes",
            json!({ "name": "7A", "grade": 7 }),
            Some(&guru),
        )
        .await;
    assert_eq!(class.status, StatusCode::CREATED, "{}", class.text);
    let class_id = class.body["id"].as_str().unwrap().to_owned();
    let join_code = class.body["joinCode"].as_str().unwrap().to_owned();
    assert_eq!(join_code.len(), 9, "shown as XXXX-XXXX");

    // The teacher makes an account for a student who has none.
    let added = app
        .post(
            &format!("/v1/teacher/classes/{class_id}/students"),
            json!({ "username": "Budi", "nickname": "Budi" }),
            Some(&guru),
        )
        .await;
    assert_eq!(added.status, StatusCode::CREATED, "{}", added.text);
    assert_eq!(added.body["member"]["pending"], true);
    let budi = activate(&app, "budi", added.body["code"].as_str().unwrap()).await;

    // A student with an account joins with the code, typed any way.
    let rani = app.student("rani").await;
    let typed = join_code.replace('-', "").to_lowercase();
    for _ in 0..2 {
        let joined = app
            .post("/v1/classes/join", json!({ "code": typed }), Some(&rani))
            .await;
        assert_eq!(joined.status, StatusCode::OK, "{}", joined.text);
        assert_eq!(joined.body["name"], "7A");
    }
    let wrong = app
        .post(
            "/v1/classes/join",
            json!({ "code": "ZZZZ-ZZZZ" }),
            Some(&rani),
        )
        .await;
    assert_eq!(wrong.status, StatusCode::NOT_FOUND);
    let not_student = app
        .post(
            "/v1/classes/join",
            json!({ "code": join_code }),
            Some(&guru),
        )
        .await;
    assert_eq!(not_student.status, StatusCode::FORBIDDEN);

    let assignment = app
        .post(
            &format!("/v1/teacher/classes/{class_id}/assignments"),
            json!({
                "title": "Latihan pemuaian",
                "subjectId": "ipa",
                "topic": "Pemuaian",
                "practiceType": "mcq_normal",
                "totalQuestions": 5,
                "dueAt": "2026-12-20T10:00:00.000Z",
            }),
            Some(&guru),
        )
        .await;
    assert_eq!(
        assignment.status,
        StatusCode::CREATED,
        "{}",
        assignment.text
    );
    let assignment_id = assignment.body["id"].as_str().unwrap().to_owned();

    let mine = app.get("/v1/me/assignments", Some(&rani)).await;
    assert_eq!(mine.status, StatusCode::OK);
    assert_eq!(
        mine.body["data"][0]["assignment"]["id"],
        assignment_id.as_str()
    );
    assert_eq!(mine.body["data"][0]["className"], "7A");
    assert_eq!(mine.body["data"][0]["progress"]["state"], "not_started");

    // Rani submits the assigned practice: 4 of 5.
    let rani_id: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE username = 'rani'")
        .fetch_one(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO practice_sets (id, student_id, subject_id, topic, practice_type, \
             total_questions, status, practice, score_correct, submitted_at, assignment_id) \
         VALUES ($1, $2, 'ipa', 'Pemuaian', 'mcq_normal', 5, 'submitted', '{}'::jsonb, 4, now(), \
             $3::uuid)",
    )
    .bind(Uuid::now_v7())
    .bind(rani_id)
    .bind(&assignment_id)
    .execute(&pool)
    .await
    .unwrap();

    let detail = app
        .get(&format!("/v1/teacher/classes/{class_id}"), Some(&guru))
        .await;
    assert_eq!(detail.status, StatusCode::OK, "{}", detail.text);
    assert_eq!(detail.body["class"]["memberCount"], 2);
    let r = member(&detail.body, "rani");
    assert_eq!(r["practiceWeek"], 1);
    assert_eq!(r["scoreMonth"], 80);
    assert_eq!(r["assignmentsDone"], 1);
    assert_eq!(member(&detail.body, "budi")["pending"], false);
    assert_eq!(detail.body["assignments"][0]["doneCount"], 1);

    let status = app
        .get(
            &format!("/v1/teacher/classes/{class_id}/assignments/{assignment_id}"),
            Some(&guru),
        )
        .await;
    assert_eq!(status.status, StatusCode::OK, "{}", status.text);
    let rows = status.body["members"].as_array().unwrap();
    let done = rows.iter().find(|m| m["username"] == "rani").unwrap();
    assert_eq!(done["progress"]["state"], "done");
    assert_eq!(done["progress"]["correct"], 4);
    let open = rows.iter().find(|m| m["username"] == "budi").unwrap();
    assert_eq!(open["progress"]["state"], "not_started");

    // A forgotten password: the teacher issues a reset code for an active student.
    let reset = app
        .post(
            &format!("/v1/teacher/classes/{class_id}/students/{rani_id}/code"),
            json!({}),
            Some(&guru),
        )
        .await;
    assert_eq!(reset.status, StatusCode::CREATED, "{}", reset.text);
    assert_eq!(reset.body["purpose"], "reset");

    // Budi leaves the class: the assignment is no longer his to start.
    let budi_id: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE username = 'budi'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let removed = app
        .delete(
            &format!("/v1/teacher/classes/{class_id}/students/{budi_id}"),
            Some(&guru),
        )
        .await;
    assert_eq!(removed.status, StatusCode::NO_CONTENT);
    let start = app
        .post(
            "/v1/practice-sets",
            json!({
                "subjectId": "ipa", "topic": "x", "practiceType": "mcq_normal",
                "totalQuestions": 5, "assignmentId": assignment_id,
            }),
            Some(&budi),
        )
        .await;
    assert_eq!(start.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_class_is_only_its_teachers(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (owner, _) = setup_superadmin(&app, &pool).await;
    let guru = teacher(&app, &owner, "bu.sari").await;
    let other = teacher(&app, &owner, "pak.dodi").await;
    let class = app
        .post(
            "/v1/teacher/classes",
            json!({ "name": "7A", "grade": 7 }),
            Some(&guru),
        )
        .await;
    let class_id = class.body["id"].as_str().unwrap();

    let peek = app
        .get(&format!("/v1/teacher/classes/{class_id}"), Some(&other))
        .await;
    assert_eq!(peek.status, StatusCode::NOT_FOUND);
    let list = app.get("/v1/teacher/classes", Some(&other)).await;
    assert_eq!(list.body["data"].as_array().unwrap().len(), 0);

    let rani = app.student("rani").await;
    let res = app.get("/v1/teacher/classes", Some(&rani)).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.body["error"]["code"], "permission_denied");

    let bad = app
        .post(
            &format!("/v1/teacher/classes/{class_id}/assignments"),
            json!({
                "title": "", "subjectId": "nope", "topic": "x",
                "practiceType": "essay", "totalQuestions": 7,
            }),
            Some(&guru),
        )
        .await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST);
    assert_eq!(bad.body["error"]["code"], "invalid_request");
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_assignment_is_edited_and_deleted_but_a_started_one_keeps_its_questions(pool: PgPool) {
    let app = TestApp::new(pool.clone()).await;
    let (owner, _) = setup_superadmin(&app, &pool).await;
    let guru = teacher(&app, &owner, "bu.sari").await;
    let other = teacher(&app, &owner, "pak.dodi").await;
    let class = app
        .post(
            "/v1/teacher/classes",
            json!({ "name": "7A", "grade": 7 }),
            Some(&guru),
        )
        .await;
    let class_id = class.body["id"].as_str().unwrap().to_owned();
    let body = |title: &str, count: u16, due: Value| {
        json!({
            "title": title, "subjectId": "ipa", "topic": "Pemuaian",
            "practiceType": "mcq_normal", "totalQuestions": count, "dueAt": due,
        })
    };
    let created = app
        .post(
            &format!("/v1/teacher/classes/{class_id}/assignments"),
            body("Latihan", 5, json!("2026-12-20T10:00:00.000Z")),
            Some(&guru),
        )
        .await;
    let assignment_id = created.body["id"].as_str().unwrap().to_owned();
    let path = format!("/v1/teacher/classes/{class_id}/assignments/{assignment_id}");

    // Nobody started it yet: everything may change, and the due date may go.
    let edited = app
        .put(
            &path,
            body("Latihan pemuaian", 10, Value::Null),
            Some(&guru),
        )
        .await;
    assert_eq!(edited.status, StatusCode::OK, "{}", edited.text);
    assert_eq!(edited.body["title"], "Latihan pemuaian");
    assert_eq!(edited.body["totalQuestions"], 10);
    assert!(edited.body["dueAt"].is_null());

    // Another teacher sees nothing to edit or delete.
    let peek = app
        .put(&path, body("x", 5, Value::Null), Some(&other))
        .await;
    assert_eq!(peek.status, StatusCode::NOT_FOUND);
    assert_eq!(
        app.delete(&path, Some(&other)).await.status,
        StatusCode::NOT_FOUND
    );

    // A student starts it: its questions are fixed, its title and due date are not.
    let rani = app.student("rani").await;
    let joined = app
        .post(
            "/v1/classes/join",
            json!({ "code": class.body["joinCode"] }),
            Some(&rani),
        )
        .await;
    assert_eq!(joined.status, StatusCode::OK);
    let rani_id: Uuid = sqlx::query_scalar("SELECT id FROM users WHERE username = 'rani'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let set_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO practice_sets (id, student_id, subject_id, topic, practice_type, \
             total_questions, status, practice, assignment_id) \
         VALUES ($1, $2, 'ipa', 'Pemuaian', 'mcq_normal', 10, 'ready', '{}'::jsonb, $3::uuid)",
    )
    .bind(set_id)
    .bind(rani_id)
    .bind(&assignment_id)
    .execute(&pool)
    .await
    .unwrap();
    let locked = app
        .put(
            &path,
            body("Latihan pemuaian", 15, Value::Null),
            Some(&guru),
        )
        .await;
    assert_eq!(locked.status, StatusCode::CONFLICT, "{}", locked.text);
    assert_eq!(locked.body["error"]["code"], "conflict");
    let retitled = app
        .put(
            &path,
            body("Pemuaian (wajib)", 10, json!("2026-12-22T10:00:00.000Z")),
            Some(&guru),
        )
        .await;
    assert_eq!(retitled.status, StatusCode::OK, "{}", retitled.text);
    assert_eq!(retitled.body["title"], "Pemuaian (wajib)");

    // Deleted: gone from the class and the student's list, but the student keeps the set.
    assert_eq!(
        app.delete(&path, Some(&guru)).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        app.get(&path, Some(&guru)).await.status,
        StatusCode::NOT_FOUND
    );
    let mine = app.get("/v1/me/assignments", Some(&rani)).await;
    assert_eq!(mine.body["data"].as_array().unwrap().len(), 0);
    let kept: Option<Uuid> =
        sqlx::query_scalar("SELECT assignment_id FROM practice_sets WHERE id = $1")
            .bind(set_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(kept, None);
}
