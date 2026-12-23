//! Stinkyscape+ #142 Call to Chaos (Mindustrial-Swarm Edition) (SPEC §8.12 row 142, R28, R87, R423, R436,
//! R3570000–R3570005): its ten effects, which Core #95's `call_to_chaos.rs` rolls and resolves, each built as
//! it resolves (`lazy_part`, R87, R113).
//!
//! Entry 8 is the engine's own rest-of-game rule (R3570004), as S #150's death watcher is (R1882004), so the
//! table never leans on a card file; its per-turn cap terminates it.

use serde_json::{Value, json};

use crate::catalog::def_id_by_index;
use crate::config::{
    CHAOS_MS_CARD_COST, CHAOS_MS_GIGA_MIN_COST, CHAOS_MS_GIGA_UNITS, CHAOS_MS_LAUNCH_WATCH_ANSWERS_PER_TURN,
    CHAOS_MS_LAUNCH_WATCH_CAP, CHAOS_MS_PAPERCLIP_REPLENISH, CHAOS_MS_TERMINUS_REPLENISH,
    CHAOS_MS_UNIT_BUFFS, CHAOS_MS_UNIT_PRINTED_COST, CHAOS_MS_WEAPON_COST,
};
use crate::effects::delay::delayed_resume;
use crate::params::{param, param_or};
use crate::prelude::json_as;
use crate::script::{Effect, EffectContext, EffectPart, Hook, hook};
use crate::state::{DrawCount, GameState, ModifierKind};
use crate::subsystems::call_to_chaos::{
    ChaosEffectDef, ChaosGroup, cast_random_call_to_chaos, cast_random_other_call_to_chaos,
};
use crate::wire::{CATALOG_SETS, PlayerId, SetName, Tag};

/// §8.12's indices (B2.2).
const SET: SetName = SetName::StinkyscapePlus;
/// Entry 6.
const TOXOPID_INDEX: &str = "121";
/// Entry 9.
const MINDUSTRIAL_GOLEM_INDEX: &str = "142.1";
const SWARM_GOLEM_INDEX: &str = "142.2";

/// The card's declared numbers (`params` in `catalog.json`), read with `param` as the entry resolves (rule
/// 9).
const PAPERCLIP_COUNT_KEY: &str = "card";
const SWARM_COUNT_KEY: &str = "card2";
const JLOCKEED_COUNT_KEY: &str = "card3";
const TERMINUS_COUNT_KEY: &str = "card4";
const TOXIC_KEY: &str = "toxic";
const BURN_KEY: &str = "burn";
/// R4783032: declared since #4783; a definition through v0.6.13h declares neither and reads
/// `CHAOS_MS_TERMINUS_REPLENISH` and `CHAOS_MS_CARD_COST` (`param_or`, R2657006).
const TERMINUS_REPLENISH_KEY: &str = "replenish";
const TOXOPID_COST_KEY: &str = "toxopidCost";

/// R3570004: entry 8's hook; `work::script_step_for` answers it with `launch_watch_step`.
pub const CHAOS_MS_LAUNCH_WATCH_HOOK: &str = "@chaosMsLaunchWatch";
const CHAOS_MS_LAUNCH_WATCH_STEP: &str = "chaosMsLaunchWatch";
/// R169, R3570000: entry 8's clause and badge.
pub const CHAOS_MS_LAUNCH_WATCH_LABEL: &str = "For the rest of the game, when you launch a Starship, cast a random Call to Chaos and summon a random (2) Cost Weapon";

