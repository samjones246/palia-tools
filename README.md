# palia-tools

A collection of tools for [Palia](https://www.palia.com/), a game by Singularity 6.
Very early development, largely just for my personal use.

## Features

- **Fishing tracker** - Record data on caught fish to a local sqlite database. Schema:

```sql
CREATE TABLE catches (
    id           INTEGER PRIMARY KEY,
    session_id   INTEGER NOT NULL REFERENCES sessions(id),
    timestamp_ms INTEGER NOT NULL,
    outcome      TEXT    NOT NULL,
    fish_asset   TEXT,
    is_starred   INTEGER CHECK (is_starred IN (0, 1)),
    bait         TEXT,
    water_body   TEXT,
    game_time    REAL,
    time_period  TEXT,
    character_name TEXT
);
CREATE TABLE extra_loot (
    id           INTEGER PRIMARY KEY,
    session_id   INTEGER NOT NULL REFERENCES sessions(id),
    catch_id     INTEGER NOT NULL REFERENCES catches(id),
    item_name    TEXT    NOT NULL,
    is_starred   INTEGER CHECK (is_starred IN (0, 1)),
    quantity     INTEGER NOT NULL
);
```

The fishing view also shows how many worms and glow worms are left in your bags.

- **Storage browser** - Search and count items in primary storage, the lockbox, and your bags, either per tab or combined in `All`. `Ctrl-E` exports the current tab to a timestamped CSV. Every inventory is cached in `./palia-storage-cache.json` (override with `PALIA_CACHE_PATH`), so storage can still be searched while the game is closed.

## Usage

Requires [Rust](https://rust-lang.org/tools/install/) to be installed.

```sh
git clone git@github.com:samjones246/palia-tools.git
cd palia-tools
cargo run
```

Default path for the sqlite DB is `.`, change by setting the `DB_PATH` environment variable.

This application reads game state from Palia's process memory. It does not write to process memory (e.g. cheat) at any point. There are existing, developer-approved tools for Palia which do exactly this without issue. Nevertheless, use at your own risk.
