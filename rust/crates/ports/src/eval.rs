//! The eval slice: runs of the answer-quality harness, queued from the admin pages, claimed and
//! finished by the eval worker, and reviewed case by case by a person.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::conversations::PageCursor;
use crate::store::StoreError;

/// Which case list a run executes: the fixed smoke list or the whole golden set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalKind {
    Smoke,
    Golden,
}

impl EvalKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Smoke => "smoke",
            Self::Golden => "golden",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "smoke" => Some(Self::Smoke),
            "golden" => Some(Self::Golden),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalRunStatus {
    Queued,
    Running,
    Done,
    Failed,
}

impl EvalRunStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "queued" => Some(Self::Queued),
            "running" => Some(Self::Running),
            "done" => Some(Self::Done),
            "failed" => Some(Self::Failed),
            _ => None,
        }
    }
}

/// `Infra` is an outage (network, timeout, 5xx), never a judgement of the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvalCaseStatus {
    Pass,
    Fail,
    Infra,
}

impl EvalCaseStatus {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::Infra => "infra",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "pass" => Some(Self::Pass),
            "fail" => Some(Self::Fail),
            "infra" => Some(Self::Infra),
            _ => None,
        }
    }
}

/// A person's verdict on a case that did not pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewVerdict {
    /// The answer is acceptable; the automatic check judged it wrongly.
    CheckWrong,
    /// The answer really is wrong: the failure stands.
    RealFailure,
}

impl ReviewVerdict {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CheckWrong => "check_wrong",
            Self::RealFailure => "real_failure",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "check_wrong" => Some(Self::CheckWrong),
            "real_failure" => Some(Self::RealFailure),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EvalCounts {
    pub total: u32,
    pub pass: u32,
    pub fail: u32,
    pub infra: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalRun {
    pub id: Uuid,
    pub kind: EvalKind,
    pub status: EvalRunStatus,
    pub requested_by: Option<String>,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub ended_at: Option<DateTime<Utc>>,
    pub git_commit: Option<String>,
    pub engine_host: Option<String>,
    pub counts: EvalCounts,
    pub timed_out: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EvalCheck {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalReview {
    pub verdict: ReviewVerdict,
    pub note: String,
    pub reviewer: Option<String>,
    pub reviewed_at: DateTime<Utc>,
}

/// One case of a run as the worker reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEvalCase {
    pub case_id: String,
    pub capability: String,
    pub category: String,
    pub grade: u8,
    pub status: EvalCaseStatus,
    pub elapsed_ms: u32,
    pub reason: Option<String>,
    pub preview: String,
    pub checks: Vec<EvalCheck>,
}

/// One case of a run as the admin pages read it, with the same case's status in the previous
/// finished run of the same kind, and its review if it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalCase {
    pub case: NewEvalCase,
    pub previous_status: Option<EvalCaseStatus>,
    pub review: Option<EvalReview>,
}

/// What the worker reports when a run ends. `error` is a short machine reason when the harness
/// could not run at all; the cases are then usually empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvalOutcome {
    pub succeeded: bool,
    pub git_commit: Option<String>,
    pub engine_host: Option<String>,
    pub timed_out: bool,
    pub error: Option<String>,
    pub cases: Vec<NewEvalCase>,
}

#[async_trait]
pub trait EvalStore: Send + Sync {
    /// Queues a run and writes the audit row in one transaction. Another run already queued or
    /// running answers `Conflict`; one abandoned for longer than `stale_after` is failed first.
    async fn queue_run(
        &self,
        kind: EvalKind,
        actor: Uuid,
        request_id: &str,
        now: DateTime<Utc>,
        stale_after: chrono::Duration,
    ) -> Result<EvalRun, StoreError>;

    /// Newest first, at most `limit` rows after `after`.
    async fn list_runs(
        &self,
        after: Option<PageCursor>,
        limit: u32,
    ) -> Result<Vec<EvalRun>, StoreError>;

    /// One run and its cases, failing ones first. `NotFound` when there is no such run.
    async fn run_detail(&self, id: Uuid) -> Result<(EvalRun, Vec<EvalCase>), StoreError>;

    /// The oldest queued run, now marked running; `None` when nothing waits. Runs abandoned for
    /// longer than `stale_after` are failed first.
    async fn claim_run(
        &self,
        now: DateTime<Utc>,
        stale_after: chrono::Duration,
    ) -> Result<Option<EvalRun>, StoreError>;

    /// Stores the outcome of a running run. `NotFound` for no such run, `Conflict` when the run is
    /// not running (already finished, or failed as abandoned).
    async fn finish_run(
        &self,
        id: Uuid,
        outcome: &EvalOutcome,
        now: DateTime<Utc>,
    ) -> Result<EvalRun, StoreError>;

    /// Sets the review of one case, replacing an earlier one, and writes the audit row.
    #[allow(
        clippy::too_many_arguments,
        reason = "one review is these fields; a struct would only rename them"
    )]
    async fn review_case(
        &self,
        run_id: Uuid,
        case_id: &str,
        verdict: ReviewVerdict,
        note: &str,
        actor: Uuid,
        request_id: &str,
        now: DateTime<Utc>,
    ) -> Result<EvalReview, StoreError>;

    /// Removes the review of one case, if any, and writes the audit row. `NotFound` for no such
    /// case.
    async fn clear_review(
        &self,
        run_id: Uuid,
        case_id: &str,
        actor: Uuid,
        request_id: &str,
    ) -> Result<(), StoreError>;
}
