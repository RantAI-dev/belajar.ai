//! `SetupStore` on Postgres: the single bootstrap token, and the one-time codes that let an account
//! choose its password.

use async_trait::async_trait;
use belajar_core::roles::{AccountStatus, Role};
use belajar_core::secret::constant_time_eq;
use belajar_ports::accounts::StudentAccount;
use belajar_ports::setup::{NewSuperadmin, SetupStore};
use belajar_ports::store::StoreError;
use chrono::{DateTime, Utc};
use serde_json::json;
use uuid::Uuid;

use crate::Db;

/// One advisory key, so two servers starting at the same moment replace the token one after the
/// other instead of both believing they wrote it.
const BOOTSTRAP_LOCK: i64 = 42_001_000;

fn internal(err: sqlx::Error) -> StoreError {
    StoreError::Internal(err.to_string())
}

fn map_db_err(err: sqlx::Error) -> StoreError {
    crate::accounts::map_db_err(err)
}

#[async_trait]
impl SetupStore for Db {
    async fn has_superadmin(&self) -> Result<bool, StoreError> {
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE role = 'superadmin')")
                .fetch_one(&self.pool)
                .await
                .map_err(map_db_err)?;
        Ok(exists)
    }

    async fn prepare_bootstrap_token(&self, token_hash: &[u8]) -> Result<bool, StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(BOOTSTRAP_LOCK)
            .execute(tx.as_mut())
            .await
            .map_err(map_db_err)?;
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE role = 'superadmin')")
                .fetch_one(tx.as_mut())
                .await
                .map_err(map_db_err)?;
        if exists {
            // A finished setup leaves no token behind; deleting a stale one keeps it that way.
            sqlx::query("DELETE FROM bootstrap_tokens")
                .execute(tx.as_mut())
                .await
                .map_err(map_db_err)?;
            tx.commit().await.map_err(internal)?;
            return Ok(false);
        }
        sqlx::query("DELETE FROM bootstrap_tokens")
            .execute(tx.as_mut())
            .await
            .map_err(map_db_err)?;
        sqlx::query("INSERT INTO bootstrap_tokens (id, token_hash) VALUES ($1, $2)")
            .bind(Uuid::now_v7())
            .bind(token_hash)
            .execute(tx.as_mut())
            .await
            .map_err(map_db_err)?;
        tx.commit().await.map_err(internal)?;
        Ok(true)
    }

    async fn complete_bootstrap(
        &self,
        presented_hash: &[u8],
        new: &NewSuperadmin<'_>,
        request_id: &str,
    ) -> Result<StudentAccount, StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        // Taking the row is what makes concurrent first-run calls race: only one gets it, and the
        // comparison below runs against what that call took. A mismatch returns before commit, so
        // the delete rolls back and the operator can try again.
        let stored: Option<Vec<u8>> =
            sqlx::query_scalar("DELETE FROM bootstrap_tokens RETURNING token_hash")
                .fetch_optional(tx.as_mut())
                .await
                .map_err(map_db_err)?;
        let Some(stored) = stored else {
            return Err(StoreError::NotFound);
        };
        if !constant_time_eq(&stored, presented_hash) {
            return Err(StoreError::NotFound);
        }
        let exists: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE role = 'superadmin')")
                .fetch_one(tx.as_mut())
                .await
                .map_err(map_db_err)?;
        if exists {
            return Err(StoreError::NotFound);
        }

        let id = Uuid::now_v7();
        let created_at: DateTime<Utc> = sqlx::query_scalar(
            "INSERT INTO users (id, username, password_hash, role, status, email) \
             VALUES ($1, $2, $3, 'superadmin', 'active', $4) RETURNING created_at",
        )
        .bind(id)
        .bind(new.username)
        .bind(new.password_hash)
        .bind(new.email)
        .fetch_one(tx.as_mut())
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

        sqlx::query(
            "INSERT INTO audit_log (id, actor_id, action, target_user_id, detail, request_id) \
             VALUES ($1, NULL, 'setup.completed', $2, $3, $4)",
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(json!({ "role": "superadmin" }))
        .bind(request_id)
        .execute(tx.as_mut())
        .await
        .map_err(map_db_err)?;

        tx.commit().await.map_err(internal)?;

        Ok(StudentAccount {
            id,
            username: new.username.to_owned(),
            nickname: new.nickname.to_owned(),
            grade: new.grade,
            theme: belajar_core::theme::ThemePreference::default(),
            email: Some(new.email.to_owned()),
            role: Role::Superadmin,
            status: AccountStatus::Active,
            must_change_password: false,
            created_at,
        })
    }

    async fn activate(
        &self,
        username: &str,
        code_hash: &[u8],
        password_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<StudentAccount, StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        // The conditions live on the code row itself, so a second call that waited on the same
        // row re-checks `used_at` after the lock and finds nothing. One code, one winner. A
        // disabled account never activates: only an admin turns it back on.
        let consumed: Option<Uuid> = sqlx::query_scalar(
            "UPDATE setup_codes SET used_at = now() \
             WHERE user_id = (SELECT id FROM users WHERE username = $1 AND status <> 'disabled') \
               AND code_hash = $2 AND used_at IS NULL AND expires_at > $3 \
             RETURNING user_id",
        )
        .bind(username)
        .bind(code_hash)
        .bind(now)
        .fetch_optional(tx.as_mut())
        .await
        .map_err(map_db_err)?;
        let Some(user_id) = consumed else {
            return Err(StoreError::NotFound);
        };

        // A code that was issued before this one must never work after it.
        sqlx::query(
            "UPDATE setup_codes SET used_at = now() WHERE user_id = $1 AND used_at IS NULL",
        )
        .bind(user_id)
        .execute(tx.as_mut())
        .await
        .map_err(map_db_err)?;

        sqlx::query(
            "UPDATE users SET password_hash = $2, status = 'active', \
                 must_change_password = false, updated_at = now() \
             WHERE id = $1",
        )
        .bind(user_id)
        .bind(password_hash)
        .execute(tx.as_mut())
        .await
        .map_err(map_db_err)?;

        sqlx::query("DELETE FROM sessions WHERE user_id = $1")
            .bind(user_id)
            .execute(tx.as_mut())
            .await
            .map_err(map_db_err)?;

        let account = crate::accounts::load_student(&mut *tx, user_id).await?;
        tx.commit().await.map_err(internal)?;
        Ok(account)
    }
}
