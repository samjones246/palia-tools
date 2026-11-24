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
