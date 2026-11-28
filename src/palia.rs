use num_enum::TryFromPrimitive;

use crate::{
    remote::{FName, SoftPtr},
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

pub fn game_clock(t: f32) -> (u32, u32) {
    let minutes = (t.rem_euclid(1.0) * 24.0 * 60.0).floor() as u32 % (24 * 60);
    (minutes / 60, minutes % 60)
}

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
    pub struct UItemTypeDefinitionAsset [size = 0x0908] {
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
