//! `RewardStore` on Postgres: mascot accessory unlocks, equipped accessory, streak shields and
//! star redemptions. Every query filters by `student_id`.

use std::collections::BTreeSet;

use async_trait::async_trait;
use belajar_core::rewards::{DEFAULT_ACCESSORY, MAX_STREAK_SHIELDS};
use belajar_ports::rewards::{RewardError, RewardStore, StudentRewards};
use belajar_ports::store::StoreError;
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgConnection, Postgres};
use uuid::Uuid;

use crate::Db;

fn internal(err: sqlx::Error) -> StoreError {
    StoreError::Internal(err.to_string())
}

fn count(column: &str, value: i64) -> Result<u32, StoreError> {
    u32::try_from(value).map_err(|_| StoreError::Internal(format!("{column} is out of range")))
}

#[derive(Debug, sqlx::FromRow)]
struct RewardMetaRow {
    equipped_accessory: String,
    streak_shields: i16,
}

#[derive(Debug, sqlx::FromRow)]
struct StarTotalsRow {
    lifetime: i64,
    spent: i64,
}

/// Reads a student's reward state inside an existing transaction (used by `progress`, `home`, and
/// `rewards`).
pub(crate) async fn load_rewards_tx(
    conn: &mut PgConnection,
    student_id: Uuid,
) -> Result<StudentRewards, StoreError> {
    let totals = sqlx::query_as::<Postgres, StarTotalsRow>(
        "SELECT \
             (SELECT COALESCE(SUM(amount), 0)::bigint FROM star_ledger WHERE student_id = $1) \
                 AS lifetime, \
             (SELECT COALESCE(SUM(cost), 0)::bigint FROM star_redemptions WHERE student_id = $1) \
                 AS spent",
    )
    .bind(student_id)
    .fetch_one(&mut *conn)
    .await
    .map_err(internal)?;

    let meta = sqlx::query_as::<Postgres, RewardMetaRow>(
        "SELECT equipped_accessory, streak_shields \
         FROM student_rewards WHERE student_id = $1",
    )
    .bind(student_id)
    .fetch_optional(&mut *conn)
    .await
    .map_err(internal)?;

    let owned_vec: Vec<String> = sqlx::query_scalar(
        "SELECT item_id FROM student_unlocks WHERE student_id = $1 ORDER BY item_id",
    )
    .bind(student_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(internal)?;

    let shield_dates: Vec<NaiveDate> = sqlx::query_scalar(
        "SELECT on_date FROM streak_shield_uses WHERE student_id = $1 ORDER BY on_date",
    )
    .bind(student_id)
    .fetch_all(&mut *conn)
    .await
    .map_err(internal)?;

    let (equipped_accessory, streak_shields) = match meta {
        Some(row) => {
            let shields = u8::try_from(row.streak_shields).map_err(|_| {
                StoreError::Internal("student_rewards.streak_shields is negative".to_owned())
            })?;
            (row.equipped_accessory, shields)
        }
        None => (DEFAULT_ACCESSORY.to_owned(), 0),
    };

    Ok(StudentRewards {
        lifetime_stars: count("lifetime_stars", totals.lifetime)?,
        spent_stars: count("spent_stars", totals.spent)?,
        equipped_accessory,
        owned_items: owned_vec.into_iter().collect::<BTreeSet<_>>(),
        streak_shields,
        shielded_days: shield_dates.into_iter().collect::<BTreeSet<_>>(),
    })
}

async fn ensure_rewards_row(
    conn: &mut PgConnection,
    student_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO student_rewards (student_id, equipped_accessory, streak_shields, created_at, updated_at) \
         VALUES ($1, $2, 0, $3, $3) ON CONFLICT (student_id) DO NOTHING",
    )
    .bind(student_id)
    .bind(DEFAULT_ACCESSORY)
    .bind(now)
    .execute(&mut *conn)
    .await
    .map_err(internal)?;
    Ok(())
}

