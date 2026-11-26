use crate::{
    engine::resolve_pawn,
    palia::FValeriaItem,
    proc::Proc,
    remote::{Ctx, Ptr, TArray},
    remote_struct,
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
    let ctx = Ctx { p, base };
    let ch: AValeriaCharacter = ctx.read(pawn)?;
    ch.inventory
        .get(&ctx)?
        .bags
        .iter(&ctx)
        .map(|bag| {
            let mut items = HashMap::new();
            bag.slots.iter(&ctx).for_each(|item| {
                if let Some(name) = item.item_type.asset_name(&ctx) {
                    *items.entry(name).or_insert(0) += item.amount;
                }
            });
            Some(BagContents {
                config_id: Some(bag.inventory_bag_config_id),
                items,
            })
        })
        .collect()
}

fn count_in_bags(bags: &[BagContents], item_name: &str) -> i32 {
    bags.iter().filter_map(|bag| bag.items.get(item_name)).sum()
}

remote_struct! {
    /** class AValeriaCharacter */
    pub struct AValeriaCharacter [size = 0x1A40] {
        0x09C0 => pub inventory: Ptr<UInventoryComponent>,
        0x09C8 => pub storage: Ptr<UStorageComponent>,
    }
}

remote_struct! {
    /** class UStorageComponent */
    pub struct UStorageComponent [size = 0x01D8] {
        0x0148 => pub primary_storage: FStoragePool,
    }
}

remote_struct! {
    /** struct FStoragePool */
    pub struct FStoragePool [size = 0x0068] {
        0x0030 => pub items_client: TArray<FValeriaItem>,
    }
}

remote_struct! {
    pub struct UInventoryComponent [size = 0x0158] {
        0x00E8 => pub bags: TArray<FInventoryBag>
    }
}

remote_struct! {
    pub struct FInventoryBag [size = 0x0018] {
        0x0000 => slots: TArray<FValeriaItem>,
        0x0010 => inventory_bag_config_id: i32,
    }
}
