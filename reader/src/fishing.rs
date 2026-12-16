use palia::Inventory;
use palia::event::{Catch as WireCatch, ExtraLoot as WireExtraLoot};

use crate::{
    events::EventSender,
    logger::{CatchEvent, ExtraLootEvent, Logger},
    palia::{AValeriaCharacter, FishingAction, FishingResult},
    player::PlayerModule,
    remote::Ctx,
    world::WorldModule,
};

const ITEM_WORM: &str = "Bug_Worm";
const ITEM_GLOW_WORM: &str = "Bug_Glow_Worm";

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
    pub inventory_snapshot: Option<Inventory>,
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

        if vs.state == FishingAction::Waiting && cache.inventory_snapshot.is_none() {
            cache.inventory_snapshot = player.inventory(ctx, ch, true);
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
            action,
            result,
            fish_blueprint,
            fish_variants,
            water_body_config_asset,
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
        events: &EventSender,
    ) {
        if self.result == last.result {
            return;
        }

        match self.result {
            Some(FishingResult::Success) | Some(FishingResult::Failure) => {
                let is_starred = last
                    .fish_variants
                    .iter()
                    .any(|v| v == "Variant.StarQuality");
                let inv_diff = player
                    .inventory(ctx, ch, true)
                    .zip(cache.inventory_snapshot.clone())
                    .map(|(now, prev)| now.subtract(&prev));
                let bait_consumed = inv_diff.as_ref().and_then(|inv_diff| {
                    if inv_diff.unstarred_count_of(ITEM_WORM) < 0 {
                        Some(BaitType::Worm)
                    } else if inv_diff.unstarred_count_of(ITEM_GLOW_WORM) < 0 {
                        Some(BaitType::GlowWorm)
                    } else {
                        None
                    }
                });
                let extra_loot: Vec<(&String, bool, &i32)> = inv_diff
                    .as_ref()
                    .map(|inv| {
                        inv.entries()
                            .map(|(n, (u, s))| vec![(n, false, u), (n, true, s)])
                            .flatten()
                            .filter(|(n, _, c)| !n.starts_with("Fish_") && c.is_positive())
                            .collect()
                    })
                    .unwrap_or_default();
                let wire_extra_loot: Vec<WireExtraLoot> = extra_loot
                    .iter()
                    .map(|(item_name, loot_starred, quantity)| WireExtraLoot {
                        item_name: item_name.to_string(),
                        is_starred: *loot_starred,
                        quantity: **quantity,
                    })
                    .collect();
                let (game_time, time_period) = world.current_time(ctx).unzip();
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
                let catch_id = match logger.log_catch(&ev) {
                    Ok(id) => id,
                    Err(e) => {
                        eprintln!("log failed: {e}");
                        return;
                    }
                };
                for (item_name, is_starred, quantity) in extra_loot {
                    let ev = ExtraLootEvent {
                        catch_id,
                        item_name: item_name.to_string(),
                        is_starred,
                        quantity: *quantity,
                    };
                    println!(" - {}", ev.describe());
                    if let Err(e) = logger.log_extra_loot(&ev) {
                        eprintln!("log failed: {e}");
                    }
                }
                events.send_catch(WireCatch {
                    real_time_ms: ev.timestamp_ms,
                    game_time: palia::game_clock(ev.game_time.unwrap_or_default()),
                    time_period: ev.time_period,
                    fish_name: ev.fish_asset,
                    is_starred,
                    water_body_name: ev.water_body,
                    bait: ev.bait,
                    is_success: matches!(self.result, Some(FishingResult::Success)),
                    extra_loot: wire_extra_loot,
                });
            }
            _ => {}
        }
        cache.inventory_snapshot = None;
    }
}
