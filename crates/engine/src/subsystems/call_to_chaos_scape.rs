//! Stinkyscape #151 Call to Chaos (SPEC §8.10 row 151, R28, R87, R423, R436, R1882005–R1882009, R3135001):
//! its entries' builders for Core #95's `call_to_chaos.rs`. The table (`CHAOS_SCAPE_EFFECTS`) is the card's,
//! as entry 1 lays an Anomaly board the cards crate holds (`t_anomaly_found.rs`). Entries build as they
//! resolve (`lazy_part`, R87, R113); entry 4 memoizes its draw for a resume. `_before_5700`: before R5700058.

use serde_json::{Value, json};

use crate::catalog::{def_id_by_index, query};
use crate::config::{
    BACKROW_ZONES, CHAOS_SCAPE_CORVETTE_INTERCEPTORS, CHAOS_SCAPE_CORVETTE_INTERCEPTORS_BEFORE_9131,
    CHAOS_SCAPE_CORVETTES, CHAOS_SCAPE_CORVETTES_BEFORE_5700, CHAOS_SCAPE_CREDITS, CHAOS_SCAPE_FUSED_PIECES,
    CHAOS_SCAPE_FUSED_PIECES_BEFORE_5700, CHAOS_SCAPE_HAND_PIECES, CHAOS_SCAPE_LOT_PRICE,
    CHAOS_SCAPE_STACKED_INTERCEPTORS, CHAOS_SCAPE_SYSTEMS, CHAOS_SCAPE_WEAPONS,
    CHAOS_SCAPE_WEAPONS_BEFORE_5700, CHAOS_STINKYSCAPE_COST, UNIT_ZONES,
};
use crate::effects::cast::{CastHow, CastNewArgs, CastNewDef};
use crate::effects::delay::ForRestOfGameArgs;
use crate::effects::tray::{AddMarketLotArgs, GainMarketCreditsArgs};
use crate::prelude::json_as;
use crate::script::{Effect, EffectContext, EffectPart, Hook, hook};
use crate::subsystems::call_to_chaos::CHAOS_TAG;
use crate::wire::{KeywordKind, SetName, Tag};

/// §8.10's indices (B2.2).
const SET: SetName = SetName::Stinkyscape;
/// Entries 2, 3 and 6 (§7).
const CORVETTE_INDEX: &str = "T-drone-corvette";
const INTERCEPTOR_INDEX: &str = "T-drone-interceptor";
/// Entry 3, bottom first (R1842000).
const BATTLESHIP_LAYERS: [&str; 3] = ["T-meltdown-layer", "T-propagation-layer", "T-shield-layer"];
/// Entry 4.
const SYSTEM_INDICES: [&str; 4] = ["117", "118", "119", "120"];
/// R5700058: entry 9's Credits (`work::script_step_for`).
pub const CHAOS_SCAPE_CREDITS_HOOK: &str = "@chaosScapeCredits";
const CHAOS_SCAPE_CREDITS_STEP: &str = "chaosScapeCredits";
/// R169: its badge.
pub const CHAOS_SCAPE_CREDITS_LABEL: &str = "At the start of each of your turns you gain 20 Credits";

/// An effect's kind is a static name.
fn entry_kind(name: &str) -> &'static str {
    match name {
        "anomaly" => "callToChaosScape:anomaly",
        "corvettes" => "callToChaosScape:corvettes",
        "battleship" => "callToChaosScape:battleship",
        "systems" => "callToChaosScape:systems",
        "pieces" => "callToChaosScape:pieces",
        "interceptors" => "callToChaosScape:interceptors",
        "launch" => "callToChaosScape:launch",
        "weapons" => "callToChaosScape:weapons",
        "market" => "callToChaosScape:market",
        _ => "callToChaosScape",
    }
}

