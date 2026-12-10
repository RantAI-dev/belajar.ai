//! The student side of classes: `POST /v1/classes/join` and `GET /v1/me/assignments`.

use axum::Extension;
use axum::Json;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use belajar_core::roles::Role;

use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody};
use crate::current_student::CurrentStudent;
use crate::current_user::CurrentUser;
use crate::error_codes::ErrorCode;
use crate::routes::teacher::dto::{
    JoinClassRequest, JoinedClassDto, StudentAssignmentDto, StudentAssignmentListDto,
};
use crate::state::AppState;
use crate::store_errors;
use crate::tokens;
use crate::wire::extract::ApiJson;
use crate::wire::fields;

#[utoipa::path(
    post,
    operation_id = "join_class",
    path = "/v1/classes/join",
    request_body = JoinClassRequest,
    responses(
        (status = 200, description = "The caller is in the class (joining twice is fine)", body = JoinedClassDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, description = "Only a student joins a class", body = ErrorBody),
        (status = 404, description = "No open class has this code", body = ErrorBody),
    )
)]
pub(crate) async fn join(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    user: CurrentUser,
    ApiJson(req): ApiJson<JoinClassRequest>,
) -> Response {
    if user.role != Role::Student {
        return ApiError::new(ErrorCode::PermissionDenied).into_response(&id.0);
    }
    let code = tokens::normalize_code(&req.code);
    if code.len() != 8 {
        return ApiError::invalid(vec![fields::invalid_format(
            "/code",
            "the 8-character class code",
        )])
        .into_response(&id.0);
    }
    let now = state.clock.now();
    match state.classes.join_class(user.user_id, &code, now).await {
        Ok((class_id, name, grade)) => Json(JoinedClassDto {
            class_id,
            name,
            grade: grade.get(),
        })
        .into_response(),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

#[utoipa::path(
    get,
    operation_id = "my_assignments",
    path = "/v1/me/assignments",
    responses(
        (status = 200, description = "Practice assigned to the caller's classes: open ones first, by due date", body = StudentAssignmentListDto),
        (status = 401, body = ErrorBody),
    )
)]
pub(crate) async fn my_assignments(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    student: CurrentStudent,
) -> Response {
    match state.classes.student_assignments(student.student_id).await {
        Ok(rows) => Json(StudentAssignmentListDto {
            data: rows.into_iter().map(StudentAssignmentDto::from).collect(),
            next_cursor: None,
        })
        .into_response(),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}
