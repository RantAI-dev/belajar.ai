//! The HTTP server: routes, middleware and the static web app. Handlers stay thin: decode, call
//! one service, map the error through `api_error`.

pub mod api_error;
pub mod bootstrap;
pub mod config;
pub mod cookies;
pub mod current_student;
pub mod current_user;
pub mod error_codes;
pub mod google;
pub mod logging;
pub mod login_limiter;
pub mod openapi;
pub mod passwords;
mod request_id;
mod routes;
pub mod state;
pub mod store_errors;
pub mod tokens;
pub mod upstream_errors;
pub mod upstream_stub;
pub mod wire;

use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::handler::Handler;
use axum::http::StatusCode;
use axum::middleware;
use axum::response::{IntoResponse, Response};
use tower_http::services::{ServeDir, ServeFile};

pub use config::Config;
pub use request_id::RequestId;
pub use state::{AppState, Deps};

/// The whole app, ready to serve. `Deps` is everything outside the process; later slices add one
/// field to it and one store to `AppState`, here and nowhere else.
pub fn app(config: Config, deps: Deps) -> Router {
    let state = AppState::new(config.clone(), deps);
    let index = ServeFile::new(state.config.web_dir.join("index.html"));
    let shell = app_shell.with_state(index);
    let web = ServeDir::new(&state.config.web_dir).fallback(shell);
    Router::new()
        .merge(routes::root::routes())
        .nest("/v1", routes::v1())
        .fallback_service(web)
        .layer(middleware::from_fn(logging::trace))
        .layer(middleware::from_fn(request_id::stamp))
        .with_state(state)
}

/// A path the web app routes (`/setup`, `/admin/audit`) gets `index.html` with a 200, so a link
/// opened or refreshed is a normal page. A missing file (`/assets/old.js`) stays a 404: serving
/// HTML in place of a script would hide a stale bundle.
async fn app_shell(State(mut index): State<ServeFile>, req: Request) -> Response {
    let last = req.uri().path().rsplit('/').next().unwrap_or_default();
    if last.contains('.') {
        return StatusCode::NOT_FOUND.into_response();
    }
    match index.try_call(req).await {
        Ok(res) => res.map(Body::new),
        Err(err) => {
            tracing::error!(error = %err, "the web app's index.html could not be read");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}
