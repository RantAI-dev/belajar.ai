//! The wire shapes of `/v1/admin/eval/*` and `/v1/eval/worker/*`.

use belajar_ports::eval::{
    EvalCase, EvalCaseStatus, EvalCheck, EvalKind, EvalReview, EvalRun, EvalRunStatus,
    ReviewVerdict,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::wire::instant;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum EvalKindDto {
    Smoke,
    Golden,
}

impl From<EvalKind> for EvalKindDto {
    fn from(k: EvalKind) -> Self {
        match k {
            EvalKind::Smoke => Self::Smoke,
            EvalKind::Golden => Self::Golden,
        }
    }
}

impl From<EvalKindDto> for EvalKind {
    fn from(k: EvalKindDto) -> Self {
        match k {
            EvalKindDto::Smoke => Self::Smoke,
            EvalKindDto::Golden => Self::Golden,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum EvalRunStatusDto {
    Queued,
    Running,
    Done,
    Failed,
}

impl From<EvalRunStatus> for EvalRunStatusDto {
    fn from(s: EvalRunStatus) -> Self {
        match s {
            EvalRunStatus::Queued => Self::Queued,
            EvalRunStatus::Running => Self::Running,
            EvalRunStatus::Done => Self::Done,
            EvalRunStatus::Failed => Self::Failed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum EvalCaseStatusDto {
    Pass,
    Fail,
    Infra,
}

impl From<EvalCaseStatus> for EvalCaseStatusDto {
    fn from(s: EvalCaseStatus) -> Self {
        match s {
            EvalCaseStatus::Pass => Self::Pass,
            EvalCaseStatus::Fail => Self::Fail,
            EvalCaseStatus::Infra => Self::Infra,
        }
    }
}

impl From<EvalCaseStatusDto> for EvalCaseStatus {
    fn from(s: EvalCaseStatusDto) -> Self {
        match s {
            EvalCaseStatusDto::Pass => Self::Pass,
            EvalCaseStatusDto::Fail => Self::Fail,
            EvalCaseStatusDto::Infra => Self::Infra,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReviewVerdictDto {
    /// The answer is fine; the automatic check was wrong.
    CheckWrong,
    /// The failure is real.
    RealFailure,
}

impl From<ReviewVerdict> for ReviewVerdictDto {
    fn from(v: ReviewVerdict) -> Self {
        match v {
            ReviewVerdict::CheckWrong => Self::CheckWrong,
            ReviewVerdict::RealFailure => Self::RealFailure,
        }
    }
}

impl From<ReviewVerdictDto> for ReviewVerdict {
    fn from(v: ReviewVerdictDto) -> Self {
        match v {
            ReviewVerdictDto::CheckWrong => Self::CheckWrong,
            ReviewVerdictDto::RealFailure => Self::RealFailure,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvalCountsDto {
    pub total: u32,
    pub pass: u32,
    pub fail: u32,
    pub infra: u32,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvalRunDto {
    pub id: Uuid,
    pub kind: EvalKindDto,
    pub status: EvalRunStatusDto,
    /// The username of who queued it, while that account exists.
    pub requested_by: Option<String>,
    #[serde(with = "instant")]
    #[schema(format = DateTime)]
    pub created_at: DateTime<Utc>,
    #[serde(with = "instant::option")]
    #[schema(format = DateTime)]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(with = "instant::option")]
    #[schema(format = DateTime)]
    pub ended_at: Option<DateTime<Utc>>,
    pub git_commit: Option<String>,
    pub engine_host: Option<String>,
    pub counts: EvalCountsDto,
    pub timed_out: bool,
    /// A machine reason when the run could not finish, such as `worker_lost`.
    pub error: Option<String>,
}

impl From<EvalRun> for EvalRunDto {
    fn from(r: EvalRun) -> Self {
        Self {
            id: r.id,
            kind: r.kind.into(),
            status: r.status.into(),
            requested_by: r.requested_by,
            created_at: r.created_at,
            started_at: r.started_at,
            ended_at: r.ended_at,
            git_commit: r.git_commit,
            engine_host: r.engine_host,
            counts: EvalCountsDto {
                total: r.counts.total,
                pass: r.counts.pass,
                fail: r.counts.fail,
                infra: r.counts.infra,
            },
            timed_out: r.timed_out,
            error: r.error,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvalRunListDto {
    pub data: Vec<EvalRunDto>,
    pub next_cursor: Option<String>,
    /// Whether this server can queue a run (an eval worker token is set).
    pub can_run: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvalCheckDto {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

impl From<EvalCheck> for EvalCheckDto {
    fn from(c: EvalCheck) -> Self {
        Self {
            name: c.name,
            passed: c.passed,
            detail: c.detail,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvalReviewDto {
    pub verdict: ReviewVerdictDto,
    pub note: String,
    pub reviewer: Option<String>,
    #[serde(with = "instant")]
    #[schema(format = DateTime)]
    pub reviewed_at: DateTime<Utc>,
}

impl From<EvalReview> for EvalReviewDto {
    fn from(r: EvalReview) -> Self {
        Self {
            verdict: r.verdict.into(),
            note: r.note,
            reviewer: r.reviewer,
            reviewed_at: r.reviewed_at,
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvalCaseDto {
    pub case_id: String,
    pub capability: String,
    pub category: String,
    pub grade: u8,
    pub status: EvalCaseStatusDto,
    pub elapsed_ms: u32,
    pub reason: Option<String>,
    /// The start of the answer the engine gave.
    pub preview: String,
    pub checks: Vec<EvalCheckDto>,
    /// The same case in the previous finished run of the same kind; `null` when it was not there.
    pub previous_status: Option<EvalCaseStatusDto>,
    pub review: Option<EvalReviewDto>,
}

impl From<EvalCase> for EvalCaseDto {
    fn from(c: EvalCase) -> Self {
        Self {
            case_id: c.case.case_id,
            capability: c.case.capability,
            category: c.case.category,
            grade: c.case.grade,
            status: c.case.status.into(),
            elapsed_ms: c.case.elapsed_ms,
            reason: c.case.reason,
            preview: c.case.preview,
            checks: c.case.checks.into_iter().map(EvalCheckDto::from).collect(),
            previous_status: c.previous_status.map(EvalCaseStatusDto::from),
            review: c.review.map(EvalReviewDto::from),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvalRunDetailDto {
    pub run: EvalRunDto,
    pub cases: Vec<EvalCaseDto>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueueEvalRunRequest {
    pub kind: EvalKindDto,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReviewCaseRequest {
    pub verdict: ReviewVerdictDto,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListEvalRunsQuery {
    pub cursor: Option<String>,
    pub limit: Option<String>,
}

/// One case as the worker reports it.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkerCaseDto {
    pub case_id: String,
    pub capability: String,
    pub category: String,
    pub grade: u8,
    pub status: EvalCaseStatusDto,
    pub elapsed_ms: u32,
    pub reason: Option<String>,
    pub preview: String,
    pub checks: Vec<EvalCheckDto>,
}

/// The end of a run, from the worker.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FinishEvalRunRequest {
    /// `false` when the harness could not run (bad config, crash); `error` then says why.
    pub succeeded: bool,
    pub git_commit: Option<String>,
    pub engine_host: Option<String>,
    #[serde(default)]
    pub timed_out: bool,
    pub error: Option<String>,
    pub cases: Vec<WorkerCaseDto>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ClaimedEvalRunDto {
    pub id: Uuid,
    pub kind: EvalKindDto,
}
