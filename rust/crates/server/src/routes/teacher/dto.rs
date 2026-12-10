//! The wire shapes of `/v1/teacher/*` and of the student side of classes (`/v1/classes/join`,
//! `/v1/me/assignments`).

use belajar_ports::classes::{
    Assignment, AssignmentMemberStatus, AssignmentProgress, Class, ClassMember, StudentAssignment,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::routes::practice::practice_dto::practice_type_name;
use crate::wire::instant;

/// "ABCD2345" → "ABCD-2345", the form people read and type.
#[must_use]
pub fn format_join_code(code: &str) -> String {
    let (head, tail) = code.split_at(code.len().min(4));
    if tail.is_empty() {
        head.to_owned()
    } else {
        format!("{head}-{tail}")
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClassDto {
    pub id: Uuid,
    pub name: String,
    pub grade: u8,
    /// `XXXX-XXXX`: students type it under Akun → Gabung kelas.
    pub join_code: String,
    pub member_count: u32,
    #[serde(with = "instant")]
    #[schema(format = DateTime)]
    pub created_at: DateTime<Utc>,
}

impl From<Class> for ClassDto {
    fn from(c: Class) -> Self {
        Self {
            id: c.id,
            name: c.name,
            grade: c.grade.get(),
            join_code: format_join_code(&c.join_code),
            member_count: c.member_count,
            created_at: c.created_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClassListDto {
    pub data: Vec<ClassDto>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateClassRequest {
    pub name: String,
    pub grade: u8,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClassMemberDto {
    pub student_id: Uuid,
    pub username: String,
    pub nickname: String,
    /// The account still waits for its activation code.
    pub pending: bool,
    #[serde(with = "instant")]
    #[schema(format = DateTime)]
    pub joined_at: DateTime<Utc>,
    #[serde(with = "instant::option")]
    #[schema(format = DateTime)]
    pub last_active_at: Option<DateTime<Utc>>,
    /// Practice sets submitted in the last 7 days.
    pub practice_week: u32,
    /// Percent correct in practice submitted in the last 30 days; `null` with none.
    pub score_month: Option<u8>,
    pub assignments_done: u32,
}

impl From<ClassMember> for ClassMemberDto {
    fn from(m: ClassMember) -> Self {
        Self {
            student_id: m.student_id,
            username: m.username,
            nickname: m.nickname,
            pending: m.pending,
            joined_at: m.joined_at,
            last_active_at: m.last_active_at,
            practice_week: m.practice_week,
            score_month: m.score_month,
            assignments_done: m.assignments_done,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AssignmentDto {
    pub id: Uuid,
    pub class_id: Uuid,
    pub title: String,
    pub subject_id: String,
    pub chapter_id: Option<String>,
    pub topic: String,
    /// `mcq_normal`, `mcq_multiple_correct`, `mcq_story` or `mcq_mixed`.
    pub practice_type: String,
    pub total_questions: u16,
    #[serde(with = "instant::option")]
    #[schema(format = DateTime)]
    pub due_at: Option<DateTime<Utc>>,
    #[serde(with = "instant")]
    #[schema(format = DateTime)]
    pub created_at: DateTime<Utc>,
    /// Members who submitted it (teacher views only; 0 for a student).
    pub done_count: u32,
}

impl From<Assignment> for AssignmentDto {
    fn from(a: Assignment) -> Self {
        Self {
            id: a.id,
            class_id: a.class_id,
            title: a.title,
            subject_id: a.subject_id,
            chapter_id: a.chapter_id,
            topic: a.topic,
            practice_type: practice_type_name(a.practice_type).to_owned(),
            total_questions: a.total_questions,
            due_at: a.due_at,
            created_at: a.created_at,
            done_count: a.done_count,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClassDetailDto {
    pub class: ClassDto,
    pub members: Vec<ClassMemberDto>,
    pub assignments: Vec<AssignmentDto>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AddClassStudentRequest {
    pub username: String,
    pub nickname: String,
}

/// A student account the teacher just made: the code is shown once, on the slip to hand over.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AddedClassStudentDto {
    pub member: ClassMemberDto,
    pub code: String,
    #[serde(with = "instant")]
    #[schema(format = DateTime)]
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateAssignmentRequest {
    pub title: String,
    pub subject_id: String,
    #[serde(default)]
    pub chapter_id: Option<String>,
    pub topic: String,
    pub practice_type: String,
    pub total_questions: u64,
    /// RFC 3339; `null` for no due date.
    #[serde(default)]
    pub due_at: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssignmentStateDto {
    NotStarted,
    Started,
    Done,
}

/// Where one student is with one assignment. `correct`/`total`/`submittedAt` only when `done`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AssignmentProgressDto {
    pub state: AssignmentStateDto,
    pub practice_set_id: Option<Uuid>,
    pub correct: Option<u16>,
    pub total: Option<u16>,
    #[serde(with = "instant::option")]
    #[schema(format = DateTime)]
    pub submitted_at: Option<DateTime<Utc>>,
}

impl From<AssignmentProgress> for AssignmentProgressDto {
    fn from(p: AssignmentProgress) -> Self {
        match p {
            AssignmentProgress::NotStarted => Self {
                state: AssignmentStateDto::NotStarted,
                practice_set_id: None,
                correct: None,
                total: None,
                submitted_at: None,
            },
            AssignmentProgress::Started { practice_set_id } => Self {
                state: AssignmentStateDto::Started,
                practice_set_id: Some(practice_set_id),
                correct: None,
                total: None,
                submitted_at: None,
            },
            AssignmentProgress::Done {
                practice_set_id,
                correct,
                total,
                submitted_at,
            } => Self {
                state: AssignmentStateDto::Done,
                practice_set_id: Some(practice_set_id),
                correct: Some(correct),
                total: Some(total),
                submitted_at: Some(submitted_at),
            },
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AssignmentMemberDto {
    pub student_id: Uuid,
    pub nickname: String,
    pub username: String,
    pub progress: AssignmentProgressDto,
}

impl From<AssignmentMemberStatus> for AssignmentMemberDto {
    fn from(m: AssignmentMemberStatus) -> Self {
        Self {
            student_id: m.student_id,
            nickname: m.nickname,
            username: m.username,
            progress: m.progress.into(),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AssignmentDetailDto {
    pub assignment: AssignmentDto,
    pub members: Vec<AssignmentMemberDto>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JoinClassRequest {
    /// The class code, with or without its dash, in any case.
    pub code: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct JoinedClassDto {
    pub class_id: Uuid,
    pub name: String,
    pub grade: u8,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StudentAssignmentDto {
    pub assignment: AssignmentDto,
    pub class_name: String,
    pub progress: AssignmentProgressDto,
}

impl From<StudentAssignment> for StudentAssignmentDto {
    fn from(s: StudentAssignment) -> Self {
        Self {
            assignment: s.assignment.into(),
            class_name: s.class_name,
            progress: s.progress.into(),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StudentAssignmentListDto {
    pub data: Vec<StudentAssignmentDto>,
    pub next_cursor: Option<String>,
}
