use num_enum::TryFromPrimitive;

use crate::{
    remote::{FName, FString, FText, Maybe, Ptr, SoftPtr, TArray, WeakPtr},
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

#[derive(Debug, PartialEq, Eq, Clone, Copy, PartialOrd, Ord, TryFromPrimitive)]
#[repr(u8)]
pub enum EItemCategory {
    NotSpecified,
    Consumable,
    Material,
    Equipment,
    Customization,
    Vegetable,
    Fruit,
    Fish,
    Meat,
    Spice,
    Ingredient,
    Storage,
    Tool,
    Crafter,
    Junk,
    Book,
    Fertilizer,
    Bug,
    Seed,
    Product,
    Crop,
    Gatherable,
    Wallpaper,
    FloorTiling,
    ExteriorWallpaper,
    Quest,
    Instrument,
    Sticker,
    Nameplate,
    Artifact,
    Currency,
    Animal,
    Tint,
    Treat,
    ProfileIcon,
    Spell,
    Title,
    SpellKit,
    CombatBoost,
    CombatGear,
    MaterialPack,
}
remote_enum!(EItemCategory);

#[derive(Debug, PartialEq, Eq, Clone, Copy, PartialOrd, Ord, TryFromPrimitive)]
#[repr(u8)]
pub enum EItemStorageCategory {
    NotSpecified,
    Alchemy,
    All,
    Bugs,
    Cooking,
    Crops,
    Decor,
    Equipment,
    Fish,
    Gatherable,
    Growables,
    Knicknacks,
    Lights,
    Materials,
    Plushes,
    Products,
    Seeds,
    Sittables,
    Sorted,
    Surfaces,
    Tints,
    Treats,
}
remote_enum!(EItemStorageCategory);

impl EItemStorageCategory {
    pub fn to_item_storage_category(self) -> Option<palia::ItemStorageCategory> {
        Some(match self {
            Self::NotSpecified => return None,
            Self::Alchemy => palia::ItemStorageCategory::Alchemy,
            Self::All => palia::ItemStorageCategory::All,
            Self::Bugs => palia::ItemStorageCategory::Bugs,
            Self::Cooking => palia::ItemStorageCategory::Cooking,
            Self::Crops => palia::ItemStorageCategory::Crops,
            Self::Decor => palia::ItemStorageCategory::Decor,
            Self::Equipment => palia::ItemStorageCategory::Equipment,
            Self::Fish => palia::ItemStorageCategory::Fish,
            Self::Gatherable => palia::ItemStorageCategory::Gatherable,
            Self::Growables => palia::ItemStorageCategory::Growables,
            Self::Knicknacks => palia::ItemStorageCategory::Knicknacks,
            Self::Lights => palia::ItemStorageCategory::Lights,
            Self::Materials => palia::ItemStorageCategory::Materials,
            Self::Plushes => palia::ItemStorageCategory::Plushes,
            Self::Products => palia::ItemStorageCategory::Products,
            Self::Seeds => palia::ItemStorageCategory::Seeds,
            Self::Sittables => palia::ItemStorageCategory::Sittables,
            Self::Sorted => palia::ItemStorageCategory::Sorted,
            Self::Surfaces => palia::ItemStorageCategory::Surfaces,
            Self::Tints => palia::ItemStorageCategory::Tints,
            Self::Treats => palia::ItemStorageCategory::Treats,
        })
    }
}

impl EItemCategory {
    /// Maps the raw game category to the shared item metadata. Returns None for
    /// `NotSpecified`, which is not a useful tag.
    pub fn to_item_category(self) -> Option<palia::ItemCategory> {
        Some(match self {
            Self::NotSpecified => return None,
            Self::Consumable => palia::ItemCategory::Consumable,
            Self::Material => palia::ItemCategory::Material,
            Self::Equipment => palia::ItemCategory::Equipment,
            Self::Customization => palia::ItemCategory::Customization,
            Self::Vegetable => palia::ItemCategory::Vegetable,
            Self::Fruit => palia::ItemCategory::Fruit,
            Self::Fish => palia::ItemCategory::Fish,
            Self::Meat => palia::ItemCategory::Meat,
            Self::Spice => palia::ItemCategory::Spice,
            Self::Ingredient => palia::ItemCategory::Ingredient,
            Self::Storage => palia::ItemCategory::Storage,
            Self::Tool => palia::ItemCategory::Tool,
            Self::Crafter => palia::ItemCategory::Crafter,
            Self::Junk => palia::ItemCategory::Junk,
            Self::Book => palia::ItemCategory::Book,
            Self::Fertilizer => palia::ItemCategory::Fertilizer,
            Self::Bug => palia::ItemCategory::Bug,
            Self::Seed => palia::ItemCategory::Seed,
            Self::Product => palia::ItemCategory::Product,
            Self::Crop => palia::ItemCategory::Crop,
            Self::Gatherable => palia::ItemCategory::Gatherable,
            Self::Wallpaper => palia::ItemCategory::Wallpaper,
            Self::FloorTiling => palia::ItemCategory::FloorTiling,
            Self::ExteriorWallpaper => palia::ItemCategory::ExteriorWallpaper,
            Self::Quest => palia::ItemCategory::Quest,
            Self::Instrument => palia::ItemCategory::Instrument,
            Self::Sticker => palia::ItemCategory::Sticker,
            Self::Nameplate => palia::ItemCategory::Nameplate,
            Self::Artifact => palia::ItemCategory::Artifact,
            Self::Currency => palia::ItemCategory::Currency,
            Self::Animal => palia::ItemCategory::Animal,
            Self::Tint => palia::ItemCategory::Tint,
            Self::Treat => palia::ItemCategory::Treat,
            Self::ProfileIcon => palia::ItemCategory::ProfileIcon,
            Self::Spell => palia::ItemCategory::Spell,
            Self::Title => palia::ItemCategory::Title,
            Self::SpellKit => palia::ItemCategory::SpellKit,
            Self::CombatBoost => palia::ItemCategory::CombatBoost,
            Self::CombatGear => palia::ItemCategory::CombatGear,
            Self::MaterialPack => palia::ItemCategory::MaterialPack,
        })
    }
}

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
        0x0571 => pub category: u8,
        0x0588 => pub sell_value_config: FDataTableRowHandle,
        0x0720 => pub can_store: Maybe<TArray<u8>>,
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
