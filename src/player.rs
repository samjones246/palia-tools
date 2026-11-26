use crate::{
    engine::resolve_pawn,
    offsets::{InventoryBag, InventoryComponent, InventorySlot, ValeriaCharacter, ValeriaItem},
    proc::Proc,
    remote::{AValeriaCharacter, Ctx},
};
use std::collections::HashMap;

const WORM: &str = "DA_ItemType_Bug_Worm";
const GLOW_WORM: &str = "DA_ItemType_Bug_Glow_Worm";

#[derive(Debug, PartialEq, Clone, Default)]
pub struct PlayerState {
    pub storage: Option<Vec<StoredItem>>,
    pub worm_count: i32,
    pub glow_worm_count: i32,
}

#[derive(Debug, PartialEq, Eq, Clone, PartialOrd, Ord)]
pub struct StoredItem {
    pub asset: Option<String>,
    pub name: Option<String>,
    pub amount: i32,
    pub is_starred: bool,
}

struct BagContents {
    config_id: Option<i32>,
    items: HashMap<String, i32>, // asset name -> total amount
}

impl PlayerState {
    pub fn read(p: &Proc, base: usize) -> Option<Self> {
        let pawn = resolve_pawn(p, base)?;
        let mut row_cache = HashMap::new();
        let storage = read_storage(p, base, pawn, &mut row_cache);
        let bags = read_bags(&p, base, pawn)?;
        let worm_count = count_in_bags(&bags, WORM);
        let glow_worm_count = count_in_bags(&bags, GLOW_WORM);
        Some(Self {
            storage,
            worm_count,
            glow_worm_count,
        })
    }
    pub fn log_diff(&self, last: &Self) {
        log_diff!(self, last, worm_count, glow_worm_count);
    }
    pub fn log_top_storage(&self, n: usize) {
        let mut items: Vec<&StoredItem> = self.storage.iter().flatten().collect();
        items.sort_by(|a, b| b.amount.cmp(&a.amount));

        println!(
            "{}",
            items
                .iter()
                .take(n)
                .map(|it| format!(
                    "{:>5}  {}{}",
                    it.amount,
                    it.name
                        .as_ref()
                        .or(it.asset.as_ref())
                        .as_deref()
                        .unwrap_or(&"?".to_string()),
                    if it.is_starred { "*" } else { "" },
                ))
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
    pub fn search_storage(&self, term: &str) -> Vec<&StoredItem> {
        let term = term.to_lowercase();
        let matches = |s: &Option<String>| {
            s.as_deref()
                .is_some_and(|s| s.to_lowercase().contains(&term))
        };

        self.storage
            .iter()
            .flatten() // Option<Vec<_>> -> &StoredItem; None yields nothing
            .filter(|it| matches(&it.asset) || matches(&it.name))
            .collect()
    }
}

fn read_storage(
    p: &Proc,
    base: usize,
    pawn: usize,
    row_cache: &mut HashMap<String, Option<String>>, // asset name -> sell row
) -> Option<Vec<StoredItem>> {
    let ctx = Ctx { p, base };
    let ch: AValeriaCharacter = ctx.read(pawn)?;
    let items_client = ch.storage.get(&ctx)?.primary_storage.items_client;

    items_client
        .iter(&ctx)
        .map(|item| {
            let asset = item.item_type.asset_name(&ctx)?;
            let name = row_cache.entry(asset.clone()).or_insert_with(|| {
                item.item_type
                    .get(&ctx)?
                    .sell_value_config
                    .row_name
                    .resolve(&ctx)
            });
            Some(StoredItem {
                asset: Some(asset),
                name: name.clone(),
                amount: item.amount,
                is_starred: item.metadata.quality_stars > 0,
            })
        })
        .collect::<Option<Vec<StoredItem>>>()
}

fn read_bags(p: &Proc, base: usize, pawn: usize) -> Option<Vec<BagContents>> {
    let inv = p.ptr(pawn + ValeriaCharacter::INVENTORY)?;
    let bags_arr = inv + InventoryComponent::BAGS;
    let nbags = p.u32(bags_arr + 8)? as usize;
    if nbags == 0 || nbags > 32 {
        return None;
    }
    let bags_ptr = p.ptr(bags_arr)?;
    let bags_buf = p.read_vec(bags_ptr, nbags * InventoryBag::SIZEOF)?;

    let mut out = Vec::new();
    for b in 0..nbags {
        let at = b * InventoryBag::SIZEOF;
        let bag = bags_ptr + at;
        let config_id = p.i32(bag + InventoryBag::INVENTORY_BAG_CONFIG_ID);
        let slots_ptr = u64::from_le_bytes(
            bags_buf[b * InventoryBag::SIZEOF..b * InventoryBag::SIZEOF + 8]
                .try_into()
                .unwrap(),
        ) as usize;
        let nslots = u32::from_le_bytes(
            bags_buf[b * InventoryBag::SIZEOF + 8..b * InventoryBag::SIZEOF + 12]
                .try_into()
                .unwrap(),
        ) as usize;

        let mut items = HashMap::new();
        if slots_ptr > 0x10000 && nslots > 0 && nslots <= 512 {
            if let Some(buf) = p.read_vec(slots_ptr, nslots * InventorySlot::SIZEOF) {
                for s in 0..nslots {
                    let at = s * InventorySlot::SIZEOF;
                    let amount_addr = at + ValeriaItem::AMOUNT;
                    let amount =
                        i32::from_le_bytes(buf[amount_addr..amount_addr + 4].try_into().unwrap());
                    // empty slots have no item type, so the FName comes back None
                    if let Some(name) =
                        p.fname_at(base, slots_ptr + at + ValeriaItem::ITEM_TYPE + 0x10)
                    {
                        *items.entry(name).or_insert(0) += amount;
                    }
                }
            }
        }
        out.push(BagContents { config_id, items });
    }
    Some(out)
}

fn count_in_bags(bags: &[BagContents], item_name: &str) -> i32 {
    bags.iter().filter_map(|bag| bag.items.get(item_name)).sum()
}
