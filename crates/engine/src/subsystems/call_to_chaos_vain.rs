//! VG #192 Call to Chaos (Vain Edition)'s entries (§8.16 row 192, R7784002 to R7784008), rolled by Core #95's
//! `call_to_chaos.rs`.

use serde_json::json;

use crate::catalog::{def_id_by_index, roll_weighted};
use crate::config::{
    CHAOS_VAIN_CRIT, CHAOS_VAIN_DISENCHANT_CAST_PERCENT, CHAOS_VAIN_DISENCHANT_WATCH_CAP,
    CHAOS_VAIN_HAND_CAP, CHAOS_VAIN_INFUSION_KEY, CHAOS_VAIN_INFUSION_LEVEL, CHAOS_VAIN_LUCKY,
    CHAOS_VAIN_TRACE_COST, MINION_ODDS, UNIT_ZONES,
};
use crate::effects::delay::delayed_resume;
use crate::effects::summon::{SummonPlacement, summon_fresh};
use crate::prelude::json_as;
use crate::script::{Effect, EffectContext, EffectPart, Hook, hook};
use crate::state::{GameState, ModifierKind};
use crate::subsystems::call_to_chaos::{ChaosEffectDef, ChaosGroup, cast_random_call_to_chaos};
use crate::wire::{PlayerId, SetName, Tag};
use crate::zones::OffFieldZone;

const SET: SetName = SetName::Vainglorious;
const CRYSTAL_INDEX: &str = "191";
const TREANT_INDICES: [&str; 4] = ["141", "142", "143", "144"];
const DRAKE_INDICES: [&str; 4] = ["45", "46", "47", "48"];
const LANE_GIANT_INDICES: [&str; 2] = ["149", "189"];
const GOLEM_INDICES: [&str; 2] = ["192.1", "192.2"];
const RUSH_TOKEN_SET: SetName = SetName::Core;
const RUSH_TOKEN_INDEX: &str = "T-rush";

/// R7784005: entry 9's hook.
pub const CHAOS_VAIN_DISENCHANT_WATCH_HOOK: &str = "@chaosVainDisenchantWatch";
const CHAOS_VAIN_DISENCHANT_WATCH_STEP: &str = "chaosVainDisenchantWatch";
/// R169: entry 9's badge.
pub const CHAOS_VAIN_DISENCHANT_WATCH_LABEL: &str =
    "For the rest of the game, when you Disenchant, cast a random Call to Chaos 25% of the time";

/// R7784004: "the middle lane", the unit row's middle zone.
pub const MIDDLE_LANE: i32 = (UNIT_ZONES + 1) / 2;

fn entry_kind(name: &str) -> &'static str {
    match name {
        "crystal" => "callToChaosVain:crystal",
        "minions" => "callToChaosVain:minions",
        "treants" => "callToChaosVain:treants",
        "drakes" => "callToChaosVain:drakes",
        "rush" => "callToChaosVain:rush",
        "giant" => "callToChaosVain:giant",
        "traces" => "callToChaosVain:traces",
        "golem" => "callToChaosVain:golem",
        "disenchant" => "callToChaosVain:disenchant",
        _ => "callToChaosVain",
    }
}

