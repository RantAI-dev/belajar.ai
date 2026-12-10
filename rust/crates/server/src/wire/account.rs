//! Account enums on the wire. The names are the database values too, so a promotion means the same
//! string in the store, the API and the UI.

use belajar_core::roles::{AccountStatus, Role};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum RoleDto {
    Student,
    Teacher,
    Admin,
    Superadmin,
}

impl From<Role> for RoleDto {
    fn from(role: Role) -> Self {
        match role {
            Role::Student => Self::Student,
            Role::Teacher => Self::Teacher,
            Role::Admin => Self::Admin,
            Role::Superadmin => Self::Superadmin,
        }
    }
}

impl From<RoleDto> for Role {
    fn from(role: RoleDto) -> Self {
        match role {
            RoleDto::Student => Self::Student,
            RoleDto::Teacher => Self::Teacher,
            RoleDto::Admin => Self::Admin,
            RoleDto::Superadmin => Self::Superadmin,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccountStatusDto {
    Active,
    PendingSetup,
    Disabled,
}

impl From<AccountStatus> for AccountStatusDto {
    fn from(status: AccountStatus) -> Self {
        match status {
            AccountStatus::Active => Self::Active,
            AccountStatus::PendingSetup => Self::PendingSetup,
            AccountStatus::Disabled => Self::Disabled,
        }
    }
}
