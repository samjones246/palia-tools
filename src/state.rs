use crate::{fishing::FishingState, player::PlayerState, proc::Proc, world::WorldState};

#[derive(Default, Debug)]
pub struct State {
    pub fishing: FishingState,
    pub player: PlayerState,
    pub world: WorldState,
}

impl State {
    pub fn read(p: &Proc, base: usize) -> Option<Self> {
        let fishing = FishingState::read(p, base)?;
        let player = PlayerState::read(p, base)?;
        let world = WorldState::read(p, base)?;
        Some(Self {
            fishing,
            player,
            world,
        })
    }
}
