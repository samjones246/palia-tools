use crate::{
    palia::{AValEnvironmentManager, TimePeriod},
    remote::Ctx,
};
use std::time::{Duration, Instant};

const SEARCH_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Default)]
pub struct WorldModule {
    world: usize,
    env_manager: Option<usize>,
    last_search: Option<Instant>,
}
impl WorldModule {
    pub fn current_time(&mut self, ctx: &Ctx) -> Option<(f32, TimePeriod)> {
        let world = ctx.p.world(ctx.base)?;
        let env_manager = self.env_manager(ctx, world)?;
        Some((
            env_manager.current_time,
            env_manager.current_time_of_day_state,
        ))
    }
    fn env_manager(&mut self, ctx: &Ctx, world: usize) -> Option<AValEnvironmentManager> {
        let p = ctx.p;
        let base = ctx.base;
        // New UWorld (map change): everything cached from the old one is stale.
        if world != self.world {
            self.world = world;
            self.env_manager = None;
            self.last_search = None;
        }

        // Cheap validation: is the cached address still an EnvironmentManager?
        if let Some(em) = self.env_manager {
            if p.uobj_class_name(base, em)
                .is_some_and(|c| c.contains("EnvironmentManager"))
            {
                return ctx.read(em);
            }
            self.env_manager = None; // destroyed or memory reused
        }

        // Re-search, but rate-limited so a missing actor (loading screen) doesn't scan every poll.
        let due = self
            .last_search
            .map_or(true, |t| t.elapsed() >= SEARCH_INTERVAL);
        if due {
            self.last_search = Some(Instant::now());
            self.env_manager = p.find_actor_by_class(base, world, "EnvironmentManager");
        }
        self.env_manager.and_then(|addr| ctx.read(addr))
    }
}
