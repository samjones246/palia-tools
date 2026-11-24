use crate::{engine::resolve_pawn, proc::Proc};
use std::collections::HashMap;

const OFF_STORAGE: usize = 0x09C8; // AValeriaCharacter::Storage
const OFF_PRIMARY_STORAGE: usize = 0x0148; // UStorageComponent::PrimaryStorage
const OFF_ITEMS_CLIENT: usize = 0x0030; // FStoragePool::ItemsClient
const OFF_AMOUNT: usize = 0x0000; // FValeriaItem::Amount
const OFF_ITEM_TYPE: usize = 0x0008; // FValeriaItem::ItemType
const OFF_SELL_VALUE_CONFIG: usize = 0x0588; // UVAL_ItemTypeDefinitionAsset::SellValueConfig
const OFF_ROW_NAME: usize = 0x0008; // FDataTableRowHandle::RowName
const OFF_METADATA: usize = 0x0030; // FValeriaItem::Metadata
const OFF_QUALITY_STARS: usize = 0x0001; // FValeriaItemMetadata::QualityStars
const ITEM_STRIDE: usize = 0x0058; // FValeriaItem
const OFF_INVENTORY: usize = 0x09C0; // AValeriaCharacter::InventoryComp
const OFF_BAGS: usize = 0xE8; // UInventoryComponent::Bags
const BAG_STRIDE: usize = 0x18; // sizeof(FInventoryBag)
const OFF_BAG_CONFIG_ID: usize = 0x10;
const SLOT_STRIDE: usize = 0x58; // sizeof(FInventorySlot) == sizeof(FValeriaItem)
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
    let storage = p.ptr(pawn + OFF_STORAGE)?;
    let arr = storage + OFF_PRIMARY_STORAGE + OFF_ITEMS_CLIENT;
    let num = p.u32(arr + 8)? as usize;
    if num == 0 {
        return Some(vec![]);
    }
    if num > 4096 {
        return None;
    } // garbage length guard
    let data = p.ptr(arr)?;
    let buf = p.read_vec(data, num * ITEM_STRIDE)?; // one bulk read

    let mut out = Vec::new();
    for i in 0..num {
        let at = i * ITEM_STRIDE;
        let amount = i32::from_le_bytes(
            buf[at + OFF_AMOUNT..at + OFF_AMOUNT + 4]
                .try_into()
                .unwrap(),
        );
        let sp = data + at + OFF_ITEM_TYPE;
        let asset = p.fname_at(base, sp + 0x10);
        let Some(asset_name) = asset.clone() else {
            continue;
        }; // empty slot

        let name = row_cache
            .entry(asset_name.clone())
            .or_insert_with(|| {
                p.u32(sp)
                    .zip(p.u32(sp + 4))
                    .filter(|&(i, s)| i != 0 || s != 0)
                    .and_then(|(i, s)| p.gobject_by_index(base, i, s))
                    .and_then(|obj| p.fname_at(base, obj + OFF_SELL_VALUE_CONFIG + OFF_ROW_NAME))
            })
            .clone();

        let is_starred = u8::from_le(buf[at + OFF_METADATA + OFF_QUALITY_STARS]) > 0;

        out.push(StoredItem {
            asset,
            name,
            amount,
            is_starred,
        });
    }
    Some(out)
}

fn read_bags(p: &Proc, base: usize, pawn: usize) -> Option<Vec<BagContents>> {
    let inv = p.ptr(pawn + OFF_INVENTORY)?;
    let bags_arr = inv + OFF_BAGS;
    let nbags = p.u32(bags_arr + 8)? as usize;
    if nbags == 0 || nbags > 32 {
        return None;
    }
    let bags_ptr = p.ptr(bags_arr)?;
    let bags_buf = p.read_vec(bags_ptr, nbags * BAG_STRIDE)?;

    let mut out = Vec::new();
    for b in 0..nbags {
        let bag = bags_ptr + b * BAG_STRIDE;
        let config_id = p.u32(bag + OFF_BAG_CONFIG_ID).map(|v| v as i32);
        let slots_ptr = u64::from_le_bytes(
            bags_buf[b * BAG_STRIDE..b * BAG_STRIDE + 8]
                .try_into()
                .unwrap(),
        ) as usize;
        let nslots = u32::from_le_bytes(
            bags_buf[b * BAG_STRIDE + 8..b * BAG_STRIDE + 12]
                .try_into()
                .unwrap(),
        ) as usize;

        let mut items = HashMap::new();
        if slots_ptr > 0x10000 && nslots > 0 && nslots <= 512 {
            if let Some(buf) = p.read_vec(slots_ptr, nslots * SLOT_STRIDE) {
                for s in 0..nslots {
                    let at = s * SLOT_STRIDE;
                    let amount = i32::from_le_bytes(
                        buf[at + OFF_AMOUNT..at + OFF_AMOUNT + 4]
                            .try_into()
                            .unwrap(),
                    );
                    // empty slots have no item type, so the FName comes back None
                    if let Some(name) = p.fname_at(base, slots_ptr + at + OFF_ITEM_TYPE + 0x10) {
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
