use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use palia::{Inventory, InventoryKind};
use serde::{Deserialize, Serialize};

/// Env var to override where the UI stores its last storage snapshot.
pub const CACHE_PATH_ENV: &str = "PALIA_CACHE_PATH";
pub const DEFAULT_CACHE_PATH: &str = "./palia-storage-cache.json";

pub fn default_path() -> PathBuf {
    std::env::var_os(CACHE_PATH_ENV).map_or_else(|| DEFAULT_CACHE_PATH.into(), PathBuf::from)
}

/// Last storage snapshot received from the reader, covering every inventory
/// kind so all storage tabs work while the game is closed.
///
/// One file keyed by kind (rather than one file per kind) keeps every tab in a
/// single atomic snapshot and lets the pre-tabs cache format load as primary
/// storage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StorageCache {
    /// Character the snapshot belongs to, when known.
    pub character_name: Option<String>,
    pub saved_ms: u64,
    pub inventories: HashMap<InventoryKind, Inventory>,
}

/// Accepts the pre-tabs cache format too: a single `inventory` field is treated
/// as primary storage.
#[derive(Deserialize)]
struct StorageCacheWire {
    #[serde(default)]
    character_name: Option<String>,
    #[serde(default)]
    saved_ms: u64,
    #[serde(default)]
    inventories: HashMap<InventoryKind, Inventory>,
    #[serde(default)]
    inventory: Option<Inventory>,
}

impl<'de> Deserialize<'de> for StorageCache {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = StorageCacheWire::deserialize(deserializer)?;
        let mut inventories = wire.inventories;
        if inventories.is_empty()
            && let Some(inventory) = wire.inventory
        {
            inventories.insert(InventoryKind::PrimaryStorage, inventory);
        }
        Ok(Self {
            character_name: wire.character_name,
            saved_ms: wire.saved_ms,
            inventories,
        })
    }
}

/// Owns the cache file and remembers the last snapshot so unchanged storage
/// polls do not rewrite the file every second.
#[derive(Debug)]
pub struct StorageCacheWriter {
    path: PathBuf,
    last: Option<StorageCache>,
}

impl StorageCacheWriter {
    pub fn new(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref().to_path_buf();
        let last = load(&path).ok().flatten();
        Self { path, last }
    }

    pub fn cached(&self) -> Option<&StorageCache> {
        self.last.as_ref()
    }

    /// Writes the snapshot if it differs from the last one. Returns whether the
    /// file was written.
    pub fn save(
        &mut self,
        character_name: Option<&str>,
        inventories: &HashMap<InventoryKind, Inventory>,
    ) -> io::Result<bool> {
        let character_name = character_name.filter(|name| !name.is_empty());
        if let Some(last) = &self.last
            && last.character_name.as_deref() == character_name
            && same_inventories(&last.inventories, inventories)
        {
            return Ok(false);
        }

        let cache = StorageCache {
            character_name: character_name.map(str::to_owned),
            saved_ms: now_ms(),
            inventories: inventories.clone(),
        };
        write(&self.path, &cache)?;
        self.last = Some(cache);
        Ok(true)
    }
}

fn same_inventories(
    left: &HashMap<InventoryKind, Inventory>,
    right: &HashMap<InventoryKind, Inventory>,
) -> bool {
    left.len() == right.len()
        && left.iter().all(|(kind, inventory)| {
            right
                .get(kind)
                .is_some_and(|other| inventory.same_contents(other))
        })
}

