//! The four account roles and their rules, plus the three account states. Pure decisions: the
//! handlers and the store ask these functions instead of writing the matrix again.
//!
//! The rules, in one place:
//! - an `admin` may create, edit, disable and issue codes for `student` and `teacher` accounts;
//! - a `superadmin` may do it for every role, and is the only one who can give an account the
//!   `admin` or `superadmin` role (at creation, promotion or demotion);
//! - nobody changes their own role or status;
//! - the last active `superadmin` is never demoted or disabled (the store counts in the same
//!   transaction, `may_remove_active_superadmin` is the decision it asks).

use std::fmt;

/// Ordered so `Student < Teacher < Admin < Superadmin`; `at_least` is the comparison routes use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    Student,
    Teacher,
    Admin,
    Superadmin,
}

/// Where an account is in its life cycle. Only `active` accounts can hold a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccountStatus {
    Active,
    PendingSetup,
    Disabled,
}

impl Role {
    pub const ALL: [Self; 4] = [Self::Student, Self::Teacher, Self::Admin, Self::Superadmin];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Student => "student",
            Self::Teacher => "teacher",
            Self::Admin => "admin",
            Self::Superadmin => "superadmin",
        }
    }

    /// `None` for anything that is not one of the four names; the caller answers 400.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|role| role.as_str() == text)
    }

    #[must_use]
    pub fn at_least(self, other: Self) -> bool {
        self >= other
    }
}

impl AccountStatus {
    pub const ALL: [Self; 3] = [Self::Active, Self::PendingSetup, Self::Disabled];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::PendingSetup => "pending_setup",
            Self::Disabled => "disabled",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.as_str() == text)
    }

    /// A `pending_setup` account has no password yet; a `disabled` one is refused like a stranger.
    #[must_use]
    pub const fn may_sign_in(self) -> bool {
        matches!(self, Self::Active)
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Display for AccountStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Whether `actor` may edit, disable or issue codes for an account whose current role is `target`.
#[must_use]
pub const fn may_manage(actor: Role, target: Role) -> bool {
    match actor {
        Role::Superadmin => true,
        Role::Admin => matches!(target, Role::Student | Role::Teacher),
        Role::Teacher | Role::Student => false,
    }
}

/// Whether `actor` may give an account the role `role`, when creating it or changing it later.
#[must_use]
pub const fn may_assign_role(actor: Role, role: Role) -> bool {
    match actor {
        Role::Superadmin => true,
        Role::Admin => matches!(role, Role::Student | Role::Teacher),
        Role::Teacher | Role::Student => false,
    }
}

/// A role change needs both rights: over the account as it is now, and over the new role.
#[must_use]
pub const fn may_change_role(actor: Role, target: Role, new_role: Role, is_self: bool) -> bool {
    !is_self && may_manage(actor, target) && may_assign_role(actor, new_role)
}

/// Enabling or disabling an account follows the same matrix as editing it, but is never self-service.
#[must_use]
pub const fn may_change_status(actor: Role, target: Role, is_self: bool) -> bool {
    !is_self && may_manage(actor, target)
}

/// The store asks this inside its transaction, with the number of *other* active superadmins: the
/// account it is about to demote or disable must not be the last one standing.
#[must_use]
pub const fn may_remove_active_superadmin(other_active_superadmins: i64) -> bool {
    other_active_superadmins >= 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_order_from_student_to_superadmin_and_round_trip_through_their_names() {
        assert!(Role::Student < Role::Teacher);
        assert!(Role::Teacher < Role::Admin);
        assert!(Role::Admin < Role::Superadmin);
        for role in Role::ALL {
            assert_eq!(Role::parse(role.as_str()), Some(role));
            assert!(role.at_least(role));
            assert!(Role::Superadmin.at_least(role));
            assert!(role.at_least(Role::Student));
        }
        assert_eq!(Role::parse("Admin"), None);
        assert_eq!(Role::parse(""), None);
    }

    #[test]
    fn statuses_round_trip_and_only_active_may_sign_in() {
        for status in AccountStatus::ALL {
            assert_eq!(AccountStatus::parse(status.as_str()), Some(status));
        }
        assert!(AccountStatus::Active.may_sign_in());
        assert!(!AccountStatus::PendingSetup.may_sign_in());
        assert!(!AccountStatus::Disabled.may_sign_in());
        assert_eq!(AccountStatus::parse("pending"), None);
    }

    #[test]
    fn an_admin_manages_students_and_teachers_only() {
        assert!(may_manage(Role::Admin, Role::Student));
        assert!(may_manage(Role::Admin, Role::Teacher));
        assert!(!may_manage(Role::Admin, Role::Admin));
        assert!(!may_manage(Role::Admin, Role::Superadmin));
        assert!(may_manage(Role::Superadmin, Role::Student));
        assert!(may_manage(Role::Superadmin, Role::Teacher));
        assert!(may_manage(Role::Superadmin, Role::Admin));
        assert!(may_manage(Role::Superadmin, Role::Superadmin));
        assert!(!may_manage(Role::Student, Role::Student));
        assert!(!may_manage(Role::Teacher, Role::Student));
    }

    #[test]
    fn only_a_superadmin_assigns_admin_or_superadmin() {
        for role in Role::ALL {
            assert!(may_assign_role(Role::Superadmin, role));
            assert_eq!(
                may_assign_role(Role::Admin, role),
                matches!(role, Role::Student | Role::Teacher),
                "admin assigning {role}"
            );
            assert!(!may_assign_role(Role::Student, role));
            assert!(!may_assign_role(Role::Teacher, role));
        }
    }

    #[test]
    fn a_role_change_needs_rights_over_the_target_and_the_new_role() {
        assert!(may_change_role(
            Role::Superadmin,
            Role::Student,
            Role::Admin,
            false
        ));
        assert!(!may_change_role(
            Role::Admin,
            Role::Student,
            Role::Admin,
            false
        ));
        assert!(may_change_role(
            Role::Admin,
            Role::Teacher,
            Role::Student,
            false
        ));
        assert!(!may_change_role(
            Role::Admin,
            Role::Admin,
            Role::Teacher,
            false
        ));
        assert!(!may_change_role(
            Role::Superadmin,
            Role::Superadmin,
            Role::Student,
            true
        ));
        assert!(!may_change_role(
            Role::Admin,
            Role::Student,
            Role::Student,
            true
        ));
    }

    #[test]
    fn nobody_changes_their_own_status() {
        for actor in Role::ALL {
            assert!(!may_change_status(actor, actor, true));
        }
        assert!(may_change_status(Role::Admin, Role::Student, false));
        assert!(!may_change_status(Role::Admin, Role::Superadmin, false));
        assert!(may_change_status(Role::Superadmin, Role::Admin, false));
    }

    #[test]
    fn the_last_active_superadmin_stays() {
        assert!(!may_remove_active_superadmin(0));
        assert!(may_remove_active_superadmin(1));
        assert!(may_remove_active_superadmin(2));
    }
}
