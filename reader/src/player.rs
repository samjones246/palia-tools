use palia::{Inventory, InventoryKind, Item};

use crate::{
    palia::{AValeriaCharacter, FValeriaItem, UItemTypeDefinitionAsset},
    remote::{Ctx, FName, SoftPtr},
};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct PlayerModule {
    inventory_cache: HashMap<InventoryKind, Inventory>,
    item_cache: ItemCache,
}

#[derive(Default)]
pub struct ItemCache {
    items: HashMap<FName, Item>,
    missed: HashSet<FName>,
}

impl PlayerModule {
    pub fn get_inventories(
        &mut self,
        ctx: &Ctx,
        ch: &AValeriaCharacter,
        refresh: bool,
    ) -> HashMap<InventoryKind, Inventory> {
        let mut out = HashMap::new();
        for kind in [
            InventoryKind::PlayerInventory,
            InventoryKind::PrimaryStorage,
            InventoryKind::LockboxStorage,
        ] {
            if let Some(inv) = self.get_inventory(kind, ctx, ch, refresh) {
                out.insert(kind, inv);
            }
        }
        out
    }
    pub fn get_inventory(
        &mut self,
        kind: InventoryKind,
        ctx: &Ctx,
        ch: &AValeriaCharacter,
        refresh: bool,
    ) -> Option<Inventory> {
        if refresh {
            self.inventory_cache.remove(&kind);
        }
        self.inventory_cache
            .get(&kind)
            .or(read_inventory(kind, ctx, ch, &mut self.item_cache).as_ref())
            .cloned()
    }
}

fn read_inventory(
    kind: InventoryKind,
    ctx: &Ctx,
    ch: &AValeriaCharacter,
    cache: &mut ItemCache,
) -> Option<Inventory> {
    let items = match kind {
        InventoryKind::PlayerInventory => ch
            .inventory
            .get(ctx)?
            .bags
            .iter(ctx)
            .filter_map(|bag| bag.slots.read_all(ctx))
            .flatten()
            .collect(),
        InventoryKind::PrimaryStorage => ch
            .storage
            .get(ctx)?
            .primary_storage
            .items_client
            .read_all(ctx)?,
        InventoryKind::LockboxStorage => ch
            .storage
            .get(ctx)?
            .lockbox_storage
            .items_client
            .read_all(ctx)?,
    };
    let counts = count_items(ctx, items.into_iter(), cache);
    Some(Inventory::from(counts))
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
