//! The streak: consecutive active days, counted in Jakarta calendar days. The streak survives a
//! day that has not started yet — today missing keeps yesterday's run alive — and dies only when
//! a full day passes with nothing done.

use std::collections::BTreeSet;

use chrono::NaiveDate;

/// The number of consecutive active days ending today, or ending yesterday when today has no
/// activity yet (the streak is still alive). 0 when neither today nor yesterday is active.
#[must_use]
pub fn streak_days(active: &BTreeSet<NaiveDate>, today: NaiveDate) -> u32 {
    // Count from today when it is active; otherwise the streak may still be alive at yesterday.
    let start = if active.contains(&today) {
        today
    } else {
        match today.pred_opt() {
            Some(yesterday) if active.contains(&yesterday) => yesterday,
            _ => return 0,
        }
    };

    let mut count = 0_u32;
    let mut day = start;
    while active.contains(&day) {
        count += 1;
        // `pred_opt` is None at the smallest representable date: the loop simply ends there.
        match day.pred_opt() {
            Some(previous) => day = previous,
            None => break,
        }
    }
    count
}

/// Streak length when `shielded` dates bridge single missed days without adding new active days
/// on top of a day that is already active.
#[must_use]
pub fn streak_days_with_shields(
    active: &BTreeSet<NaiveDate>,
    shielded: &BTreeSet<NaiveDate>,
    today: NaiveDate,
) -> u32 {
    let covered = |d: NaiveDate| active.contains(&d) || shielded.contains(&d);
    let start = if covered(today) {
        today
    } else {
        match today.pred_opt() {
            Some(yesterday) if covered(yesterday) => yesterday,
            _ => return 0,
        }
    };

    let mut count = 0_u32;
    let mut day = start;
    while covered(day) {
        if active.contains(&day) {
            count += 1;
        }
        match day.pred_opt() {
            Some(previous) => day = previous,
            None => break,
        }
    }
    count
}

/// If yesterday was a single-day gap between an earlier active/shielded run and today, returns
/// `Some(yesterday)` so a student's Streak Shield can protect the run automatically.
#[must_use]
pub fn gap_date_to_shield(
    active: &BTreeSet<NaiveDate>,
    shielded: &BTreeSet<NaiveDate>,
    today: NaiveDate,
) -> Option<NaiveDate> {
    let yesterday = today.pred_opt()?;
    if active.contains(&yesterday) || shielded.contains(&yesterday) {
        return None;
    }
    let day_before = yesterday.pred_opt()?;
    if active.contains(&day_before) || shielded.contains(&day_before) {
        Some(yesterday)
    } else {
        None
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, reason = "tests")]
mod tests {
    use std::collections::BTreeSet;

    use chrono::NaiveDate;

    use super::streak_days;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("the test dates are valid")
    }

    fn days(specs: &[(i32, u32, u32)]) -> BTreeSet<NaiveDate> {
        specs.iter().map(|&(y, m, d)| date(y, m, d)).collect()
    }

    #[test]
    fn no_activity_is_no_streak() {
        assert_eq!(streak_days(&days(&[]), date(2026, 11, 19)), 0);
    }

    #[test]
    fn activity_only_today_counts_one() {
        assert_eq!(streak_days(&days(&[(2026, 11, 19)]), date(2026, 11, 19)), 1);
    }

    #[test]
    fn today_without_activity_keeps_yesterdays_streak_alive() {
        let active = days(&[(2026, 11, 17), (2026, 11, 18)]);
        assert_eq!(streak_days(&active, date(2026, 11, 19)), 2);
    }

    #[test]
    fn a_missed_day_kills_the_streak() {
        assert_eq!(
            streak_days(&days(&[(2026, 11, 17), (2026, 11, 18)]), date(2026, 11, 21)),
            0
        );
        assert_eq!(streak_days(&days(&[(2026, 11, 20)]), date(2026, 11, 21)), 1);
    }

    #[test]
    fn a_gap_inside_the_run_stops_the_count_at_the_gap() {
        // Active 17, 18 and 15: counting back from the 19th (yesterday alive) stops after two.
        let active = days(&[(2026, 11, 15), (2026, 11, 17), (2026, 11, 18)]);
        assert_eq!(streak_days(&active, date(2026, 11, 19)), 2);
    }

    #[test]
    fn activity_far_in_the_past_or_future_does_not_count() {
        assert_eq!(
            streak_days(&days(&[(2026, 11, 1), (2026, 10, 30)]), date(2026, 11, 19)),
            0
        );
    }

    #[test]
    fn a_shielded_day_bridges_a_single_missed_day() {
        let active = days(&[(2026, 11, 16), (2026, 11, 17), (2026, 11, 19)]);
        let shielded = days(&[(2026, 11, 18)]);
        assert_eq!(
            super::streak_days_with_shields(&active, &shielded, date(2026, 11, 19)),
            3
        );
    }

    #[test]
    fn gap_date_to_shield_detects_yesterday_only() {
        let active = days(&[(2026, 11, 17)]);
        let empty = BTreeSet::new();
        assert_eq!(
            super::gap_date_to_shield(&active, &empty, date(2026, 11, 19)),
            Some(date(2026, 11, 18))
        );
        // Two missed days cannot be bridged by one shield.
        assert_eq!(
            super::gap_date_to_shield(&active, &empty, date(2026, 11, 20)),
            None
        );
    }
}
