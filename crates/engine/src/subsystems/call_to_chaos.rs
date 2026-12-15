//! Call to Chaos (SPEC §8 #95, R28, R87, R423, R436).
//!
//! Base: one effect; Radiant: three different ones in list order (R423, as Classic+ #73), each reading the
//! board as it resolves (R58). The chain length rides the cast instance's `memory` (§10.1); `chaosRolled`
//! shows the roll first (R436). Numbers: `crate::config` (CLAUDE.md rule 9, SURFACE §6.4).

use serde_json::{Value, json};

use crate::catalog::CatalogQueryArgs;
use crate::config::{
    CALL_TO_CHAOS_CHAIN_CAP, CALL_TO_CHAOS_RADIANT_EFFECTS, CHAOS_ADDED_CARDS, CHAOS_BACKROW_CARDS,
    CHAOS_COST_DISCOUNT, CHAOS_HEAL, CHAOS_HEAL_BEFORE_5700, CHAOS_HEAL_BEFORE_7203, CHAOS_MANA,
    CHAOS_RUSH_TOKENS, CHAOS_RUSH_TOKENS_BEFORE_5700, CHAOS_RUSH_TOKENS_BEFORE_7203, CHAOS_UNIT_COST,
    CHAOS_UNIT_COUNT, DECK_SIZE,
};
use crate::prelude::json_as;
use crate::rng::Rng;
use crate::script::{Effect, EffectContext, EffectPart, EngineSink, Memo};
use crate::state::{CardInstance, new_instance};
use crate::wire::{GameEvent, Selection, SetName, Tag, Zone};

/// §5, §8 #95: the family's tag, the recursion's pool (§10.7).
pub const CHAOS_TAG: Tag = Tag::CallToChaos;
/// §7: #95's tokens by catalog index.
const RUSH_TOKEN_INDEX: &str = "T-rush";
const CHAOS_GOLEM_INDEX: &str = "95.1";
/// B2.2: their set (indices are per set).
const TOKEN_SET: SetName = SetName::Core;

/// §5.1: the backrow half of the catalog (§8).
fn chaos_backrow_query() -> Value {
    json!({ "type": ["Field Spell", "Trap", "Field Trap"] })
}

/// R28: this instance's place in the chain (the played #95 is 0), on its `memory` (§10.1).
pub const CHAOS_CHAIN_KEY: &str = "chaosChain";

pub fn chaos_chain_of(instance: Option<&CardInstance>) -> i32 {
    // Read defensively off JSON (SURFACE §4.4.10).
    let value = instance
        .and_then(|card| card.memory.get(CHAOS_CHAIN_KEY))
        .and_then(Value::as_f64);
    match value {
        Some(n) if n.is_finite() && n > 0.0 => n.trunc() as i32,
        _ => 0,
    }
}

/// R28: at the cap the recursion resolves into nothing.
pub fn chaos_chain_cap_reached(depth: i32) -> bool {
    depth >= CALL_TO_CHAOS_CHAIN_CAP
}

fn sink_of<'c>(ctx: &'c mut EffectContext<'_>) -> EngineSink<'c> {
    ctx.sink.reborrow()
}

/// §7: a token's def id.
fn token_def_id(index: &str) -> Option<String> {
    crate::catalog::def_id_by_index(TOKEN_SET, index)
}

fn chaos_kind(name: ChaosEffectName) -> &'static str {
    match name {
        ChaosEffectName::Units => "callToChaos:units",
        ChaosEffectName::Heal => "callToChaos:heal",
        ChaosEffectName::Draw => "callToChaos:draw",
        ChaosEffectName::Add => "callToChaos:add",
        ChaosEffectName::Radiant => "callToChaos:radiant",
        ChaosEffectName::Tokens => "callToChaos:tokens",
        ChaosEffectName::Discount => "callToChaos:discount",
        ChaosEffectName::Golem => "callToChaos:golem",
        ChaosEffectName::Backrow => "callToChaos:backrow",
        ChaosEffectName::Recast => "callToChaos:recast",
    }
}

