use crate::{fishing::FishingState, proc::Proc};

#[derive(Default, Debug)]
pub struct State {
    pub fishing: FishingState,
}

impl State {
    pub fn read(p: &Proc, base: usize) -> Option<Self> {
        let fishing = FishingState::read(p, base)?;
        Some(Self { fishing })
    }
}
