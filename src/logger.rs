use chrono::TimeZone;
use rusqlite::{Connection, Result, params};
use std::fmt::Debug;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::palia::game_clock;

/// One finished cast. Plain strings keep this module independent of the
/// reader's enums; convert at the call site.
#[derive(Debug, Clone, Default)]
pub struct CatchEvent {
    pub timestamp_ms: i64,          // use CatchEvent::now_ms()
    pub outcome: String,            // "Success" or "Failure"
    pub fish_asset: Option<String>, // BP_Fish_..._C; None for cancels
    pub is_starred: Option<bool>,
    pub bait: Option<String>,        // None = no bait detected
    pub water_body: Option<String>,  // "WaterBody.Default" / "WaterBody.StarQuality"
    pub game_time: Option<f32>,      // raw 0.0..1.0 day fraction
    pub time_period: Option<String>, // "Morning" / "Day" / ...
}

impl CatchEvent {
    pub fn now_ms() -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }
}

impl CatchEvent {
    pub fn describe(&self) -> String {
        let (h, m) = game_clock(self.game_time.unwrap_or_default());
        format!(
            "[{}][{:02}:{:02}/{}] {}: {}{}from {}, bait: {}",
            chrono::Utc
                .timestamp_millis_opt(self.timestamp_ms)
                .map(|dt| dt.format("%Y-%m-%d %H:%M:%S"))
                .unwrap(),
            h,
            m,
            self.time_period.clone().unwrap_or("Unknown".to_string()),
            self.outcome,
            self.fish_asset.clone().unwrap_or("Unknown".to_string()),
            if self.is_starred.unwrap_or_default() {
                " * "
            } else {
                " "
            },
            self.water_body.clone().unwrap_or("Unknown".to_string()),
            self.bait.clone().unwrap_or("None".to_string())
        )
    }
}

#[derive(Debug, Clone, Default)]
pub struct ExtraLootEvent {
    pub catch_id: i64,
    pub item_name: String,
    pub is_starred: bool,
    pub quantity: i32,
}

impl ExtraLootEvent {
    pub fn describe(&self) -> String {
        format!(
            "extra loot: {}x {}{}",
            self.quantity,
            self.item_name,
            if self.is_starred { " *" } else { "" },
        )
    }
}

pub struct Logger {
    conn: Connection,
    session_id: i64,
}

impl Logger {
    /// Opens (creating if needed) the database, applies migrations, and starts a new session.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open(path)?;
        // DELETE journal, not WAL: WAL's shared-memory file is risky across the Wine boundary.
        conn.pragma_update(None, "journal_mode", "DELETE")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        migrate(&conn)?;

        conn.execute(
            "INSERT INTO sessions (started_ms) VALUES (?1)",
            params![CatchEvent::now_ms()],
        )?;
        let session_id = conn.last_insert_rowid();
        let logger = Self { conn, session_id };
        if let Ok(n) = logger.catches_count() {
            println!("{n} catches tracked")
        }
        Ok(logger)
    }

    pub fn session_id(&self) -> i64 {
        self.session_id
    }

    pub fn catches_count(&self) -> Result<i32> {
        let mut stmt = self.conn.prepare_cached("SELECT COUNT(*) FROM CATCHES;")?;
        stmt.query_one(params![], |r| r.get(0))
    }

    /// Inserts one catch event; returns its row id.
    pub fn log_catch(&self, ev: &CatchEvent) -> Result<i64> {
        let mut stmt = self.conn.prepare_cached(
            "INSERT INTO catches (
                session_id, timestamp_ms, outcome, fish_asset, is_starred, bait,
                water_body, game_time, time_period
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        stmt.execute(params![
            self.session_id,
            ev.timestamp_ms,
            ev.outcome,
            ev.fish_asset,
            ev.is_starred,
            ev.bait,
            ev.water_body,
            ev.game_time,
            ev.time_period,
        ])?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn log_extra_loot(&self, ev: &ExtraLootEvent) -> Result<i64> {
        let mut stmt = self.conn.prepare_cached(
            "INSERT INTO extra_loot (
                session_id, catch_id, item_name, is_starred, quantity
            ) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        stmt.execute(params![
            self.session_id,
            ev.catch_id,
            ev.item_name,
            ev.is_starred,
            ev.quantity,
        ])?;
        Ok(self.conn.last_insert_rowid())
    }
}

/// Schema versioning via PRAGMA user_version. Add `if v < 2 { ... }` blocks for later changes.
fn migrate(conn: &Connection) -> Result<()> {
    let v: i32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if v < 1 {
        conn.execute_batch(
            "BEGIN;
             CREATE TABLE sessions (
                 id         INTEGER PRIMARY KEY,
                 started_ms INTEGER NOT NULL
             );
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
                 time_period  TEXT
             );
             CREATE INDEX catches_fish    ON catches(fish_asset);
             CREATE INDEX catches_water   ON catches(water_body);
             CREATE INDEX catches_outcome ON catches(outcome);
             PRAGMA user_version = 1;
             COMMIT;",
        )?;
    }
    if v < 2 {
        conn.execute_batch(
            "BEGIN;
            CREATE TABLE extra_loot (
                id         INTEGER PRIMARY KEY,
                session_id INTEGER NOT NULL REFERENCES sessions(id),
                catch_id   INTEGER NOT NULL REFERENCES catches(id),
                item_name  TEXT    NOT NULL,
                is_starred INTEGER CHECK (is_starred IN (0, 1)),
                quantity   INTEGER NOT NULL
            );
            CREATE INDEX extra_loot_item ON extra_loot(item_name);
            PRAGMA user_version = 2;
            COMMIT;
            ",
        )?;
    }
    Ok(())
}