/// Kept by name across a pause (R87); the card's board swap uses it too.
pub fn scape_entry(
    name: &'static str,
    build: impl Fn(&mut EffectContext<'_>) -> Vec<Effect> + Send + Sync + 'static,
) -> Effect {
    crate::resolve::lazy_part(entry_kind(name), move |ctx, _memo| EffectPart {
        effects: build(ctx),
        memo: None,
    })
}

fn def_id_at(index: &str) -> Option<String> {
    def_id_by_index(SET, index)
}

/// R1878000: matches the cards crate's `starship_pieces()`.
pub(crate) fn starship_pieces_query() -> Value {
    json!({ "set": SET, "keywords": [KeywordKind::StarshipPiece] })
}

/// `count` of the card at `index`, the `n`th with `args(n)`, per R64.
fn summon_at(index: &str, count: i32, args: impl Fn(i32) -> Value) -> Vec<Effect> {
    let Some(def_id) = def_id_at(index) else {
        return vec![];
    };
    (1..=count)
        .map(|n| {
            let mut summon = args(n);
            summon["defId"] = json!(def_id);
            crate::effects::summon::summon(json_as(summon))
        })
        .collect()
}

/// 2. R3135001: Corvettes, then (R5700058) Interceptors.
fn corvettes(corvettes: i32, interceptors: i32) -> Effect {
    scape_entry("corvettes", move |_ctx| {
        let mut effects = summon_at(CORVETTE_INDEX, corvettes, |_| json!({}));
        effects.extend(summon_at(INTERCEPTOR_INDEX, interceptors, |_| json!({})));
        effects
    })
}

pub fn scape_corvettes() -> Effect {
    corvettes(CHAOS_SCAPE_CORVETTES, CHAOS_SCAPE_CORVETTE_INTERCEPTORS)
}

pub fn scape_corvettes_before_9131() -> Effect {
    corvettes(
        CHAOS_SCAPE_CORVETTES,
        CHAOS_SCAPE_CORVETTE_INTERCEPTORS_BEFORE_9131,
    )
}

pub fn scape_corvettes_before_5700() -> Effect {
    corvettes(CHAOS_SCAPE_CORVETTES_BEFORE_5700, 0)
}

/// 3. R1842000: one pile in one unit zone, Shield on top; R5700058: the board exiled first (R3539002).
fn battleship(exile: bool) -> Effect {
    scape_entry("battleship", move |_ctx| {
        let def_ids: Vec<String> = BATTLESHIP_LAYERS
            .iter()
            .filter_map(|index| def_id_at(index))
            .collect();
        let mut effects = Vec::new();
        if exile {
            effects.push(crate::effects::exile_board(Default::default()));
        }
        effects.push(crate::effects::summon::summon_pile(json_as(
            json!({ "defIds": def_ids }),
        )));
        effects
    })
}

pub fn scape_battleship() -> Effect {
    battleship(true)
}

pub fn scape_battleship_before_5700() -> Effect {
    battleship(false)
}

/// What entry 4 does with its Systems: R9131006's fresh (0) hand cards, or a cast.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SystemsGo {
    ToHand,
    Cast,
}

/// 4. R1882006: different Systems (R60), Radiant (R5700058), added to hand at (0) in draw order (R9131006);
///    before #9131 cast as the caster's new cards (R453), choices theirs (R70).
fn systems(radiant: bool, go: SystemsGo) -> Effect {
    crate::resolve::lazy_part(entry_kind("systems"), move |ctx, memo| {
        let kept: Option<Vec<String>> = memo.as_ref().and_then(Value::as_array).map(|list| {
            list.iter()
                .filter_map(|id| id.as_str().map(str::to_string))
                .collect()
        });
        let picked = match kept {
            Some(picked) => picked,
            None => {
                let mut left: Vec<String> = SYSTEM_INDICES
                    .iter()
                    .filter_map(|index| def_id_at(index))
                    .collect();
                let mut picked = Vec::new();
                for _ in 0..CHAOS_SCAPE_SYSTEMS {
                    if left.is_empty() {
                        break;
                    }
                    let at = ctx.sink.rng.int(left.len() as i32) as usize;
                    if at < left.len() {
                        picked.push(left.remove(at));
                    }
                }
                picked
            }
        };
        let effects = picked
            .iter()
            .map(|def_id| {
                if go == SystemsGo::ToHand {
                    return crate::effects::add_to_hand(json_as(json!({
                        "defId": def_id,
                        "radiant": radiant,
                        "costOverride": CHAOS_STINKYSCAPE_COST
                    })));
                }
                crate::effects::cast::cast_new(CastNewArgs {
                    def: CastNewDef::Id(def_id.clone()),
                    radiant: radiant.then_some(true),
                    how: CastHow::default(),
                })
            })
            .collect();
        EffectPart {
            effects,
            memo: Some(json!(picked)),
        }
    })
}

pub fn scape_systems() -> Effect {
    systems(true, SystemsGo::ToHand)
}

pub fn scape_systems_before_9131() -> Effect {
    systems(true, SystemsGo::Cast)
}

pub fn scape_systems_before_5700() -> Effect {
    systems(false, SystemsGo::Cast)
}

/// 5. R3135001: picks (R60), fresh (0) hand cards (§2.4).
pub fn scape_pieces() -> Effect {
    scape_entry("pieces", |_ctx| {
        vec![crate::effects::add_random_from_catalog(json_as(json!({
            "query": starship_pieces_query(),
            "count": CHAOS_SCAPE_HAND_PIECES,
            "costOverride": CHAOS_STINKYSCAPE_COST
        })))]
    })
}

