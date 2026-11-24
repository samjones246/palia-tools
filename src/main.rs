use std::{thread, time::Duration};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ};

use crate::player::StoredItem;
use crate::proc::{Proc, find_module, find_pid};
use crate::state::State;

macro_rules! log_diff {
    ($new:expr, $old:expr, $($field:ident),+ $(,)?) => {
        if $new == $old {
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
pub mod palia;
pub mod player;
pub mod proc;
pub mod state;

const PROCESS_NAME: &str = "PaliaClientSteam-Win64-Shipping.exe";

fn run(pid: u32, base: usize) -> windows::core::Result<()> {
    let h = unsafe { OpenProcess(PROCESS_VM_READ | PROCESS_QUERY_INFORMATION, false, pid)? };
    let p = Proc(h);

    let mut last: State = State::default();
    let mut cached_water_body: Option<fishing::WaterBody> = None;
    let mut logged_storage = false;
    loop {
        match State::read(&p, base) {
            None => continue,
            Some(state) => {
                // state.fishing.log_diff(&last.fishing);
                // state.player.log_diff(&last.player);
                if state.fishing.water_body != None {
                    cached_water_body = state.fishing.water_body.clone();
                }
                state.fishing.log_catches(&last.fishing, &cached_water_body);
                if !logged_storage && state.player.storage != None {
                    let mut items: Vec<&StoredItem> =
                        state.player.storage.iter().flatten().collect();
                    items.sort_by(|a, b| b.amount.cmp(&a.amount));

                    println!(
                        "{}",
                        items
                            .iter()
                            .take(10)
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
                    logged_storage = true;
                }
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