/// An effect's kind is a static name.
fn entry_kind(name: &str) -> &'static str {
    match name {
        "paperclips" => "callToChaosMindustrialSwarm:paperclips",
        "swarm" => "callToChaosMindustrialSwarm:swarm",
        "units" => "callToChaosMindustrialSwarm:units",
        "giga" => "callToChaosMindustrialSwarm:giga",
        "jlockeed" => "callToChaosMindustrialSwarm:jlockeed",
        "terminus" => "callToChaosMindustrialSwarm:terminus",
        "toxopid" => "callToChaosMindustrialSwarm:toxopid",
        "afflict" => "callToChaosMindustrialSwarm:afflict",
        "launchWatch" => "callToChaosMindustrialSwarm:launchWatch",
        "golems" => "callToChaosMindustrialSwarm:golems",
        "recast" => "callToChaosMindustrialSwarm:recast",
        _ => "callToChaosMindustrialSwarm",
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

/// R3570000: held sets included (R1420), as S #150's quest pool.
fn tag_pool(tag: Tag) -> Value {
    json!({ "tags": [tag], "set": CATALOG_SETS })
}

/// R8851000: Great Paperclip Theory I to III, entry 1's pool, in §5 index order.
pub const CHAOS_MS_PAPERCLIPS: [&str; 3] = ["stinkyscape-044", "stinkyscapeplus-132", "stinkyscapeplus-133"];

/// 1. R3570000: a full hand burns the rest (§2.4); then Refresh (§6.3, R364) regardless.
fn build_paperclips() -> Effect {
    entry("paperclips", |ctx| {
        vec![
            crate::effects::add_to_hand::add_random_from_catalog(json_as(json!({
                "query": json!({ "defId": CHAOS_MS_PAPERCLIPS, "set": CATALOG_SETS }),
                "count": param(&*ctx, PAPERCLIP_COUNT_KEY),
                "costOverride": CHAOS_MS_CARD_COST,
            }))),
            crate::effects::mana::refresh_mana(json_as(json!({ "amount": CHAOS_MS_PAPERCLIP_REPLENISH }))),
        ]
    })
}

/// 2. R3570000, R3570001: marked to enter evolved where their text prints an Evolve hook (R3536002).
fn build_swarm() -> Effect {
    entry("swarm", |ctx| {
        vec![crate::effects::add_to_hand::add_random_from_catalog(json_as(
            json!({
                "query": tag_pool(Tag::Swarm),
                "count": param(&*ctx, SWARM_COUNT_KEY),
                "costOverride": CHAOS_MS_CARD_COST,
                "entersEvolved": true,
            }),
        ))]
    })
}

/// 2. R7619004: since #7619, random (2) Cost Units of any set (R1420) costing (0), each Buffed (Upgraded,
///    R1320) twice once in hand; a card burned by a full hand (§2.4) is never Buffed.
fn build_units() -> Effect {
    entry("units", |ctx| {
        let count = param(&*ctx, SWARM_COUNT_KEY);
        vec![Effect::new("callToChaosMindustrialSwarm:buffAdded", move |ctx| {
            let player = ctx.controller;
            let before: Vec<String> = ctx.state.players[player]
                .hand
                .iter()
                .map(|card| card.id.clone())
                .collect();
            crate::resolve::apply_effects(
                &[crate::effects::add_to_hand::add_random_from_catalog(json_as(
                    json!({
                        "query": { "type": "Unit", "cost": CHAOS_MS_UNIT_PRINTED_COST, "set": CATALOG_SETS },
                        "count": count,
                        "costOverride": CHAOS_MS_CARD_COST,
                    }),
                ))],
                ctx,
            );
            let added: Vec<String> = ctx.state.players[player]
                .hand
                .iter()
                .filter(|card| !before.contains(&card.id))
                .map(|card| card.id.clone())
                .collect();
            let buffs: Vec<Effect> = added
                .into_iter()
                .map(|instance_id| {
                    crate::effects::tune::upgrade(crate::effects::tune::TuneArgs {
                        instance_id: Some(instance_id),
                        times: Some(CHAOS_MS_UNIT_BUFFS),
                        ..crate::effects::tune::TuneArgs::default()
                    })
                })
                .collect();
            crate::resolve::apply_effects(&buffs, ctx);
        })]
    })
}

/// 3. R3570000, R3570002: Radiant Units of any set (R380) summoned GIGA, drawn only when four open zones fit
///    one (R129, R3546000); since #5700 of a printed cost of at least `min_cost` (R5700056).
fn giga(min_cost: Option<i32>) -> Effect {
    entry("giga", move |_ctx| {
        (0..CHAOS_MS_GIGA_UNITS)
            .map(|_| {
                crate::effects::summon_random_with(json_as(json!({
                    "query": { "type": "Unit", "costRange": { "min": min_cost } },
                    "radiant": true,
                    "giga": true,
                })))
            })
            .collect()
    })
}

/// 4. R3570003: each Spell cast and each permanent summoned.
fn build_jlockeed() -> Effect {
    entry("jlockeed", |ctx| {
        (0..param(&*ctx, JLOCKEED_COUNT_KEY).max(0))
            .map(|_| crate::effects::cast::summon_or_cast_one_random(json_as(tag_pool(Tag::Jlockeed))))
            .collect()
    })
}

/// 5. R3570000: tokens included (the designer text names no printed set: SP5), at printed price, then Refresh
///    `replenish` (R4783032).
fn build_terminus() -> Effect {
    entry("terminus", |ctx| {
        let mut query = tag_pool(Tag::Terminus);
        query["withTokens"] = json!(true);
        let replenish = param_or(&*ctx, TERMINUS_REPLENISH_KEY, CHAOS_MS_TERMINUS_REPLENISH);
        vec![
            crate::effects::add_to_hand::add_random_from_catalog(json_as(json!({
                "query": query,
                "count": param(&*ctx, TERMINUS_COUNT_KEY),
            }))),
            crate::effects::mana::refresh_mana(json_as(json!({ "amount": replenish }))),
        ]
    })
}

/// 6. R3570000: at `toxopidCost` (R4783032); a full hand burns it (§2.4).
fn build_toxopid() -> Effect {
    entry("toxopid", |ctx| match def_id_by_index(SET, TOXOPID_INDEX) {
        None => vec![],
        Some(def_id) => vec![crate::effects::add_to_hand::add_to_hand(json_as(json!({
            "defId": def_id,
            "costOverride": param_or(&*ctx, TOXOPID_COST_KEY, CHAOS_MS_CARD_COST),
        })))],
    })
}

/// 7. R3570000: on every enemy Unit and their hero (R3540000).
fn build_afflict() -> Effect {
    entry("afflict", |ctx| {
        vec![
            crate::effects::toxic_all(json_as(json!({
                "amount": param(&*ctx, TOXIC_KEY),
                "side": "enemy",
                "heroes": true,
            }))),
            crate::effects::burn_all(json_as(json!({
                "amount": param(&*ctx, BURN_KEY),
                "side": "enemy",
                "heroes": true,
            }))),
        ]
    })
}

/// R3570004: how many of entry 8's watchers `player` holds.
pub fn launch_watches_held(state: &GameState, player: PlayerId) -> i32 {
    state.players[player]
        .mods
        .iter()
        .filter(|held| {
            matches!(
                &held.kind,
                ModifierKind::LaunchWatch { resume, .. } if resume.hook == CHAOS_MS_LAUNCH_WATCH_HOOK
            )
        })
        .count() as i32
}

/// R3570004: launches answered for `player` this turn.
pub fn launch_watch_answers_this_turn(state: &GameState, player: PlayerId) -> i32 {
    match state.players[player].launch_watch_casts {
        Some(casts) if casts.turn == state.turn => casts.count,
        _ => 0,
    }
}

/// R3570004: entry 8's step after each holder's Starship launch: a base Call to Chaos with no `self`, a new
/// chain (R28's cap), then a random Weapon (R129); capped per turn (R2176001's shape).
pub fn launch_watch_step() -> Hook {
    hook(|ctx| {
        let player = ctx.controller;
        let count = launch_watch_answers_this_turn(&*ctx.state, player);
        if count >= CHAOS_MS_LAUNCH_WATCH_ANSWERS_PER_TURN {
            return vec![];
        }
        // Rule 5 binds card files, not this step, so it writes the count as it reads it: the cast and every
        // launch it causes see this answer.
        let turn = ctx.state.turn;
        ctx.state.players[player].launch_watch_casts = Some(DrawCount {
            turn,
            count: count + 1,
        });
        vec![
            cast_random_call_to_chaos(),
            crate::effects::summon_random(json_as(json!({
                "query": { "tags": [Tag::Weapon], "cost": CHAOS_MS_WEAPON_COST, "set": CATALOG_SETS }
            }))),
        ]
    })
}

/// 8. R3570004: stacks to `CHAOS_MS_LAUNCH_WATCH_CAP`; at the cap, nothing.
fn build_launch_watch() -> Effect {
    entry("launchWatch", |ctx| {
        if launch_watches_held(ctx.state, ctx.controller) >= CHAOS_MS_LAUNCH_WATCH_CAP {
            return vec![];
        }
        vec![Effect::new("callToChaosMindustrialSwarm:watchLaunches", |ctx| {
            let mut resume = delayed_resume(
                ctx,
                CHAOS_MS_LAUNCH_WATCH_STEP,
                Default::default(),
                CHAOS_MS_LAUNCH_WATCH_HOOK,
            );
            resume.instance_id = None;
            let player = ctx.controller;
            crate::modifiers::add_launch_watch(ctx, player, resume, CHAOS_MS_LAUNCH_WATCH_LABEL);
        })]
    })
}

/// 9. Each placed per R64.
fn build_golems() -> Effect {
    entry("golems", |_ctx| {
        [MINDUSTRIAL_GOLEM_INDEX, SWARM_GOLEM_INDEX]
            .into_iter()
            .filter_map(|index| def_id_by_index(SET, index))
            .map(|def_id| crate::effects::summon::summon(json_as(json!({ "defId": def_id }))))
            .collect()
    })
}

fn build_giga() -> Effect {
    giga(Some(CHAOS_MS_GIGA_MIN_COST))
}

fn build_giga_before_5700() -> Effect {
    giga(None)
}

/// 10. R3570005: Core's recursion over every edition's casts (R28, R87), never drawing this card.
fn build_recast() -> Effect {
    cast_random_other_call_to_chaos()
}

/// §8.12 row 142's entries in print order; `chaosRolled` names each `label` to both players (R436), unchanged
/// by a tuned `param` (R3570000). Cut by #3996 (R3996200), #4154 (R4154303), #4783 (R4783032) and #5700
/// (R5700056), declared numbers a replay reads from its own catalog, but for #5700's GIGA cost.
pub const CHAOS_MS_EFFECTS: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "paperclips",
        group: ChaosGroup::Unique,
        label: "Add 1 random Great Paperclip Theory card to your hand, they cost (0), replenish 2 mana",
        build: build_paperclips,
    },
    ChaosEffectDef {
        name: "units",
        group: ChaosGroup::Unique,
        label: "Add 3 random (2) Cost Units to your hand, Buff them twice, they cost (0)",
        build: build_units,
    },
    ChaosEffectDef {
        name: "giga",
        group: ChaosGroup::Unique,
        label: "Summon two random Radiant Units that cost (3) or more, make them GIGA",
        build: build_giga,
    },
    ChaosEffectDef {
        name: "jlockeed",
        group: ChaosGroup::Unique,
        label: "Summon or cast 3 random Jlockeed cards",
        build: build_jlockeed,
    },
    ChaosEffectDef {
        name: "terminus",
        group: ChaosGroup::Unique,
        label: "Add 2 random Terminus cards to your hand, replenish 3 mana",
        build: build_terminus,
    },
    ChaosEffectDef {
        name: "toxopid",
        group: ChaosGroup::Unique,
        label: "Add the Toxopid to your hand, it costs (2)",
        build: build_toxopid,
    },
    ChaosEffectDef {
        name: "afflict",
        group: ChaosGroup::Unique,
        label: "Toxic 3 and Burn 1 all enemies",
        build: build_afflict,
    },
    ChaosEffectDef {
        name: "launchWatch",
        group: ChaosGroup::More,
        label: CHAOS_MS_LAUNCH_WATCH_LABEL,
        build: build_launch_watch,
    },
    ChaosEffectDef {
        name: "golems",
        group: ChaosGroup::Golem,
        label: "Summon a Mindustrial Golem and a Swarm Golem",
        build: build_golems,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: build_recast,
    },
];

