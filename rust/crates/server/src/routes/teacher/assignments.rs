//! `/v1/teacher/classes/{id}/assignments*`: practice a teacher assigns to a class, and who did it.

use axum::Extension;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use belajar_ports::classes::NewAssignment;
use belajar_ports::store::StoreError;
use belajar_ports::upstream::PracticeType;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody};
use crate::current_user::TeacherActor;
use crate::error_codes::ErrorCode;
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
    let checked = match checked(&state, teacher, class_id, &req, &id).await {
        Ok(checked) => checked,
        Err(response) => return *response,
    };
    let now = state.clock.now();
    match state
        .classes
        .create_assignment(teacher, class_id, &checked.as_new(), now)
        .await
    {
        Ok(assignment) => {
            (StatusCode::CREATED, Json(AssignmentDto::from(assignment))).into_response()
        }
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

/// An assignment request that passed every check, owning its trimmed fields.
struct Checked {
    title: String,
    subject_id: String,
    chapter_id: Option<String>,
    topic: String,
    practice_type: PracticeType,
    total_questions: u16,
    due_at: Option<DateTime<Utc>>,
}

impl Checked {
    fn as_new(&self) -> NewAssignment<'_> {
        NewAssignment {
            title: &self.title,
            subject_id: &self.subject_id,
            chapter_id: self.chapter_id.as_deref(),
            topic: &self.topic,
            practice_type: self.practice_type,
            total_questions: self.total_questions,
            due_at: self.due_at,
        }
    }
}

/// Validates a create or replace body against the teacher's class: every bad field at once, and
/// a subject that exists for the class's grade, as it must when a student picks it.
async fn checked(
    state: &AppState,
    teacher: Uuid,
    class_id: Uuid,
    req: &CreateAssignmentRequest,
    id: &RequestId,
) -> Result<Checked, Box<Response>> {
    let class = state
        .classes
        .get_class(teacher, class_id)
        .await
        .map_err(|err| Box::new(store_errors::into_response(err, &id.0)))?;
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
                return Err(Box::new(ApiError::invalid(errors).into_response(&id.0)));
            }
            return Err(Box::new(upstream_errors::into_response(&err, &id.0)));
        }
    };
    let (Some(subject), Some(practice_type), Some(total)) = (subject, practice_type, total) else {
        return Err(Box::new(ApiError::invalid(errors).into_response(&id.0)));
    };
    if !errors.is_empty() {
        return Err(Box::new(ApiError::invalid(errors).into_response(&id.0)));
    }
    Ok(Checked {
        title: title.to_owned(),
        subject_id: subject.id,
        chapter_id: chapter.map(str::to_owned),
        topic: topic.to_owned(),
        practice_type,
        total_questions: total,
        due_at,
    })
}

#[utoipa::path(
    put,
    operation_id = "teacher_replace_assignment",
    path = "/v1/teacher/classes/{id}/assignments/{assignmentId}",
    params(
        ("id" = Uuid, Path, description = "The class"),
        ("assignmentId" = Uuid, Path, description = "An assignment of the class"),
    ),
    request_body = CreateAssignmentRequest,
    responses(
        (status = 200, description = "The assignment with its new fields", body = AssignmentDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 409, description = "A student already started it: only the title and due date may change", body = ErrorBody),
        (status = 503, description = "The subject list could not be read", body = ErrorBody),
    )
)]
pub(crate) async fn replace(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: TeacherActor,
    Path((class_id, assignment_id)): Path<(Uuid, Uuid)>,
    ApiJson(req): ApiJson<CreateAssignmentRequest>,
) -> Response {
    let teacher = actor.0.user_id;
    let checked = match checked(&state, teacher, class_id, &req, &id).await {
        Ok(checked) => checked,
        Err(response) => return *response,
    };
    let now = state.clock.now();
    match state
        .classes
        .update_assignment(teacher, class_id, assignment_id, &checked.as_new(), now)
        .await
    {
        Ok(assignment) => Json(AssignmentDto::from(assignment)).into_response(),
        Err(StoreError::Conflict) => ApiError::new(ErrorCode::Conflict)
            .message("A student already started this assignment: only its title and due date can change.")
            .into_response(&id.0),
        Err(err) => store_errors::into_response(err, &id.0),
    }
}

#[utoipa::path(
    delete,
    operation_id = "teacher_delete_assignment",
    path = "/v1/teacher/classes/{id}/assignments/{assignmentId}",
    params(
        ("id" = Uuid, Path, description = "The class"),
        ("assignmentId" = Uuid, Path, description = "An assignment of the class"),
    ),
    responses(
        (status = 204, description = "Deleted; sets students made for it stay theirs"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
    )
)]
pub(crate) async fn delete(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: TeacherActor,
    Path((class_id, assignment_id)): Path<(Uuid, Uuid)>,
) -> Response {
    match state
        .classes
        .delete_assignment(actor.0.user_id, class_id, assignment_id)
        .await
    {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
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
