//! The student-scoped routes' caller. It is a thin view of `CurrentUser`: the route asks only for
//! the id it scopes its queries by, while the role and the password-change rule are enforced once
//! in `current_user`.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::response::Response;
use uuid::Uuid;

use crate::current_user::CurrentUser;
use crate::state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrentStudent {
    pub student_id: Uuid,
    pub session_id: Uuid,
}

impl FromRequestParts<AppState> for CurrentStudent {
    type Rejection = Response;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let user = CurrentUser::from_request_parts(parts, state).await?;
        Ok(Self {
            student_id: user.user_id,
            session_id: user.session_id,
        })
    }
}
