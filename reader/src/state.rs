use crate::{
    fishing::{FishingCache, FishingState},
    palia::AValeriaCharacter,
    player::PlayerModule,
    prof::Prof,
    remote::Ctx,
};

#[derive(Default, Debug)]
pub struct State {
    pub fishing: FishingState,
}

#[derive(Default)]
pub struct StateCache {
    pub fishing: FishingCache,
}

impl State {
    pub fn read(
        ctx: &Ctx,
        ch: &AValeriaCharacter,
        player: &mut PlayerModule,
        cache: &mut StateCache,
        prof: &mut Prof,
    ) -> Option<Self> {
        let fishing = prof.timed("fishing", || {
            FishingState::read(ctx, ch, player, &mut cache.fishing)
        })?;
        Some(Self { fishing })
    }
}
