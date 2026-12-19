use palia::event::{Catch as WireCatch, ExtraLoot as WireExtraLoot};
use palia::{Inventory, InventoryKind, Item};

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
            cache.inventory_snapshot =
                player.get_inventory(InventoryKind::PlayerInventory, ctx, ch, true);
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
                    .get_inventory(InventoryKind::PlayerInventory, ctx, ch, true)
                    .zip(cache.inventory_snapshot.clone())
                    .map(|(now, prev)| now.difference(&prev));
                // The caught fish is the fish item added to the inventory by
                // this cast; its display name is what the player sees in-game.
                let caught_fish = inv_diff.as_ref().and_then(|inv| {
                    inv.entries()
                        .filter(|(item, (u, s))| {
                            item.asset_name.starts_with("Fish_") && (*u > 0 || *s > 0)
                        })
                        .max_by_key(|(_, (u, s))| *u + *s)
                        .map(|(item, _)| item.clone())
                });
                let bait_consumed = inv_diff.as_ref().and_then(|inv_diff| {
                    if inv_diff.unstarred_count_of_asset(ITEM_WORM) < 0 {
                        Some(BaitType::Worm)
                    } else if inv_diff.unstarred_count_of_asset(ITEM_GLOW_WORM) < 0 {
                        Some(BaitType::GlowWorm)
                    } else {
                        None
                    }
                });
                let extra_loot: Vec<(&Item, bool, &i32)> = inv_diff
                    .as_ref()
                    .map(|inv| {
                        inv.entries()
                            .filter(|(item, _)| !item.asset_name.starts_with("Fish_"))
                            .flat_map(|(item, (u, s))| [(item, false, u), (item, true, s)])
                            .filter(|(_, _, c)| c.is_positive())
                            .collect()
                    })
                    .unwrap_or_default();
                let wire_extra_loot: Vec<WireExtraLoot> = extra_loot
                    .iter()
                    .map(|(item, loot_starred, quantity)| WireExtraLoot {
                        item_name: item.display_name().to_string(),
                        is_starred: *loot_starred,
                        quantity: **quantity,
                    })
                    .collect();
                let (game_time, time_period) = world.current_time(ctx).unzip();
                let character_name = ch.character_name.resolve(ctx);
                let ev = CatchEvent {
                    timestamp_ms: CatchEvent::now_ms(),
                    outcome: format!("{:?}", self.result.unwrap()),
                    // Persisted logs keep the stable asset name.
                    fish_asset: self.fish_blueprint.clone(),
                    is_starred: Some(is_starred),
                    bait: bait_consumed.map(|b| format!("{b:?}")),
                    water_body: cache.water_body_config_asset.clone(),
                    game_time,
                    time_period: time_period.as_ref().map(|p| format!("{p:?}")),
                    character_name: character_name.clone(),
                };
                let wire_catch = WireCatch {
                    real_time_ms: ev.timestamp_ms,
                    game_time: palia::game_clock(ev.game_time.unwrap_or_default()),
                    time_period: ev.time_period.clone(),
                    character_name,
                    fish_name: caught_fish
                        .map(|item| item.display_name().to_string())
                        .or_else(|| self.fish_blueprint.clone()),
                    is_starred,
                    water_body_name: ev.water_body.clone(),
                    bait: ev.bait.clone(),
                    is_success: matches!(self.result, Some(FishingResult::Success)),
                    extra_loot: wire_extra_loot,
                };
                println!("{}", wire_catch.describe());
                let catch_id = match logger.log_catch(&ev) {
                    Ok(id) => id,
                    Err(e) => {
                        eprintln!("log failed: {e}");
                        return;
                    }
                };
                for ((item, is_starred, quantity), wire) in
                    extra_loot.into_iter().zip(&wire_catch.extra_loot)
                {
                    println!(" - {}", wire.describe());
                    // Persisted logs keep the stable asset name.
                    let ev = ExtraLootEvent {
                        catch_id,
                        item_name: item.asset_name.clone(),
                        is_starred,
                        quantity: *quantity,
                    };
                    if let Err(e) = logger.log_extra_loot(&ev) {
                        eprintln!("log failed: {e}");
                    }
                }
                events.send_catch(wire_catch);
            }
            _ => {}
        }
        cache.inventory_snapshot = None;
    }
}
