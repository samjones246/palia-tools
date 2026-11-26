use num_enum::TryFromPrimitive;

use crate::{
    engine::resolve_pawn,
    logger::{CatchEvent, Logger},
    offsets,
    palia::{ItemRarity, TimePeriod},
    proc::Proc,
};
use offsets::*;

#[derive(Debug, PartialEq, Eq, Clone, Copy, PartialOrd, Ord, TryFromPrimitive)]
#[repr(u8)]
pub enum FishingAction {
    Inactive,
    AimingCast,
    CancellingCast,
    DeployingCast,
    SelectingLoot,
    Waiting,
    Nibbling,
    Biting,
    Reeling,
    Finished,
    Catching,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, PartialOrd, Ord, TryFromPrimitive, Default)]
#[repr(u8)]
pub enum FishingResult {
    #[default]
    None,
    Success,
    Failure,
    Cancelled,
    CancelledCast,
    EmptyHanded,
}

#[derive(Debug, PartialEq, Eq, Clone, PartialOrd, Ord, Default)]
pub struct WaterBody {
    map: String,
    kind: String,
    actor: String,
    info: WaterBodyInfo,
}

#[derive(Debug, PartialEq, Eq, Clone, PartialOrd, Ord, Default)]
pub struct FishingState {
    pub action: Option<FishingAction>,
    pub result: Option<FishingResult>,
    pub fish_blueprint: Option<String>,
    pub fish_rarity: Option<ItemRarity>,
    pub fish_variants: Vec<String>,
    pub water_body: Option<WaterBody>,
    pub additional_rewards: Option<Vec<AdditionalReward>>,
    pub reward: Option<AdditionalReward>,
}

#[derive(Default)]
pub struct FishingCache {
    pub water_body: Option<WaterBody>,
    pub bait_consumed: Option<BaitType>,
}

#[derive(Debug)]
pub enum BaitType {
    Worm,
    GlowWorm,
}

#[derive(Debug, Eq, PartialEq, Clone, PartialOrd, Ord)]
pub struct AdditionalReward {
    item_name: Option<String>,
    currency_name: Option<String>,
    item_amount: i32,
    currency_amount: i32,
}

impl FishingState {
    pub fn read(p: &Proc, base: usize, cache: &mut FishingCache) -> Option<Self> {
        let pawn = resolve_pawn(p, base)?;
        let component = p.ptr(pawn + ValeriaCharacter::FISHING)?;

        let view_state = component + FishingComponent::VIEW_STATE_ON_SERVER;
        let action = p
            .byte(view_state + FishingMiniGameViewState::STATE)
            .and_then(|b| FishingAction::try_from(b).ok());
        let result = p
            .byte(view_state + FishingMiniGameViewState::END_STATE)
            .and_then(|b| FishingResult::try_from(b).ok());
        let fish_bp_name = p.fname_at(
            base,
            view_state + FishingMiniGameViewState::FISH_BLUEPRINT + 0x10,
        );
        let fish_variants =
            p.read_tag_array(base, view_state + FishingMiniGameViewState::FISH_VARIANTS);

        let config = p.ptr(
            component + FishingComponent::START_FISHING_PARAMS + StartFishingParams::FISH_TO_CATCH,
        );
        let reward = config
            .and_then(|addr| p.ptr(addr + FishMinigameConfig::REWARD))
            .and_then(|addr| p.additional_reward(base, addr));
        let additional_rewards = config
            .and_then(|addr| {
                p.tarray(
                    addr + FishMinigameConfig::ADDITIONAL_REWARDS,
                    FishMinigameConfig::SIZEOF,
                )
            })
            .and_then(|rewards| {
                rewards
                    .iter()
                    .map(|addr| p.additional_reward(base, *addr))
                    .collect::<Option<Vec<AdditionalReward>>>()
            });
        let fish_rarity = config
            .and_then(|addr| p.byte(addr + FishMinigameConfig::FISH_RARITY))
            .and_then(|b| ItemRarity::try_from(b).ok());

        let water_body = read_water_body(p, base, component);
        if water_body != None && water_body != cache.water_body {
            cache.water_body = water_body.clone();
        }
        Some(Self {
            action,
            result,
            fish_blueprint: fish_bp_name,
            fish_rarity,
            fish_variants,
            water_body,
            reward,
            additional_rewards,
        })
    }
    pub fn log_diff(&self, last: &Self) {
        log_diff!(
            self,
            last,
            action,
            result,
            fish_blueprint,
            fish_rarity,
            fish_variants,
            water_body,
            reward,
            additional_rewards,
        );
    }
    pub fn log_catches(
        &self,
        last: &Self,
        cache: &mut FishingCache,
        current_time: &Option<f32>,
        current_time_period: &Option<TimePeriod>,
        logger: &Logger,
    ) {
        if self.result == last.result {
            return;
        }
        let is_starred = last
            .fish_variants
            .iter()
            .any(|v| v == "Variant.StarQuality");
        let water_body_config_asset = cache
            .water_body
            .as_ref()
            .and_then(|b| b.info.config_asset.clone());
        match self.result {
            Some(FishingResult::Success) | Some(FishingResult::Failure) => {
                let ev = CatchEvent {
                    timestamp_ms: CatchEvent::now_ms(),
                    outcome: format!("{:?}", self.result.unwrap()),
                    fish_asset: self.fish_blueprint.clone(),
                    is_starred: Some(is_starred),
                    bait: cache.bait_consumed.as_ref().map(|b| format!("{b:?}")),
                    water_body: water_body_config_asset,
                    game_time: *current_time,
                    time_period: current_time_period.as_ref().map(|p| format!("{p:?}")),
                };
                println!("{}", ev.describe());
                if let Err(e) = logger.log_catch(&ev) {
                    eprintln!("log failed: {e}");
                }
                cache.bait_consumed = None;
            }
            _ => {}
        }
    }
}

