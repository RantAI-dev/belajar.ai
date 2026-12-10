//! `EvalStore` on Postgres. One run may be queued or running at a time (a partial unique index);
//! the worker claims with `FOR UPDATE SKIP LOCKED`, and a run abandoned by a dead worker is failed
//! before the next one is queued or claimed, so the queue never stays blocked.

use async_trait::async_trait;
use belajar_ports::conversations::PageCursor;
use belajar_ports::eval::{
    EvalCase, EvalCaseStatus, EvalCheck, EvalCounts, EvalKind, EvalOutcome, EvalReview, EvalRun,
    EvalRunStatus, EvalStore, NewEvalCase, ReviewVerdict,
};
use belajar_ports::store::StoreError;
use chrono::{DateTime, Duration, Utc};
use serde_json::json;
use sqlx::{Postgres, Row};
use uuid::Uuid;

use crate::Db;
use crate::admin::write_audit;

#[derive(Debug, sqlx::FromRow)]
struct RunRow {
    id: Uuid,
    kind: String,
    status: String,
    requested_by: Option<String>,
    created_at: DateTime<Utc>,
    started_at: Option<DateTime<Utc>>,
    ended_at: Option<DateTime<Utc>>,
    git_commit: Option<String>,
    engine_host: Option<String>,
    total: i32,
    pass: i32,
    fail: i32,
    infra: i32,
    timed_out: bool,
    error: Option<String>,
}

fn drifted(text: &str) -> StoreError {
    StoreError::Internal(text.to_owned())
}

fn internal(err: sqlx::Error) -> StoreError {
    StoreError::Internal(err.to_string())
}

fn count(value: i32) -> u32 {
    u32::try_from(value).unwrap_or(0)
}

impl TryFrom<RunRow> for EvalRun {
    type Error = StoreError;

    fn try_from(row: RunRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: row.id,
            kind: EvalKind::parse(&row.kind).ok_or_else(|| drifted("eval_runs.kind is unknown"))?,
            status: EvalRunStatus::parse(&row.status)
                .ok_or_else(|| drifted("eval_runs.status is unknown"))?,
            requested_by: row.requested_by,
            created_at: row.created_at,
            started_at: row.started_at,
            ended_at: row.ended_at,
            git_commit: row.git_commit,
            engine_host: row.engine_host,
            counts: EvalCounts {
                total: count(row.total),
                pass: count(row.pass),
                fail: count(row.fail),
                infra: count(row.infra),
            },
            timed_out: row.timed_out,
            error: row.error,
        })
    }
}

const RUN_SELECT: &str = "SELECT r.id, r.kind, r.status, u.username AS requested_by, r.created_at, \
     r.started_at, r.ended_at, r.git_commit, r.engine_host, r.total, r.pass, r.fail, r.infra, \
     r.timed_out, r.error FROM eval_runs r LEFT JOIN users u ON u.id = r.requested_by";

async fn load_run<'e, E>(executor: E, id: Uuid) -> Result<EvalRun, StoreError>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    let sql = format!("{RUN_SELECT} WHERE r.id = $1");
    sqlx::query_as::<Postgres, RunRow>(&sql)
        .bind(id)
        .fetch_optional(executor)
        .await
        .map_err(internal)?
        .ok_or(StoreError::NotFound)
        .and_then(EvalRun::try_from)
}

/// Fails every run a worker took and never finished, and every queued run nobody picked up.
async fn fail_abandoned<'e, E>(
    executor: E,
    now: DateTime<Utc>,
    stale_after: Duration,
) -> Result<(), StoreError>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query(
        "UPDATE eval_runs SET status = 'failed', ended_at = $1, \
             error = CASE status WHEN 'running' THEN 'worker_lost' ELSE 'not_picked_up' END \
         WHERE status IN ('queued', 'running') AND COALESCE(started_at, created_at) < $2",
    )
    .bind(now)
    .bind(now - stale_after)
    .execute(executor)
    .await
    .map_err(internal)?;
    Ok(())
}