fn entry(
    name: &'static str,
    build: impl Fn(&mut EffectContext<'_>) -> Vec<Effect> + Send + Sync + 'static,
) -> Effect {
    crate::resolve::lazy_part(entry_kind(name), move |ctx, _memo| EffectPart {
        effects: build(ctx),
        memo: None,
    })
}

fn def_ids_at(indices: &[&str]) -> Vec<String> {
    indices
        .iter()
        .filter_map(|index| def_id_by_index(SET, index))
        .collect()
}

/// R60, R129.
fn one_of(ctx: &mut EffectContext<'_>, indices: &[&str]) -> Option<String> {
    let ids = def_ids_at(indices);
    if ids.is_empty() {
        return None;
    }
    ctx.sink.rng.pick(&ids).cloned()
}

fn summon_def(def_id: &str, radiant: bool) -> Effect {
    crate::effects::summon(json_as(json!({ "defId": def_id, "radiant": radiant })))
}

/// 1. R7784008: VG-N's level in memory, no Cry, no Health lost.
fn build_crystal() -> Effect {
    entry("crystal", |_ctx| {
        def_id_by_index(SET, CRYSTAL_INDEX)
            .map(|def_id| {
                crate::effects::summon(json_as(json!({
                    "defId": def_id,
                    "memory": { CHAOS_VAIN_INFUSION_KEY: CHAOS_VAIN_INFUSION_LEVEL }
                })))
            })
            .into_iter()
            .collect()
    })
}

/// 2. R7784003.
fn build_minions() -> Effect {
    entry("minions", |_ctx| {
        vec![Effect::new("callToChaosVain:fillMinions", |ctx| {
            let player = ctx.controller;
            let slots = crate::zones::fill_board_zones(ctx.state, player);
            let lucky = crate::query::luck_of(&*ctx.sink.state, player);
            for slot in slots {
                let def_id = roll_weighted(ctx.sink.rng, MINION_ODDS, lucky);
                if def_id.is_empty() {
                    return;
                }
                let at = SummonPlacement {
                    lane: Some(slot.lane),
                    ..SummonPlacement::default()
                };
                summon_fresh(ctx, &def_id, player, &at);
            }
        })]
    })
}

/// 3. R1080.
fn build_treants() -> Effect {
    entry("treants", |_ctx| {
        vec![crate::effects::fill_board_random(json_as(json!({
            "query": { "defId": def_ids_at(&TREANT_INDICES), "set": SET },
            "radiant": true
        })))]
    })
}

/// 4. R1143, §2.4.
fn build_drakes() -> Effect {
    entry("drakes", |_ctx| {
        let mut effects = vec![crate::effects::set_hand_cap(json_as(
            json!({ "cap": CHAOS_VAIN_HAND_CAP }),
        ))];
        effects.extend(
            def_ids_at(&DRAKE_INDICES)
                .into_iter()
                .map(|def_id| crate::effects::add_to_hand(json_as(json!({ "defId": def_id })))),
        );
        effects
    })
}

/// 5. R7784002.
fn build_rush() -> Effect {
    entry("rush", |_ctx| {
        let mut effects: Vec<Effect> = def_id_by_index(RUSH_TOKEN_SET, RUSH_TOKEN_INDEX)
            .map(|def_id| summon_def(&def_id, true))
            .into_iter()
            .collect();
        for keyword in [
            json!({ "kind": "Crit", "n": CHAOS_VAIN_CRIT }),
            json!({ "kind": "Lucky", "n": CHAOS_VAIN_LUCKY }),
        ] {
            effects.push(crate::effects::grant_keyword_cards(json_as(json!({
                "scope": { "zones": ["hand", "field", "library"] },
                "keyword": keyword
            }))));
        }
        effects
    })
}

/// 6. R7784004.
fn build_giant() -> Effect {
    entry("giant", |ctx| {
        let Some(def_id) = one_of(ctx, &LANE_GIANT_INDICES) else {
            return vec![];
        };
        vec![crate::effects::summon(json_as(json!({
            "defId": def_id,
            "lane": MIDDLE_LANE,
            "exileBelow": true
        })))]
    })
}

/// 7. R7784007.
fn build_traces() -> Effect {
    entry("traces", |ctx| {
        let room = crate::query::room_in(ctx.state, ctx.controller, OffFieldZone::Hand);
        if room <= 0 {
            return vec![];
        }
        vec![crate::effects::add_random_from_catalog(json_as(json!({
            "query": { "tags": [Tag::Trace], "set": SET },
            "count": room,
            "costOverride": CHAOS_VAIN_TRACE_COST
        })))]
    })
}

/// 8. R64.
fn build_golem() -> Effect {
    entry("golem", |ctx| {
        one_of(ctx, &GOLEM_INDICES)
            .map(|def_id| summon_def(&def_id, false))
            .into_iter()
            .collect()
    })
}

/// R7784005.
pub fn disenchant_watches_held(state: &GameState, player: PlayerId) -> i32 {
    state.players[player]
        .mods
        .iter()
        .filter(|held| {
            matches!(
                &held.kind,
                ModifierKind::DisenchantWatch { resume, .. } if resume.hook == CHAOS_VAIN_DISENCHANT_WATCH_HOOK
            )
        })
        .count() as i32
}

/// R7784005: a new chain (R28).
pub fn disenchant_watch_step() -> Hook {
    hook(|ctx| {
        if !ctx
            .sink
            .rng
            .chance(f64::from(CHAOS_VAIN_DISENCHANT_CAST_PERCENT) / 100.0)
        {
            return vec![];
        }
        vec![cast_random_call_to_chaos()]
    })
}

/// 9. R7784005.
fn build_disenchant() -> Effect {
    entry("disenchant", |ctx| {
        let mut effects = vec![crate::effects::grant_keyword_cards(json_as(json!({
            "scope": { "zones": ["hand", "library"] },
            "keyword": { "kind": "Disenchant" }
        })))];
        if disenchant_watches_held(ctx.state, ctx.controller) >= CHAOS_VAIN_DISENCHANT_WATCH_CAP {
            return effects;
        }
        effects.push(Effect::new("callToChaosVain:watchDisenchants", |ctx| {
            let mut resume = delayed_resume(
                ctx,
                CHAOS_VAIN_DISENCHANT_WATCH_STEP,
                Default::default(),
                CHAOS_VAIN_DISENCHANT_WATCH_HOOK,
            );
            resume.instance_id = None;
            let player = ctx.controller;
            crate::modifiers::add_disenchant_watch(ctx, player, resume, CHAOS_VAIN_DISENCHANT_WATCH_LABEL);
        }));
        effects
    })
}

/// R436: each `label` printed.
pub const CHAOS_VAIN_EFFECTS: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "crystal",
        group: ChaosGroup::Unique,
        label: "Summon a Vain Crystal infused with 40% of your life, without its Cry",
        build: build_crystal,
    },
    ChaosEffectDef {
        name: "minions",
        group: ChaosGroup::Unique,
        label: "Fill your board with random Minions",
        build: build_minions,
    },
    ChaosEffectDef {
        name: "treants",
        group: ChaosGroup::Unique,
        label: "Fill your board with Radiant Treants",
        build: build_treants,
    },
    ChaosEffectDef {
        name: "drakes",
        group: ChaosGroup::Unique,
        label: "Set your hand size to 15, then add one of each Drake to your hand",
        build: build_drakes,
    },
    ChaosEffectDef {
        name: "rush",
        group: ChaosGroup::Unique,
        label: "Summon a Radiant Rush Token. Every card in your hand, board and deck gains Crit +25 and Lucky +2",
        build: build_rush,
    },
    ChaosEffectDef {
        name: "giant",
        group: ChaosGroup::Unique,
        label: "Summon The Kraken or Blackclaw in the middle lane, exiling the card there",
        build: build_giant,
    },
    ChaosEffectDef {
        name: "traces",
        group: ChaosGroup::Unique,
        label: "Fill your hand with Traces. Their cards always cost (0)",
        build: build_traces,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon the Vain Golem or the Glory Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "disenchant",
        group: ChaosGroup::More,
        label: "The cards in your hand and deck gain Disenchant. For the rest of the game, when you Disenchant, cast a random Call to Chaos 25% of the time",
        build: build_disenchant,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];