fn read_water_body(p: &Proc, base: usize, comp: usize) -> Option<WaterBody> {
    let (i, s) = p.u32(comp + 0x8E8).zip(p.u32(comp + 0x8E8 + 4))?;
    if i == 0 && s == 0 {
        return None;
    }

    let wb_comp = p.gobject_by_index(base, i, s)?;
    let actor = p.ptr(wb_comp + 0x20)?; // component's Outer = owning actor
    let level = p.ptr(actor + 0x20)?; // PersistentLevel (or a sublevel)
    let world = p.ptr(level + 0x20)?; // Village_Root

    let class = p.uobj_class_name(base, actor)?; // e.g. "BP_WaterBody_Lake_C"
    let kind = class.to_string();
    let body_info = read_water_body_info(p, base, wb_comp);

    Some(WaterBody {
        map: p.uobj_name(base, world)?,
        kind,
        actor: p.uobj_name(base, actor)?,
        info: body_info,
    })
}

#[derive(Debug, PartialEq, Eq, Clone, PartialOrd, Ord, Default)]
struct WaterBodyInfo {
    config_asset: Option<String>, // asset name from the soft ptr, always available
    tag: Option<String>,          // the gameplay tag, if the config object was found
    variants: Option<Vec<String>>,
}

fn read_water_body_info(p: &Proc, base: usize, wb_comp: usize) -> WaterBodyInfo {
    let sp = wb_comp + ValeriaWaterBodyComponent::FISH_MINIGAME_WATER_BODY_CONFIG;
    let config_asset = p.fname_at(base, sp + 0x10);

    // 1. fast path: the weak pointer is already resolved
    let config_obj = p
        .u32(sp)
        .zip(p.u32(sp + 4))
        .filter(|&(i, s)| i != 0 || s != 0)
        .and_then(|(i, s)| p.gobject_by_index(base, i, s));

    let tag = config_obj
        .and_then(|addr| p.fname_at(base, addr + FishMinigameWaterBodyConfig::WATER_BODY_TAG));
    let variants = config_obj
        .map(|addr| p.read_tag_array(base, addr + FishMinigameWaterBodyConfig::VARIANTS_TO_APPLY));
    WaterBodyInfo {
        config_asset,
        tag,
        variants,
    }
}

impl Proc {
    fn additional_reward(&self, base: usize, addr: usize) -> Option<AdditionalReward> {
        Some(AdditionalReward {
            item_name: self.ptr(addr + 0x20).and_then(|o| self.uobj_name(base, o)),
            currency_name: self.ptr(addr + 0x98).and_then(|o| self.uobj_name(base, o)),
            item_amount: self.i32(addr + 0x28)?,
            currency_amount: self.i32(addr + 0xA0)?,
        })
    }
}
