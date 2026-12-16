# AGENTS.md

Personal Palia tooling. Rust workspace with three crates:

- `palia/` — shared, platform-agnostic types: `Inventory` (name → `(unstarred, starred)` counts), `game_clock`, and `event::PaliaEvent` (serde event enum; currently unused).
- `reader/` — Windows-only CLI. Attaches to Palia, reads game memory **read-only**, logs fishing catches to SQLite, and emits JSON events to the UI.
- `ui/` — host TUI (ratatui/crossterm) skeleton. Currently renders `Inventory::dummy()`; not wired to live reader data yet.

## Build & verify

The workspace does **not** build for the host on macOS: `cargo check --workspace` fails because `reader` pulls in the `windows` crate. Use the Windows target for anything workspace-wide:

```sh
cargo check   --target x86_64-pc-windows-gnu --workspace
cargo clippy  --target x86_64-pc-windows-gnu --workspace --all-targets
cargo build   --release --target x86_64-pc-windows-gnu -p reader
```

- Host-only crates check normally: `cargo check -p palia`, `cargo check -p ui`.
- `ui` runs on the host: `cargo run -p ui` (`q` quits). It is a full-screen TUI, so don't launch it non-interactively.
- Cross-compiling needs `rustup target add x86_64-pc-windows-gnu` plus `x86_64-w64-mingw32-gcc` (`brew install mingw-w64`).
- No tests, CI, rustfmt, or clippy config exist. Edition 2024 (Rust ≥ 1.85). `cargo fmt` uses defaults.
- The README's `cargo run` is stale: the workspace root has no binary.

## Running against the game (macOS + Wine)

- `./run.sh` builds `reader` for Windows, sources `./wine-env.sh`, and launches `reader.exe` under the local Steam Wine bundle.
- Both scripts are **gitignored** and hardcode `/Users/samjo/...` paths — they are local-machine helpers, not portable.
- `reader` waits for `PaliaClientSteam-Win64-Shipping.exe` (Steam build), reattaches after the game closes, and exits on Ctrl+C. It takes no CLI arguments; `run.sh`'s `-ui` flag is ignored.
- DB path comes from `DB_PATH`; default is `./palia-tools.db` (`reader/src/main.rs`). `run.sh` points it at `Z:/.../fish.db`, a Windows-style path because it runs under Wine. Ignore the README's "default path `.`".
- Memory access is read-only (`ReadProcessMemory` only). Keep it that way.

## Reader → UI events

- `reader` is the TCP client; `ui` listens. Events are `palia::event::PaliaEvent` values as newline-delimited JSON.
- Default `127.0.0.1:7878`; both sides read `PALIA_UI_ADDR`.
- Storage snapshots are pushed every ~1s (`STORAGE_POLL_INTERVAL` in `reader/src/main.rs`); the UI keeps the latest in `App.storage`.

## Game-memory model

Offsets are hardcoded and tied to one dumped game build:

- `reader/src/engine.rs` — globals (`GWORLD`, `GNAMES`, `GOBJECTS`) and engine struct offsets.
- `reader/src/palia.rs` — game struct layouts.
- `res/Offsets/Offsets.txt` — source dump (Osiris) these values came from. `res/` is a ~287 MB gitignored SDK/data dump; don't edit it.

`reader/src/offsets.rs` is an unused legacy duplicate of the offsets; the live definitions are the `remote_struct!` blocks in `palia.rs`.

Conventions when adding reads:

- Declare structs with `remote_struct! { ... [size = 0x...] { offset => field: Type } }`. It asserts at compile time that each field fits inside the declared size.
- Enums need `#[repr(u8)]`, `num_enum::TryFromPrimitive`, then `remote_enum!`; objects need `uobject!`.
- Read through `Ctx::read::<T>(addr)` / `FromRemote`. `Ptr`, `WeakPtr`, `SoftPtr`, `TArray`, and `FName` resolve lazily; failed reads return `None` instead of panicking.
- `TArray::read_all` returns `None` if any element fails; `iter` skips bad elements.
- A game update moves globals/offsets: reads then fail (the reader idles) until offsets are refreshed from a new dump.

## SQLite

- Schema and migrations live in `reader/src/logger.rs`, versioned with `PRAGMA user_version`. Add new `if v < N { ... }` blocks; don't rewrite old ones.
- Journal mode is deliberately `DELETE`, not WAL: WAL's shared-memory file is unsafe across the Wine boundary. Leave it.
