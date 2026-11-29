use crate::{
    logger::{CatchEvent, Logger},
    palia::{AValeriaCharacter, FishingAction, FishingResult},
    player::PlayerModule,
    remote::Ctx,
    world::WorldModule,
};

const ITEM_WORM: &str = "Bug_Worm";
const ITEM_GLOW_WORM: &str = "Bug_GlowWorm";

#[derive(Debug, PartialEq, Clone, PartialOrd, Default)]
pub struct FishingState {
    pub action: Option<FishingAction>,
    pub result: Option<FishingResult>,
    pub fish_blueprint: Option<String>,
    pub fish_variants: Vec<String>,
    pub water_body_config_asset: Option<String>,
}

#[derive(Default)]
pub struct FishingCache {
    pub water_body_config_asset: Option<String>,
    pub bait_counts: Option<(i32, i32)>,
}

#[derive(Debug)]
pub enum BaitType {
    Worm,
    GlowWorm,
}

impl FishingState {
    pub fn read(
        ctx: &Ctx,
        ch: &AValeriaCharacter,
        player: &mut PlayerModule,
        cache: &mut FishingCache,
    ) -> Option<Self> {
        let comp = ch.fishing.get(&ctx)?;
        let vs = &comp.view_state_on_server;

        let fish_variants = vs
            .fish_variants
            .iter(&ctx)
            .filter_map(|fname| fname.resolve(&ctx))
            .collect();

        let water_body_config_asset = comp
            .previous_source_water_body
            .get(ctx)
            .and_then(|wb| wb.fish_minigame_water_body_component.asset_name(ctx));

        if let Some(asset) = water_body_config_asset.clone() {
            cache.water_body_config_asset = Some(asset);
        }

        if vs.state == FishingAction::Waiting && cache.bait_counts.is_none() {
            cache.bait_counts = Some(bait_counts(ctx, ch, player));
        }

        Some(Self {
            action: Some(vs.state),
            result: Some(vs.end_state),
            fish_blueprint: vs.fish_blueprint.asset_name(&ctx),
            fish_variants,
            water_body_config_asset,
        })
    }
    pub fn log_diff(&self, last: &Self) {
        log_diff!(
            self,
            last,
            // action,
            // result,
            fish_blueprint,
            // fish_variants,
            // water_body_config_asset,
        );
    }
    pub fn log_catches(
        &self,
        ctx: &Ctx,
        ch: &AValeriaCharacter,
        player: &mut PlayerModule,
        world: &mut WorldModule,
        last: &Self,
        cache: &mut FishingCache,
        logger: &Logger,
    ) {
        if self.result == last.result {
            return;
        }
        let is_starred = last
            .fish_variants
            .iter()
            .any(|v| v == "Variant.StarQuality");
        let bait_counts = bait_counts(ctx, ch, player);
        let bait_consumed = cache.bait_counts.and_then(|cached| {
            if cached.0 > bait_counts.0 {
                Some(BaitType::Worm)
            } else if cached.1 > bait_counts.1 {
                Some(BaitType::GlowWorm)
            } else {
                None
            }
        });
        let (game_time, time_period) = world.current_time(ctx).unzip();

        match self.result {
            Some(FishingResult::Success) | Some(FishingResult::Failure) => {
                let ev = CatchEvent {
                    timestamp_ms: CatchEvent::now_ms(),
                    outcome: format!("{:?}", self.result.unwrap()),
                    fish_asset: self.fish_blueprint.clone(),
                    is_starred: Some(is_starred),
                    bait: bait_consumed.map(|b| format!("{b:?}")),
                    water_body: cache.water_body_config_asset.clone(),
                    game_time,
                    time_period: time_period.as_ref().map(|p| format!("{p:?}")),
                };
                println!("{}", ev.describe());
                if let Err(e) = logger.log_catch(&ev) {
                    eprintln!("log failed: {e}");
                }
                cache.bait_counts = None;
            }
            _ => {}
        }
    }
}

fn bait_counts(ctx: &Ctx, ch: &AValeriaCharacter, player: &mut PlayerModule) -> (i32, i32) {
    player.request_refresh_inventory();
    let inv = player.inventory(ctx, ch);
    let worms = inv
        .as_ref()
        .and_then(|inv| inv.get(ITEM_WORM))
        .map(|pair| pair.0)
        .unwrap_or_default();
    let glow_worms = inv
        .as_ref()
        .and_then(|inv| inv.get(ITEM_GLOW_WORM))
        .map(|pair| pair.0)
        .unwrap_or_default();
    (worms, glow_worms)
}
