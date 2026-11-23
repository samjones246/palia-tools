use num_enum::TryFromPrimitive;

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
