use num_enum::TryFromPrimitive;

use crate::{
    remote::{FName, FString, FText, Ptr, SoftPtr, TArray, WeakPtr},
    remote_enum, remote_struct, uobject,
};

#[derive(Debug, PartialEq, Eq, Clone, PartialOrd, Ord, TryFromPrimitive)]
#[repr(u8)]
pub enum ItemRarity {
    NotSpecified,
    Abundant,
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
}
remote_enum!(ItemRarity);

#[derive(Debug, PartialEq, Eq, Clone, PartialOrd, Ord, TryFromPrimitive)]
#[repr(u8)]
pub enum ItemQuality {
    NotSpecified,
    Simple,
    Standard,
    Fine,
    Exquisite,
    Impeccable,
    Perfect,
}
remote_enum!(ItemQuality);

#[derive(Debug, PartialEq, Eq, Clone, PartialOrd, Ord, TryFromPrimitive)]
#[repr(u8)]
pub enum TimePeriod {
    Morning,
    Day,
    Evening,
    Night,
    Custom,
}
remote_enum!(TimePeriod);

remote_struct! {
    /** struct FValeriaItem */
    pub struct FValeriaItem [size = 0x0058] {
        0x0000 => pub amount: i32,
        0x0008 => pub item_type: SoftPtr<UItemTypeDefinitionAsset>,
        0x0030 => pub metadata: FItemMetadata,
    }
}

remote_struct! {
    /** class UVAL_ItemTypeDefinitionAsset */
    pub struct UItemTypeDefinitionAsset [size = 0x09F8] {
        0x0098 => pub display_name: FText,
        0x0588 => pub sell_value_config: FDataTableRowHandle,
    }
}
uobject!(UItemTypeDefinitionAsset);

remote_struct! {
    /** struct FDataTableRowHandle */
    pub struct FDataTableRowHandle [size = 0x0010] {
        0x0008 => pub row_name: FName,
    }
}

remote_struct! {
    /** struct FItemMetadata */
    pub struct FItemMetadata [size = 0x0020] {
        0x0001 => pub quality_stars: u8,
    }
}

remote_struct! {
    /** class AValeriaCharacter */
    pub struct AValeriaCharacter [size = 0x1F40] {
        0x0500 => pub character_name: FString,
        0x0A10 => pub fishing: Ptr<UFishingComponent>,
        0x09D8 => pub inventory: Ptr<UInventoryComponent>,
        0x09E0 => pub storage: Ptr<UStorageComponent>,
    }
}

remote_struct! {
    /** class UStorageComponent */
    pub struct UStorageComponent [size = 0x0298] {
        0x0148 => pub primary_storage: FStoragePool,
        0x01B0 => pub lockbox_storage: FStoragePool,
    }
}

remote_struct! {
    /** struct FStoragePool */
    pub struct FStoragePool [size = 0x0068] {
        0x0030 => pub items_client: TArray<FValeriaItem>,
    }
}

remote_struct! {
    pub struct UInventoryComponent [size = 0x0238] {
        0x00E8 => pub bags: TArray<FInventoryBag>
    }
}

remote_struct! {
    pub struct FInventoryBag [size = 0x0018] {
        0x0000 => pub slots: TArray<FValeriaItem>,
        0x0010 => pub inventory_bag_config_id: i32,
    }
}

remote_struct! {
    pub struct UFishingComponent [size = 0x09C0] {
        0x00F0 => pub view_state_on_server: FFishingMinigameViewState,
        0x07E0 => pub start_fishing_params: FStartFishingParams,
        0x08E8 => pub previous_source_water_body: WeakPtr<UValeriaWaterBodyComponent>,
    }
}

remote_struct! {
    /** struct FStartFishingParams */
    pub struct FStartFishingParams [size = 0x0090] {
        0x0008 => pub fish_to_catch: Ptr<UFishMinigameConfig>,
    }
}

remote_struct! {
    /** class UFishMinigameConfig */
    pub struct UFishMinigameConfig [size = 0x03C0] {
        0x0068 => pub item_type: SoftPtr<UItemTypeDefinitionAsset>,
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

remote_struct! {
    pub struct UValeriaWaterBodyComponent [size = 0x01A0] {
        0x00D0 => pub fish_minigame_water_body_component: SoftPtr<UFishMinigameWaterBodyConfig>
    }
}

remote_struct! {
    pub struct UFishMinigameWaterBodyConfig [size = 0x0250] {}
}

uobject!(UFishingComponent, UValeriaWaterBodyComponent);

remote_struct! {
    pub struct AValEnvironmentManager [size = 0x0FF0] {
        0x046C => pub current_time: f32,
        0x0478 => pub current_time_of_day_state: TimePeriod,
    }
}
