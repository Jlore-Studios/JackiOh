//! Stinkyscape #150 Call to Chaos (SPEC §8.10 row 150, R28, R87, R423, R436, R1882001–R1882004): its ten
//! effects, which Core #95's `call_to_chaos.rs` rolls and resolves. Entry 8 is the engine's own rest-of-game
//! rule (R1882004), so the table never leans on a card file; its per-turn cap ends it (R2176001).
//! `_BEFORE_5700`: before R5700057.

use serde_json::json;

use crate::catalog::{def_id_by_index, query_cost};
use crate::combat::{SwitchPositionOptions, switch_position};
use crate::config::{
    CHAOS_STINKY_DEATH_WATCH_CAP, CHAOS_STINKY_DEATH_WATCH_CASTS_PER_TURN, CHAOS_STINKY_FIELD_SPELLS,
    CHAOS_STINKY_HUMANS, CHAOS_STINKY_SIVAS, CHAOS_STINKYSCAPE_COST,
};
use crate::effects::add_to_hand::AddToHandArgs;
use crate::effects::delay::delayed_resume;
use crate::prelude::json_as;
use crate::script::{Effect, EffectContext, EffectPart, Hook, hook};
use crate::state::{CardInstance, GameState, ModifierKind};
use crate::subsystems::call_to_chaos::{ChaosEffectDef, ChaosGroup, cast_random_call_to_chaos};
use crate::wire::{CATALOG_SETS, PlayerId, Position, SetName, Tag, opponent_of};

/// §8.10's indices (B2.2).
const SET: SetName = SetName::Stinkyscape;
/// Entry 1.
const ETHICS_INDEX: &str = "159";
const VANGUARD_INDEX: &str = "95";
/// Entry 2.
const DANDY_LAD_INDEX: &str = "113";
const ARCTIC_CITADEL_INDEX: &str = "114";
/// Entry 8: Siva 1 (R5700057).
const SIVA_INDEX: &str = "87";
/// Entry 9.
const GOLEM_INDEX: &str = "150.1";

/// R1882004: entry 8's hook; `work::script_step_for` answers it with `death_watch_step`.
pub const CHAOS_DEATH_WATCH_HOOK: &str = "@chaosDeathWatch";
const CHAOS_DEATH_WATCH_STEP: &str = "chaosDeathWatch";
/// R169: entry 8's badge (R5700057).
pub const CHAOS_DEATH_WATCH_LABEL: &str =
    "For the rest of the game, whenever an Acclaimed card you control dies, cast a random Call to Chaos";
pub const CHAOS_DEATH_WATCH_LABEL_BEFORE_5700: &str =
    "For the rest of the game, whenever an Acclaimed card dies, its controller casts a random Call to Chaos";
/// R5700057: a watcher holding it answers only its holder's cards.
pub const CHAOS_DEATH_WATCH_OWN_KEY: &str = "own";

/// A kind is a `&'static str`.
fn entry_kind(name: &str) -> &'static str {
    match name {
        "ethics" => "callToChaosStinky:ethics",
        "dandy" => "callToChaosStinky:dandy",
        "quests" => "callToChaosStinky:quests",
        "acclaimed" => "callToChaosStinky:acclaimed",
        "freeze" => "callToChaosStinky:freeze",
        "humans" => "callToChaosStinky:humans",
        "allure" => "callToChaosStinky:allure",
        "deathWatch" => "callToChaosStinky:deathWatch",
        "golem" => "callToChaosStinky:golem",
        _ => "callToChaosStinky",
    }
}

