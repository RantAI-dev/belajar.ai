//! `/v1/teacher/classes*`: a teacher's classes and the students in them. A class that is not the
//! caller's answers 404, as if it did not exist.

use axum::Extension;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use belajar_core::grade::Grade;
use belajar_core::roles::{AccountStatus, Role};
use belajar_ports::admin::{CodePurpose, NewCode, NewUser};
use belajar_ports::classes::Class;
use belajar_ports::store::StoreError;
use chrono::Duration;
use serde_json::json;
use uuid::Uuid;

use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody};
use crate::current_user::TeacherActor;
use crate::routes::admin::dto::{CodePurposeDto, IssuedCodeDto};
use crate::routes::admin::users::{ACTIVATE_CODE_DAYS, RESET_CODE_HOURS};
use crate::routes::auth::{validate_grade, validate_nickname, validate_username};
use crate::routes::teacher::dto::{
    AddClassStudentRequest, AddedClassStudentDto, AssignmentDto, ClassDetailDto, ClassDto,
    ClassListDto, ClassMemberDto, CreateClassRequest,
};
use crate::state::AppState;
use crate::store_errors;
use crate::tokens;
use crate::wire::extract::ApiJson;
use crate::wire::fields;

const NAME_MAX: usize = 80;
/// A drawn code that is already taken is drawn again; three misses in a row is a broken RNG.
const CODE_ATTEMPTS: usize = 3;

fn new_join_code() -> String {
    tokens::normalize_code(&tokens::new_code())
}