/// One of the ten effects, built as it resolves, a part of its list (`resolve.lazyPart`): one that asks
/// pauses the rest (R113), as the partner waits for the recursion (R87).
fn chaos_effect(
    name: ChaosEffectName,
    build: impl Fn(&mut EffectContext<'_>) -> Vec<Effect> + Send + Sync + 'static,
) -> Effect {
    crate::resolve::lazy_part(chaos_kind(name), move |ctx, _memo| EffectPart {
        effects: build(ctx),
        memo: None,
    })
}

/// Aims a library effect at one card through a play's selections (R81), so `setCostMod` stays the only cost
/// writer.
fn on_instance(effect: Effect, instance_id: String) -> Effect {
    let kind = effect.kind;
    Effect::new(kind, move |ctx| {
        let selection = Selection::Instance {
            instance_id: instance_id.clone(),
        };
        let saved = std::mem::replace(&mut ctx.targets, vec![selection]);
        (effect.apply)(ctx);
        ctx.targets = saved;
    })
}

// The ten effects (§8 #95).

/// 1. Independent picks (R60; unique within the run, R3563000), placed per R64, each only with a zone (R129).
pub fn summon_random_three_cost_units() -> Effect {
    chaos_effect(ChaosEffectName::Units, |_ctx| {
        (0..CHAOS_UNIT_COUNT)
            .map(|_| {
                crate::effects::summon_random(json_as(json!({
                    "query": { "type": "Unit", "cost": CHAOS_UNIT_COST }
                })))
            })
            .collect()
    })
}

/// 2. Uncapped (§6.3): it may pass 30 health.
fn heal_hero_by(amount: i32) -> Effect {
    chaos_effect(ChaosEffectName::Heal, move |_ctx| {
        vec![crate::effects::heal(json_as(json!({
            "target": { "of": "selfHero" },
            "amount": amount
        })))]
    })
}

pub fn heal_hero() -> Effect {
    heal_hero_by(CHAOS_HEAL)
}

pub fn heal_hero_thirty() -> Effect {
    heal_hero_by(CHAOS_HEAL_BEFORE_5700)
}

pub fn heal_hero_before_7203() -> Effect {
    heal_hero_by(CHAOS_HEAL_BEFORE_7203)
}

/// 3. The count is fixed at the start (R58) against cast-on-draw; an empty library takes no fatigue (§2.4,
///    R3). R5700053: then a new deck of `DECK_SIZE` random Core cards, never this one (R387).
fn draw_library(refill: bool) -> Effect {
    chaos_effect(ChaosEffectName::Draw, move |ctx| {
        let count = ctx.sink.state.players[ctx.controller].library.len();
        let mut effects = vec![
            crate::effects::draw(json_as(json!({ "count": count }))),
            crate::effects::gain_mana(json_as(json!({ "amount": CHAOS_MANA }))),
        ];
        if refill {
            effects.push(crate::effects::shuffle_random::shuffle_random_from_catalog(
                json_as(json!({ "query": { "set": SetName::Core }, "count": DECK_SIZE })),
            ));
        }
        effects
    })
}

pub fn draw_library_gain_mana_and_refill() -> Effect {
    draw_library(true)
}

pub fn draw_library_and_gain_mana() -> Effect {
    draw_library(false)
}

/// 4. Three catalog picks (R60), no tokens or the generating card (§5.1), a 0 `costOverride` taken in hand
///    (R65), a full hand burning the rest (§2.4, R4).
pub fn add_random_zero_cost_cards() -> Effect {
    chaos_effect(ChaosEffectName::Add, |_ctx| {
        vec![crate::effects::add_random_from_catalog(json_as(json!({
            "count": CHAOS_ADDED_CARDS,
            "costOverride": 0
        })))]
    })
}

/// 5. Every card in hand now (§5.2; §6.3 Make Radiant).
pub fn make_hand_radiant() -> Effect {
    chaos_effect(ChaosEffectName::Radiant, |ctx| {
        ctx.sink.state.players[ctx.controller]
            .hand
            .iter()
            .map(|card| crate::effects::set_radiant(json_as(json!({ "instanceId": card.id }))))
            .collect()
    })
}

/// 6. The §7 Rush Token's Radiant face, one summon each (R64).
fn rush_tokens(count: i32) -> Effect {
    chaos_effect(ChaosEffectName::Tokens, move |_ctx| {
        let Some(def_id) = token_def_id(RUSH_TOKEN_INDEX) else {
            return vec![];
        };
        (0..count)
            .map(|_| crate::effects::summon(json_as(json!({ "defId": def_id, "radiant": true }))))
            .collect()
    })
}

pub fn summon_rush_tokens() -> Effect {
    rush_tokens(CHAOS_RUSH_TOKENS)
}

pub fn summon_rush_tokens_before_5700() -> Effect {
    rush_tokens(CHAOS_RUSH_TOKENS_BEFORE_5700)
}

pub fn summon_rush_tokens_before_7203() -> Effect {
    rush_tokens(CHAOS_RUSH_TOKENS_BEFORE_7203)
}

/// 7. Cards there as it resolves, each a travelling `costMod` (R78, R766).
pub fn discount_hand_and_library() -> Effect {
    chaos_effect(ChaosEffectName::Discount, |ctx| {
        let side = &ctx.sink.state.players[ctx.controller];
        let discount = crate::effects::set_cost_mod(json_as(json!({
            "target": { "of": "chosen" },
            "amount": -CHAOS_COST_DISCOUNT
        })));
        side.hand
            .iter()
            .chain(side.library.iter())
            .map(|card| on_instance(discount.clone(), card.id.clone()))
            .collect()
    })
}

/// 8. §7's 10/10 Chaos Golem (index 95.1), placed per R64.
pub fn summon_chaos_golem() -> Effect {
    chaos_effect(ChaosEffectName::Golem, |_ctx| {
        match token_def_id(CHAOS_GOLEM_INDEX) {
            None => vec![],
            Some(def_id) => vec![crate::effects::summon(json_as(json!({ "defId": def_id })))],
        }
    })
}

/// 9. Five backrow picks (R60; unique within the run, R3563000), Traps face-down, Field Spells public (§3.2,
///    R33), each only with a zone (R129).
pub fn summon_random_backrow() -> Effect {
    chaos_effect(ChaosEffectName::Backrow, |_ctx| {
        (0..CHAOS_BACKROW_CARDS)
            .map(|_| crate::effects::summon_random(json_as(json!({ "query": chaos_backrow_query() }))))
            .collect()
    })
}

/// 10. A Cast per R70 from every set's (R380), always *base* (R28); nothing at CALL_TO_CHAOS_CHAIN_CAP casts,
///     no re-roll (R87, R423). The cast card is real (R60), to the graveyard at §10.5 step 7.
pub fn cast_random_call_to_chaos() -> Effect {
    recast(false)
}

/// R3570005: `cast_random_call_to_chaos` minus the casting card's own definition (S+ #142), lest it loop
/// (R387); each cast counts toward R28's cap.
pub fn cast_random_other_call_to_chaos() -> Effect {
    recast(true)
}

fn recast(exclude_self: bool) -> Effect {
    Effect::new("callToChaos:recast", move |ctx| {
        let depth = chaos_chain_of(ctx.live_self());
        if chaos_chain_cap_reached(depth) {
            return;
        }

        let asked: CatalogQueryArgs = json_as(json!({ "tags": [CHAOS_TAG] }));
        let pool = if exclude_self {
            let own = ctx
                .live_self()
                .map(|card| card.def_id.clone())
                .or_else(|| ctx.def_id.clone());
            crate::catalog::query_whole(&crate::catalog::excluding_def_id(
                Some(&*ctx.sink.state),
                &asked,
                own.as_deref(),
            ))
        } else {
            crate::catalog::query_whole(&asked)
        };
        // R3563000: through the run's tally (`UNIQUE_RANDOM_DRAWS`). R6369000: preferring the format.
        let Some(def_id) =
            crate::catalog::pick_generated_unique(&mut *ctx.sink.rng, &pool, None, &mut ctx.draw_tally)
                .map(|def| def.id.clone())
        else {
            return;
        };

        let controller = ctx.controller;
        let mut card = new_instance(
            &mut *ctx.sink.state,
            &def_id,
            controller,
            Zone::Resolving { player: controller },
        );
        card.memory.insert(CHAOS_CHAIN_KEY.to_string(), json!(depth + 1));
        crate::generators::record_generator(ctx, &card);
        crate::resolve::cast_card(&mut sink_of(ctx), &card, crate::resolve::CastOptions::default());
    })
}

// The roll (§8 #95, R28, R423).

/// Core #95's entries by name; Classic+ #73 names its own.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum ChaosEffectName {
    Units,
    Heal,
    Draw,
    Add,
    Radiant,
    Tokens,
    Discount,
    Golem,
    Backrow,
    Recast,
}