fn case_status(text: &str) -> Result<EvalCaseStatus, StoreError> {
    EvalCaseStatus::parse(text).ok_or_else(|| drifted("eval_cases.status is unknown"))
}

fn review_of(row: &sqlx::postgres::PgRow) -> Result<Option<EvalReview>, StoreError> {
    let verdict: Option<String> = row.try_get("verdict").map_err(internal)?;
    let Some(verdict) = verdict else {
        return Ok(None);
    };
    Ok(Some(EvalReview {
        verdict: ReviewVerdict::parse(&verdict)
            .ok_or_else(|| drifted("eval_reviews.verdict is unknown"))?,
        note: row
            .try_get::<Option<String>, _>("note")
            .map_err(internal)?
            .unwrap_or_default(),
        reviewer: row.try_get("reviewer").map_err(internal)?,
        reviewed_at: row
            .try_get::<Option<DateTime<Utc>>, _>("reviewed_at")
            .map_err(internal)?
            .ok_or_else(|| drifted("eval_reviews.reviewed_at is null"))?,
    }))
}

fn case_of(row: &sqlx::postgres::PgRow) -> Result<EvalCase, StoreError> {
    let grade: i16 = row.try_get("grade").map_err(internal)?;
    let elapsed: i32 = row.try_get("elapsed_ms").map_err(internal)?;
    let checks: serde_json::Value = row.try_get("checks").map_err(internal)?;
    let previous: Option<String> = row.try_get("previous_status").map_err(internal)?;
    let status: String = row.try_get("status").map_err(internal)?;
    Ok(EvalCase {
        case: NewEvalCase {
            case_id: row.try_get("case_id").map_err(internal)?,
            capability: row.try_get("capability").map_err(internal)?,
            category: row.try_get("category").map_err(internal)?,
            grade: u8::try_from(grade).map_err(|_| drifted("eval_cases.grade is out of range"))?,
            status: case_status(&status)?,
            elapsed_ms: u32::try_from(elapsed).unwrap_or(0),
            reason: row.try_get("reason").map_err(internal)?,
            preview: row.try_get("preview").map_err(internal)?,
            checks: serde_json::from_value::<Vec<EvalCheck>>(checks)
                .map_err(|_| drifted("eval_cases.checks is not a check list"))?,
        },
        previous_status: previous.as_deref().map(case_status).transpose()?,
        review: review_of(row)?,
    })
}

