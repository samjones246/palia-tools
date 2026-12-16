---
name: Update Palia Offsets
description: Refresh game-memory struct sizes and field offsets in reader/src/palia.rs from a new Palia SDK dump in res/, and report every offset found, changed, unchanged, or missing.
---

# Update Palia Offsets

Use this when the game has updated and the SDK dump in `res/` is newer than the
hardcoded layouts in `reader/src/palia.rs`.

## Rules

- Only edit the live definitions in `reader/src/palia.rs`.
- Do **not** edit anything under `res/` — it is a generated, gitignored dump.
- `reader/src/offsets.rs` is an unused legacy duplicate. Leave it alone unless
  explicitly asked.
- Keep memory access read-only and do not change behavior beyond offsets/sizes.
- Report what you changed, what stayed the same, and anything you could not find.

## Workflow

1. **Find the dump files.**
   - List `res/` and look for the newest SDK headers, usually
     `res/Palia_classes.hpp` and `res/Palia_structs.hpp`.
   - The user may call them `res/palia_classes.cpp` / `res/palia_structs.cpp`;
     if those exact names are missing, use the matching `.hpp` files and say so.
   - Engine/other-package types are not in the Palia headers. Search
     `res/TextDump/FullDump.txt` (and other `res/` dumps if present) for those.

2. **Inventory every `remote_struct!` in `reader/src/palia.rs`.**
   - Record each Rust struct name, `[size = 0x...]`, and each
     `offset => field: Type` line.
   - Rust names/fields are often renamed from C++:
     - `FItemMetadata` ↔ `FItemMetaData`
     - `view_state_on_server` ↔ `ViewStateOnServer`
     - `items_client` ↔ `Items_Client`
     - `inventory_bag_config_id` ↔ `InventoryBagConfigId`
   - Use the `/** struct F... */` or `/** class U... */` doc comment above each
     Rust struct as a hint, and match field names case-insensitively ignoring
     underscores.

3. **Extract offsets and total sizes from the dump.**
   Dumper-7 headers use this shape:

   ```cpp
   // ScriptStruct Palia.StoragePool
   // 0x0068 (0x0068 - 0x0000)
   struct FStoragePool final
   {
   public:
       TArray<struct FValeriaItem> Items_Client; // 0x0030(0x0010)(...)
   };
   ```

   - A field's offset is the first number in `// 0xOFFSET(0xSIZE)`.
     The number in parentheses is the field size, not the offset.
   - The comment above a `class`/`struct` gives
     `// 0xDELTA (0xTOTAL - 0xBASE)`. Use `0xTOTAL` as the Rust
     `[size = ...]`.
   - Match the **exact** C++ declaration name. There are similarly named types
     (e.g. `UInventoryComponent` vs `UPlayerInventoryComponent`); if a pointer
     type changed, confirm inheritance makes the existing Rust pointer type
     still valid.
   - Beware duplicate names in other contexts; anchor searches to declaration
     lines like `^(class|struct)\s+(?:\w+_API\s+)?Name\b`.
   - A Python script over both headers is fine and less error-prone than manual
     grep for many structs.

4. **Update `reader/src/palia.rs`.**
   - Update every field offset and every `[size = 0x...]` to the new dump.
   - Use the same formatting style: hex offsets with 4+ digits, e.g. `0x0A10`.
   - Keep existing Rust field/type names unchanged unless a type genuinely moved
     to an incompatible class.
   - If a type or field is absent from the Palia dump, search the other `res/`
     dumps (`TextDump/FullDump.txt`, `Offsets/Offsets.txt`). If still missing,
     leave that value unchanged and list it under "not found" in the report.

5. **Verify.**
   Run the Windows-target check (host `cargo check` fails on the `windows`
   crate):

   ```sh
   cargo check --target x86_64-pc-windows-gnu --workspace
   ```

   The `remote_struct!` macro compile-time-asserts that each field fits inside
   its declared struct size, so a build failure can mean a wrong `[size]`. A
   passing build does **not** prove offsets are semantically right — re-check
   each offset against its field line.

6. **Report.**
   Return a concise summary covering:
   - Every `remote_struct` and field with old → new offset (or "unchanged").
   - Every struct/class size old → new (or "unchanged").
   - Any type/field not found in the dump and what it was left as.
   - The verification command result.