impl ChaosEffectName {
    pub fn as_str(self) -> &'static str {
        match self {
            ChaosEffectName::Units => "units",
            ChaosEffectName::Heal => "heal",
            ChaosEffectName::Draw => "draw",
            ChaosEffectName::Add => "add",
            ChaosEffectName::Radiant => "radiant",
            ChaosEffectName::Tokens => "tokens",
            ChaosEffectName::Discount => "discount",
            ChaosEffectName::Golem => "golem",
            ChaosEffectName::Backrow => "backrow",
            ChaosEffectName::Recast => "recast",
        }
    }
}

/// R5698000: what an entry is, so every edition's statistics line up row for row: its Golem, its entry that
/// brings more Calls to Chaos later, its "Cast a random Call to Chaos", or one of its own (numbered in list order).
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum ChaosGroup {
    Golem,
    More,
    Other,
    Unique,
}

/// One list entry, plain data so a list is a `const` slice.
#[derive(Clone, Copy)]
pub struct ChaosEffectDef {
    /// Unique within its list: a paused roll's memo key.
    pub name: &'static str,
    /// R5698000: what the entry is, for the statistics.
    pub group: ChaosGroup,
    /// The printed clause `chaosRolled` names (R436).
    pub label: &'static str,
    pub build: fn() -> Effect,
}