pub fn load(path: impl AsRef<Path>) -> io::Result<Option<StorageCache>> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn write(path: &Path, cache: &StorageCache) -> io::Result<()> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec(cache).map_err(io::Error::other)?;
    // Write beside the target and rename so a crash cannot leave half a file.
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use palia::Item;

    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("palia-{name}-{}-{unique}.json", std::process::id()))
    }

    fn inventory(asset: &str, display: &str, counts: (i32, i32)) -> Inventory {
        Inventory::from(HashMap::from([(
            Item::new(asset, Some(display.to_string())),
            counts,
        )]))
    }

    fn inventories() -> HashMap<InventoryKind, Inventory> {
        HashMap::from([
            (
                InventoryKind::PrimaryStorage,
                inventory("Carrot", "Carrot", (3, 1)),
            ),
            (
                InventoryKind::LockboxStorage,
                inventory("Bug_Worm", "Worm", (2, 0)),
            ),
            (
                InventoryKind::PlayerInventory,
                inventory("Fish_Carp", "Carp", (1, 4)),
            ),
        ])
    }

    #[test]
    fn snapshot_round_trips_and_skips_unchanged_saves() {
        let path = temp_path("cache-roundtrip");
        let mut writer = StorageCacheWriter::new(&path);
        assert!(writer.cached().is_none());
        assert!(writer.save(Some("Samjo"), &inventories()).unwrap());
        assert!(!writer.save(Some("Samjo"), &inventories()).unwrap());

        let loaded = StorageCacheWriter::new(&path);
        let cached = loaded.cached().expect("cache missing");
        assert_eq!(cached.character_name.as_deref(), Some("Samjo"));
        assert_eq!(cached.inventories, inventories());
        fs::remove_file(path).ok();
    }

    #[test]
    fn changing_one_inventory_saves_the_snapshot() {
        let path = temp_path("cache-one-kind");
        let mut writer = StorageCacheWriter::new(&path);
        writer.save(None, &inventories()).unwrap();

        let mut changed = inventories();
        changed.insert(
            InventoryKind::LockboxStorage,
            inventory("Bug_Glow_Worm", "Glow Worm", (9, 0)),
        );
        assert!(writer.save(None, &changed).unwrap());

        let loaded = StorageCacheWriter::new(&path);
        assert_eq!(loaded.cached().unwrap().inventories, changed);
        fs::remove_file(path).ok();
    }

    #[test]
    fn missing_cache_is_none() {
        assert!(load(temp_path("cache-missing")).unwrap().is_none());
    }

    #[test]
    fn corrupt_cache_is_an_error() {
        let path = temp_path("cache-corrupt");
        fs::write(&path, b"not json").unwrap();
        assert!(load(&path).is_err());
        fs::remove_file(path).ok();
    }

    #[test]
    fn empty_character_name_is_stored_as_unknown() {
        let path = temp_path("cache-empty-name");
        let mut writer = StorageCacheWriter::new(&path);
        writer.save(Some(""), &inventories()).unwrap();
        let loaded = StorageCacheWriter::new(&path);
        assert_eq!(loaded.cached().unwrap().character_name, None);
        fs::remove_file(path).ok();
    }

    #[test]
    fn display_name_changes_are_saved() {
        let path = temp_path("cache-display-name");
        let mut writer = StorageCacheWriter::new(&path);
        writer.save(None, &inventories()).unwrap();

        let mut renamed = inventories();
        renamed.insert(
            InventoryKind::PrimaryStorage,
            inventory("Carrot", "Crunchy Carrot", (3, 1)),
        );
        assert!(writer.save(None, &renamed).unwrap());
        fs::remove_file(path).ok();
    }

    #[test]
    fn legacy_single_inventory_cache_loads_as_primary_storage() {
        let path = temp_path("cache-legacy");
        fs::write(
            &path,
            r#"{"character_name":"Samjo","saved_ms":1,"inventory":{"Carrot":{"display_name":"Carrot","unstarred":3,"starred":1}}}"#,
        )
        .unwrap();

        let loaded = StorageCacheWriter::new(&path);
        let cached = loaded.cached().expect("legacy cache missing");
        assert_eq!(cached.character_name.as_deref(), Some("Samjo"));
        assert_eq!(cached.inventories.len(), 1);
        assert_eq!(
            cached.inventories[&InventoryKind::PrimaryStorage].counts_of_asset("Carrot"),
            (3, 1)
        );
        fs::remove_file(path).ok();
    }
}
