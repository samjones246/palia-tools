use crate::{
    engine::resolve_pawn,
    fishing::UFishingComponent,
    palia::{FValeriaItem, UItemTypeDefinitionAsset},
    remote::{Ctx, FName, Ptr, SoftPtr, TArray},
    remote_struct,
};
use std::collections::{HashMap, HashSet};

const WORM: &str = "Bug_Worm";
const GLOW_WORM: &str = "Bug_GlowWorm";

#[derive(Debug, PartialEq, Clone, Default)]
pub struct PlayerState {
    pub storage: Option<Vec<StoredItem>>,
    pub worm_count: i32,
    pub glow_worm_count: i32,
}

#[derive(Default)]
pub struct PlayerCache {
    pub storage: Option<Vec<StoredItem>>,
    pub item_cache: ItemCache,
}

#[derive(Default)]
pub struct ItemCache {
    sell_row: HashMap<FName, String>,
    missed: HashSet<FName>,
}

#[derive(Debug, PartialEq, Eq, Clone, PartialOrd, Ord)]
pub struct StoredItem {
    pub asset: Option<String>,
    pub name: Option<String>,
    pub amount: i32,
    pub is_starred: bool,
}

#[derive(Debug)]
struct BagContents {
    config_id: Option<i32>,
    items: HashMap<String, i32>, // asset name -> total amount
}

impl PlayerState {
    pub fn read(ctx: &Ctx, cache: &mut PlayerCache) -> Option<Self> {
        let pawn = resolve_pawn(ctx.p, ctx.base)?;
        let storage = read_storage(ctx, pawn, cache);
        let bags = read_bags(ctx, pawn, &mut cache.item_cache)?;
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

fn read_storage(ctx: &Ctx, pawn: usize, cache: &mut PlayerCache) -> Option<Vec<StoredItem>> {
    if let Some(storage) = cache.storage.as_ref() {
        return Some(storage.clone());
    }
    let ch: AValeriaCharacter = ctx.read(pawn)?;
    let items_client = ch.storage.get(&ctx)?.primary_storage.items_client;

    let storage = items_client
        .iter(&ctx)
        .map(|item| {
            Some(StoredItem {
                asset: item.item_type.asset_name(ctx),
                name: item_name(ctx, &mut cache.item_cache, &item.item_type),
                amount: item.amount,
                is_starred: item.metadata.quality_stars > 0,
            })
        })
        .collect::<Option<Vec<StoredItem>>>();
    cache.storage = storage.clone();
    storage
}

fn read_bags(ctx: &Ctx, pawn: usize, cache: &mut ItemCache) -> Option<Vec<BagContents>> {
    let ch: AValeriaCharacter = ctx.read(pawn)?;
    ch.inventory
        .get(&ctx)?
        .bags
        .iter(&ctx)
        .map(|bag| {
            let mut items = HashMap::new();
            bag.slots.iter(&ctx).for_each(|item| {
                if let Some(name) = item_name(ctx, cache, &item.item_type) {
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

fn item_name(
    ctx: &Ctx,
    cache: &mut ItemCache,
    item_type: &SoftPtr<UItemTypeDefinitionAsset>,
) -> Option<String> {
    let key = item_type.asset_fname();
    if key.is_none() {
        return None;
    }
    if let Some(row) = cache.sell_row.get(&key) {
        return Some(row.clone());
    }

    let Some(obj) = item_type.object_addr(ctx) else {
        if cache.missed.insert(key) {
            eprintln!(
                "item type not resolvable via weak ptr: {:?}",
                item_type.asset_name(ctx)
            );
        }
        return None;
    };
    let row = item_type
        .get(ctx)
        .and_then(|it| it.sell_value_config.row_name.resolve(ctx))?;
    cache.sell_row.insert(key, row.clone());
    Some(row)
}

fn count_in_bags(bags: &[BagContents], item_name: &str) -> i32 {
    bags.iter().filter_map(|bag| bag.items.get(item_name)).sum()
}

remote_struct! {
    /** class AValeriaCharacter */
    pub struct AValeriaCharacter [size = 0x1A40] {
        0x09F8 => pub fishing: Ptr<UFishingComponent>,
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