impl std::fmt::Debug for ChaosEffectDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChaosEffectDef")
            .field("name", &self.name)
            .field("label", &self.label)
            .field("group", &self.group)
            .finish()
    }
}

/// R5698000: the Call to Chaos table `def_id`'s script rolls (`Script::chaos_table`), for its statistics' groups;
/// `None` for any other card.
pub fn chaos_table_of(def_id: &str) -> Option<&'static [ChaosEffectDef]> {
    crate::scripts::registered_entry(def_id).and_then(|scripts| scripts.base.chaos_table)
}

/// R28: the recursion (R423: rolled like any other).
pub const CHAOS_RECURSION: ChaosEffectName = ChaosEffectName::Recast;

/// §8 #95's effects in card order, `label` printed (R432's cost words, R373's "deck").
pub const CHAOS_EFFECTS: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "units",
        group: ChaosGroup::Unique,
        label: "Summon 3 random (3) Cost Units",
        build: summon_random_three_cost_units,
    },
    ChaosEffectDef {
        name: "heal",
        group: ChaosGroup::Unique,
        label: "Heal your hero 35",
        build: heal_hero,
    },
    ChaosEffectDef {
        name: "draw",
        group: ChaosGroup::Unique,
        label: "Draw your whole deck and gain 4 mana, then shuffle 25 random Core cards into your deck",
        build: draw_library_gain_mana_and_refill,
    },
    ChaosEffectDef {
        name: "add",
        group: ChaosGroup::Unique,
        label: "Add 3 random cards to your hand, which cost (0)",
        build: add_random_zero_cost_cards,
    },
    ChaosEffectDef {
        name: "radiant",
        group: ChaosGroup::Unique,
        label: "Make your hand Radiant",
        build: make_hand_radiant,
    },
    ChaosEffectDef {
        name: "tokens",
        group: ChaosGroup::Unique,
        label: "Summon 2 Radiant Rush Tokens",
        build: summon_rush_tokens,
    },
    ChaosEffectDef {
        name: "discount",
        group: ChaosGroup::Unique,
        label: "Cards in your hand and deck cost (2) less",
        build: discount_hand_and_library,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a Chaos Golem",
        build: summon_chaos_golem,
    },
    ChaosEffectDef {
        name: "backrow",
        group: ChaosGroup::Unique,
        label: "Summon 5 random Field Spells or Traps into your backrow, Traps face-down",
        build: summon_random_backrow,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];

