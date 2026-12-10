//! Mascot wardrobe unlocks, streak shields and star redemptions for one student.
//! No HTTP, no SQL: those live in `belajar-server` and `belajar-store-pg`.

use std::collections::BTreeSet;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

use crate::store::StoreError;

/// The student's reward wallet, wardrobe unlocks, equipped mascot accessory and streak shields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StudentRewards {
    pub lifetime_stars: u32,
    pub spent_stars: u32,
    pub equipped_accessory: String,
    pub owned_items: BTreeSet<String>,
    pub streak_shields: u8,
    pub shielded_days: BTreeSet<NaiveDate>,
}

impl StudentRewards {
    /// Spendable star balance: lifetime stars earned minus redeemed star costs.
    #[must_use]
    pub const fn wallet_stars(&self) -> u32 {
        self.lifetime_stars.saturating_sub(self.spent_stars)
    }
}

impl Default for StudentRewards {
    fn default() -> Self {
        Self {
            lifetime_stars: 0,
            spent_stars: 0,
            equipped_accessory: "default".to_owned(),
            owned_items: BTreeSet::new(),
            streak_shields: 0,
            shielded_days: BTreeSet::new(),
        }
    }
}

/// Domain failures when redeeming or equipping a reward item.
#[derive(Debug)]
pub enum RewardError {
    InsufficientStars,
    AlreadyOwned,
    ShieldsFull,
    NotOwned,
    Store(StoreError),
}

impl From<StoreError> for RewardError {
    fn from(err: StoreError) -> Self {
        Self::Store(err)
    }
}

#[async_trait]
pub trait RewardStore: Send + Sync {
    /// Reads the student's current reward wallet, unlocks and streak shields.
    async fn get_rewards(&self, student_id: Uuid) -> Result<StudentRewards, StoreError>;

    /// Atomically redeems an accessory or streak shield using spendable stars.
    async fn redeem_item(
        &self,
        student_id: Uuid,
        item_id: &str,
        cost: u32,
        is_shield: bool,
        now: DateTime<Utc>,
    ) -> Result<StudentRewards, RewardError>;

    /// Equips an accessory the student owns (or `"default"`).
    async fn equip_accessory(
        &self,
        student_id: Uuid,
        accessory_id: &str,
        now: DateTime<Utc>,
    ) -> Result<StudentRewards, RewardError>;
}