/// R767000, R7619004: the table before #7619, whose entry 2 added Evolved Swarm cards.
pub const CHAOS_MS_EFFECTS_BEFORE_7619: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "paperclips",
        group: ChaosGroup::Unique,
        label: "Add 1 random Paperclip card to your hand, they cost (0), replenish 2 mana",
        build: build_paperclips,
    },
    ChaosEffectDef {
        name: "swarm",
        group: ChaosGroup::Unique,
        label: "Add 3 random Evolved Swarm cards to your hand, they cost (0)",
        build: build_swarm,
    },
    ChaosEffectDef {
        name: "giga",
        group: ChaosGroup::Unique,
        label: "Summon two random Radiant Units that cost (3) or more, make them GIGA",
        build: build_giga,
    },
    ChaosEffectDef {
        name: "jlockeed",
        group: ChaosGroup::Unique,
        label: "Summon or cast 3 random Jlockeed cards",
        build: build_jlockeed,
    },
    ChaosEffectDef {
        name: "terminus",
        group: ChaosGroup::Unique,
        label: "Add 2 random Terminus cards to your hand, replenish 3 mana",
        build: build_terminus,
    },
    ChaosEffectDef {
        name: "toxopid",
        group: ChaosGroup::Unique,
        label: "Add the Toxopid to your hand, it costs (2)",
        build: build_toxopid,
    },
    ChaosEffectDef {
        name: "afflict",
        group: ChaosGroup::Unique,
        label: "Toxic 3 and Burn 1 all enemies",
        build: build_afflict,
    },
    ChaosEffectDef {
        name: "launchWatch",
        group: ChaosGroup::More,
        label: CHAOS_MS_LAUNCH_WATCH_LABEL,
        build: build_launch_watch,
    },
    ChaosEffectDef {
        name: "golems",
        group: ChaosGroup::Golem,
        label: "Summon a Mindustrial Golem and a Swarm Golem",
        build: build_golems,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: build_recast,
    },
];

