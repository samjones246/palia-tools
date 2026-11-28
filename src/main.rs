use std::{thread, time::Duration};

use crate::fishing::{BaitType, FishingAction};
use crate::logger::Logger;
use crate::proc::try_attach;
use crate::prof::Prof;
use crate::remote::Ctx;
use crate::state::{State, StateCache};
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
pub mod fishing;
pub mod logger;
pub mod offsets;
pub mod palia;
pub mod player;
pub mod proc;
pub mod prof;
pub mod remote;
pub mod state;
pub mod world;

const PROCESS_NAME: &str = "PaliaClientSteam-Win64-Shipping.exe";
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

fn run(ctx: &Ctx) {
    let mut last = State::default();
    let mut cache = StateCache::default();
    let logger = Logger::open("Z:/Users/samjo/repos/palia-tools/fish.db").expect("open db");
    let mut prof = Prof::default();
    let mut logged_storage = false;

    while !quitting() && ctx.p.is_alive() {
        let start = chrono::Local::now().timestamp_millis();
        if let Some(state) = State::read(ctx, &mut cache, &mut prof) {
            // prof.tick();
            if !logged_storage {
                state.player.log_top_storage(10);
                logged_storage = true;
            }
            if state.fishing.action != Some(FishingAction::Inactive) {
                if state.player.glow_worm_count < last.player.glow_worm_count {
                    cache.fishing.bait_consumed = Some(BaitType::GlowWorm);
                } else if state.player.worm_count < last.player.worm_count {
                    cache.fishing.bait_consumed = Some(BaitType::Worm);
                }
            }
            state.fishing.log_catches(
                &last.fishing,
                &mut cache.fishing,
                &state.world.current_time,
                &state.world.current_time_period,
                &logger,
            );
            last = state;
        }
        let duration = chrono::Local::now().timestamp_millis() - start;
        // println!("{duration}ms");
        sleep_unless_quit(Duration::from_millis(100)); // sleeps on failed reads too
    }
}

fn main() {
    ctrlc::set_handler(|| {
        eprintln!("Exiting.");
        std::process::exit(130);
    })
    .expect("install Ctrl+C handler");

    let mut announced = false;
    while !quitting() {
        match try_attach(PROCESS_NAME) {
            Some((base, p)) => {
                let ctx = Ctx::new(&p, base);
                announced = false;
                run(&ctx);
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
