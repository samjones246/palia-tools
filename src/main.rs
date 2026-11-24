use std::{thread, time::Duration};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ};

use crate::fishing::{BaitType, FishingAction};
use crate::logger::Logger;
use crate::proc::{Proc, find_module, find_pid};
use crate::state::{State, StateCache};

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
pub mod palia;
pub mod player;
pub mod proc;
pub mod state;
pub mod world;

const PROCESS_NAME: &str = "PaliaClientSteam-Win64-Shipping.exe";

fn run(pid: u32, base: usize) -> windows::core::Result<()> {
    let h = unsafe { OpenProcess(PROCESS_VM_READ | PROCESS_QUERY_INFORMATION, false, pid)? };
    let p = Proc(h);

    let mut last: State = State::default();
    let mut cache: StateCache = StateCache::default();
    let logger = Logger::open("Z:/Users/samjo/repos/palia-tools/fish.db").expect("open db");
    // let mut logged_storage = false;
    loop {
        match State::read(&p, base, &mut cache) {
            None => continue,
            Some(state) => {
                // state.fishing.log_diff(&last.fishing);
                // state.player.log_diff(&last.player);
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
                // if !logged_storage && state.player.storage != None {
                //     let hits = state.player.search_storage("worm");
                //     println!("{:?}", hits);
                //     //     state.player.log_top_storage(10);
                //     logged_storage = true;
                // }
                last = state;
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn main() -> windows::core::Result<()> {
    let Some(pid) = find_pid(PROCESS_NAME)? else {
        eprintln!("{PROCESS_NAME} not found. Is the game running in this prefix?");
        return Ok(());
    };
    println!("PID: {pid}");

    match find_module(pid, PROCESS_NAME)? {
        Some((base, size)) => {
            println!("Module base: {base:#x} (size {size:#x})");
            let h =
                unsafe { OpenProcess(PROCESS_VM_READ | PROCESS_QUERY_INFORMATION, false, pid)? };
            let p = Proc(h);
            let check_fname = p.fname(base, 0, 0);
            if check_fname != Some("None".to_string()) {
                eprintln!("Expected first FName = None, got {check_fname:?}");
                return Ok(());
            }
            let _ = run(pid, base);
        }
        None => eprintln!("Main module not found"),
    }
    Ok(())
}
