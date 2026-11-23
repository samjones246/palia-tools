use num_enum::TryFromPrimitive;

use crate::{engine::resolve_pawn, palia::ItemRarity, proc::Proc};

const OFF_FISHING: usize = 0x9F8; // AValeriaCharacter::Fishing

const OFF_VIEW_STATE: usize = 0x00F0; // UFishingComponent::ViewStateOnServer
const VS_FISH_BP: usize = 0x98;

const OFF_START_PARAMS: usize = 0x07E0; // UFishingComponent::StartFishingParams
const SFP_FISH_TO_CATCH: usize = 0x0008; // FStartFishingParams::FishToCatch
const FMC_FISH_RARITY: usize = 0x0314; // UFishMinigameConfig::FishRarity
const FMC_REWARD: usize = 0x00C0; // UFishMinigameConfig::Reward
const QRC_LOOT: usize = 0x0078; // FQuestRewardConfig::Loot
const OFF_ROW_NAME: usize = 0x0008; // FDataTableRowHandle::RowName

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
pub struct FishingState {
    pub action: Option<FishingAction>,
    pub result: Option<FishingResult>,
    pub fish_blueprint: Option<String>,
    pub fish_rarity: Option<ItemRarity>,
    pub loot_name: Option<String>,
}

impl FishingState {
    pub fn read(p: &Proc, base: usize) -> Option<Self> {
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
        let loot_name = p
            .ptr(comp + OFF_START_PARAMS + SFP_FISH_TO_CATCH) // UFishMinigameConfig*
            .and_then(|config| {
                let a = config + FMC_REWARD + QRC_LOOT + OFF_ROW_NAME; // FName, inline
                p.u32(a).zip(p.u32(a + 4))
            })
            .and_then(|(i, n)| p.fname(base, i, n));
        Some(Self {
            action,
            result,
            fish_blueprint: fish_bp_name,
            fish_rarity,
            loot_name,
        })
    }
    pub fn log_diff(&self, last: &Self) {
        if self.action != last.action {
            println!("Action: {:?} -> {:?}", last.action, self.action);
        }
        if self.result != last.result {
            println!("Result: {:?} -> {:?}", last.result, self.result);
        }
        if self.fish_blueprint != last.fish_blueprint {
            println!(
                "Fish: {:?} -> {:?}",
                last.fish_blueprint, self.fish_blueprint
            );
        }
        if self.fish_rarity != last.fish_rarity {
            println!("Rarity: {:?} -> {:?}", last.fish_rarity, self.fish_rarity);
        }
        if self.loot_name != last.loot_name {
            println!("Loot Name: {:?} -> {:?}", last.loot_name, self.loot_name);
        }
    }
    pub fn log_catches(&self, last: &Self) {
        if self.result == last.result {
            return;
        }
        let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let fish_name = self.fish_blueprint.clone().unwrap_or("Unknown".to_string());
        match self.result {
            Some(FishingResult::Success) => {
                println!("[{}] Caught: {:?}!", timestamp, fish_name);
            }
            Some(FishingResult::Failure) => {
                println!("[{}] Failed: {:?}", timestamp, fish_name);
            }
            Some(FishingResult::Cancelled) => {
                println!("[{}] Fishing cancelled.", timestamp);
            }
            Some(FishingResult::CancelledCast) => {
                println!("[{}] Cast cancelled.", timestamp);
            }
            Some(FishingResult::EmptyHanded) => {
                println!("[{}] Caught nothing.", timestamp);
            }
            _ => {}
        }
    }
}