/// Kept by name across a pause like Core's (R87, R113).
fn entry(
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

/// A full hand burns it (§2.4).
fn add_card(index: &str, radiant: bool, cost_override: Option<i32>) -> Option<Effect> {
    let def_id = def_id_at(index)?;
    Some(crate::effects::add_to_hand::add_to_hand(AddToHandArgs {
        def_id: Some(def_id),
        radiant: radiant.then_some(true),
        cost_override,
        ..AddToHandArgs::default()
    }))
}

/// 1. Each a fresh hand card (§5.2).
fn build_ethics() -> Effect {
    entry("ethics", |_ctx| {
        [ETHICS_INDEX, VANGUARD_INDEX]
            .into_iter()
            .filter_map(|index| add_card(index, true, None))
            .collect()
    })
}

/// Base faces, per R64.
fn summon_at(index: &str, count: i32) -> Vec<Effect> {
    let Some(def_id) = def_id_at(index) else {
        return vec![];
    };
    (0..count)
        .map(|_| crate::effects::summon::summon(json_as(json!({ "defId": def_id }))))
        .collect()
}

/// 2. R5700057: the Lad summoned, the Citadel added at its printed cost.
fn build_dandy() -> Effect {
    entry("dandy", |_ctx| {
        let mut effects = summon_at(DANDY_LAD_INDEX, 1);
        effects.extend(add_card(ARCTIC_CITADEL_INDEX, false, None));
        effects
    })
}

/// Both at (0) (`costOverride`, R65).
fn build_dandy_before_5700() -> Effect {
    entry("dandy", |_ctx| {
        [DANDY_LAD_INDEX, ARCTIC_CITADEL_INDEX]
            .into_iter()
            .filter_map(|index| add_card(index, false, Some(CHAOS_STINKYSCAPE_COST)))
            .collect()
    })
}

/// 3. R1882001: picks (R60) of Quest or Wincon Field Spells (R1422) of every set, held included (R1420), per
///    R64, drawn only if they land (R129).
fn build_quests() -> Effect {
    entry("quests", |_ctx| {
        (0..CHAOS_STINKY_FIELD_SPELLS)
            .map(|_| {
                crate::effects::summon_random(json_as(json!({
                    "query": {
                        "type": "Field Spell",
                        "anyTags": [Tag::Quest, Tag::Wincon],
                        "set": CATALOG_SETS
                    }
                })))
            })
            .collect()
    })
}

/// 4. R1882002: one pick (R60) of an Acclaimed Unit to hand, then Replenish its printed cost (§6.3, R364),
///    none if burned. R673, R4845000: a Glitch refreshes its printed (0).
fn build_acclaimed() -> Effect {
    entry("acclaimed", |_ctx| {
        vec![Effect::new("callToChaosStinky:addAcclaimed", |ctx| {
            // R6369000: every set's, the pick preferring the format.
            let pool = crate::catalog::query_whole(&json_as(json!({
                "type": "Unit",
                "tags": [Tag::Acclaimed],
                "set": SET
            })));
            // R3563000: through the run's tally. R673, R4845000: may be Glitch.
            let Some(def) = crate::catalog::pick_generated_unique(
                ctx.sink.rng,
                &pool,
                Some(&*ctx.sink.state),
                &mut ctx.draw_tally,
            ) else {
                return;
            };
            let controller = ctx.controller;
            let before = ctx.state.players[controller].hand.len();
            let add = crate::effects::add_to_hand::add_to_hand(AddToHandArgs {
                def_id: Some(def.id.clone()),
                ..AddToHandArgs::default()
            });
            (add.apply)(ctx);
            if ctx.state.players[controller].hand.len() <= before {
                return;
            }
            let refresh = crate::effects::refresh_mana(json_as(json!({ "amount": query_cost(def) })));
            (refresh.apply)(ctx);
        })]
    })
}

/// 5. R1882003: enemy Units switched to Attack Position (R20: no exertion), then Frozen (§6.3, R1174000);
///    never a hero or a Unit Immune to Spells (R4599000).
fn build_freeze() -> Effect {
    entry("freeze", |_ctx| {
        vec![
            Effect::new("callToChaosStinky:toAttack", |ctx| {
                let enemy = opponent_of(ctx.controller);
                let units: Vec<CardInstance> = crate::zones::active_units_of(ctx.state, enemy)
                    .into_iter()
                    .cloned()
                    .collect();
                for unit in units {
                    // R4599000: Immune to Spells (§6.1, R4453000).
                    if crate::restrictions::unaffected_by(ctx, &unit) {
                        continue;
                    }
                    let _ = switch_position(
                        ctx,
                        &unit,
                        SwitchPositionOptions {
                            spend_exertion: Some(false),
                            to: Some(Position::Atk),
                        },
                    );
                }
            }),
            crate::effects::freeze_all(json_as(json!({ "side": "enemy" }))),
        ]
    })
}

/// 6. R5700057: independent picks (R60), each summoned per R64, drawn only into an open zone (R129).
fn build_humans() -> Effect {
    entry("humans", |_ctx| {
        (0..CHAOS_STINKY_HUMANS)
            .map(|_| {
                crate::effects::summon_random(json_as(json!({
                    "query": { "type": "Unit", "tags": [Tag::Human], "set": SET }
                })))
            })
            .collect()
    })
}

/// R1080: each empty unit zone of the caster's gets a Human Unit.
fn build_humans_before_5700() -> Effect {
    entry("humans", |_ctx| {
        vec![crate::effects::fill_board_random(json_as(json!({
            "query": { "tags": [Tag::Human], "set": SET }
        })))]
    })
}

/// 7. R963.
fn build_allure() -> Effect {
    entry("allure", |_ctx| vec![crate::effects::allure_enemy_units()])
}

/// R1882004: how many of entry 8's watchers `player` holds.
pub fn death_watches_held(state: &GameState, player: PlayerId) -> i32 {
    state.players[player]
        .mods
        .iter()
        .filter(|held| {
            matches!(
                &held.kind,
                ModifierKind::DeathWatch { resume, .. } if resume.hook == CHAOS_DEATH_WATCH_HOOK
            )
        })
        .count() as i32
}

/// R2176001: the death watch's casts for `player` this turn.
pub fn death_watch_casts_this_turn(state: &GameState, player: PlayerId) -> i32 {
    match state.players[player].death_watch_casts {
        Some(casts) if casts.turn == state.turn => casts.count,
        _ => 0,
    }
}

/// R1882004: after each Acclaimed death, as the dead card's controller: a base Call with no `self` (a new
/// chain, R28's cap), capped per turn (R2176001).
pub fn death_watch_step() -> Hook {
    hook(|ctx| {
        let player = ctx.controller;
        let count = death_watch_casts_this_turn(&*ctx.state, player);
        if count >= CHAOS_STINKY_DEATH_WATCH_CASTS_PER_TURN {
            return vec![];
        }
        // Rule 5 binds card files, not this step: it writes the count as it reads it, so the cast and its
        // deaths see it (R2176001).
        let turn = ctx.state.turn;
        ctx.state.players[player].death_watch_casts = Some(crate::state::DrawCount {
            turn,
            count: count + 1,
        });
        vec![cast_random_call_to_chaos()]
    })
}

/// 8. R1882004: a watcher of Acclaimed deaths, stacking to `CHAOS_STINKY_DEATH_WATCH_CAP`; at the cap,
///    none. R5700057: two Siva 1s first, the watcher `own`.
fn death_watch(own: bool) -> Effect {
    entry("deathWatch", move |ctx| {
        let mut effects = if own {
            summon_at(SIVA_INDEX, CHAOS_STINKY_SIVAS)
        } else {
            vec![]
        };
        if death_watches_held(ctx.state, ctx.controller) >= CHAOS_STINKY_DEATH_WATCH_CAP {
            return effects;
        }
        effects.push(Effect::new("callToChaosStinky:watchDeaths", move |ctx| {
            let mut data = indexmap::IndexMap::new();
            if own {
                data.insert(CHAOS_DEATH_WATCH_OWN_KEY.to_string(), json!(true));
            }
            let mut resume = delayed_resume(ctx, CHAOS_DEATH_WATCH_STEP, data, CHAOS_DEATH_WATCH_HOOK);
            resume.instance_id = None;
            let player = ctx.controller;
            let label = if own {
                CHAOS_DEATH_WATCH_LABEL
            } else {
                CHAOS_DEATH_WATCH_LABEL_BEFORE_5700
            };
            crate::modifiers::add_death_watch(ctx, player, Tag::Acclaimed, resume, label);
        }));
        effects
    })
}

fn build_death_watch() -> Effect {
    death_watch(true)
}

fn build_death_watch_before_5700() -> Effect {
    death_watch(false)
}

/// 9.
fn build_golem() -> Effect {
    entry("golem", |_ctx| summon_at(GOLEM_INDEX, 1))
}

/// §8.10 row 150's entries; each `label` is the printed clause (R436).
pub const CHAOS_STINKY_EFFECTS: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "ethics",
        group: ChaosGroup::Unique,
        label: "Add a Radiant Faction: ETHICS and a Radiant Faction: Vanguard Coalition to your hand",
        build: build_ethics,
    },
    ChaosEffectDef {
        name: "dandy",
        group: ChaosGroup::Unique,
        label: "Summon A Very Dandy Lad and add an Arctic Citadel to your hand",
        build: build_dandy,
    },
    ChaosEffectDef {
        name: "quests",
        group: ChaosGroup::Unique,
        label: "Summon 3 random Quest or Wincon Field Spells into your backrow",
        build: build_quests,
    },
    ChaosEffectDef {
        name: "acclaimed",
        group: ChaosGroup::Unique,
        label: "Add a random Acclaimed Stinkyscape Unit to your hand and replenish as much mana as it costs",
        build: build_acclaimed,
    },
    ChaosEffectDef {
        name: "freeze",
        group: ChaosGroup::Unique,
        label: "Switch every enemy Unit to Attack Position and Freeze them",
        build: build_freeze,
    },
    ChaosEffectDef {
        name: "humans",
        group: ChaosGroup::Unique,
        label: "Summon 5 random Human Stinkyscape Units",
        build: build_humans,
    },
    ChaosEffectDef {
        name: "allure",
        group: ChaosGroup::Unique,
        label: "Allure every enemy Unit",
        build: build_allure,
    },
    ChaosEffectDef {
        name: "deathWatch",
        group: ChaosGroup::More,
        label: "Summon two Siva 1; for the rest of the game, whenever an Acclaimed card you control dies, cast a random Call to Chaos",
        build: build_death_watch,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a Stinkyscape Golem",
        build: build_golem,
    },
    // 10. Core's recursion over every edition's casts (R28, R87, R452).
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];

