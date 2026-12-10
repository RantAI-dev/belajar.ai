//! The teacher area: a teacher's classes, the students in them, how those students are doing, and
//! practice assigned to a class. Every teacher method takes the teacher's id and answers
//! `NotFound` for a class that is not theirs, exactly as for one that does not exist.

use async_trait::async_trait;
use belajar_core::grade::Grade;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::admin::{NewCode, NewUser};
use crate::store::StoreError;
use crate::upstream::PracticeType;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Class {
    pub id: Uuid,
    pub name: String,
    pub grade: Grade,
    /// Normalized (uppercase, no dash); the server formats it for people.
    pub join_code: String,
    pub member_count: u32,
    pub created_at: DateTime<Utc>,
}

/// One student of a class and how they are doing, for the teacher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassMember {
    pub student_id: Uuid,
    pub username: String,
    pub nickname: String,
    /// `pending_setup` until the student activates the account with its code.
    pub pending: bool,
    pub joined_at: DateTime<Utc>,
    /// The newest practice, lesson or conversation activity; `None` when there is none yet.
    pub last_active_at: Option<DateTime<Utc>>,
    /// Practice sets submitted in the last 7 days.
    pub practice_week: u32,
    /// Correct answers over questions in practice submitted in the last 30 days, 0–100.
    pub score_month: Option<u8>,
    /// Assignments of this class the student has submitted.
    pub assignments_done: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewAssignment<'a> {
    pub title: &'a str,
    pub subject_id: &'a str,
    pub chapter_id: Option<&'a str>,
    pub topic: &'a str,
    pub practice_type: PracticeType,
    pub total_questions: u16,
    pub due_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub id: Uuid,
    pub class_id: Uuid,
    pub title: String,
    pub subject_id: String,
    pub chapter_id: Option<String>,
    pub topic: String,
    pub practice_type: PracticeType,
    pub total_questions: u16,
    pub due_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    /// Members who submitted a set for it.
    pub done_count: u32,
}

/// Where one student is with one assignment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssignmentProgress {
    NotStarted,
    /// A set exists and is not submitted yet.
    Started {
        practice_set_id: Uuid,
    },
    /// The best submitted set: correct answers out of its questions.
    Done {
        practice_set_id: Uuid,
        correct: u16,
        total: u16,
        submitted_at: DateTime<Utc>,
    },
}

/// One member's row on an assignment's page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssignmentMemberStatus {
    pub student_id: Uuid,
    pub nickname: String,
    pub username: String,
    pub progress: AssignmentProgress,
}

/// An assignment as a student sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudentAssignment {
    pub assignment: Assignment,
    pub class_name: String,
    pub progress: AssignmentProgress,
}

#[async_trait]
pub trait ClassStore: Send + Sync {
    /// The teacher's classes that are not archived, newest first.
    async fn list_classes(&self, teacher: Uuid) -> Result<Vec<Class>, StoreError>;

    /// A new class with `join_code` (normalized). A taken code answers `Conflict`; the caller
    /// draws another.
    async fn create_class(
        &self,
        teacher: Uuid,
        name: &str,
        grade: Grade,
        join_code: &str,
        now: DateTime<Utc>,
    ) -> Result<Class, StoreError>;

    async fn get_class(&self, teacher: Uuid, class: Uuid) -> Result<Class, StoreError>;

    /// Gives the class a new join code; the old one stops working.
    async fn replace_join_code(
        &self,
        teacher: Uuid,
        class: Uuid,
        join_code: &str,
    ) -> Result<Class, StoreError>;

    /// Students of the class with their progress, by nickname. `now` bounds the week and month.
    async fn class_members(
        &self,
        teacher: Uuid,
        class: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Vec<ClassMember>, StoreError>;

    /// Creates a student account (pending, with its activation code) in the class, and writes the
    /// audit row, in one transaction. A taken username answers `Conflict`.
    async fn create_class_student(
        &self,
        teacher: Uuid,
        class: Uuid,
        new: &NewUser<'_>,
        code: &NewCode<'_>,
        request_id: &str,
        now: DateTime<Utc>,
    ) -> Result<ClassMember, StoreError>;

    /// The student's id when they are a member of the teacher's class; `NotFound` otherwise.
    async fn class_student(
        &self,
        teacher: Uuid,
        class: Uuid,
        student: Uuid,
    ) -> Result<Uuid, StoreError>;

    /// Takes a student out of the class; the account stays.
    async fn remove_member(
        &self,
        teacher: Uuid,
        class: Uuid,
        student: Uuid,
    ) -> Result<(), StoreError>;

    /// A student joins the class with this normalized code. `NotFound` for no such open class;
    /// joining again is a no-op. Returns the class name and grade.
    async fn join_class(
        &self,
        student: Uuid,
        join_code: &str,
        now: DateTime<Utc>,
    ) -> Result<(Uuid, String, Grade), StoreError>;

    async fn create_assignment(
        &self,
        teacher: Uuid,
        class: Uuid,
        new: &NewAssignment<'_>,
        now: DateTime<Utc>,
    ) -> Result<Assignment, StoreError>;

    /// Replaces an assignment's fields. The title and due date always change; the subject,
    /// chapter, topic, kind and count only while no student has a set for it, else `Conflict`
    /// and nothing changes. `NotFound` for another teacher's class or another class's assignment.
    async fn update_assignment(
        &self,
        teacher: Uuid,
        class: Uuid,
        assignment: Uuid,
        changed: &NewAssignment<'_>,
        now: DateTime<Utc>,
    ) -> Result<Assignment, StoreError>;

    /// Deletes an assignment. Sets students already made for it stay theirs, as ordinary practice.
    async fn delete_assignment(
        &self,
        teacher: Uuid,
        class: Uuid,
        assignment: Uuid,
    ) -> Result<(), StoreError>;

    /// The class's assignments, newest first.
    async fn list_assignments(
        &self,
        teacher: Uuid,
        class: Uuid,
    ) -> Result<Vec<Assignment>, StoreError>;

    /// One assignment of the teacher's class and every member's progress on it.
    async fn assignment_status(
        &self,
        teacher: Uuid,
        class: Uuid,
        assignment: Uuid,
    ) -> Result<(Assignment, Vec<AssignmentMemberStatus>), StoreError>;

    /// Assignments of every class the student is in, with their progress: open ones first by due
    /// date, then the rest.
    async fn student_assignments(
        &self,
        student: Uuid,
    ) -> Result<Vec<StudentAssignment>, StoreError>;

    /// One assignment the student may do (they are in its class); `NotFound` otherwise.
    async fn student_assignment(
        &self,
        student: Uuid,
        assignment: Uuid,
    ) -> Result<Assignment, StoreError>;
}