/// R767000, R7203008: the entries before issue #7203, for `script_before_7203`'s replays.
pub const CHAOS_EFFECTS_BEFORE_7203: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "units",
        group: ChaosGroup::Unique,
        label: "Summon 3 random (3) Cost Units",
        build: summon_random_three_cost_units,
    },
    ChaosEffectDef {
        name: "heal",
        group: ChaosGroup::Unique,
        label: "Heal your hero 50",
        build: heal_hero_before_7203,
    },
    ChaosEffectDef {
        name: "draw",
        group: ChaosGroup::Unique,
        label: "Draw your whole deck and gain 4 mana, then shuffle 25 random Core cards into your deck",
        build: draw_library_gain_mana_and_refill,
    },
    ChaosEffectDef {
        name: "add",
        group: ChaosGroup::Unique,
        label: "Add 3 random cards to your hand, which cost (0)",
        build: add_random_zero_cost_cards,
    },
    ChaosEffectDef {
        name: "radiant",
        group: ChaosGroup::Unique,
        label: "Make your hand Radiant",
        build: make_hand_radiant,
    },
    ChaosEffectDef {
        name: "tokens",
        group: ChaosGroup::Unique,
        label: "Summon 3 Radiant Rush Tokens",
        build: summon_rush_tokens_before_7203,
    },
    ChaosEffectDef {
        name: "discount",
        group: ChaosGroup::Unique,
        label: "Cards in your hand and deck cost (2) less",
        build: discount_hand_and_library,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a Chaos Golem",
        build: summon_chaos_golem,
    },
    ChaosEffectDef {
        name: "backrow",
        group: ChaosGroup::Unique,
        label: "Summon 5 random Field Spells or Traps into your backrow, Traps face-down",
        build: summon_random_backrow,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];

/// R767000, R5700053: the entries before issue #5700, for `script_before_5700`'s replays.
pub const CHAOS_EFFECTS_BEFORE_5700: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "units",
        group: ChaosGroup::Unique,
        label: "Summon 3 random (3) Cost Units",
        build: summon_random_three_cost_units,
    },
    ChaosEffectDef {
        name: "heal",
        group: ChaosGroup::Unique,
        label: "Heal your hero 30",
        build: heal_hero_thirty,
    },
    ChaosEffectDef {
        name: "draw",
        group: ChaosGroup::Unique,
        label: "Draw your whole deck and gain 4 mana",
        build: draw_library_and_gain_mana,
    },
    ChaosEffectDef {
        name: "add",
        group: ChaosGroup::Unique,
        label: "Add 3 random cards to your hand, which cost (0)",
        build: add_random_zero_cost_cards,
    },
    ChaosEffectDef {
        name: "radiant",
        group: ChaosGroup::Unique,
        label: "Make your hand Radiant",
        build: make_hand_radiant,
    },
    ChaosEffectDef {
        name: "tokens",
        group: ChaosGroup::Unique,
        label: "Summon 5 Radiant Rush Tokens",
        build: summon_rush_tokens_before_5700,
    },
    ChaosEffectDef {
        name: "discount",
        group: ChaosGroup::Unique,
        label: "Cards in your hand and deck cost (2) less",
        build: discount_hand_and_library,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a Chaos Golem",
        build: summon_chaos_golem,
    },
    ChaosEffectDef {
        name: "backrow",
        group: ChaosGroup::Unique,
        label: "Summon 5 random Field Spells or Traps into your backrow, Traps face-down",
        build: summon_random_backrow,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];

