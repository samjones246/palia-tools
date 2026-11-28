use crate::{
    fishing::{FishingCache, FishingState},
    player::{PlayerCache, PlayerState},
    prof::Prof,
    remote::Ctx,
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
    pub player: PlayerCache,
}

impl State {
    pub fn read(ctx: &Ctx, cache: &mut StateCache, prof: &mut Prof) -> Option<Self> {
        let fishing = prof.timed("fishing", || FishingState::read(ctx, &mut cache.fishing))?;
        let player = prof.timed("player", || PlayerState::read(ctx, &mut cache.player))?;
        let world = prof.timed("world", || WorldState::read(ctx, &mut cache.world))?;
        Some(Self {
            fishing,
            player,
            world,
        })
    }
}
