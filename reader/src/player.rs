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
    asset_name: HashMap<FName, String>,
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
        let inv = Inventory(read_bags(ctx, ch, &mut self.item_cache)?);
        self.inventory_cache = Some(inv.clone());
        Some(inv)
    }
    pub fn storage(&mut self, ctx: &Ctx, ch: &AValeriaCharacter) -> Option<Inventory> {
        if let Some(inv) = self.storage_cache.as_ref() {
            return Some(inv.clone());
        }
        let storage = Inventory(read_storage(ctx, ch, &mut self.item_cache)?);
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
) -> Option<HashMap<String, (i32, i32)>> {
    let storage = ch.storage.get(ctx)?;
    let items = storage.primary_storage.items_client.iter(ctx);
    let counts = count_items(ctx, items, cache);
    Some(counts)
}

fn read_bags(
    ctx: &Ctx,
    ch: &AValeriaCharacter,
    cache: &mut ItemCache,
) -> Option<HashMap<String, (i32, i32)>> {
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
) -> HashMap<String, (i32, i32)> {
    let mut unstarred: HashMap<String, i32> = HashMap::new();
    let mut starred: HashMap<String, i32> = HashMap::new();
    for item in items {
        let Some(name) = item_name(ctx, cache, &item.item_type) else {
            continue;
        };
        if item.metadata.quality_stars > 0 {
            *starred.entry(name).or_default() += item.amount;
        } else {
            *unstarred.entry(name).or_default() += item.amount;
        }
    }
    let keys: HashSet<&String> = unstarred.keys().chain(starred.keys()).collect();
    let mut counted = HashMap::new();
    for name in keys {
        let c_unstarred = *unstarred.get(name).unwrap_or(&0);
        let c_starred = *starred.get(name).unwrap_or(&0);
        counted.insert(name.to_string(), (c_unstarred, c_starred));
    }
    counted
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
    if let Some(name) = cache.asset_name.get(&key) {
        return Some(name.clone());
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
    let name = item_type.asset_name(ctx)?.replace("DA_ItemType_", "");
    cache.asset_name.insert(key, name.clone());
    Some(name)
}

#[derive(Clone)]
pub struct Inventory(HashMap<String, (i32, i32)>);

impl Inventory {
    pub fn log(&self) {
        for (name, (unstarred, starred)) in &self.0 {
            match (unstarred, starred) {
                (0, 0) => continue,
                (u, 0) => println!("{name}: {u}"),
                (0, s) => println!("{name}*: {s}"),
                (u, s) => println!("{name}: {u},{s}"),
            }
        }
    }
    pub fn counts_of(&self, name: &str) -> (i32, i32) {
        *self.0.get(name).unwrap_or(&(0, 0))
    }
    pub fn total_count_of(&self, name: &str) -> i32 {
        let (u, s) = self.counts_of(name);
        u + s
    }
    pub fn unstarred_count_of(&self, name: &str) -> i32 {
        self.counts_of(name).0
    }
    pub fn starred_count_of(&self, name: &str) -> i32 {
        self.counts_of(name).1
    }
    pub fn subtract(&self, other: &Self) -> Self {
        let mut out = HashMap::new();
        let keys = self.0.keys().chain(other.0.keys());
        for name in keys {
            let (s_u, s_s) = self.counts_of(name);
            let (o_u, o_s) = other.counts_of(name);
            out.insert(name.to_string(), (s_u - o_u, s_s - o_s));
        }

        Inventory(out)
    }
    pub fn entries(&self) -> impl Iterator<Item = (&String, &(i32, i32))> {
        self.0.iter()
    }
    pub fn filter(&self, pat: &String) -> impl Iterator<Item = (&String, &(i32, i32))> {
        self.0.iter().filter(|(n, __)| n.contains(&pat.clone()))
    }
}