/// R5700057, R767000: the entries before #5700.
pub const CHAOS_STINKY_EFFECTS_BEFORE_5700: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "ethics",
        group: ChaosGroup::Unique,
        label: "Add a Radiant Faction: ETHICS and a Radiant Faction: Vanguard Coalition to your hand",
        build: build_ethics,
    },
    ChaosEffectDef {
        name: "dandy",
        group: ChaosGroup::Unique,
        label: "Add A Very Dandy Lad and an Arctic Citadel to your hand, which cost (0)",
        build: build_dandy_before_5700,
    },
    ChaosEffectDef {
        name: "quests",
        group: ChaosGroup::Unique,
        label: "Summon 3 random Quest or Wincon Field Spells into your backrow",
        build: build_quests,
    },
    ChaosEffectDef {
        name: "acclaimed",
        group: ChaosGroup::Unique,
        label: "Add a random Acclaimed Stinkyscape Unit to your hand and replenish as much mana as it costs",
        build: build_acclaimed,
    },
    ChaosEffectDef {
        name: "freeze",
        group: ChaosGroup::Unique,
        label: "Switch every enemy Unit to Attack Position and Freeze them",
        build: build_freeze,
    },
    ChaosEffectDef {
        name: "humans",
        group: ChaosGroup::Unique,
        label: "Fill your board with random Human Stinkyscape Units",
        build: build_humans_before_5700,
    },
    ChaosEffectDef {
        name: "allure",
        group: ChaosGroup::Unique,
        label: "Allure every enemy Unit",
        build: build_allure,
    },
    ChaosEffectDef {
        name: "deathWatch",
        group: ChaosGroup::More,
        label: CHAOS_DEATH_WATCH_LABEL_BEFORE_5700,
        build: build_death_watch_before_5700,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a Stinkyscape Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];
