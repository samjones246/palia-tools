use std::{
    collections::HashMap,
    io::{self, Write},
    net::{TcpStream, ToSocketAddrs},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};

use palia::{
    Inventory, InventoryKind,
    event::{Catch, Character, Fishing, PaliaEvent, Storage::Update},
};

const CONNECT_TIMEOUT: Duration = Duration::from_millis(250);
const WRITE_TIMEOUT: Duration = Duration::from_millis(500);

/// Sends events to the UI over TCP without blocking the game poll loop.
///
/// A writer thread owns the socket and connects lazily. If the UI is not
/// running the event is dropped; the next poll will try again.
pub struct EventSender {
    tx: Sender<PaliaEvent>,
}

impl EventSender {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let addr = palia::event::ui_addr();
        thread::spawn(move || writer_loop(&addr, rx));
        Self { tx }
    }

    pub fn send_storage(&self, inventories: HashMap<InventoryKind, Inventory>) {
        for (kind, inv) in inventories {
            let _ = self.tx.send(PaliaEvent::Storage(Update(kind, inv)));
        }
    }

    pub fn send_catch(&self, catch: Catch) {
        let _ = self.tx.send(PaliaEvent::Fishing(Fishing::Catch(catch)));
    }

    pub fn send_fishing_status(&self, status: ::palia::event::FishingStatus) {
        let _ = self.tx.send(PaliaEvent::Fishing(Fishing::Status(status)));
    }

    pub fn send_character(&self, name: Option<String>) {
        let _ = self.tx.send(PaliaEvent::Character(Character { name }));
    }
}

impl Default for EventSender {
    fn default() -> Self {
        Self::new()
    }
}

fn writer_loop(addr: &str, rx: Receiver<PaliaEvent>) {
    let Ok(mut addrs) = addr.to_socket_addrs() else {
        eprintln!("invalid address in {}={addr}", palia::event::UI_ADDR_ENV);
        return;
    };
    let Some(addr) = addrs.next() else {
        eprintln!(
            "no address resolved for {}={addr}",
            palia::event::UI_ADDR_ENV
        );
        return;
    };

    let mut stream: Option<TcpStream> = None;
    while let Ok(ev) = rx.recv() {
        if stream.is_none() {
            stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT)
                .ok()
                .inspect(|s| {
                    let _ = s.set_write_timeout(Some(WRITE_TIMEOUT));
                    let _ = s.set_nodelay(true);
                });
        }
        let Some(s) = stream.as_mut() else { continue };
        if write_line(s, &ev).is_err() {
            stream = None;
        }
    }
}

fn write_line(stream: &mut TcpStream, ev: &PaliaEvent) -> io::Result<()> {
    let mut buf = serde_json::to_vec(ev).map_err(io::Error::other)?;
    buf.push(b'\n');
    stream.write_all(&buf)?;
    stream.flush()
}
