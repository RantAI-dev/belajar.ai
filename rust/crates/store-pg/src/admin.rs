//! `AdminStore` on Postgres. Each mutating method writes the change and its audit row in one
//! transaction; the last-active-superadmin guard counts and locks inside that same transaction.

use async_trait::async_trait;
use belajar_core::grade::{Grade, GradeError};
use belajar_core::roles::{AccountStatus, Role, may_remove_active_superadmin};
use belajar_ports::admin::{
    AdminStore, AdminUser, AuditEntry, NewCode, NewUser, UserChanges, UserFilter,
};
use belajar_ports::conversations::PageCursor;
use belajar_ports::store::StoreError;
use chrono::{DateTime, Utc};
use serde_json::{Map, Value, json};
use sqlx::{Postgres, Row};
use uuid::Uuid;

use crate::Db;
use crate::accounts::map_db_err;

/// One admin-list row.
#[derive(Debug, sqlx::FromRow)]
struct AdminRow {
    id: Uuid,
    username: String,
    nickname: String,
    grade: i16,
    email: Option<String>,
    role: String,
    status: String,
    created_at: DateTime<Utc>,
}

impl TryFrom<AdminRow> for AdminUser {
    type Error = StoreError;

    fn try_from(row: AdminRow) -> Result<Self, Self::Error> {
        let grade = u8::try_from(row.grade)
            .map_err(|_| drifted("student_profiles.grade is outside 1..=12"))
            .and_then(|g| {
                Grade::new(g).map_err(|GradeError::OutOfRange| {
                    drifted("student_profiles.grade is outside 1..=12")
                })
            })?;
        let role =
            Role::parse(&row.role).ok_or_else(|| drifted("users.role is not a known role"))?;
        let status = AccountStatus::parse(&row.status)
            .ok_or_else(|| drifted("users.status is not a known status"))?;
        Ok(AdminUser {
            id: row.id,
            username: row.username,
            nickname: row.nickname,
            grade,
            email: row.email,
            role,
            status,
            created_at: row.created_at,
        })
    }
}

fn drifted(text: &str) -> StoreError {
    StoreError::Internal(text.to_owned())
}

fn internal(err: sqlx::Error) -> StoreError {
    StoreError::Internal(err.to_string())
}

const ADMIN_SELECT: &str = "SELECT u.id, u.username, p.nickname, p.grade, u.email, u.role, \
     u.status, u.created_at FROM users u JOIN student_profiles p ON p.student_id = u.id";

async fn load_admin<'e, E>(executor: E, id: Uuid) -> Result<AdminUser, StoreError>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    let sql = format!("{ADMIN_SELECT} WHERE u.id = $1");
    let row = sqlx::query_as::<Postgres, AdminRow>(&sql)
        .bind(id)
        .fetch_optional(executor)
        .await
        .map_err(map_db_err)?;
    row.ok_or(StoreError::NotFound)?.try_into()
}

