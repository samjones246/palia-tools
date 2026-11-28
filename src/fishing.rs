use crate::{
    engine::resolve_pawn,
    logger::{CatchEvent, Logger},
    palia::{ItemRarity, TimePeriod, UItemTypeDefinitionAsset},
    player::AValeriaCharacter,
    remote::{Ctx, FName, Ptr, SoftPtr, TArray, WeakPtr},
    remote_enum, remote_struct, uobject,
};
use num_enum;
use num_enum::TryFromPrimitive;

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
remote_enum!(FishingAction, FishingResult);

#[derive(Debug, PartialEq, Eq, Clone, PartialOrd, Ord, Default)]
pub struct FishingState {
    pub action: Option<FishingAction>,
    pub result: Option<FishingResult>,
    pub fish_blueprint: Option<String>,
    pub fish_rarity: Option<ItemRarity>,
    pub fish_variants: Vec<String>,
    pub water_body_config_asset: Option<String>,
    pub reward: Option<Reward>,
    pub additional_rewards: Option<Vec<Reward>>,
}

#[derive(Default)]
pub struct FishingCache {
    pub water_body_config_asset: Option<String>,
    pub bait_consumed: Option<BaitType>,
    pub config_info: Option<(usize, ConfigInfo)>,
}

#[derive(Debug)]
pub enum BaitType {
    Worm,
    GlowWorm,
}

#[derive(Debug, Eq, PartialEq, Clone, PartialOrd, Ord)]
pub struct Reward {
    item_name: Option<String>,
    currency_name: Option<String>,
    item_amount: i32,
    currency_amount: i32,
}
impl Reward {
    fn from_reward(ctx: &Ctx, r: &FQuestRewardConfig) -> Self {
        Self {
            item_name: r.item_type.name(ctx),
            currency_name: r.currency_config.name(ctx),
            item_amount: r.item_amount,
            currency_amount: r.currency_amount,
        }
    }
}

#[derive(Clone)]
pub struct ConfigInfo {
    rarity: ItemRarity,
    reward: Reward,
    additional_rewards: Vec<Reward>,
}

impl FishingState {
    pub fn read(ctx: &Ctx, cache: &mut FishingCache) -> Option<Self> {
        let pawn = resolve_pawn(ctx.p, ctx.base)?;
        let ch: AValeriaCharacter = ctx.read(pawn)?;
        let comp = ch.fishing.get(&ctx)?;
        let vs = &comp.view_state_on_server;

        let fish_variants = vs
            .fish_variants
            .iter(&ctx)
            .filter_map(|fname| fname.resolve(&ctx))
            .collect();

        let info = config_info(ctx, cache, &comp.start_fishing_params.fish_to_catch);
        let water_body_config_asset = comp
            .previous_source_water_body
            .get(ctx)
            .and_then(|wb| wb.fish_minigame_water_body_component.asset_name(ctx));

        if let Some(asset) = water_body_config_asset.clone() {
            cache.water_body_config_asset = Some(asset);
        }

        Some(Self {
            action: Some(vs.state),
            result: Some(vs.end_state),
            fish_blueprint: vs.fish_blueprint.asset_name(&ctx),
            fish_rarity: info.as_ref().map(|i| i.rarity.clone()),
            fish_variants,
            water_body_config_asset,
            reward: info.as_ref().map(|i| i.reward.clone()),
            additional_rewards: info.as_ref().map(|i| i.additional_rewards.clone()),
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
            water_body_config_asset,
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
        match self.result {
            Some(FishingResult::Success) | Some(FishingResult::Failure) => {
                let ev = CatchEvent {
                    timestamp_ms: CatchEvent::now_ms(),
                    outcome: format!("{:?}", self.result.unwrap()),
                    fish_asset: self.fish_blueprint.clone(),
                    is_starred: Some(is_starred),
                    bait: cache.bait_consumed.as_ref().map(|b| format!("{b:?}")),
                    water_body: cache.water_body_config_asset.clone(),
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

fn config_info(
    ctx: &Ctx,
    cache: &mut FishingCache,
    ptr: &Ptr<UFishMinigameConfig>,
) -> Option<ConfigInfo> {
    if ptr.is_null() {
        return None;
    }
    if let Some((addr, info)) = &cache.config_info {
        if *addr == ptr.addr() {
            return Some(info.clone());
        } // same fish config: reuse
    }
    let config = ptr.get(ctx)?;
    let info = ConfigInfo {
        rarity: config.fish_rarity,
        reward: Reward::from_reward(ctx, &config.reward),
        additional_rewards: config
            .additional_rewards
            .iter(ctx)
            .map(|r| Reward::from_reward(ctx, &r))
            .collect(),
    };
    cache.config_info = Some((ptr.addr(), info.clone()));
    Some(info)
}

remote_struct! {
    pub struct UFishingComponent [size = 0x0900] {
        0x00F0 => pub view_state_on_server: FFishingMinigameViewState,
        0x07E0 => pub start_fishing_params: FStartFishingParams,
        0x8E8 => pub previous_source_water_body: WeakPtr<UValeriaWaterBodyComponent>,
    }
}

remote_struct! {
    pub struct FFishingMinigameViewState [size = 0x0130] {
            0x0000 => pub state: FishingAction,
            0x0001 => pub end_state: FishingResult,
            0x0098 => pub fish_blueprint: SoftPtr<usize>,
            0x00C0 => pub fish_variants: TArray<FName>,
    }
}

remote_struct! {
    pub struct FStartFishingParams [size = 0x0090] {
        0x0008 => pub fish_to_catch: Ptr<UFishMinigameConfig>,
    }
}

remote_struct! {
    pub struct UFishMinigameConfig [size = 0x0388] {
        0x0314 => pub fish_rarity: ItemRarity,
        0x00C0 => pub reward: FQuestRewardConfig,
        0x02E8 => pub additional_rewards: TArray<FQuestRewardConfig>,
    }
}

remote_struct! {
    pub struct FQuestRewardConfig [size = 0x0228] {
        0x0020 => pub item_type: Ptr<UItemTypeDefinitionAsset>,
        0x0028 => pub item_amount: i32,
        0x0098 => pub currency_config: Ptr<UCurrencyConfig>,
        0x00A0 => pub currency_amount: i32,
    }
}

remote_struct! {
    pub struct UCurrencyConfig [size = 0x0080] {}
}

remote_struct! {
    pub struct UValeriaWaterBodyComponent [size = 0x01A0] {
        0x00D0 => pub fish_minigame_water_body_component: SoftPtr<UFishMinigameWaterBodyConfig>
    }
}

remote_struct! {
    pub struct UFishMinigameWaterBodyConfig [size = 0x0250] {}
}

uobject!(
    UFishingComponent,
    UFishMinigameConfig,
    UCurrencyConfig,
    UValeriaWaterBodyComponent
);