#[utoipa::path(
    get,
    operation_id = "teacher_list_classes",
    path = "/v1/teacher/classes",
    responses(
        (status = 200, body = ClassListDto),
        (status = 401, body = ErrorBody),
        (status = 403, description = "Students have no classes to teach", body = ErrorBody),
    )
)]
pub(crate) async fn list(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: TeacherActor,
) -> Response {
    match state.classes.list_classes(actor.0.user_id).await {
        Ok(classes) => Json(ClassListDto {
            data: classes.into_iter().map(ClassDto::from).collect(),
            next_cursor: None,
        })
        .into_response(),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

#[utoipa::path(
    post,
    operation_id = "teacher_create_class",
    path = "/v1/teacher/classes",
    request_body = CreateClassRequest,
    responses(
        (status = 201, body = ClassDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
    )
)]
pub(crate) async fn create(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: TeacherActor,
    ApiJson(req): ApiJson<CreateClassRequest>,
) -> Response {
    let name = req.name.trim();
    let mut errors = Vec::new();
    fields::check_length(&mut errors, "/name", name.chars().count(), 1, NAME_MAX);
    validate_grade(&mut errors, req.grade);
    let Ok(grade) = Grade::new(req.grade) else {
        return ApiError::invalid(errors).into_response(&id.0);
    };
    if !errors.is_empty() {
        return ApiError::invalid(errors).into_response(&id.0);
    }
    let now = state.clock.now();
    let mut last = StoreError::Conflict;
    for _ in 0..CODE_ATTEMPTS {
        match state
            .classes
            .create_class(actor.0.user_id, name, grade, &new_join_code(), now)
            .await
        {
            Ok(class) => return (StatusCode::CREATED, Json(ClassDto::from(class))).into_response(),
            Err(StoreError::Conflict) => last = StoreError::Conflict,
            Err(err) => return store_errors::into_response(err, &id.0),
        }
    }
    tracing::error!(request_id = %id.0, "no free class join code after {CODE_ATTEMPTS} draws");
    store_errors::into_response(last, &id.0)
}

async fn detail(
    state: &AppState,
    teacher: Uuid,
    class: Class,
) -> Result<ClassDetailDto, StoreError> {
    let now = state.clock.now();
    let members = state.classes.class_members(teacher, class.id, now).await?;
    let assignments = state.classes.list_assignments(teacher, class.id).await?;
    Ok(ClassDetailDto {
        class: class.into(),
        members: members.into_iter().map(ClassMemberDto::from).collect(),
        assignments: assignments.into_iter().map(AssignmentDto::from).collect(),
    })
}

#[utoipa::path(
    get,
    operation_id = "teacher_get_class",
    path = "/v1/teacher/classes/{id}",
    params(("id" = Uuid, Path, description = "The class")),
    responses(
        (status = 200, description = "The class, its students with their progress, and its assignments", body = ClassDetailDto),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub(crate) async fn get(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: TeacherActor,
    Path(class_id): Path<Uuid>,
) -> Response {
    let teacher = actor.0.user_id;
    let result = match state.classes.get_class(teacher, class_id).await {
        Ok(class) => detail(&state, teacher, class).await,
        Err(err) => Err(err),
    };
    match result {
        Ok(dto) => Json(dto).into_response(),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

#[utoipa::path(
    post,
    operation_id = "teacher_replace_join_code",
    path = "/v1/teacher/classes/{id}/join-code",
    params(("id" = Uuid, Path, description = "The class")),
    responses(
        (status = 200, description = "The class with a new code; the old one stops working", body = ClassDto),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub(crate) async fn replace_join_code(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: TeacherActor,
    Path(class_id): Path<Uuid>,
) -> Response {
    let mut last = StoreError::Conflict;
    for _ in 0..CODE_ATTEMPTS {
        match state
            .classes
            .replace_join_code(actor.0.user_id, class_id, &new_join_code())
            .await
        {
            Ok(class) => return Json(ClassDto::from(class)).into_response(),
            Err(StoreError::Conflict) => last = StoreError::Conflict,
            Err(err) => return store_errors::into_response(err, &id.0),
        }
    }
    store_errors::into_response(last, &id.0)
}

#[utoipa::path(
    post,
    operation_id = "teacher_add_class_student",
    path = "/v1/teacher/classes/{id}/students",
    params(("id" = Uuid, Path, description = "The class")),
    request_body = AddClassStudentRequest,
    responses(
        (status = 201, description = "A new student account in the class, with its activation code", body = AddedClassStudentDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, description = "The username is taken", body = ErrorBody),
    )
)]
pub(crate) async fn add_student(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: TeacherActor,
    Path(class_id): Path<Uuid>,
    ApiJson(req): ApiJson<AddClassStudentRequest>,
) -> Response {
    let teacher = actor.0.user_id;
    let mut errors = Vec::new();
    validate_username(&mut errors, &req.username);
    validate_nickname(&mut errors, &req.nickname);
    if !errors.is_empty() {
        return ApiError::invalid(errors).into_response(&id.0);
    }
    // The student takes the class's grade: a teacher adds students to the class they teach.
    let class = match state.classes.get_class(teacher, class_id).await {
        Ok(class) => class,
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    let now = state.clock.now();
    let code = tokens::new_code();
    let code_hash = tokens::hash_token(&tokens::normalize_code(&code));
    let expires_at = now + Duration::days(ACTIVATE_CODE_DAYS);
    let username = req.username.to_lowercase();
    let new = NewUser {
        username: &username,
        nickname: req.nickname.trim(),
        grade: class.grade,
        email: None,
        role: Role::Student,
    };
    let issued = NewCode {
        code_hash: &code_hash,
        purpose: CodePurpose::Activate,
        expires_at,
        created_by: teacher,
    };
    match state
        .classes
        .create_class_student(teacher, class_id, &new, &issued, &id.0, now)
        .await
    {
        Ok(member) => (
            StatusCode::CREATED,
            Json(AddedClassStudentDto {
                member: member.into(),
                code,
                expires_at,
            }),
        )
            .into_response(),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

#[utoipa::path(
    post,
    operation_id = "teacher_issue_student_code",
    path = "/v1/teacher/classes/{id}/students/{studentId}/code",
    params(
        ("id" = Uuid, Path, description = "The class"),
        ("studentId" = Uuid, Path, description = "A student of the class"),
    ),
    responses(
        (status = 201, description = "An activation code for a pending account, or a reset code for an active one", body = IssuedCodeDto),
        (status = 401, body = ErrorBody),
        (status = 403, description = "The account is not a student's", body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub(crate) async fn issue_student_code(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: TeacherActor,
    Path((class_id, student_id)): Path<(Uuid, Uuid)>,
) -> Response {
    let teacher = actor.0.user_id;
    if let Err(err) = state
        .classes
        .class_student(teacher, class_id, student_id)
        .await
    {
        return store_errors::into_response(err, &id.0);
    }
    let target = match state.admin.admin_user(student_id).await {
        Ok(target) => target,
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    // A teacher resets students only: a teacher or admin who joined a class keeps their own
    // account out of another teacher's reach.
    if target.role != Role::Student {
        return ApiError::new(crate::error_codes::ErrorCode::PermissionDenied).into_response(&id.0);
    }
    let now = state.clock.now();
    let (purpose, expires_at) = if target.status == AccountStatus::PendingSetup {
        (
            CodePurpose::Activate,
            now + Duration::days(ACTIVATE_CODE_DAYS),
        )
    } else {
        (CodePurpose::Reset, now + Duration::hours(RESET_CODE_HOURS))
    };
    let code = tokens::new_code();
    let code_hash = tokens::hash_token(&tokens::normalize_code(&code));
    let issued = NewCode {
        code_hash: &code_hash,
        purpose,
        expires_at,
        created_by: teacher,
    };
    match state
        .admin
        .issue_code(student_id, &issued, teacher, &id.0)
        .await
    {
        Ok(()) => (
            StatusCode::CREATED,
            Json(IssuedCodeDto {
                code,
                purpose: CodePurposeDto::from(purpose),
                expires_at,
            }),
        )
            .into_response(),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

#[utoipa::path(
    delete,
    operation_id = "teacher_remove_class_student",
    path = "/v1/teacher/classes/{id}/students/{studentId}",
    params(
        ("id" = Uuid, Path, description = "The class"),
        ("studentId" = Uuid, Path, description = "A student of the class"),
    ),
    responses(
        (status = 204, description = "The student left the class; the account stays"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub(crate) async fn remove_student(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: TeacherActor,
    Path((class_id, student_id)): Path<(Uuid, Uuid)>,
) -> Response {
    let teacher = actor.0.user_id;
    match state
        .classes
        .remove_member(teacher, class_id, student_id)
        .await
    {
        Ok(()) => {
            if let Err(err) = state
                .admin
                .record_audit(
                    teacher,
                    "class.student_removed",
                    json!({ "classId": class_id, "studentId": student_id }),
                    &id.0,
                )
                .await
            {
                tracing::error!(request_id = %id.0, error = %err, "audit row not written");
            }
            StatusCode::NO_CONTENT.into_response()
        }
        Err(err) => store_errors::into_response(err, &id.0),
    }
}
