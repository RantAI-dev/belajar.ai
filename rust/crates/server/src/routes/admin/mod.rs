//! The admin surface: account management under `/v1/admin/users`, and the audit trail. Every route
//! asks for `AdminActor` (or `SuperadminActor`) first, so the role check happens once per request.

pub(crate) mod access;
pub(crate) mod audit;
pub(crate) mod dto;
pub(crate) mod eval;
pub(crate) mod eval_dto;
pub(crate) mod invites;
pub(crate) mod users;

use axum::Router;
use axum::routing::{get, patch, post, put};

use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin/users", get(users::list).post(users::create))
        .route("/admin/users/{id}", patch(users::patch))
        .route("/admin/users/{id}/codes", post(users::issue_code))
        .route("/admin/audit", get(audit::list))
        .route("/admin/invites", get(invites::list).post(invites::create))
        .route("/admin/invites/{id}/revoke", post(invites::revoke))
        .route(
            "/admin/access/tenants",
            get(access::list_tenants).post(access::create_tenant),
        )
        .route(
            "/admin/access/keys",
            get(access::list_keys).post(access::create_key),
        )
        .route("/admin/access/keys/{id}/revoke", post(access::revoke_key))
        .route(
            "/admin/eval/runs",
            get(eval::list_runs).post(eval::queue_run),
        )
        .route("/admin/eval/runs/{id}", get(eval::get_run))
        .route(
            "/admin/eval/runs/{id}/cases/{case_id}/review",
            put(eval::review_case).delete(eval::clear_review),
        )
}
