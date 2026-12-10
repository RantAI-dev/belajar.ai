//! `/v1/teacher/classes/{id}/assignments*`: practice a teacher assigns to a class, and who did it.

use axum::Extension;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use belajar_ports::classes::NewAssignment;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody};
use crate::current_user::TeacherActor;
use crate::routes::practice::practice_dto::practice_type_from_name;
use crate::routes::subject_catalog;
use crate::routes::teacher::dto::{
    AssignmentDetailDto, AssignmentDto, AssignmentMemberDto, CreateAssignmentRequest,
};
use crate::state::AppState;
use crate::store_errors;
use crate::upstream_errors;
use crate::wire::extract::ApiJson;
use crate::wire::fields;

const TITLE_MAX: usize = 120;
const TOPIC_MAX: usize = 100;
const CHAPTER_MAX: usize = 200;

#[utoipa::path(
    post,
    operation_id = "teacher_create_assignment",
    path = "/v1/teacher/classes/{id}/assignments",
    params(("id" = Uuid, Path, description = "The class")),
    request_body = CreateAssignmentRequest,
    responses(
        (status = 201, body = AssignmentDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 503, description = "The subject list could not be read", body = ErrorBody),
    )
)]
pub(crate) async fn create(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: TeacherActor,
    Path(class_id): Path<Uuid>,
    ApiJson(req): ApiJson<CreateAssignmentRequest>,
) -> Response {
    let teacher = actor.0.user_id;
    let class = match state.classes.get_class(teacher, class_id).await {
        Ok(class) => class,
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    let title = req.title.trim();
    let topic = req.topic.trim();
    let chapter = req
        .chapter_id
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty());
    let mut errors = Vec::new();
    fields::check_length(&mut errors, "/title", title.chars().count(), 1, TITLE_MAX);
    fields::check_length(&mut errors, "/topic", topic.chars().count(), 1, TOPIC_MAX);
    if let Some(chapter) = chapter {
        fields::check_length(
            &mut errors,
            "/chapterId",
            chapter.chars().count(),
            1,
            CHAPTER_MAX,
        );
    }
    let practice_type = practice_type_from_name(&req.practice_type);
    if practice_type.is_none() {
        errors.push(fields::invalid_format(
            "/practiceType",
            "mcq_normal, mcq_multiple_correct, mcq_story or mcq_mixed",
        ));
    }
    let total = u16::try_from(req.total_questions)
        .ok()
        .filter(|n| matches!(n, 5 | 10 | 15));
    if total.is_none() {
        errors.push(fields::out_of_range("/totalQuestions", 5, 15));
    }
    let due_at = match req.due_at.as_deref().map(DateTime::parse_from_rfc3339) {
        None => None,
        Some(Ok(at)) => Some(at.with_timezone(&Utc)),
        Some(Err(_)) => {
            errors.push(fields::invalid_format("/dueAt", "an RFC 3339 time"));
            None
        }
    };
    // The subject must exist for the class's grade, as it must when a student picks it.
    let subject = match subject_catalog::resolve_subject(
        state.upstream.as_ref(),
        class.grade,
        &req.subject_id,
    )
    .await
    {
        Ok(Some(subject)) => Some(subject),
        Ok(None) => {
            errors.push(fields::invalid_format(
                "/subjectId",
                "one of our subject ids",
            ));
            None
        }
        Err(err) => {
            if !errors.is_empty() {
                return ApiError::invalid(errors).into_response(&id.0);
            }
            return upstream_errors::into_response(&err, &id.0);
        }
    };
    let (Some(subject), Some(practice_type), Some(total)) = (subject, practice_type, total) else {
        return ApiError::invalid(errors).into_response(&id.0);
    };
    if !errors.is_empty() {
        return ApiError::invalid(errors).into_response(&id.0);
    }
    let new = NewAssignment {
        title,
        subject_id: &subject.id,
        chapter_id: chapter,
        topic,
        practice_type,
        total_questions: total,
        due_at,
    };
    let now = state.clock.now();
    match state
        .classes
        .create_assignment(teacher, class_id, &new, now)
        .await
    {
        Ok(assignment) => {
            (StatusCode::CREATED, Json(AssignmentDto::from(assignment))).into_response()
        }
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

#[utoipa::path(
    get,
    operation_id = "teacher_get_assignment",
    path = "/v1/teacher/classes/{id}/assignments/{assignmentId}",
    params(
        ("id" = Uuid, Path, description = "The class"),
        ("assignmentId" = Uuid, Path, description = "An assignment of the class"),
    ),
    responses(
        (status = 200, description = "The assignment and every student's progress on it", body = AssignmentDetailDto),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub(crate) async fn get(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: TeacherActor,
    Path((class_id, assignment_id)): Path<(Uuid, Uuid)>,
) -> Response {
    match state
        .classes
        .assignment_status(actor.0.user_id, class_id, assignment_id)
        .await
    {
        Ok((assignment, members)) => Json(AssignmentDetailDto {
            assignment: assignment.into(),
            members: members.into_iter().map(AssignmentMemberDto::from).collect(),
        })
        .into_response(),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}
