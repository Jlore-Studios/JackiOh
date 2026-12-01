//! Stinkyscape #151 Call to Chaos (SPEC §8.10 row 151, R28, R87, R423, R436, R1882005–R1882009, R3135001):
//! its entries' builders for Core #95's `call_to_chaos.rs`. The table (`CHAOS_SCAPE_EFFECTS`) is the card's,
//! as entry 1 lays an Anomaly board the cards crate holds (`t_anomaly_found.rs`). Entries build as they
//! resolve (`lazy_part`, R87, R113); entry 4 memoizes its draw for a resume.

use serde_json::{Value, json};

use crate::catalog::{def_id_by_index, query};
use crate::config::{
    CHAOS_SCAPE_CORVETTES, CHAOS_SCAPE_FUSED_PIECES, CHAOS_SCAPE_HAND_PIECES, CHAOS_SCAPE_LOT_PRICE,
    CHAOS_SCAPE_SYSTEMS, CHAOS_SCAPE_WEAPONS, CHAOS_STINKYSCAPE_COST, UNIT_ZONES,
};
use crate::effects::cast::{CastHow, CastNewArgs, CastNewDef};
use crate::effects::tray::AddMarketLotArgs;
use crate::prelude::json_as;
use crate::script::{Effect, EffectContext, EffectPart};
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

/// 2. R3135001, per R64; a full row takes fewer.
pub fn scape_corvettes() -> Effect {
    scape_entry("corvettes", |_ctx| {
        let Some(def_id) = def_id_at(CORVETTE_INDEX) else {
            return vec![];
        };
        (0..CHAOS_SCAPE_CORVETTES)
            .map(|_| crate::effects::summon::summon(json_as(json!({ "defId": def_id }))))
            .collect()
    })
}

/// 3. R1842000: one pile in one unit zone, Shield on top.
pub fn scape_battleship() -> Effect {
    scape_entry("battleship", |_ctx| {
        let def_ids: Vec<String> = BATTLESHIP_LAYERS
            .iter()
            .filter_map(|index| def_id_at(index))
            .collect();
        vec![crate::effects::summon::summon_pile(json_as(
            json!({ "defIds": def_ids }),
        ))]
    })
}

/// 4. R1882006: different Systems (R60), cast in draw order as the caster's new cards (R453), choices theirs
///    (R70).
pub fn scape_systems() -> Effect {
    crate::resolve::lazy_part(entry_kind("systems"), |ctx, memo| {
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
                crate::effects::cast::cast_new(CastNewArgs {
                    def: CastNewDef::Id(def_id.clone()),
                    radiant: None,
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
///    a zone held for a Reborn return (R64).
pub fn scape_interceptors() -> Effect {
    scape_entry("interceptors", |_ctx| {
        let Some(def_id) = def_id_at(INTERCEPTOR_INDEX) else {
            return vec![];
        };
        (1..=UNIT_ZONES)
            .map(|lane| {
                crate::effects::summon::summon(json_as(json!({
                    "defId": def_id,
                    "lane": lane,
                    "stack": true
                })))
            })
            .collect()
    })
}

/// 7. R1882008, R3135001: picks (R60) fused into the caster's Dormant Starship, summoned if none (R1852000);
///    it then awakens, launching free (R1852003, R1852006), unless buried under a Stack pile.
pub fn scape_launch() -> Effect {
    scape_entry("launch", |_ctx| {
        vec![Effect::new("callToChaosScape:fuseAndLaunch", |ctx| {
            let pool = query(&json_as(starship_pieces_query()));
            let controller = ctx.controller;
            for _ in 0..CHAOS_SCAPE_FUSED_PIECES {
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

/// 8. Weapons (R60, R1857000), fresh Radiant (0) hand cards.
pub fn scape_weapons() -> Effect {
    scape_entry("weapons", |_ctx| {
        vec![crate::effects::add_random_from_catalog(json_as(json!({
            "query": { "tags": [Tag::Weapon], "set": SET },
            "count": CHAOS_SCAPE_WEAPONS,
            "radiant": true,
            "costOverride": CHAOS_STINKYSCAPE_COST
        })))]
    })
}

/// 9. R1882009, R1853005: the caster's rest-of-game Marketplace lot, a non-Radiant Call (R380) at a fixed
///    price.
pub fn scape_market() -> Effect {
    scape_entry("market", |_ctx| {
        let pool: Vec<String> = query(&json_as(json!({ "tags": [CHAOS_TAG] })))
            .iter()
            .map(|def| def.id.clone())
            .collect();
        vec![crate::effects::tray::add_market_lot(AddMarketLotArgs {
            pool,
            price: CHAOS_SCAPE_LOT_PRICE,
            player: None,
        })]
    })
}
