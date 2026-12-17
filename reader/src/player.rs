use palia::{Inventory, Item};

use crate::{
    palia::{AValeriaCharacter, FValeriaItem, UItemTypeDefinitionAsset},
    remote::{Ctx, FName, SoftPtr},
};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct PlayerModule {
    storage_cache: Option<Inventory>,
    inventory_cache: Option<Inventory>,
    item_cache: ItemCache,
}

#[derive(Default)]
pub struct ItemCache {
    items: HashMap<FName, Item>,
    missed: HashSet<FName>,
}

impl PlayerModule {
    pub fn inventory(
        &mut self,
        ctx: &Ctx,
        ch: &AValeriaCharacter,
        refresh: bool,
    ) -> Option<Inventory> {
        if !refresh && let Some(inv) = self.inventory_cache.as_ref() {
            return Some(inv.clone());
        }
        let inv = Inventory::from(read_bags(ctx, ch, &mut self.item_cache)?);
        self.inventory_cache = Some(inv.clone());
        Some(inv)
    }
    pub fn storage(
        &mut self,
        ctx: &Ctx,
        ch: &AValeriaCharacter,
        refresh: bool,
    ) -> Option<Inventory> {
        if !refresh && let Some(inv) = self.storage_cache.as_ref() {
            return Some(inv.clone());
        }
        let storage = Inventory::from(read_storage(ctx, ch, &mut self.item_cache)?);
        self.storage_cache = Some(storage.clone());
        Some(storage)
    }
    pub fn request_refresh_inventory(&mut self) {
        self.inventory_cache = None;
    }
    pub fn request_refresh_storage(&mut self) {
        self.storage_cache = None;
    }
}

fn read_storage(
    ctx: &Ctx,
    ch: &AValeriaCharacter,
    cache: &mut ItemCache,
) -> Option<HashMap<Item, (i32, i32)>> {
    let storage = ch.storage.get(ctx)?;
    let items = storage.primary_storage.items_client.iter(ctx);
    let counts = count_items(ctx, items, cache);
    Some(counts)
}

fn read_bags(
    ctx: &Ctx,
    ch: &AValeriaCharacter,
    cache: &mut ItemCache,
) -> Option<HashMap<Item, (i32, i32)>> {
    let inv = ch.inventory.get(ctx)?;
    let all_items: Vec<FValeriaItem> = inv
        .bags
        .iter(ctx)
        .filter_map(|bag| bag.slots.read_all(ctx))
        .flatten()
        .collect();
    let counts = count_items(ctx, all_items.into_iter(), cache);
    Some(counts)
}

fn count_items(
    ctx: &Ctx,
    items: impl Iterator<Item = FValeriaItem>,
    cache: &mut ItemCache,
) -> HashMap<Item, (i32, i32)> {
    let mut unstarred: HashMap<Item, i32> = HashMap::new();
    let mut starred: HashMap<Item, i32> = HashMap::new();
    for item in items {
        let Some(item_data) = resolve_item(ctx, cache, &item.item_type) else {
            continue;
        };
        if item.metadata.quality_stars > 0 {
            *starred.entry(item_data).or_default() += item.amount;
        } else {
            *unstarred.entry(item_data).or_default() += item.amount;
        }
    }
    let keys: HashSet<&Item> = unstarred.keys().chain(starred.keys()).collect();
    let mut counted = HashMap::new();
    for item in keys {
        let c_unstarred = *unstarred.get(item).unwrap_or(&0);
        let c_starred = *starred.get(item).unwrap_or(&0);
        counted.insert(item.clone(), (c_unstarred, c_starred));
    }
    counted
}

fn resolve_item(
    ctx: &Ctx,
    cache: &mut ItemCache,
    item_type: &SoftPtr<UItemTypeDefinitionAsset>,
) -> Option<Item> {
    let key = item_type.asset_fname();
    if key.is_none() {
        return None;
    }
    if let Some(item) = cache.items.get(&key) {
        return Some(item.clone());
    }

    let Some(_) = item_type.object_addr(ctx) else {
        if cache.missed.insert(key) {
            eprintln!(
                "item type not resolvable via weak ptr: {:?}",
                item_type.asset_name(ctx)
            );
        }
        return None;
    };
    let asset_name = item_type.asset_name(ctx)?.replace("DA_ItemType_", "");
    // The in-game display name is optional; the asset name remains the identity
    // used by tracking logic and persisted logs.
    let display_name = item_type
        .get(ctx)
        .and_then(|asset| asset.display_name.resolve(ctx))
        .filter(|name| !name.is_empty());
    let item = Item::new(asset_name, display_name);
    cache.items.insert(key, item.clone());
    Some(item)
}
