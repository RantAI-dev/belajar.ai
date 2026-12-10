//! The subjects and chapters of a class's grade, for a teacher choosing what to assign. The
//! student routes read the caller's own grade; a teacher teaches other grades.

use axum::Extension;
use axum::Json;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody};
use crate::current_user::TeacherActor;
use crate::error_codes::ErrorCode;
use crate::routes::subject_catalog;
use crate::routes::subjects::{ChapterDto, ChaptersDto, SubjectDto, SubjectsDto};
use crate::state::AppState;
use crate::store_errors;
use crate::upstream_errors;

#[utoipa::path(
    get,
    operation_id = "teacher_class_subjects",
    path = "/v1/teacher/classes/{id}/subjects",
    params(("id" = Uuid, Path, description = "The class")),
    responses(
        (status = 200, description = "The subjects of the class's grade", body = SubjectsDto),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub(crate) async fn subjects(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: TeacherActor,
    Path(class_id): Path<Uuid>,
) -> Response {
    let class = match state.classes.get_class(actor.0.user_id, class_id).await {
        Ok(class) => class,
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    match subject_catalog::list_for_grade(state.upstream.as_ref(), class.grade).await {
        Ok(subjects) => Json(SubjectsDto {
            data: subjects
                .into_iter()
                .map(|s| SubjectDto {
                    id: s.id,
                    name: s.name,
                    mapel: s.mapel,
                    document_count: s.document_count,
                })
                .collect(),
            next_cursor: None,
        })
        .into_response(),
        Err(err) => upstream_errors::into_response(&err, &id.0),
    }
}

#[utoipa::path(
    get,
    operation_id = "teacher_class_chapters",
    path = "/v1/teacher/classes/{id}/subjects/{subjectId}/chapters",
    params(
        ("id" = Uuid, Path, description = "The class"),
        ("subjectId" = String, Path, description = "One of our subject ids"),
    ),
    responses(
        (status = 200, description = "The subject's chapters for the class's grade", body = ChaptersDto),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody),
        (status = 404, body = ErrorBody),
        (status = 503, body = ErrorBody),
    )
)]
pub(crate) async fn chapters(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    actor: TeacherActor,
    Path((class_id, subject_id)): Path<(Uuid, String)>,
) -> Response {
    let class = match state.classes.get_class(actor.0.user_id, class_id).await {
        Ok(class) => class,
        Err(err) => return store_errors::into_response(err, &id.0),
    };
    let subject =
        match subject_catalog::resolve_subject(state.upstream.as_ref(), class.grade, &subject_id)
            .await
        {
            Ok(Some(subject)) => subject,
            Ok(None) => return ApiError::new(ErrorCode::NotFound).into_response(&id.0),
            Err(err) => return upstream_errors::into_response(&err, &id.0),
        };
    match state.upstream.chapters(class.grade, &subject.mapel).await {
        Ok(chapters) => Json(ChaptersDto {
            data: chapters
                .into_iter()
                .map(|c| ChapterDto {
                    id: c.id,
                    number: c.number,
                    title: c.title,
                    stars: 0,
                    step: None,
                    is_completed: false,
                    lesson_id: None,
                })
                .collect(),
            next_cursor: None,
        })
        .into_response(),
        Err(err) => upstream_errors::into_response(&err, &id.0),
    }
}