#[async_trait]
impl RewardStore for Db {
    async fn get_rewards(&self, student_id: Uuid) -> Result<StudentRewards, StoreError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(tx.as_mut())
            .await
            .map_err(internal)?;
        let rewards = load_rewards_tx(tx.as_mut(), student_id).await?;
        tx.commit().await.map_err(internal)?;
        Ok(rewards)
    }

    async fn redeem_item(
        &self,
        student_id: Uuid,
        item_id: &str,
        cost: u32,
        is_shield: bool,
        now: DateTime<Utc>,
    ) -> Result<StudentRewards, RewardError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        ensure_rewards_row(tx.as_mut(), student_id, now).await?;

        // Lock this student's reward row so concurrent redemptions serialize cleanly.
        let locked_shields: i16 = sqlx::query_scalar(
            "SELECT streak_shields FROM student_rewards WHERE student_id = $1 FOR UPDATE",
        )
        .bind(student_id)
        .fetch_one(tx.as_mut())
        .await
        .map_err(internal)?;

        let current = load_rewards_tx(tx.as_mut(), student_id).await?;
        if is_shield {
            if locked_shields >= i16::from(MAX_STREAK_SHIELDS) {
                return Err(RewardError::ShieldsFull);
            }
        } else if item_id == DEFAULT_ACCESSORY || current.owned_items.contains(item_id) {
            return Err(RewardError::AlreadyOwned);
        }

        if current.wallet_stars() < cost {
            return Err(RewardError::InsufficientStars);
        }

        let cost_i32 = i32::try_from(cost)
            .map_err(|_| StoreError::Internal("reward cost does not fit i32".to_owned()))?;
        if cost_i32 > 0 {
            sqlx::query(
                "INSERT INTO star_redemptions (id, student_id, item_id, cost, created_at) \
                 VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(Uuid::now_v7())
            .bind(student_id)
            .bind(item_id)
            .bind(cost_i32)
            .bind(now)
            .execute(tx.as_mut())
            .await
            .map_err(internal)?;
        }

        if is_shield {
            sqlx::query(
                "UPDATE student_rewards \
                 SET streak_shields = streak_shields + 1, updated_at = $2 \
                 WHERE student_id = $1",
            )
            .bind(student_id)
            .bind(now)
            .execute(tx.as_mut())
            .await
            .map_err(internal)?;
        } else {
            sqlx::query(
                "INSERT INTO student_unlocks (id, student_id, item_id, created_at) \
                 VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
            )
            .bind(Uuid::now_v7())
            .bind(student_id)
            .bind(item_id)
            .bind(now)
            .execute(tx.as_mut())
            .await
            .map_err(internal)?;

            sqlx::query(
                "UPDATE student_rewards \
                 SET equipped_accessory = $2, updated_at = $3 \
                 WHERE student_id = $1",
            )
            .bind(student_id)
            .bind(item_id)
            .bind(now)
            .execute(tx.as_mut())
            .await
            .map_err(internal)?;
        }

        let updated = load_rewards_tx(tx.as_mut(), student_id).await?;
        tx.commit().await.map_err(internal)?;
        Ok(updated)
    }

    async fn equip_accessory(
        &self,
        student_id: Uuid,
        accessory_id: &str,
        now: DateTime<Utc>,
    ) -> Result<StudentRewards, RewardError> {
        let mut tx = self.pool.begin().await.map_err(internal)?;
        ensure_rewards_row(tx.as_mut(), student_id, now).await?;

        if accessory_id != DEFAULT_ACCESSORY {
            let owned: Option<String> = sqlx::query_scalar(
                "SELECT item_id FROM student_unlocks WHERE student_id = $1 AND item_id = $2",
            )
            .bind(student_id)
            .bind(accessory_id)
            .fetch_optional(tx.as_mut())
            .await
            .map_err(internal)?;
            if owned.is_none() {
                return Err(RewardError::NotOwned);
            }
        }

        sqlx::query(
            "UPDATE student_rewards SET equipped_accessory = $2, updated_at = $3 \
             WHERE student_id = $1",
        )
        .bind(student_id)
        .bind(accessory_id)
        .bind(now)
        .execute(tx.as_mut())
        .await
        .map_err(internal)?;

        let updated = load_rewards_tx(tx.as_mut(), student_id).await?;
        tx.commit().await.map_err(internal)?;
        Ok(updated)
    }
}
