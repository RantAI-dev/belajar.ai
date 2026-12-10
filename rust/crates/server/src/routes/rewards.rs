//! `POST /v1/rewards/redeem` and `PATCH /v1/rewards/equip`: star redemptions for mascot
//! accessories and streak shields, and changing the equipped mascot accessory.

use std::collections::BTreeSet;

use axum::Extension;
use axum::Json;
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{patch, post};
use belajar_core::rewards::{
    DEFAULT_ACCESSORY, MAX_STREAK_SHIELDS, REWARD_CATALOG, RewardItemKind, catalog_item,
    is_accessory,
};
use belajar_ports::rewards::{RewardError, StudentRewards};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::RequestId;
use crate::api_error::{ApiError, ErrorBody};
use crate::current_student::CurrentStudent;
use crate::error_codes::ErrorCode;
use crate::state::AppState;
use crate::store_errors;
use crate::wire::extract::ApiJson;
use crate::wire::fields::invalid_format;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RewardItemKindDto {
    Accessory,
    Shield,
}

/// One item in the mascot wardrobe & streak shield catalog, with the student's ownership state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RewardItemDto {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: RewardItemKindDto,
    pub cost: u32,
    pub owned: bool,
    pub equipped: bool,
}

/// Current reward wallet, equipped accessory and shop catalog for the signed-in student.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RewardsStateDto {
    pub lifetime_stars: u32,
    pub wallet_stars: u32,
    pub shields: u8,
    pub max_shields: u8,
    pub equipped_accessory: String,
    pub shop_items: Vec<RewardItemDto>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RedeemRewardRequest {
    pub item_id: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EquipAccessoryRequest {
    pub accessory: String,
}

pub(crate) fn shop_items_dto(
    owned_items: &BTreeSet<String>,
    equipped_accessory: &str,
) -> Vec<RewardItemDto> {
    REWARD_CATALOG
        .iter()
        .map(|item| {
            let owned = match item.kind {
                RewardItemKind::Accessory => {
                    item.id == DEFAULT_ACCESSORY || owned_items.contains(item.id)
                }
                RewardItemKind::Shield => false,
            };
            let equipped = item.kind == RewardItemKind::Accessory && equipped_accessory == item.id;
            RewardItemDto {
                id: item.id.to_owned(),
                name: item.name.to_owned(),
                description: item.description.to_owned(),
                kind: match item.kind {
                    RewardItemKind::Accessory => RewardItemKindDto::Accessory,
                    RewardItemKind::Shield => RewardItemKindDto::Shield,
                },
                cost: item.cost,
                owned,
                equipped,
            }
        })
        .collect()
}

fn state_dto(rewards: &StudentRewards) -> RewardsStateDto {
    RewardsStateDto {
        lifetime_stars: rewards.lifetime_stars,
        wallet_stars: rewards.wallet_stars(),
        shields: rewards.streak_shields,
        max_shields: MAX_STREAK_SHIELDS,
        equipped_accessory: rewards.equipped_accessory.clone(),
        shop_items: shop_items_dto(&rewards.owned_items, &rewards.equipped_accessory),
    }
}

fn reward_error_response(err: RewardError, request_id: &str) -> Response {
    match err {
        RewardError::InsufficientStars => ApiError::new(ErrorCode::Conflict)
            .message("Bintangmu belum cukup untuk menukar hadiah ini.")
            .into_response(request_id),
        RewardError::AlreadyOwned => ApiError::new(ErrorCode::Conflict)
            .message("Hadiah ini sudah kamu miliki.")
            .into_response(request_id),
        RewardError::ShieldsFull => ApiError::new(ErrorCode::Conflict)
            .message("Perisai runtunanmu sudah maksimal.")
            .into_response(request_id),
        RewardError::NotOwned => ApiError::new(ErrorCode::Conflict)
            .message("Buka gaya maskot ini dulu dengan bintangmu.")
            .into_response(request_id),
        RewardError::Store(store_err) => store_errors::into_response(store_err, request_id),
    }
}

/// `POST /v1/rewards/redeem`: exchange spendable stars for a mascot accessory or streak shield.
#[utoipa::path(
    post,
    path = "/v1/rewards/redeem",
    request_body = RedeemRewardRequest,
    responses(
        (status = 200, body = RewardsStateDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 409, body = ErrorBody),
    )
)]
pub(crate) async fn redeem_reward(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    student: CurrentStudent,
    ApiJson(req): ApiJson<RedeemRewardRequest>,
) -> Response {
    let Some(item) = catalog_item(req.item_id.trim()) else {
        return ApiError::invalid(vec![invalid_format("/itemId", "a known reward item id")])
            .into_response(&id.0);
    };
    let is_shield = item.kind == RewardItemKind::Shield;
    match state
        .rewards
        .redeem_item(
            student.student_id,
            item.id,
            item.cost,
            is_shield,
            state.clock.now(),
        )
        .await
    {
        Ok(rewards) => (StatusCode::OK, Json(state_dto(&rewards))).into_response(),
        Err(err) => reward_error_response(err, &id.0),
    }
}

/// `PATCH /v1/rewards/equip`: equip an owned mascot accessory.
#[utoipa::path(
    patch,
    path = "/v1/rewards/equip",
    request_body = EquipAccessoryRequest,
    responses(
        (status = 200, body = RewardsStateDto),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 409, body = ErrorBody),
    )
)]
pub(crate) async fn equip_accessory(
    state: State<AppState>,
    Extension(id): Extension<RequestId>,
    student: CurrentStudent,
    ApiJson(req): ApiJson<EquipAccessoryRequest>,
) -> Response {
    let accessory = req.accessory.trim();
    if !is_accessory(accessory) {
        return ApiError::invalid(vec![invalid_format(
            "/accessory",
            "a known mascot accessory id",
        )])
        .into_response(&id.0);
    }
    match state
        .rewards
        .equip_accessory(student.student_id, accessory, state.clock.now())
        .await
    {
        Ok(rewards) => (StatusCode::OK, Json(state_dto(&rewards))).into_response(),
        Err(err) => reward_error_response(err, &id.0),
    }
}

pub(crate) fn routes() -> Router<AppState> {
    Router::new()
        .route("/rewards/redeem", post(redeem_reward))
        .route("/rewards/equip", patch(equip_accessory))
}
