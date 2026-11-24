use crate::{
    fishing::{FishingCache, FishingState},
    player::PlayerState,
    proc::Proc,
    world::{WorldCache, WorldState},
};

#[derive(Default, Debug)]
pub struct State {
    pub fishing: FishingState,
    pub player: PlayerState,
    pub world: WorldState,
}

#[derive(Default)]
pub struct StateCache {
    pub world: WorldCache,
    pub fishing: FishingCache,
}

impl State {
    pub fn read(p: &Proc, base: usize, cache: &mut StateCache) -> Option<Self> {
        let fishing = FishingState::read(p, base, &mut cache.fishing)?;
        let player = PlayerState::read(p, base)?;
        let world = WorldState::read(p, base, &mut cache.world)?;
        Some(Self {
            fishing,
            player,
            world,
        })
    }
}
