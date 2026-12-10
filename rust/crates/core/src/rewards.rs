//! Explorer levels, mascot wardrobe catalog, streak shields and growth-mindset badges.
//! Pure rules with no I/O: the store counts raw events and the server projects them through here.

/// Active days in one Jakarta week needed for the weekly rhythm bonus.
pub const WEEKLY_GOAL_DAYS: u32 = 5;

/// Bonus stars awarded once per day when all three daily missions are completed.
pub const DAILY_SWEEP_STARS: u32 = 15;

/// Bonus stars awarded once per Jakarta week when `WEEKLY_GOAL_DAYS` active days are reached.
pub const WEEKLY_GOAL_STARS: u32 = 20;

/// Bonus stars awarded once when a previously practised topic rises to a higher mastery tier.
pub const COMEBACK_BONUS_STARS: u32 = 10;

/// Maximum streak shields a student can hold at once.
pub const MAX_STREAK_SHIELDS: u8 = 2;

/// Days after which a mastered topic shows a gentle "Perlu disegarkan" prompt.
pub const REFRESH_AFTER_DAYS: i64 = 14;

/// One explorer level threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelTier {
    pub level: u8,
    pub title: &'static str,
    pub min_stars: u32,
}

/// Eight progression tiers driven by lifetime stars earned (spending stars never lowers a level).
pub const LEVELS: &[LevelTier] = &[
    LevelTier {
        level: 1,
        title: "Bintang Baru",
        min_stars: 0,
    },
    LevelTier {
        level: 2,
        title: "Penjelajah Cilik",
        min_stars: 50,
    },
    LevelTier {
        level: 3,
        title: "Pencari Ilmu",
        min_stars: 120,
    },
    LevelTier {
        level: 4,
        title: "Penggemar Buku",
        min_stars: 220,
    },
    LevelTier {
        level: 5,
        title: "Jagoan Kelas",
        min_stars: 350,
    },
    LevelTier {
        level: 6,
        title: "Bintang Pelajar",
        min_stars: 520,
    },
    LevelTier {
        level: 7,
        title: "Juara Pengetahuan",
        min_stars: 750,
    },
    LevelTier {
        level: 8,
        title: "Mahaguru Muda",
        min_stars: 1000,
    },
];

/// Where a student sits along the explorer levels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelProgress {
    pub level: u8,
    pub title: &'static str,
    pub current_floor: u32,
    pub next_level: Option<u8>,
    pub next_title: Option<&'static str>,
    pub next_threshold: Option<u32>,
    pub stars_to_next: u32,
    /// 0..=100 progress inside the current tier; 100 at the top tier.
    pub progress_percent: u32,
}

/// Computes the student's level and progress from lifetime earned stars.
#[must_use]
pub fn level_for_stars(lifetime_stars: u32) -> LevelProgress {
    let mut current = LevelTier {
        level: 1,
        title: "Bintang Baru",
        min_stars: 0,
    };
    let mut next: Option<LevelTier> = None;

    for tier in LEVELS {
        if lifetime_stars >= tier.min_stars {
            current = *tier;
        } else {
            next = Some(*tier);
            break;
        }
    }

    match next {
        Some(next_tier) => {
            let span = next_tier.min_stars.saturating_sub(current.min_stars).max(1);
            let earned_in_tier = lifetime_stars.saturating_sub(current.min_stars);
            let pct = u32::try_from((u64::from(earned_in_tier) * 100) / u64::from(span))
                .unwrap_or(100)
                .min(100);
            LevelProgress {
                level: current.level,
                title: current.title,
                current_floor: current.min_stars,
                next_level: Some(next_tier.level),
                next_title: Some(next_tier.title),
                next_threshold: Some(next_tier.min_stars),
                stars_to_next: next_tier.min_stars.saturating_sub(lifetime_stars),
                progress_percent: pct,
            }
        }
        None => LevelProgress {
            level: current.level,
            title: current.title,
            current_floor: current.min_stars,
            next_level: None,
            next_title: None,
            next_threshold: None,
            stars_to_next: 0,
            progress_percent: 100,
        },
    }
}

/// Whether a catalog item is a permanent mascot accessory or a consumable streak shield.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RewardItemKind {
    Accessory,
    Shield,
}

impl RewardItemKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Accessory => "accessory",
            Self::Shield => "shield",
        }
    }
}

/// One item in the mascot wardrobe & shield catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RewardCatalogItem {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub kind: RewardItemKind,
    pub cost: u32,
}

pub const DEFAULT_ACCESSORY: &str = "default";
pub const SHIELD_ITEM_ID: &str = "shield";

