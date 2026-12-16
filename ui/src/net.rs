use std::{
    io::{BufRead, BufReader},
    net::TcpListener,
    sync::mpsc::Sender,
    thread,
};

use color_eyre::eyre::{Context, Result};
use palia::event::PaliaEvent;

/// Listens for reader events and forwards them to the UI loop.
pub fn spawn(tx: Sender<PaliaEvent>) -> Result<()> {
    let addr = palia::event::ui_addr();
    let listener = TcpListener::bind(&addr)
        .with_context(|| format!("bind {addr} (set {} to change)", palia::event::UI_ADDR_ENV))?;
    thread::spawn(move || accept_loop(listener, tx));
    Ok(())
}

fn accept_loop(listener: TcpListener, tx: Sender<PaliaEvent>) {
    for stream in listener.incoming() {
        let Ok(stream) = stream else { continue };
        let reader = BufReader::new(stream);
        for line in reader.lines() {
            let Ok(line) = line else { break };
            // Malformed input is ignored: stderr output would corrupt the TUI.
            if let Ok(ev) = serde_json::from_str::<PaliaEvent>(&line)
                && tx.send(ev).is_err()
            {
                return;
            }
        }
    }
}
