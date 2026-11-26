/** class AValeriaCharacter */
pub struct ValeriaCharacter;
impl ValeriaCharacter {
    /** Fishing : class UFishingComponent */
    pub const FISHING: usize = 0x09F8;
    /** InventoryComp: UPlayerInventoryComponent */
    pub const INVENTORY: usize = 0x09C0;
    /** Storage : class UStorageComponent */
    pub const STORAGE: usize = 0x09C8;
}

/** class UFishingComponent */
pub struct FishingComponent;
impl FishingComponent {
    /** ViewStateOnServer : struct FFishingMiniGameViewState */
    pub const VIEW_STATE_ON_SERVER: usize = 0x00F0;
    /** StartFishingParams : struct FStartFishingParams */
    pub const START_FISHING_PARAMS: usize = 0x07E0;
}

/** struct FStartFishingParams */
pub struct StartFishingParams;
impl StartFishingParams {
    /** FishToCatch : class UFishMinigameConfig */
    pub const FISH_TO_CATCH: usize = 0x0008;
}

/** class UFishMinigameConfig */
pub struct FishMinigameConfig;
impl FishMinigameConfig {
    pub const SIZEOF: usize = 0x228;

    /** FishRarity : EItemRarity */
    pub const FISH_RARITY: usize = 0x0314;
    /** Reward : struct FQuestRewardConfig */
    pub const REWARD: usize = 0x00C0;
    /** AdditionalRewards : TArray<struct FQuestRewardConfig> */
    pub const ADDITIONAL_REWARDS: usize = 0x02E8;
}

/** class UValeriaWaterBodyComponent */
pub struct ValeriaWaterBodyComponent;
impl ValeriaWaterBodyComponent {
    /** FishMinigameWaterBodyConfig : class UFishMinigameWaterBodyConfig */
    pub const FISH_MINIGAME_WATER_BODY_CONFIG: usize = 0x00D0;
}

/** class UFishMinigameWaterBodyConfig */
pub struct FishMinigameWaterBodyConfig;
impl FishMinigameWaterBodyConfig {
    /** WaterBodyTag : struct FGameplayTag */
    pub const WATER_BODY_TAG: usize = 0x0248;
    /** VariantsToApply : TArray<struct FGameplayTag> */
    pub const VARIANTS_TO_APPLY: usize = 0x01D8;
}

/** strct FFishingMiniGameViewState */
pub struct FishingMiniGameViewState;
impl FishingMiniGameViewState {
    /** State : EFishingMiniGameState */
    pub const STATE: usize = 0x0000;
    /** EndState : EFishingMiniGameState */
    pub const END_STATE: usize = 0x0001;
    /** FishBlueprint : TSoftClassPtr<class UClass> */
    pub const FISH_BLUEPRINT: usize = 0x0098;
    /** FishVariants : TArray<struct FGameplayTag> */
    pub const FISH_VARIANTS: usize = 0x00C0;
}

/** class UStorageComponent */
pub struct StorageComponent;
impl StorageComponent {
    /** PrimaryStorage : struct StoragePool */
    pub const PRIMARY_STORAGE: usize = 0x0148;
}

/** struct FStoragePool */
pub struct StoragePool;
impl StoragePool {
    /** ItemsClient : TArray\<struct ValeriaItem\> */
    pub const ITEMS_CLIENT: usize = 0x0030;
}

/** class UInventoryComponent */
pub struct InventoryComponent;
impl InventoryComponent {
    /** Bags : TArray\<struct FInventoryBag\> */
    pub const BAGS: usize = 0x00E8;
}

/** struct FInventoryBag */
pub struct InventoryBag;
impl InventoryBag {
    pub const SIZEOF: usize = 0x0018;
    /** Slots : TArray\<struct FInventorySlot\> */
    pub const SLOTS: usize = 0x0000;
    /** InventoryBagConfigId : i32 */
    pub const INVENTORY_BAG_CONFIG_ID: usize = 0x0010;
}

/** struct FInventorySlot */
pub struct InventorySlot;
impl InventorySlot {
    pub const SIZEOF: usize = 0x0058;
    /** Item : struct FValeriaItem */
    pub const ITEM: usize = 0x0000;
}

/** struct FValeriaItem */
pub struct ValeriaItem;
impl ValeriaItem {
    pub const SIZEOF: usize = 0x0058;
    /** Amount : i32 */
    pub const AMOUNT: usize = 0x0000;
    /** ItemType : TSoftObjectPtr\<class UVAL_ItemTypeDefinitionAsset\> */
    pub const ITEM_TYPE: usize = 0x0008;
    /** Metadata : struct FItemMetaData */
    pub const METADATA: usize = 0x0030;
}

/** class UVAL_ItemTypeDefinitionAsset */
pub struct ItemTypeDefinitionAsset;
impl ItemTypeDefinitionAsset {
    /** SellValueConfig : struct FDataTableRowHandle */
    pub const SELL_VALUE_CONFIG: usize = 0x0588;
}

/** struct FItemMetadata */
pub struct ItemMetadata;
impl ItemMetadata {
    /** QualityStars : uint8 */
    pub const QUALITY_STARS: usize = 0x0001;
}

/** struct FDataTableRowHandle */
pub struct DataTableRowHandle;
impl DataTableRowHandle {
    /** RowName : FName */
    pub const ROW_NAME: usize = 0x0008;
}
