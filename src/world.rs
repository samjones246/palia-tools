use crate::{palia::TimePeriod, proc::Proc, remote::Ctx};
use std::time::{Duration, Instant};

const SEARCH_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Default, Debug)]
pub struct WorldState {
    pub current_time: Option<f32>,
    pub current_time_period: Option<TimePeriod>,
}

#[derive(Default)]
pub struct WorldCache {
    world: usize,
    env_manager: Option<usize>,
    last_search: Option<Instant>,
}

impl WorldState {
    pub fn read(ctx: &Ctx, cache: &mut WorldCache) -> Option<Self> {
        let p = ctx.p;
        let base = ctx.base;
        let world = p.world(base)?;
        let env_manager = cache.env_manager(p, base, world);
        let current_time = env_manager.and_then(|em| p.f32(em + 0x458));
        let current_time_period = env_manager
            .and_then(|em| p.byte(em + 0x464))
            .and_then(|b| TimePeriod::try_from(b).ok());
        Some(Self {
            current_time,
            current_time_period,
        })
    }
}

impl WorldCache {
    fn env_manager(&mut self, p: &Proc, base: usize, world: usize) -> Option<usize> {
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
                return Some(em);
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
        self.env_manager
    }
}
