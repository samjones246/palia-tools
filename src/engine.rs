use crate::proc::Proc;

const GWORLD: usize = 0xB7A0398;
const GNAMES: usize = 0xB544F40;
const GOBJECTS: usize = 0xB613360;
const CHUNK: usize = 0x10000;
const ITEM_SZ: usize = 0x18;

const OFF_OWNING_GAME_INSTANCE: usize = 0x0228; // UWorld
const OFF_LOCAL_PLAYERS: usize = 0x0038; // UGameInstance (TArray: data ptr at +0)
const OFF_PLAYER_CONTROLLER: usize = 0x0030; // UPlayer
const OFF_ACK_PAWN: usize = 0x0358; // APlayerController
const OBJ_OFF: usize = 0x8;
const OFF_PERSISTENT_LEVEL: usize = 0x0030; // UWorld::PersistentLevel
const OFF_LEVEL_ACTORS: usize = 0x00A0; // ULevel::Actors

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
    pub fn fname_at(&self, base: usize, addr: usize) -> Option<String> {
        self.u32(addr)
            .zip(self.u32(addr + 4))
            .and_then(|(i, n)| self.fname(base, i, n))
            .filter(|s| s != "None")
    }
    pub fn gobject_by_index(&self, base: usize, idx: u32, serial: u32) -> Option<usize> {
        let item = self.gobject_item(base, idx)?;
        if self.u32(item + 0x10)? != serial {
            return None;
        } // stale slot
        self.ptr(item + OBJ_OFF)
    }

    pub fn uobj_name(&self, base: usize, obj: usize) -> Option<String> {
        self.fname_at(base, obj + 0x18) // UObject::NamePrivate
    }
    pub fn uobj_class_name(&self, base: usize, obj: usize) -> Option<String> {
        self.ptr(obj + 0x10).and_then(|c| self.uobj_name(base, c)) // ClassPrivate
    }
    pub fn outer_chain(&self, base: usize, mut obj: usize) -> Vec<String> {
        let mut v = vec![];
        for _ in 0..8 {
            if let Some(n) = self.uobj_name(base, obj) {
                v.push(n);
            }
            match self.ptr(obj + 0x20) {
                Some(o) => obj = o,
                None => break,
            }
        }
        v
    }
    fn gobject_item(&self, base: usize, idx: u32) -> Option<usize> {
        let chunks = self.ptr(base + GOBJECTS)?;
        let chunk = self.ptr(chunks + (idx as usize / CHUNK) * 8)?;
        Some(chunk + (idx as usize % CHUNK) * ITEM_SZ)
    }
    /// TArray<FGameplayTag> at `addr`: { T* data, int32 num, int32 max }
    pub fn read_tag_array(&self, base: usize, addr: usize) -> Vec<String> {
        let num = self.u32(addr + 8).unwrap_or(0).min(32) as usize;
        let Some(data) = self.ptr(addr) else {
            return vec![];
        };
        (0..num)
            .filter_map(|i| self.fname_at(base, data + i * 8))
            .collect()
    }
    pub fn find_actor_by_class(&self, base: usize, world: usize, needle: &str) -> Option<usize> {
        let level = self.ptr(world + OFF_PERSISTENT_LEVEL)?;
        let arr = level + OFF_LEVEL_ACTORS;
        let num = self.u32(arr + 8)? as usize;
        if num == 0 || num > 200_000 {
            return None;
        }
        let data = self.ptr(arr)?;
        let buf = self.read_vec(data, num * 8)?; // one bulk read
        for i in 0..num {
            let a = u64::from_le_bytes(buf[i * 8..i * 8 + 8].try_into().unwrap()) as usize;
            if a < 0x10000 {
                continue;
            }
            if self
                .uobj_class_name(base, a)
                .is_some_and(|c| c.contains(needle))
            {
                return Some(a);
            }
        }
        None
    }
    pub fn world(&self, base: usize) -> Option<usize> {
        self.ptr(base + GWORLD)
    }
    pub fn tarray(&self, addr: usize, item_size: usize) -> Option<Vec<usize>> {
        let len = self.u32(addr + 0x8)?;
        if len > 256 {
            return None;
        }
        let data = self.ptr(addr)?;
        Some((0..len).map(|i| data + (i as usize) * item_size).collect())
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

pub fn scan_for_names(p: &Proc, base: usize, start: usize, len: usize, needles: &[&str]) {
    let Some(buf) = p.read_vec(start, len) else {
        return;
    };
    for off in (0..len.saturating_sub(8)).step_by(4) {
        let idx = u32::from_le_bytes(buf[off..off + 4].try_into().unwrap());
        let num = u32::from_le_bytes(buf[off + 4..off + 8].try_into().unwrap());
        if idx < 0x400 || num > 64 {
            continue;
        }
        if let Some(s) = p.fname(base, idx, num) {
            let l = s.to_lowercase();
            if needles.iter().any(|n| l.contains(n)) {
                println!("+{off:#05x}  {s}");
            }
        }
    }
}
