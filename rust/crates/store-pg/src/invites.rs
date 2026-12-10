//! `InviteStore` on Postgres: teacher invitations and the accounts made with them.

use async_trait::async_trait;
use belajar_ports::accounts::StudentAccount;
use belajar_ports::conversations::PageCursor;
use belajar_ports::invites::{InviteStore, NewTeacher, TeacherInvite};
use belajar_ports::store::StoreError;
use chrono::{DateTime, Utc};
use serde_json::json;
use sqlx::Row;
use sqlx::postgres::PgRow;
use uuid::Uuid;

use crate::Db;
use crate::admin::write_audit;

fn internal(err: sqlx::Error) -> StoreError {
    StoreError::Internal(err.to_string())
}

fn map_db_err(err: sqlx::Error) -> StoreError {
    crate::accounts::map_db_err(err)
}

const INVITE_SELECT: &str = "SELECT i.id, i.note, creator.username AS created_by_username, \
        i.created_at, i.expires_at, i.used_at, invitee.username AS used_by_username, i.revoked_at \
     FROM teacher_invites i \
     LEFT JOIN users creator ON creator.id = i.created_by \
     LEFT JOIN users invitee ON invitee.id = i.used_by";

fn invite_of(row: &PgRow) -> Result<TeacherInvite, StoreError> {
    Ok(TeacherInvite {
        id: row.try_get("id").map_err(internal)?,
        note: row.try_get("note").map_err(internal)?,
        created_by_username: row.try_get("created_by_username").map_err(internal)?,
        created_at: row.try_get("created_at").map_err(internal)?,
        expires_at: row.try_get("expires_at").map_err(internal)?,
        used_at: row.try_get("used_at").map_err(internal)?,
        used_by_username: row.try_get("used_by_username").map_err(internal)?,
        revoked_at: row.try_get("revoked_at").map_err(internal)?,
    })
}

async fn load_invite<'e, E>(executor: E, id: Uuid) -> Result<TeacherInvite, StoreError>
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    let sql = format!("{INVITE_SELECT} WHERE i.id = $1");
    let row = sqlx::query(&sql)
        .bind(id)
        .fetch_optional(executor)
        .await
        .map_err(internal)?
        .ok_or(StoreError::NotFound)?;
    invite_of(&row)
}

#[async_trait]
impl InviteStore for Db {
    async fn create_invite(
        &self,
        actor: Uuid,
        note: &str,
        code_hash: &[u8],
        expires_at: DateTime<Utc>,
        request_id: &str,
    ) -> Result<TeacherInvite, StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO teacher_invites (id, code_hash, note, created_by, expires_at) \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(id)
        .bind(code_hash)
        .bind(note)
        .bind(actor)
        .bind(expires_at)
        .execute(tx.as_mut())
        .await
        .map_err(map_db_err)?;
        write_audit(
            tx.as_mut(),
            actor,
            "invite.created",
            None,
            json!({ "inviteId": id, "note": note }),
            request_id,
        )
        .await?;
        let invite = load_invite(tx.as_mut(), id).await?;
        tx.commit().await.map_err(internal)?;
        Ok(invite)
    }

    async fn list_invites(
        &self,
        after: Option<PageCursor>,
        limit: u32,
    ) -> Result<Vec<TeacherInvite>, StoreError> {
        let (cursor_at, cursor_id) = match after {
            Some(cursor) => (Some(cursor.at), Some(cursor.id)),
            None => (None, None),
        };
        let sql = format!(
            "{INVITE_SELECT} \
             WHERE ($1::timestamptz IS NULL OR (i.created_at, i.id) < ($1, $2)) \
             ORDER BY i.created_at DESC, i.id DESC LIMIT $3"
        );
        let rows = sqlx::query(&sql)
            .bind(cursor_at)
            .bind(cursor_id)
            .bind(i64::from(limit))
            .fetch_all(&self.pool)
            .await
            .map_err(internal)?;
        rows.iter().map(invite_of).collect()
    }

    async fn revoke_invite(
        &self,
        actor: Uuid,
        invite: Uuid,
        request_id: &str,
    ) -> Result<TeacherInvite, StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        let state: Option<(Option<DateTime<Utc>>, Option<DateTime<Utc>>)> = sqlx::query_as(
            "SELECT used_at, revoked_at FROM teacher_invites WHERE id = $1 FOR UPDATE",
        )
        .bind(invite)
        .fetch_optional(tx.as_mut())
        .await
        .map_err(internal)?;
        match state {
            None => return Err(StoreError::NotFound),
            Some((Some(_), _)) => return Err(StoreError::Conflict),
            Some((None, Some(_))) => {}
            Some((None, None)) => {
                sqlx::query("UPDATE teacher_invites SET revoked_at = now() WHERE id = $1")
                    .bind(invite)
                    .execute(tx.as_mut())
                    .await
                    .map_err(internal)?;
                write_audit(
                    tx.as_mut(),
                    actor,
                    "invite.revoked",
                    None,
                    json!({ "inviteId": invite }),
                    request_id,
                )
                .await?;
            }
        }
        let found = load_invite(tx.as_mut(), invite).await?;
        tx.commit().await.map_err(internal)?;
        Ok(found)
    }

    async fn redeem_invite(
        &self,
        code_hash: &[u8],
        new: &NewTeacher<'_>,
        now: DateTime<Utc>,
        request_id: &str,
    ) -> Result<StudentAccount, StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        // The conditions sit on the row being updated: a second call that waited on the same
        // row re-checks `used_at` after the lock and finds nothing. One code, one account.
        let invite: Option<Uuid> = sqlx::query_scalar(
            "UPDATE teacher_invites SET used_at = $2 \
             WHERE code_hash = $1 AND used_at IS NULL AND revoked_at IS NULL AND expires_at > $2 \
             RETURNING id",
        )
        .bind(code_hash)
        .bind(now)
        .fetch_optional(tx.as_mut())
        .await
        .map_err(internal)?;
        let Some(invite) = invite else {
            return Err(StoreError::NotFound);
        };
        let id = Uuid::now_v7();
        // A taken username or email is a unique violation: `Conflict`, and the rollback leaves
        // the invitation unused for another try.
        sqlx::query(
            "INSERT INTO users (id, username, password_hash, role, status, email) \
             VALUES ($1, $2, $3, 'teacher', 'active', $4)",
        )
        .bind(id)
        .bind(new.username)
        .bind(new.password_hash)
        .bind(new.email)
        .execute(tx.as_mut())
        .await
        .map_err(map_db_err)?;
        sqlx::query(
            "INSERT INTO student_profiles (student_id, grade, nickname) VALUES ($1, $2, $3)",
        )
        .bind(id)
        .bind(i16::from(new.grade.get()))
        .bind(new.nickname)
        .execute(tx.as_mut())
        .await
        .map_err(map_db_err)?;
        sqlx::query("UPDATE teacher_invites SET used_by = $2 WHERE id = $1")
            .bind(invite)
            .bind(id)
            .execute(tx.as_mut())
            .await
            .map_err(internal)?;
        write_audit(
            tx.as_mut(),
            id,
            "invite.used",
            Some(id),
            json!({ "inviteId": invite, "role": "teacher" }),
            request_id,
        )
        .await?;
        let account = crate::accounts::load_student(&mut *tx, id).await?;
        tx.commit().await.map_err(internal)?;
        Ok(account)
    }
}
