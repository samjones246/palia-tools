use crate::{palia::TimePeriod, proc::Proc};

#[derive(Default, Debug)]
pub struct WorldState {
    pub current_time: Option<f32>,
    pub current_time_period: Option<TimePeriod>,
}

impl WorldState {
    pub fn read(p: &Proc, base: usize) -> Option<Self> {
        let world = p.world(base)?;
        let env_manager = p.find_actor_by_class(base, world, "EnvironmentManager");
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
