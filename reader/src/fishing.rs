use palia::event::{Catch as WireCatch, ExtraLoot as WireExtraLoot};
use palia::{ITEM_GLOW_WORM, ITEM_WORM, Inventory, InventoryKind, Item};

use crate::{
    events::EventSender,
    logger::{CatchEvent, ExtraLootEvent, Logger},
    palia::{AValeriaCharacter, FishingAction, FishingResult, UFishingComponent},
    player::PlayerModule,
    remote::Ctx,
    world::WorldModule,
};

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
    /// Display name of the fish the client is currently reeling, resolved from
    /// the fishing component's start params. Used to name failed catches, whose
    /// fish never reaches the inventory.
    fish_name: Option<String>,
    /// Why the last name resolution failed, for a one-line diagnostic at catch
    /// time. Cleared alongside `fish_name`.
    fish_name_miss: Option<&'static str>,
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

        // The current fish is known on the client as soon as the cast starts, so
        // it can name a catch even when the reel fails and nothing is added to
        // the inventory. A fresh cast clears whatever the previous one resolved.
        if vs.state == FishingAction::AimingCast {
            cache.fish_name = None;
            cache.fish_name_miss = None;
        } else if cache.fish_name.is_none() {
            match resolve_fish_name(ctx, &comp) {
                Ok(name) => cache.fish_name = Some(name),
                Err(miss) => cache.fish_name_miss = Some(miss),
            }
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
                // The inventory holds the fish on a success; a failed reel never
                // adds one, so fall back to the fish the client started reeling.
                let inventory_fish_name = caught_fish
                    .as_ref()
                    .map(|item| item.display_name().to_string());
                if cache.fish_name.is_none() {
                    eprintln!(
                        "fish name from start params unresolved ({}); {} (blueprint {:?})",
                        cache
                            .fish_name_miss
                            .unwrap_or("no resolution attempt recorded"),
                        if inventory_fish_name.is_some() {
                            "using the caught inventory item"
                        } else {
                            "falling back to the blueprint"
                        },
                        self.fish_blueprint.as_deref().unwrap_or("?"),
                    );
                }
                let fish_name = choose_fish_name(
                    inventory_fish_name,
                    cache.fish_name.clone(),
                    self.fish_blueprint.clone(),
                );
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
                    fish_name,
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
        cache.fish_name = None;
        cache.fish_name_miss = None;
    }
}

/// Picks the name shown for a catch: the item added to the inventory (a
/// successful reel), then the fish the client started reeling (needed when a
/// failed reel adds nothing), then the stable blueprint name.
fn choose_fish_name(
    inventory_name: Option<String>,
    config_name: Option<String>,
    blueprint: Option<String>,
) -> Option<String> {
    inventory_name.or(config_name).or(blueprint)
}

/// Resolves the display name of the fish the client is currently reeling from
/// the fishing component's start params. Returns why it failed when it can't.
fn resolve_fish_name(ctx: &Ctx, comp: &UFishingComponent) -> Result<String, &'static str> {
    let params = &comp.start_fishing_params.fish_to_catch;
    if params.is_null() {
        return Err("start fishing params hold no fish to catch");
    }
    let config = params
        .get(ctx)
        .ok_or("start fishing params hold no fish to catch")?;
    let item_type = config
        .item_type
        .get(ctx)
        .ok_or("fish config has no resolvable item type")?;
    item_type
        .display_name
        .resolve(ctx)
        .filter(|name| !name.is_empty())
        .ok_or("fish item type has no display name")
}

#[cfg(test)]
mod tests {
    use super::choose_fish_name;

    #[test]
    fn catch_name_prefers_inventory_then_config_then_blueprint() {
        let s = |text: &str| Some(text.to_string());
        assert_eq!(
            choose_fish_name(s("Inventory"), s("Config"), s("Blueprint")),
            s("Inventory")
        );
        assert_eq!(
            choose_fish_name(None, s("Config"), s("Blueprint")),
            s("Config")
        );
        assert_eq!(choose_fish_name(None, None, s("Blueprint")), s("Blueprint"));
        assert_eq!(choose_fish_name(None, None, None), None);
    }
}