pub const REWARD_CATALOG: &[RewardCatalogItem] = &[
    RewardCatalogItem {
        id: "default",
        name: "Topi Wisuda",
        description: "Gaya bawaan maskot belajar.ai",
        kind: RewardItemKind::Accessory,
        cost: 0,
    },
    RewardCatalogItem {
        id: "glasses",
        name: "Kacamata Ilmuwan",
        description: "Cocok buat pecinta IPA dan Matematika",
        kind: RewardItemKind::Accessory,
        cost: 30,
    },
    RewardCatalogItem {
        id: "scarf",
        name: "Syal Petualang",
        description: "Teman setia menjelajah bab baru",
        kind: RewardItemKind::Accessory,
        cost: 35,
    },
    RewardCatalogItem {
        id: "headphones",
        name: "Headphone Fokus",
        description: "Siap fokus penuh saat latihan",
        kind: RewardItemKind::Accessory,
        cost: 40,
    },
    RewardCatalogItem {
        id: "crown",
        name: "Mahkota Bintang",
        description: "Tanda penjelajah yang rajin belajar",
        kind: RewardItemKind::Accessory,
        cost: 50,
    },
    RewardCatalogItem {
        id: "shield",
        name: "Perisai Runtunan",
        description: "Lindungi runtunanmu jika terlewat 1 hari (maks. 2)",
        kind: RewardItemKind::Shield,
        cost: 40,
    },
];

/// Looks up one catalog item by id.
#[must_use]
pub fn catalog_item(id: &str) -> Option<&'static RewardCatalogItem> {
    REWARD_CATALOG.iter().find(|item| item.id == id)
}

/// True when `id` is a valid mascot accessory that can be equipped.
#[must_use]
pub fn is_accessory(id: &str) -> bool {
    catalog_item(id).is_some_and(|item| item.kind == RewardItemKind::Accessory)
}

/// Raw counts used to compute a student's badges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BadgeInputs {
    pub questions_asked: u32,
    pub perfect_sets: u32,
    pub comebacks: u32,
    pub streak_days: u32,
    pub daily_sweeps: u32,
    pub max_mastered_in_subject: u32,
}

/// One badge with its current progress toward unlocking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BadgeStatus {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub current: u32,
    pub target: u32,
    pub earned: bool,
}

fn badge(
    id: &'static str,
    title: &'static str,
    description: &'static str,
    current: u32,
    target: u32,
) -> BadgeStatus {
    BadgeStatus {
        id,
        title,
        description,
        current: current.min(target),
        target,
        earned: current >= target,
    }
}

/// Computes the six growth-mindset badges from the student's counts.
#[must_use]
pub fn evaluate_badges(input: BadgeInputs) -> [BadgeStatus; 6] {
    [
        badge(
            "comeback",
            "Bangkit Lagi",
            "Naikkan 1 topik ke tingkat penguasaan lebih tinggi",
            input.comebacks,
            1,
        ),
        badge(
            "perfect_set",
            "Sempurna!",
            "Dapat 100% benar dalam 1 set latihan",
            input.perfect_sets,
            1,
        ),
        badge(
            "curious",
            "Rasa Ingin Tahu",
            "Bertanya 5 kali dari buku pelajaranmu",
            input.questions_asked,
            5,
        ),
        badge(
            "streak_7",
            "Api 7 Hari",
            "Jaga runtunan belajar 7 hari berturut-turut",
            input.streak_days,
            7,
        ),
        badge(
            "daily_sweep",
            "Sapu Bersih",
            "Selesaikan semua 3 misi dalam satu hari",
            input.daily_sweeps,
            1,
        ),
        badge(
            "subject_master",
            "Penakluk Mapel",
            "Kuasai minimal 3 topik di satu mapel",
            input.max_mastered_in_subject,
            3,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_advance_monotonically_and_cap_cleanly() {
        let l1 = level_for_stars(0);
        assert_eq!(l1.level, 1);
        assert_eq!(l1.next_level, Some(2));
        assert_eq!(l1.stars_to_next, 50);
        assert_eq!(l1.progress_percent, 0);

        let l3 = level_for_stars(165);
        assert_eq!(l3.level, 3);
        assert_eq!(l3.title, "Pencari Ilmu");
        assert_eq!(l3.next_level, Some(4));
        assert_eq!(l3.stars_to_next, 55);
        assert_eq!(l3.progress_percent, 45);

        let top = level_for_stars(1500);
        assert_eq!(top.level, 8);
        assert_eq!(top.next_level, None);
        assert_eq!(top.stars_to_next, 0);
        assert_eq!(top.progress_percent, 100);
    }

    #[test]
    fn catalog_distinguishes_accessories_from_shields() {
        assert!(is_accessory("default"));
        assert!(is_accessory("glasses"));
        assert!(is_accessory("crown"));
        assert!(!is_accessory("shield"));
        assert!(!is_accessory("unknown"));
        assert_eq!(
            catalog_item("shield").map(|i| i.kind),
            Some(RewardItemKind::Shield)
        );
    }

    #[test]
    fn badges_cap_progress_and_unlock_at_target() {
        let list = evaluate_badges(BadgeInputs {
            questions_asked: 12,
            perfect_sets: 1,
            comebacks: 0,
            streak_days: 5,
            daily_sweeps: 2,
            max_mastered_in_subject: 3,
        });
        let by_id = |id: &str| list.iter().find(|b| b.id == id);
        assert_eq!(
            by_id("curious").map(|b| (b.earned, b.current)),
            Some((true, 5))
        );
        assert_eq!(
            by_id("comeback").map(|b| (b.earned, b.current)),
            Some((false, 0))
        );
        assert_eq!(
            by_id("streak_7").map(|b| (b.earned, b.current)),
            Some((false, 5))
        );
        assert_eq!(by_id("subject_master").map(|b| b.earned), Some(true));
    }
}
