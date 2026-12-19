use std::{thread, time::Duration};

use ::palia::event::{FishingStatus, FishingStatusTracker};

use crate::engine::resolve_pawn;
use crate::events::EventSender;
use crate::logger::Logger;
use crate::palia::AValeriaCharacter;
use crate::player::PlayerModule;
use crate::proc::try_attach;
use crate::prof::Prof;
use crate::remote::Ctx;
use crate::state::{State, StateCache};
use crate::world::WorldModule;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

macro_rules! log_diff {
    ($new:expr, $old:expr, $($field:ident),+ $(,)?) => {
        let mut changed = false;
        $(
            if $new.$field != $old.$field {
                changed = true;
            }
        )+
        if !changed {
            return;
        }
        println!("--- {} ---", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
        $(
            if $new.$field != $old.$field {
                println!("{}: {:?} -> {:?}", stringify!($field), $old.$field, $new.$field);
            }
        )+
    };
}

pub mod engine;
pub mod events;
pub mod fishing;
pub mod logger;
pub mod palia;
pub mod player;
pub mod proc;
pub mod prof;
pub mod remote;
pub mod state;
pub mod world;

const PROCESS_NAME: &str = "PaliaClientSteam-Win64-Shipping.exe";
const ENV_DB_PATH: &str = "DB_PATH";
const DEFAULT_DB_PATH: &str = "./palia-tools.db";
const STORAGE_POLL_INTERVAL: Duration = Duration::from_secs(1);
static QUIT: AtomicBool = AtomicBool::new(false);

fn quitting() -> bool {
    QUIT.load(Ordering::Relaxed)
}

/// Sleeps up to `dur` in short slices so Ctrl+C is noticed quickly.
/// Returns true if we should quit.
fn sleep_unless_quit(dur: Duration) -> bool {
    let end = Instant::now() + dur;
    while !quitting() {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        thread::sleep(left.min(Duration::from_millis(50)));
    }
    quitting()
}

fn run(ctx: &Ctx, events: &EventSender) {
    let logger_path = std::env::var(ENV_DB_PATH).unwrap_or(DEFAULT_DB_PATH.to_string());
    let mut last = State::default();
    let mut cache = StateCache::default();
    let mut fishing_status = FishingStatusTracker::default();
    let logger = Logger::open(logger_path).expect("open db");
    let mut prof = Prof::default();

    let mut player = PlayerModule::default();
    let mut world = WorldModule::default();
    let mut last_storage_poll: Option<Instant> = None;
    let log_tick_durations = false;

    while !quitting() && ctx.p.is_alive() {
        let start = chrono::Local::now().timestamp_micros();
        if let Some(ch) = prof.timed("resolve ch", || {
            resolve_pawn(ctx.p, ctx.base).and_then(|pawn| ctx.read::<AValeriaCharacter>(pawn))
        }) {
            if let Some(state) = State::read(ctx, &ch, &mut player, &mut cache, &mut prof) {
                let _ = prof.timed("log", || {
                    state.fishing.log_catches(
                        ctx,
                        &ch,
                        &mut player,
                        &mut world,
                        &last.fishing,
                        &mut cache.fishing,
                        &logger,
                        events,
                    )
                });
                if let Some(status) = fishing_status.update(
                    state.fishing.water_body_config_asset.as_deref(),
                    Instant::now(),
                ) {
                    events.send_fishing_status(status);
                }
                // state.fishing.log_diff(&last.fishing);
                last = state;
            }

            let storage_due =
                last_storage_poll.is_none_or(|t: Instant| t.elapsed() >= STORAGE_POLL_INTERVAL);
            if storage_due {
                last_storage_poll = Some(Instant::now());
                let invs = player.get_inventories(ctx, &ch, true);
                events.send_storage(invs);
                // Resent with every storage snapshot so a UI started after the
                // reader still learns the current character name and status.
                events.send_character(ch.character_name.resolve(ctx));
                events.send_fishing_status(fishing_status.status());
            }
        }
        let duration = (chrono::Local::now().timestamp_micros() - start) as f64 / 1000f64;
        if log_tick_durations {
            println!("{duration}ms");
        }
        // prof.tick();
        sleep_unless_quit(Duration::from_millis(100)); // sleeps on failed reads too
    }
    events.send_fishing_status(FishingStatus {
        water_body_name: None,
    });
}

fn main() {
    ctrlc::set_handler(|| {
        eprintln!("Exiting.");
        std::process::exit(130);
    })
    .expect("install Ctrl+C handler");

    let mut announced = false;
    let events = EventSender::new();
    while !quitting() {
        match try_attach(PROCESS_NAME) {
            Some((base, p)) => {
                let ctx = Ctx::new(&p, base);
                announced = false;
                run(&ctx, &events);
                if !quitting() {
                    println!("Game closed. Waiting for it to start again...");
                }
            }
            None => {
                if !announced {
                    println!("Waiting for {PROCESS_NAME}... (Ctrl+C to quit)");
                    announced = true;
                }
                sleep_unless_quit(Duration::from_secs(2));
            }
        }
    }
    println!("Bye.");
}
