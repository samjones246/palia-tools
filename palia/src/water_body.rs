use std::fmt;

/// Fishing groups that share a catch table. Several `DA_Fishing_Water_*` asset
/// IDs can belong to the same group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaterBodyGroup {
    Ponds,
    Caves,
    KilimaLake,
    KilimaRivers,
    BahariCoast,
    BahariRivers,
    ElderwoodFreshwater,
    ElderwoodSaltwater,
    RoyalHighlandsFreshwater,
    RoyalHighlandsSaltwater,
}

impl WaterBodyGroup {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ponds => "Ponds",
            Self::Caves => "Caves",
            Self::KilimaLake => "Kilima Lake",
            Self::KilimaRivers => "Kilima Rivers",
            Self::BahariCoast => "Bahari Coast",
            Self::BahariRivers => "Bahari Rivers",
            Self::ElderwoodFreshwater => "Elderwood Freshwater",
            Self::ElderwoodSaltwater => "Elderwood Saltwater",
            Self::RoyalHighlandsFreshwater => "Royal Highlands Freshwater",
            Self::RoyalHighlandsSaltwater => "Royal Highlands Saltwater",
        }
    }

    /// Maps a `DA_Fishing_Water_*` asset ID (or its bare `Village_River` form)
    /// to its fishing group. Unknown IDs return None so callers can fall back
    /// to the raw name.
    pub fn from_id(id: &str) -> Option<Self> {
        let id = id.rsplit('/').next().unwrap_or(id);
        let id = id.strip_prefix("DA_Fishing_Water_").unwrap_or(id);
        let mut parts = id.split('_');
        let zone = parts.next()?;
        let kind = parts.next()?.trim_end_matches("SQ");
        match (zone, kind) {
            ("Village", "Pond") => Some(Self::Ponds),
            ("Village", "Lake") => Some(Self::KilimaLake),
            ("Village", "River") => Some(Self::KilimaRivers),
            ("AZ1", "Cave") => Some(Self::Caves),
            ("AZ1", "Ocean") => Some(Self::BahariCoast),
            ("AZ1", "River") => Some(Self::BahariRivers),
            ("AZ2", "Pond") => Some(Self::ElderwoodFreshwater),
            ("AZ2", "Bay") => Some(Self::ElderwoodSaltwater),
            ("AZ3", "LakeBay") => Some(Self::RoyalHighlandsSaltwater),
            ("AZ3", "RiverPond") => Some(Self::RoyalHighlandsFreshwater),
            _ => None,
        }
    }
}

impl fmt::Display for WaterBodyGroup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Display name for a raw water-body ID, falling back to the raw ID when the
/// group is unknown.
pub fn group_name(id: &str) -> &str {
    match WaterBodyGroup::from_id(id) {
        Some(group) => group.name(),
        None => id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every water-body ID currently present in fish.db.
    const TRACKED_IDS: [(&str, WaterBodyGroup); 23] = [
        ("DA_Fishing_Water_Village_Pond", WaterBodyGroup::Ponds),
        ("DA_Fishing_Water_Village_Pond_SQ", WaterBodyGroup::Ponds),
        ("DA_Fishing_Water_Village_Lake", WaterBodyGroup::KilimaLake),
        (
            "DA_Fishing_Water_Village_LakeSQ",
            WaterBodyGroup::KilimaLake,
        ),
        (
            "DA_Fishing_Water_Village_River",
            WaterBodyGroup::KilimaRivers,
        ),
        (
            "DA_Fishing_Water_Village_RiverSQ",
            WaterBodyGroup::KilimaRivers,
        ),
        ("DA_Fishing_Water_AZ1_Cave", WaterBodyGroup::Caves),
        ("DA_Fishing_Water_AZ1_CaveSQ", WaterBodyGroup::Caves),
        ("DA_Fishing_Water_AZ1_Ocean", WaterBodyGroup::BahariCoast),
        ("DA_Fishing_Water_AZ1_OceanSQ", WaterBodyGroup::BahariCoast),
        ("DA_Fishing_Water_AZ1_River", WaterBodyGroup::BahariRivers),
        ("DA_Fishing_Water_AZ1_RiverSQ", WaterBodyGroup::BahariRivers),
        (
            "DA_Fishing_Water_AZ2_Pond",
            WaterBodyGroup::ElderwoodFreshwater,
        ),
        (
            "DA_Fishing_Water_AZ2_Bay",
            WaterBodyGroup::ElderwoodSaltwater,
        ),
        (
            "DA_Fishing_Water_AZ2_Bay_Echo",
            WaterBodyGroup::ElderwoodSaltwater,
        ),
        (
            "DA_Fishing_Water_AZ2_Bay_SQ",
            WaterBodyGroup::ElderwoodSaltwater,
        ),
        (
            "DA_Fishing_Water_AZ3_LakeBay",
            WaterBodyGroup::RoyalHighlandsSaltwater,
        ),
        (
            "DA_Fishing_Water_AZ3_LakeBay_AmberEcho",
            WaterBodyGroup::RoyalHighlandsSaltwater,
        ),
        (
            "DA_Fishing_Water_AZ3_LakeBay_SQ",
            WaterBodyGroup::RoyalHighlandsSaltwater,
        ),
        (
            "DA_Fishing_Water_AZ3_RiverPond",
            WaterBodyGroup::RoyalHighlandsFreshwater,
        ),
        (
            "DA_Fishing_Water_AZ3_RiverPond_AmberEcho",
            WaterBodyGroup::RoyalHighlandsFreshwater,
        ),
        (
            "DA_Fishing_Water_AZ3_RiverPond_SQ",
            WaterBodyGroup::RoyalHighlandsFreshwater,
        ),
        (
            "DA_Fishing_Water_AZ3_RiverPond_SoutheastLake",
            WaterBodyGroup::RoyalHighlandsFreshwater,
        ),
    ];

    #[test]
    fn maps_every_tracked_water_body_id() {
        for (id, expected) in TRACKED_IDS {
            assert_eq!(WaterBodyGroup::from_id(id), Some(expected), "{id}");
        }
    }

    #[test]
    fn accepts_bare_ids_and_object_paths() {
        assert_eq!(
            WaterBodyGroup::from_id("AZ1_River"),
            Some(WaterBodyGroup::BahariRivers)
        );
        assert_eq!(
            WaterBodyGroup::from_id("AZ1_RiverSQ"),
            Some(WaterBodyGroup::BahariRivers)
        );
        assert_eq!(
            WaterBodyGroup::from_id("Village_Pond_SQ"),
            Some(WaterBodyGroup::Ponds)
        );
        assert_eq!(
            WaterBodyGroup::from_id("/Game/Fishing/DA_Fishing_Water_AZ3_LakeBay"),
            Some(WaterBodyGroup::RoyalHighlandsSaltwater)
        );
    }

    #[test]
    fn unknown_ids_fall_back_to_the_raw_name() {
        assert_eq!(WaterBodyGroup::from_id("WaterBody.Default"), None);
        assert_eq!(group_name("WaterBody.Default"), "WaterBody.Default");
        assert_eq!(group_name("DA_Fishing_Water_AZ1_Ocean"), "Bahari Coast");
    }
}