#[async_trait]
impl EvalStore for Db {
    async fn queue_run(
        &self,
        kind: EvalKind,
        actor: Uuid,
        request_id: &str,
        now: DateTime<Utc>,
        stale_after: Duration,
    ) -> Result<EvalRun, StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        fail_abandoned(&mut *tx, now, stale_after).await?;
        let id = Uuid::now_v7();
        let inserted = sqlx::query(
            "INSERT INTO eval_runs (id, kind, status, requested_by, created_at) \
             VALUES ($1, $2, 'queued', $3, $4)",
        )
        .bind(id)
        .bind(kind.as_str())
        .bind(actor)
        .bind(now)
        .execute(&mut *tx)
        .await;
        if let Err(err) = inserted {
            let active = err
                .as_database_error()
                .and_then(|e| e.constraint())
                .is_some_and(|c| c == "uq_eval_runs_one_active");
            return Err(if active {
                StoreError::Conflict
            } else {
                internal(err)
            });
        }
        write_audit(
            &mut *tx,
            actor,
            "eval.run_queued",
            None,
            json!({ "runId": id, "kind": kind.as_str() }),
            request_id,
        )
        .await?;
        let run = load_run(&mut *tx, id).await?;
        tx.commit().await.map_err(internal)?;
        Ok(run)
    }

    async fn list_runs(
        &self,
        after: Option<PageCursor>,
        limit: u32,
    ) -> Result<Vec<EvalRun>, StoreError> {
        let (cursor_at, cursor_id) = match after {
            Some(cursor) => (Some(cursor.at), Some(cursor.id)),
            None => (None, None),
        };
        let sql = format!(
            "{RUN_SELECT} WHERE ($1::timestamptz IS NULL OR (r.created_at, r.id) < ($1, $2)) \
             ORDER BY r.created_at DESC, r.id DESC LIMIT $3"
        );
        sqlx::query_as::<Postgres, RunRow>(&sql)
            .bind(cursor_at)
            .bind(cursor_id)
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await
            .map_err(internal)?
            .into_iter()
            .map(EvalRun::try_from)
            .collect()
    }

    async fn run_detail(&self, id: Uuid) -> Result<(EvalRun, Vec<EvalCase>), StoreError> {
        let run = load_run(&self.pool, id).await?;
        // The previous run is the newest finished run of the same kind created before this one.
        let rows = sqlx::query(
            "WITH prev AS ( \
                 SELECT p.id FROM eval_runs p, eval_runs cur \
                 WHERE cur.id = $1 AND p.kind = cur.kind AND p.status = 'done' \
                   AND (p.created_at, p.id) < (cur.created_at, cur.id) \
                 ORDER BY p.created_at DESC, p.id DESC LIMIT 1) \
             SELECT c.case_id, c.capability, c.category, c.grade, c.status, c.elapsed_ms, \
                    c.reason, c.preview, c.checks, pc.status AS previous_status, \
                    rv.verdict, rv.note, ru.username AS reviewer, rv.reviewed_at \
             FROM eval_cases c \
             LEFT JOIN eval_cases pc ON pc.run_id = (SELECT id FROM prev) AND pc.case_id = c.case_id \
             LEFT JOIN eval_reviews rv ON rv.run_id = c.run_id AND rv.case_id = c.case_id \
             LEFT JOIN users ru ON ru.id = rv.reviewer_id \
             WHERE c.run_id = $1 \
             ORDER BY CASE c.status WHEN 'fail' THEN 0 WHEN 'infra' THEN 1 ELSE 2 END, c.case_id",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        let cases = rows.iter().map(case_of).collect::<Result<Vec<_>, _>>()?;
        Ok((run, cases))
    }

    async fn claim_run(
        &self,
        now: DateTime<Utc>,
        stale_after: Duration,
    ) -> Result<Option<EvalRun>, StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        fail_abandoned(&mut *tx, now, stale_after).await?;
        let claimed: Option<Uuid> = sqlx::query_scalar(
            "UPDATE eval_runs SET status = 'running', started_at = $1 \
             WHERE id = (SELECT id FROM eval_runs WHERE status = 'queued' \
                         ORDER BY created_at, id LIMIT 1 FOR UPDATE SKIP LOCKED) \
             RETURNING id",
        )
        .bind(now)
        .fetch_optional(&mut *tx)
        .await
        .map_err(internal)?;
        let run = match claimed {
            Some(id) => Some(load_run(&mut *tx, id).await?),
            None => None,
        };
        tx.commit().await.map_err(internal)?;
        Ok(run)
    }

    async fn finish_run(
        &self,
        id: Uuid,
        outcome: &EvalOutcome,
        now: DateTime<Utc>,
    ) -> Result<EvalRun, StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let status: Option<String> =
            sqlx::query_scalar("SELECT status FROM eval_runs WHERE id = $1 FOR UPDATE")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(internal)?;
        match status.as_deref() {
            None => return Err(StoreError::NotFound),
            Some("running") => {}
            Some(_) => return Err(StoreError::Conflict),
        }
        let mut counts = EvalCounts::default();
        for case in &outcome.cases {
            counts.total += 1;
            match case.status {
                EvalCaseStatus::Pass => counts.pass += 1,
                EvalCaseStatus::Fail => counts.fail += 1,
                EvalCaseStatus::Infra => counts.infra += 1,
            }
            let checks = serde_json::to_value(&case.checks)
                .map_err(|err| StoreError::Internal(err.to_string()))?;
            sqlx::query(
                "INSERT INTO eval_cases (run_id, case_id, capability, category, grade, status, \
                     elapsed_ms, reason, preview, checks) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
                 ON CONFLICT (run_id, case_id) DO NOTHING",
            )
            .bind(id)
            .bind(&case.case_id)
            .bind(&case.capability)
            .bind(&case.category)
            .bind(i16::from(case.grade))
            .bind(case.status.as_str())
            .bind(i32::try_from(case.elapsed_ms).unwrap_or(i32::MAX))
            .bind(&case.reason)
            .bind(&case.preview)
            .bind(checks)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
        }
        let as_int = |n: u32| i32::try_from(n).unwrap_or(i32::MAX);
        sqlx::query(
            "UPDATE eval_runs SET status = $2, ended_at = $3, git_commit = $4, engine_host = $5, \
                 total = $6, pass = $7, fail = $8, infra = $9, timed_out = $10, error = $11 \
             WHERE id = $1",
        )
        .bind(id)
        .bind(if outcome.succeeded { "done" } else { "failed" })
        .bind(now)
        .bind(&outcome.git_commit)
        .bind(&outcome.engine_host)
        .bind(as_int(counts.total))
        .bind(as_int(counts.pass))
        .bind(as_int(counts.fail))
        .bind(as_int(counts.infra))
        .bind(outcome.timed_out)
        .bind(&outcome.error)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
        let run = load_run(&mut *tx, id).await?;
        tx.commit().await.map_err(internal)?;
        Ok(run)
    }

    async fn review_case(
        &self,
        run_id: Uuid,
        case_id: &str,
        verdict: ReviewVerdict,
        note: &str,
        actor: Uuid,
        request_id: &str,
        now: DateTime<Utc>,
    ) -> Result<EvalReview, StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let exists: Option<i32> =
            sqlx::query_scalar("SELECT 1 FROM eval_cases WHERE run_id = $1 AND case_id = $2")
                .bind(run_id)
                .bind(case_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(internal)?;
        if exists.is_none() {
            return Err(StoreError::NotFound);
        }
        sqlx::query(
            "INSERT INTO eval_reviews (run_id, case_id, verdict, note, reviewer_id, reviewed_at) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             ON CONFLICT (run_id, case_id) DO UPDATE SET verdict = EXCLUDED.verdict, \
                 note = EXCLUDED.note, reviewer_id = EXCLUDED.reviewer_id, \
                 reviewed_at = EXCLUDED.reviewed_at",
        )
        .bind(run_id)
        .bind(case_id)
        .bind(verdict.as_str())
        .bind(note)
        .bind(actor)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(internal)?;
        write_audit(
            &mut *tx,
            actor,
            "eval.case_reviewed",
            None,
            json!({ "runId": run_id, "caseId": case_id, "verdict": verdict.as_str() }),
            request_id,
        )
        .await?;
        let reviewer: Option<String> =
            sqlx::query_scalar("SELECT username FROM users WHERE id = $1")
                .bind(actor)
                .fetch_optional(&mut *tx)
                .await
                .map_err(internal)?;
        tx.commit().await.map_err(internal)?;
        Ok(EvalReview {
            verdict,
            note: note.to_owned(),
            reviewer,
            reviewed_at: now,
        })
    }

    async fn clear_review(
        &self,
        run_id: Uuid,
        case_id: &str,
        actor: Uuid,
        request_id: &str,
    ) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let exists: Option<i32> =
            sqlx::query_scalar("SELECT 1 FROM eval_cases WHERE run_id = $1 AND case_id = $2")
                .bind(run_id)
                .bind(case_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(internal)?;
        if exists.is_none() {
            return Err(StoreError::NotFound);
        }
        let removed = sqlx::query("DELETE FROM eval_reviews WHERE run_id = $1 AND case_id = $2")
            .bind(run_id)
            .bind(case_id)
            .execute(&mut *tx)
            .await
            .map_err(internal)?;
        if removed.rows_affected() > 0 {
            write_audit(
                &mut *tx,
                actor,
                "eval.review_cleared",
                None,
                json!({ "runId": run_id, "caseId": case_id }),
                request_id,
            )
            .await?;
        }
        tx.commit().await.map_err(internal)?;
        Ok(())
    }
}
