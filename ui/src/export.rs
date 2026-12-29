use std::{
    fs, io,
    path::{Path, PathBuf},
};

use palia::Inventory;

/// Builds the default export path: `storage-<character>-<timestamp>.csv`.
/// The character segment is omitted when the name is unknown.
pub fn default_path(character_name: Option<&str>) -> PathBuf {
    let timestamp = chrono::Local::now().format("%Y%m%d-%H%M%S%3f");
    let filename = match character_name.filter(|name| !name.is_empty()) {
        Some(name) => format!("storage-{}-{timestamp}.csv", sanitize(name)),
        None => format!("storage-{timestamp}.csv"),
    };
    PathBuf::from(filename)
}

/// Writes the full storage contents to `path`; returns the number of item rows.
pub fn export_storage(
    inventory: &Inventory,
    character_name: Option<&str>,
) -> io::Result<(PathBuf, usize)> {
    let path = default_path(character_name);
    let rows = write_storage_csv(&path, inventory)?;
    Ok((path, rows))
}

/// Writes a storage inventory as CSV. Items are sorted by display name so the
/// file is stable and easy to scan in a spreadsheet.
pub fn write_storage_csv(path: impl AsRef<Path>, inventory: &Inventory) -> io::Result<usize> {
    let mut items: Vec<_> = inventory.entries().collect();
    items.sort_by_cached_key(|(item, _)| {
        (item.display_name().to_lowercase(), item.asset_name.clone())
    });

    let mut out = String::from("asset_name,display_name,category,unstarred,starred,total\n");
    for (item, (unstarred, starred)) in &items {
        out.push_str(&csv_field(&item.asset_name));
        out.push(',');
        out.push_str(&csv_field(item.display_name()));
        out.push(',');
        out.push_str(&csv_field(
            item.category.map(palia::ItemCategory::label).unwrap_or(""),
        ));
        out.push(',');
        out.push_str(&unstarred.to_string());
        out.push(',');
        out.push_str(&starred.to_string());
        out.push(',');
        out.push_str(&(unstarred + starred).to_string());
        out.push('\n');
    }

    fs::write(path, out)?;
    Ok(items.len())
}

fn csv_field(value: &str) -> String {
    if value.chars().any(|c| matches!(c, ',' | '"' | '\n' | '\r')) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::time::{SystemTime, UNIX_EPOCH};

    use palia::{Item, ItemCategory};

    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("palia-{name}-{}-{unique}.csv", std::process::id()))
    }

    #[test]
    fn writes_sorted_csv_and_escapes_fields() {
        let path = temp_path("storage-export");
        let inventory = Inventory::from(HashMap::from([
            (
                Item::with_category(
                    "Fish_Comma",
                    Some("Fish, \"Special\"".to_string()),
                    Some(ItemCategory::Fish),
                ),
                (2, 1),
            ),
            (Item::new("Carrot", None), (3, 0)),
        ]));

        let rows = write_storage_csv(&path, &inventory).unwrap();
        assert_eq!(rows, 2);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "asset_name,display_name,category,unstarred,starred,total\n\
             Carrot,Carrot,,3,0,3\n\
             Fish_Comma,\"Fish, \"\"Special\"\"\",Fish,2,1,3\n"
        );
        fs::remove_file(path).ok();
    }

    #[test]
    fn default_path_includes_sanitized_character_and_timestamp() {
        let path = default_path(Some("Sam/Jo"));
        let filename = path.file_name().unwrap().to_str().unwrap();
        assert!(filename.starts_with("storage-Sam_Jo-"), "{filename}");
        assert!(filename.ends_with(".csv"), "{filename}");

        let path = default_path(None);
        let filename = path.file_name().unwrap().to_str().unwrap();
        assert!(filename.starts_with("storage-"), "{filename}");
        assert!(!filename.contains("storage--"), "{filename}");
    }
}
