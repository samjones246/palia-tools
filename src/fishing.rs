use num_enum::TryFromPrimitive;

use crate::{
    engine::resolve_pawn,
    palia::{ItemRarity, game_clock},
    proc::Proc,
};

const OFF_FISHING: usize = 0x9F8; // AValeriaCharacter::Fishing

const OFF_VIEW_STATE: usize = 0x00F0; // UFishingComponent::ViewStateOnServer
const VS_FISH_BP: usize = 0x98;

const OFF_START_PARAMS: usize = 0x07E0; // UFishingComponent::StartFishingParams
const SFP_FISH_TO_CATCH: usize = 0x0008; // FStartFishingParams::FishToCatch
const FMC_FISH_RARITY: usize = 0x0314; // UFishMinigameConfig::FishRarity

const OFF_WB_CONFIG: usize = 0xD0; // UValeriaWaterBodyComponent::FishMinigameWaterBodyConfig
const OFF_WB_TAG: usize = 0x248; // UFishMinigameWaterBodyConfig::WaterBodyTag
const OFF_WB_VARIANTS: usize = 0x1D8; // UFishMinigameWaterBodyConfig::VariantsToApply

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

#[derive(Debug, PartialEq, Eq, Clone, Copy, PartialOrd, Ord, TryFromPrimitive)]
#[repr(u8)]
pub enum FishingResult {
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
}

#[derive(Default)]
pub struct FishingCache {
    pub water_body: Option<WaterBody>,
}

impl FishingState {
    pub fn read(p: &Proc, base: usize, cache: &mut FishingCache) -> Option<Self> {
        let pawn = resolve_pawn(p, base)?;
        let comp = p.ptr(pawn + OFF_FISHING)?;
        let view_state = comp + OFF_VIEW_STATE;

        let action = p
            .byte(view_state)
            .and_then(|b| FishingAction::try_from(b).ok());
        let result = p
            .byte(view_state + 0x01)
            .and_then(|b| FishingResult::try_from(b).ok());
        let sp = view_state + VS_FISH_BP;
        let fish_bp_name = p
            .u32(sp + 0x10)
            .zip(p.u32(sp + 0x14))
            .and_then(|(i, n)| p.fname(base, i, n));
        let fish_rarity = p
            .ptr(comp + OFF_START_PARAMS + SFP_FISH_TO_CATCH)
            .and_then(|ptr| p.byte(ptr + FMC_FISH_RARITY))
            .and_then(|b| ItemRarity::try_from(b).ok());
        let fish_variants = p.read_tag_array(base, comp + 0xF0 + 0xC0);
        let water_body = read_water_body(p, base, comp);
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
            water_body
        );
    }
    pub fn log_catches(&self, last: &Self, cache: &FishingCache, current_time: &Option<f32>) {
        if self.result == last.result {
            return;
        }
        let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let game_clock = current_time.map(game_clock).unwrap_or((0, 0));
        let fish_name = self.fish_blueprint.clone().unwrap_or("Unknown".to_string());
        let is_starred = last
            .fish_variants
            .iter()
            .any(|v| v == "Variant.StarQuality");
        let water_body_config_asset = cache
            .water_body
            .as_ref()
            .and_then(|b| b.info.config_asset.clone())
            .unwrap_or("Unknown".to_string());
        let combined_timestamp = format!("{}/{:02}:{:02}", timestamp, game_clock.0, game_clock.1);
        match self.result {
            Some(FishingResult::Success) => {
                println!(
                    "[{}] Caught: {:?} {} from {:?}",
                    combined_timestamp,
                    fish_name,
                    if is_starred { "*" } else { "" },
                    water_body_config_asset
                );
            }
            Some(FishingResult::Failure) => {
                println!("[{}] Failed: {:?}", combined_timestamp, fish_name);
            }
            Some(FishingResult::Cancelled) => {
                println!("[{}] Fishing cancelled.", combined_timestamp);
            }
            Some(FishingResult::CancelledCast) => {
                println!("[{}] Cast cancelled.", combined_timestamp);
            }
            Some(FishingResult::EmptyHanded) => {
                println!("[{}] Caught nothing.", combined_timestamp);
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
    let sp = wb_comp + OFF_WB_CONFIG;
    let config_asset = p.fname_at(base, sp + 0x10);

    // 1. fast path: the weak pointer is already resolved
    let config_obj = p
        .u32(sp)
        .zip(p.u32(sp + 4))
        .filter(|&(i, s)| i != 0 || s != 0)
        .and_then(|(i, s)| p.gobject_by_index(base, i, s));

    let tag = config_obj.and_then(|c| p.fname_at(base, c + OFF_WB_TAG));
    let variants = config_obj.map(|c| p.read_tag_array(base, c + OFF_WB_VARIANTS));
    WaterBodyInfo {
        config_asset,
        tag,
        variants,
    }
}
