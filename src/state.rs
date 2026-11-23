use crate::{fishing::FishingState, player::PlayerState, proc::Proc};

#[derive(Default, Debug)]
pub struct State {
    pub fishing: FishingState,
    pub player: PlayerState,
}

impl State {
    pub fn read(p: &Proc, base: usize) -> Option<Self> {
        let fishing = FishingState::read(p, base)?;
        let player = PlayerState::read(p, base)?;
        Some(Self { fishing, player })
    }
}