/// R5700056, R767000: the entries before issue #5700, for `script_before_5700`'s replays.
pub const CHAOS_MS_EFFECTS_BEFORE_5700: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "paperclips",
        group: ChaosGroup::Unique,
        label: "Add 2 random Paperclip cards to your hand, they cost (0), replenish 2 mana",
        build: build_paperclips,
    },
    ChaosEffectDef {
        name: "swarm",
        group: ChaosGroup::Unique,
        label: "Add 2 random Evolved Swarm cards to your hand, they cost (0)",
        build: build_swarm,
    },
    ChaosEffectDef {
        name: "giga",
        group: ChaosGroup::Unique,
        label: "Summon two random Radiant Units, make them GIGA",
        build: build_giga_before_5700,
    },
    ChaosEffectDef {
        name: "jlockeed",
        group: ChaosGroup::Unique,
        label: "Summon or cast 3 random Jlockeed cards",
        build: build_jlockeed,
    },
    ChaosEffectDef {
        name: "terminus",
        group: ChaosGroup::Unique,
        label: "Add 2 random Terminus cards to your hand, replenish 3 mana",
        build: build_terminus,
    },
    ChaosEffectDef {
        name: "toxopid",
        group: ChaosGroup::Unique,
        label: "Add the Toxopid to your hand, it costs (2)",
        build: build_toxopid,
    },
    ChaosEffectDef {
        name: "afflict",
        group: ChaosGroup::Unique,
        label: "Toxic 3 and Burn 1 all enemies",
        build: build_afflict,
    },
    ChaosEffectDef {
        name: "launchWatch",
        group: ChaosGroup::More,
        label: CHAOS_MS_LAUNCH_WATCH_LABEL,
        build: build_launch_watch,
    },
    ChaosEffectDef {
        name: "golems",
        group: ChaosGroup::Golem,
        label: "Summon a Mindustrial Golem and a Swarm Golem",
        build: build_golems,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: build_recast,
    },
];