/// `%` and `_` typed by an admin mean themselves, never a wildcard.
fn like_pattern(query: &str) -> String {
    let escaped = query
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

fn audit_detail(changes: &UserChanges) -> Value {
    let mut detail = Map::new();
    let mut fields: Vec<&str> = Vec::new();
    if changes.nickname.is_some() {
        fields.push("nickname");
    }
    if changes.grade.is_some() {
        fields.push("grade");
    }
    if changes.email.is_some() {
        fields.push("email");
    }
    if let Some(role) = changes.role {
        fields.push("role");
        detail.insert("role".to_owned(), json!(role.as_str()));
    }
    if let Some(status) = changes.status {
        fields.push("status");
        detail.insert("status".to_owned(), json!(status.as_str()));
    }
    detail.insert("fields".to_owned(), json!(fields));
    Value::Object(detail)
}

/// A pending account with its profile, its `activate` code and the audit row, inside the caller's
/// transaction: admin pages and a teacher's class both create accounts this one way.
pub(crate) async fn insert_pending_user(
    tx: &mut sqlx::Transaction<'_, Postgres>,
    new: &NewUser<'_>,
    code: &NewCode<'_>,
    actor: Uuid,
    request_id: &str,
) -> Result<Uuid, StoreError> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO users (id, username, password_hash, role, status, email) \
             VALUES ($1, $2, NULL, $3, 'pending_setup', $4)",
    )
    .bind(id)
    .bind(new.username)
    .bind(new.role.as_str())
    .bind(new.email)
    .execute(tx.as_mut())
    .await
    .map_err(map_db_err)?;
    sqlx::query("INSERT INTO student_profiles (student_id, grade, nickname) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(i16::from(new.grade.get()))
        .bind(new.nickname)
        .execute(tx.as_mut())
        .await
        .map_err(map_db_err)?;
    sqlx::query(
        "INSERT INTO setup_codes (id, user_id, purpose, code_hash, expires_at, created_by) \
             VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(id)
    .bind(code.purpose.as_str())
    .bind(code.code_hash)
    .bind(code.expires_at)
    .bind(code.created_by)
    .execute(tx.as_mut())
    .await
    .map_err(map_db_err)?;
    write_audit(
        tx.as_mut(),
        actor,
        "user.created",
        Some(id),
        json!({ "role": new.role.as_str() }),
        request_id,
    )
    .await?;
    Ok(id)
}

pub(crate) async fn write_audit<'e, E>(
    executor: E,
    actor: Uuid,
    action: &str,
    target: Option<Uuid>,
    detail: Value,
    request_id: &str,
) -> Result<(), StoreError>
where
    E: sqlx::Executor<'e, Database = Postgres>,
{
    sqlx::query(
        "INSERT INTO audit_log (id, actor_id, action, target_user_id, detail, request_id) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(actor)
    .bind(action)
    .bind(target)
    .bind(detail)
    .bind(request_id)
    .execute(executor)
    .await
    .map_err(map_db_err)?;
    Ok(())
}

#[async_trait]
impl AdminStore for Db {
    async fn list_users(
        &self,
        filter: &UserFilter,
        after: Option<PageCursor>,
        limit: u32,
    ) -> Result<Vec<AdminUser>, StoreError> {
        let pattern = filter.query.as_deref().map(like_pattern);
        let role = filter.role.map(Role::as_str);
        let status = filter.status.map(AccountStatus::as_str);
        let (cursor_at, cursor_id) = match after {
            Some(cursor) => (Some(cursor.at), Some(cursor.id)),
            None => (None, None),
        };
        let rows = sqlx::query_as::<Postgres, AdminRow>(
            "SELECT u.id, u.username, p.nickname, p.grade, u.email, u.role, u.status, \
                 u.created_at \
             FROM users u JOIN student_profiles p ON p.student_id = u.id \
             WHERE ($1::text IS NULL OR u.username ILIKE $1 ESCAPE '\\' \
                    OR p.nickname ILIKE $1 ESCAPE '\\' OR u.email ILIKE $1 ESCAPE '\\') \
               AND ($2::text IS NULL OR u.role = $2) \
               AND ($3::text IS NULL OR u.status = $3) \
               AND ($4::timestamptz IS NULL OR (u.created_at, u.id) < ($4, $5)) \
             ORDER BY u.created_at DESC, u.id DESC \
             LIMIT $6",
        )
        .bind(pattern)
        .bind(role)
        .bind(status)
        .bind(cursor_at)
        .bind(cursor_id)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_err)?;
        rows.into_iter().map(TryInto::try_into).collect()
    }

    async fn admin_user(&self, id: Uuid) -> Result<AdminUser, StoreError> {
        load_admin(&self.pool, id).await
    }

    async fn create_user(
        &self,
        new: &NewUser<'_>,
        code: &NewCode<'_>,
        actor: Uuid,
        request_id: &str,
    ) -> Result<AdminUser, StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let id = insert_pending_user(&mut tx, new, code, actor, request_id).await?;
        let created = load_admin(&mut *tx, id).await?;
        tx.commit().await.map_err(internal)?;
        Ok(created)
    }

    async fn issue_code(
        &self,
        target: Uuid,
        code: &NewCode<'_>,
        actor: Uuid,
        request_id: &str,
    ) -> Result<(), StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let exists: Option<Uuid> = sqlx::query_scalar("SELECT id FROM users WHERE id = $1")
            .bind(target)
            .fetch_optional(tx.as_mut())
            .await
            .map_err(map_db_err)?;
        exists.ok_or(StoreError::NotFound)?;
        // Only the newest code of an account may work.
        sqlx::query(
            "UPDATE setup_codes SET used_at = now() WHERE user_id = $1 AND used_at IS NULL",
        )
        .bind(target)
        .execute(tx.as_mut())
        .await
        .map_err(map_db_err)?;
        sqlx::query(
            "INSERT INTO setup_codes (id, user_id, purpose, code_hash, expires_at, created_by) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::now_v7())
        .bind(target)
        .bind(code.purpose.as_str())
        .bind(code.code_hash)
        .bind(code.expires_at)
        .bind(code.created_by)
        .execute(tx.as_mut())
        .await
        .map_err(map_db_err)?;
        write_audit(
            tx.as_mut(),
            actor,
            "user.code_issued",
            Some(target),
            json!({ "purpose": code.purpose.as_str() }),
            request_id,
        )
        .await?;
        tx.commit().await.map_err(internal)?;
        Ok(())
    }

    async fn update_user(
        &self,
        target: Uuid,
        changes: &UserChanges,
        actor: Uuid,
        request_id: &str,
    ) -> Result<AdminUser, StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let row = sqlx::query("SELECT role, status FROM users WHERE id = $1 FOR UPDATE")
            .bind(target)
            .fetch_optional(tx.as_mut())
            .await
            .map_err(map_db_err)?;
        let Some(row) = row else {
            return Err(StoreError::NotFound);
        };
        let current_role: String = row.try_get("role").map_err(map_db_err)?;
        let current_status: String = row.try_get("status").map_err(map_db_err)?;

        let removes_superadmin = current_role == Role::Superadmin.as_str()
            && current_status == AccountStatus::Active.as_str()
            && (changes.role.is_some_and(|role| role != Role::Superadmin)
                || changes.status == Some(AccountStatus::Disabled));
        if removes_superadmin {
            // Locking every active superadmin makes two concurrent demotions take turns: the
            // second one then sees the first one's result and refuses to leave the app without one.
            let active: Vec<Uuid> = sqlx::query_scalar(
                "SELECT id FROM users WHERE role = 'superadmin' AND status = 'active' FOR UPDATE",
            )
            .fetch_all(tx.as_mut())
            .await
            .map_err(map_db_err)?;
            let others = i64::try_from(active.iter().filter(|id| **id != target).count())
                .unwrap_or(i64::MAX);
            if !may_remove_active_superadmin(others) {
                return Err(StoreError::Conflict);
            }
        }

        sqlx::query(
            "UPDATE users SET role = COALESCE($2, role), status = COALESCE($3, status), \
                 email = CASE WHEN $4 THEN $5 ELSE email END, updated_at = now() \
             WHERE id = $1",
        )
        .bind(target)
        .bind(changes.role.map(Role::as_str))
        .bind(changes.status.map(AccountStatus::as_str))
        .bind(changes.email.is_some())
        // An empty string clears the email: the CASE above then writes NULL.
        .bind(changes.email.as_deref().filter(|email| !email.is_empty()))
        .execute(tx.as_mut())
        .await
        .map_err(map_db_err)?;

        if changes.nickname.is_some() || changes.grade.is_some() {
            sqlx::query(
                "UPDATE student_profiles \
                 SET nickname = COALESCE($2, nickname), grade = COALESCE($3, grade), \
                     updated_at = now() \
                 WHERE student_id = $1",
            )
            .bind(target)
            .bind(changes.nickname.as_deref())
            .bind(changes.grade.map(|g| i16::from(g.get())))
            .execute(tx.as_mut())
            .await
            .map_err(map_db_err)?;
        }

        if changes.status == Some(AccountStatus::Disabled) {
            sqlx::query("DELETE FROM sessions WHERE user_id = $1")
                .bind(target)
                .execute(tx.as_mut())
                .await
                .map_err(map_db_err)?;
            // A code handed out before the account was disabled must not outlive the decision.
            sqlx::query(
                "UPDATE setup_codes SET used_at = now() WHERE user_id = $1 AND used_at IS NULL",
            )
            .bind(target)
            .execute(tx.as_mut())
            .await
            .map_err(map_db_err)?;
        }

        write_audit(
            tx.as_mut(),
            actor,
            "user.updated",
            Some(target),
            audit_detail(changes),
            request_id,
        )
        .await?;
        let updated = load_admin(&mut *tx, target).await?;
        tx.commit().await.map_err(internal)?;
        Ok(updated)
    }

    async fn record_audit(
        &self,
        actor: Uuid,
        action: &str,
        detail: Value,
        request_id: &str,
    ) -> Result<(), StoreError> {
        write_audit(&self.pool, actor, action, None, detail, request_id).await
    }

    async fn list_audit(
        &self,
        after: Option<PageCursor>,
        limit: u32,
    ) -> Result<Vec<AuditEntry>, StoreError> {
        let (cursor_at, cursor_id) = match after {
            Some(cursor) => (Some(cursor.at), Some(cursor.id)),
            None => (None, None),
        };
        let rows = sqlx::query(
            "SELECT a.id, a.actor_id, actor.username AS actor_username, a.action, \
                    a.target_user_id, target.username AS target_username, a.detail, \
                    a.request_id, a.created_at \
             FROM audit_log a \
             LEFT JOIN users actor ON actor.id = a.actor_id \
             LEFT JOIN users target ON target.id = a.target_user_id \
             WHERE ($1::timestamptz IS NULL OR (a.created_at, a.id) < ($1, $2)) \
             ORDER BY a.created_at DESC, a.id DESC LIMIT $3",
        )
        .bind(cursor_at)
        .bind(cursor_id)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(map_db_err)?;
        let mut entries = Vec::with_capacity(rows.len());
        for row in rows {
            entries.push(AuditEntry {
                id: row.try_get("id").map_err(map_db_err)?,
                actor_id: row.try_get("actor_id").map_err(map_db_err)?,
                actor_username: row.try_get("actor_username").map_err(map_db_err)?,
                action: row.try_get("action").map_err(map_db_err)?,
                target_user_id: row.try_get("target_user_id").map_err(map_db_err)?,
                target_username: row.try_get("target_username").map_err(map_db_err)?,
                detail: row.try_get("detail").map_err(map_db_err)?,
                request_id: row.try_get("request_id").map_err(map_db_err)?,
                created_at: row.try_get("created_at").map_err(map_db_err)?,
            });
        }
        Ok(entries)
    }
}
