use crate::{engine::resolve_pawn, proc::Proc};

#[derive(Debug, PartialEq, Eq, Clone, PartialOrd, Ord, Default)]
pub struct PlayerState {
    pub location_id: Option<i32>,
}

impl PlayerState {
    pub fn read(p: &Proc, base: usize) -> Option<Self> {
        let pawn = resolve_pawn(p, base)?;
        let location_id = p.u32(pawn + 0x754).map(|v| v as i32);
        Some(Self { location_id })
    }
    pub fn log_diff(&self, last: &Self) {
        log_diff!(self, last, location_id);
    }
}