/// 6. R1882007: one per caster's unit zone in lane order, atop a pile (§3.2), Locked included (R688); none in
///    a zone held for a Reborn return (R64). R5700059: then `backrow` of the backrow's, atop any card (R447).
fn interceptors(backrow: i32) -> Effect {
    scape_entry("interceptors", move |_ctx| {
        let mut effects = summon_at(
            INTERCEPTOR_INDEX,
            UNIT_ZONES,
            |lane| json!({ "lane": lane, "stack": true }),
        );
        effects.extend(summon_at(
            INTERCEPTOR_INDEX,
            backrow,
            |lane| json!({ "lane": lane, "stack": true, "backrow": true }),
        ));
        effects
    })
}

/// R9131006: `CHAOS_SCAPE_STACKED_INTERCEPTORS` in all, the unit zones first.
pub fn scape_interceptors() -> Effect {
    interceptors(CHAOS_SCAPE_STACKED_INTERCEPTORS - UNIT_ZONES)
}

pub fn scape_interceptors_before_9131() -> Effect {
    interceptors(BACKROW_ZONES)
}

pub fn scape_interceptors_before_5700() -> Effect {
    interceptors(0)
}

/// 7. R1882008, R3135001: picks (R60) fused into the caster's Dormant Starship, summoned if none (R1852000);
///    it then awakens, launching free (R1852003, R1852006), unless buried under a Stack pile.
fn launch(pieces: i32) -> Effect {
    scape_entry("launch", move |_ctx| {
        vec![Effect::new("callToChaosScape:fuseAndLaunch", move |ctx| {
            // R6369000: every set's, each pick preferring the format.
            let pool = crate::catalog::query_whole(&json_as(starship_pieces_query()));
            let controller = ctx.controller;
            for _ in 0..pieces {
                // R3563000: the run's tally.
                let Some(def_id) = crate::catalog::pick_unique(ctx.sink.rng, &pool, &mut ctx.draw_tally)
                    .map(|def| def.id.clone())
                else {
                    return;
                };
                crate::starship::fuse_fresh_piece(&mut ctx.sink, controller, &def_id);
            }
            let Some(ship_id) =
                crate::starship::dormant_starship_of(ctx.state, controller).map(|ship| ship.id.clone())
            else {
                return;
            };
            crate::slumber::awaken_card(&mut ctx.sink, &ship_id);
        })]
    })
}

pub fn scape_launch() -> Effect {
    launch(CHAOS_SCAPE_FUSED_PIECES)
}

pub fn scape_launch_before_5700() -> Effect {
    launch(CHAOS_SCAPE_FUSED_PIECES_BEFORE_5700)
}

/// 8. Weapons (R60, R1857000), fresh (0) hand cards (R5700058).
fn weapons(count: i32, radiant: bool) -> Effect {
    scape_entry("weapons", move |_ctx| {
        vec![crate::effects::add_random_from_catalog(json_as(json!({
            "query": { "tags": [Tag::Weapon], "set": SET },
            "count": count,
            "radiant": radiant,
            "costOverride": CHAOS_STINKYSCAPE_COST
        })))]
    })
}

pub fn scape_weapons() -> Effect {
    weapons(CHAOS_SCAPE_WEAPONS, false)
}

pub fn scape_weapons_before_5700() -> Effect {
    weapons(CHAOS_SCAPE_WEAPONS_BEFORE_5700, true)
}

pub fn credits_step() -> Hook {
    hook(|_ctx| {
        vec![crate::effects::tray::gain_market_credits(GainMarketCreditsArgs {
            amount: CHAOS_SCAPE_CREDITS,
            player: None,
        })]
    })
}

/// 9. R1882009, R1853005: the caster's rest-of-game Marketplace lot, a non-Radiant Call (R380) at a fixed
///    price; R5700058: and Credits each turn (R458).
fn market(credits: bool) -> Effect {
    scape_entry("market", move |_ctx| {
        let pool: Vec<String> = query(&json_as(json!({ "tags": [CHAOS_TAG] })))
            .iter()
            .map(|def| def.id.clone())
            .collect();
        let mut effects = vec![crate::effects::tray::add_market_lot(AddMarketLotArgs {
            pool,
            price: CHAOS_SCAPE_LOT_PRICE,
            player: None,
        })];
        if credits {
            effects.push(crate::effects::delay::for_rest_of_game(ForRestOfGameArgs {
                step: CHAOS_SCAPE_CREDITS_STEP.into(),
                label: CHAOS_SCAPE_CREDITS_LABEL.into(),
                hook: Some(CHAOS_SCAPE_CREDITS_HOOK.into()),
                data: None,
                player: None,
                at_end: None,
            }));
        }
        effects
    })
}

pub fn scape_market() -> Effect {
    market(true)
}

pub fn scape_market_before_5700() -> Effect {
    market(false)
}
