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

#[derive(Debug, PartialEq, Clone, Default)]
pub struct PlayerState {
    pub storage: Option<Vec<StoredItem>>,
}

#[derive(Debug, PartialEq, Eq, Clone, PartialOrd, Ord)]
pub struct StoredItem {
    pub asset: Option<String>,
    pub name: Option<String>,
    pub amount: i32,
    pub is_starred: bool,
}

impl PlayerState {
    pub fn read(p: &Proc, base: usize) -> Option<Self> {
        let pawn = resolve_pawn(p, base)?;
        let mut row_cache = HashMap::new();
        let storage = read_storage(p, base, pawn, &mut row_cache);

        Some(Self { storage })
    }
    pub fn log_diff(&self, last: &Self) {
        log_diff!(self, last, storage);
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
