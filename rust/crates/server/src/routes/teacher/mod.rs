//! The teacher area under `/v1/teacher`, and the student side of classes: joining one with its
//! code and reading the practice assigned to you.

pub(crate) mod assignments;
pub(crate) mod catalog;
pub(crate) mod classes;
pub(crate) mod dto;
pub(crate) mod student;

use axum::Router;
use axum::routing::{delete, get, post};

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/teacher/classes", get(classes::list).post(classes::create))
        .route("/teacher/classes/{id}", get(classes::get))
        .route(
            "/teacher/classes/{id}/join-code",
            post(classes::replace_join_code),
        )
        .route("/teacher/classes/{id}/students", post(classes::add_student))
        .route(
            "/teacher/classes/{id}/students/{student_id}",
            delete(classes::remove_student),
        )
        .route(
            "/teacher/classes/{id}/students/{student_id}/code",
            post(classes::issue_student_code),
        )
        .route(
            "/teacher/classes/{id}/assignments",
            post(assignments::create),
        )
        .route(
            "/teacher/classes/{id}/assignments/{assignment_id}",
            get(assignments::get)
                .put(assignments::replace)
                .delete(assignments::delete),
        )
        .route("/teacher/classes/{id}/subjects", get(catalog::subjects))
        .route(
            "/teacher/classes/{id}/subjects/{subject_id}/chapters",
            get(catalog::chapters),
        )
        .route("/classes/join", post(student::join))
        .route("/me/assignments", get(student::my_assignments))
}