/// R28, R423: one entry, or `CALL_TO_CHAOS_RADIANT_EFFECTS` *different* ones Radiant, in list order (R87),
/// from the edition's `table` (Core #95, Classic+ #73).
pub fn roll_chaos_effects(
    rng: &mut Rng,
    radiant: bool,
    table: Option<&[ChaosEffectDef]>,
) -> Vec<ChaosEffectDef> {
    let table = table.unwrap_or(CHAOS_EFFECTS);
    let wanted = if radiant { CALL_TO_CHAOS_RADIANT_EFFECTS } else { 1 };
    let count = (wanted.max(0) as usize).min(table.len());
    let mut left: Vec<ChaosEffectDef> = table.to_vec();
    let mut drawn: Vec<&'static str> = Vec::new();
    for _ in 0..count {
        let at = rng.int(left.len() as i32) as usize;
        if at < left.len() {
            let one = left.remove(at);
            drawn.push(one.name);
        }
    }
    // Names are unique within a list.
    table
        .iter()
        .filter(|effect| drawn.contains(&effect.name))
        .copied()
        .collect()
}

/// R436: tells both players the rolled labels in resolve order before any resolves (the card per R97).
/// R4707000: `roll` is the places and table size for the game record, `None` for a whole list.
pub(crate) fn announce_chaos(
    kind: &'static str,
    labels: Vec<String>,
    roll: Option<(Vec<i32>, i32)>,
) -> Effect {
    Effect::new(kind, move |ctx| {
        let (instance_id, def_id) = match ctx.live_self() {
            Some(card) => (card.id.clone(), card.def_id.clone()),
            None => (String::new(), ctx.def_id.clone().unwrap_or_default()),
        };
        let player = ctx.controller;
        let (indices, table_size) = match &roll {
            Some((indices, size)) => (Some(indices.clone()), Some(*size)),
            None => (None, None),
        };
        ctx.sink.events.push(GameEvent::ChaosRolled {
            player,
            instance_id,
            def_id,
            effects: labels.clone(),
            indices,
            table_size,
        });
    })
}

/// R4707000: an `i32`; no table outgrows it.
fn place(at: usize) -> i32 {
    i32::try_from(at).unwrap_or(i32::MAX)
}

/// `callToChaos(args)`: `radiant` defaults to the context's face, `table` to Core #95's.
#[derive(Clone, Copy, Debug, Default)]
pub struct CallToChaosArgs {
    pub radiant: Option<bool>,
    pub table: Option<&'static [ChaosEffectDef]>,
}

/// The whole card as one effect, #95's Cry (CLAUDE.md rule 5), rolling as it resolves so a replay stopped on
/// a prompt lines up (§10.7).
pub fn call_to_chaos(args: CallToChaosArgs) -> Effect {
    let table: &'static [ChaosEffectDef] = args.table.unwrap_or(CHAOS_EFFECTS);
    crate::resolve::lazy_part("callToChaos", move |ctx, memo| {
        // R87: a recursion cast can ask, so the roll is a part memoizing its names; the announcement heads
        // it, never repeating (R436).
        let kept = rolled_names(memo);
        let rolled: Vec<ChaosEffectDef> = match kept {
            None => {
                let radiant = args.radiant.unwrap_or(ctx.radiant);
                roll_chaos_effects(&mut *ctx.sink.rng, radiant, Some(table))
            }
            Some(names) => names
                .iter()
                .filter_map(|name| table.iter().find(|effect| effect.name == name.as_str()).copied())
                .collect(),
        };
        // R4707000: for the game record.
        let indices: Vec<i32> = rolled
            .iter()
            .filter_map(|chosen| table.iter().position(|effect| effect.name == chosen.name))
            .map(place)
            .collect();
        let mut effects = vec![announce_chaos(
            "callToChaos:announce",
            rolled.iter().map(|effect| effect.label.to_string()).collect(),
            Some((indices, place(table.len()))),
        )];
        effects.extend(rolled.iter().map(|chosen| (chosen.build)()));
        let names: Vec<&str> = rolled.iter().map(|chosen| chosen.name).collect();
        EffectPart {
            effects,
            memo: Some(json!(names)),
        }
    })
}

/// A paused roll, read defensively off JSON.
fn rolled_names(memo: &Memo) -> Option<Vec<String>> {
    let list = memo.as_ref()?.as_array()?;
    Some(
        list.iter()
            .filter_map(|name| name.as_str().map(str::to_string))
            .collect(),
    )
}
