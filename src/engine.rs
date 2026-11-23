use crate::proc::Proc;

const GWORLD: usize = 0xB7A0398;
const GNAMES: usize = 0xB544F40;

const OFF_OWNING_GAME_INSTANCE: usize = 0x0228; // UWorld
const OFF_LOCAL_PLAYERS: usize = 0x0038; // UGameInstance (TArray: data ptr at +0)
const OFF_PLAYER_CONTROLLER: usize = 0x0030; // UPlayer
const OFF_ACK_PAWN: usize = 0x0358; // APlayerController

impl Proc {
    pub fn fname(&self, base: usize, index: u32, number: u32) -> Option<String> {
        let pool = base + GNAMES;
        let block = (index >> 16) as usize;
        let offset = (index & 0xFFFF) as usize * 2;
        let block_ptr = self.ptr(pool + 0x10 + block * 8)?;
        let entry = block_ptr + offset;

        let hdr = u16::from_le_bytes(self.read::<2>(entry)?);
        let wide = hdr & 1 != 0;
        let len = (hdr >> 6) as usize;
        if len == 0 || len > 1024 {
            return None;
        }

        let mut s = if wide {
            let raw = self.read_vec(entry + 2, len * 2)?;
            let u: Vec<u16> = raw
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16_lossy(&u)
        } else {
            String::from_utf8_lossy(&self.read_vec(entry + 2, len)?).into_owned()
        };
        if number > 0 {
            s.push_str(&format!("_{}", number - 1));
        }
        Some(s)
    }
}

pub fn resolve_pawn(p: &Proc, base: usize) -> Option<usize> {
    let world = p.ptr(base + GWORLD)?;
    let gi = p.ptr(world + OFF_OWNING_GAME_INSTANCE)?;
    let players = p.ptr(gi + OFF_LOCAL_PLAYERS)?; // TArray data pointer
    let local_player = p.ptr(players)?; // element 0
    let controller = p.ptr(local_player + OFF_PLAYER_CONTROLLER)?;
    p.ptr(controller + OFF_ACK_PAWN)
}
