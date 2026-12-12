//! Training Grounds #39 Call to Chaos (SPEC §8.11 row 39, R28, R87, R423, R436, R2200000–R2200004, R3135000):
//! its ten effects, which Core #95's `call_to_chaos.rs` rolls and resolves, each built as it resolves
//! (`lazy_part`, R87, R113). `CHAOS_TG_EFFECTS_V0_6_6H`, `_BEFORE_5347` and `_BEFORE_5700` are the tables
//! before #4154 (R4154304), #5347 and #5700 (R5700055), for the kept scripts' replays (R767000).

use indexmap::IndexMap;
use serde_json::{Value, json};

use crate::config::{
    CHAOS_TG_ALTERNATE_CAP, CHAOS_TG_ARMY_TOKENS, CHAOS_TG_ARMY_TOKENS_BEFORE_5700,
    CHAOS_TG_ARMY_TOKENS_V0_6_6H, CHAOS_TG_CARD_COST, CHAOS_TG_CARDS, CHAOS_TG_CARDS_MANA,
    CHAOS_TG_CARDS_V0_6_6H, CHAOS_TG_DRAW, CHAOS_TG_EVERY, CHAOS_TG_MANA, CHAOS_TG_MANA_BEFORE_5347,
    CHAOS_TG_MANA_V0_6_6H, CHAOS_TG_PERMANENTS, CHAOS_TG_PERMANENTS_BEFORE_5347, CHAOS_TG_PERMANENTS_V0_6_6H,
    CHAOS_TG_RADIANT_CARDS, CHAOS_TG_RADIANT_MANA, CHAOS_TG_REFRESH, CHAOS_TG_REFRESH_V0_6_6H,
    CHAOS_TG_RUSH_TOKENS, CHAOS_TG_RUSH_TOKENS_V0_6_6H,
};
use crate::effects::add_to_hand::AddToHandArgs;
use crate::effects::delay::ForRestOfGameArgs;
use crate::prelude::json_as;
use crate::query::room_in;
use crate::script::{Effect, EffectContext, EffectPart, Hook, hook};
use crate::state::{GameState, ModifierKind};
use crate::subsystems::call_to_chaos::{CHAOS_TAG, ChaosEffectDef, ChaosGroup, cast_random_call_to_chaos};
use crate::wire::{PlayerId, SetName};
use crate::zones::OffFieldZone;

/// R2200000: the set's non-token cards, held or shipped (R2194001).
const TG_SET: &str = "Training Grounds";
/// §7: the cards this edition makes.
const RUSH_TOKEN_INDEX: &str = "T-rush";
const DESIGN_INDEX: &str = "40";
const GOLEM_INDEX: &str = "39.1";

/// R2200002, R3135000, R458: entry 9's hook; `work::script_step_for` answers it with `alternate_step`.
pub const CHAOS_TG_ALTERNATE_HOOK: &str = "@chaosTgAlternate";
const CHAOS_TG_ALTERNATE_STEP: &str = "chaosTgAlternate";
/// Entry 9's data: the caster's `turns_started` when made, and whether its Calls are Radiant (R5700055).
const FROM_KEY: &str = "fromTurn";
const RADIANT_KEY: &str = "radiant";
/// R169, R3135000: entry 9's clause and badge.
pub const CHAOS_TG_ALTERNATE_LABEL: &str = "At the start of every turn of yours for the rest of the game, add a random Radiant Call to Chaos to your hand";
/// R5700055: entry 9's clause before #5700, its Calls base.
pub const CHAOS_TG_ALTERNATE_LABEL_BEFORE_5700: &str =
    "At the start of every turn of yours for the rest of the game, add a random Call to Chaos to your hand";

/// An effect's kind is a static name.
fn entry_kind(name: &str) -> &'static str {
    match name {
        "fortify" => "callToChaosTrainingGrounds:fortify",
        "designs" => "callToChaosTrainingGrounds:designs",
        "cards" => "callToChaosTrainingGrounds:cards",
        "mana" => "callToChaosTrainingGrounds:mana",
        "permanents" => "callToChaosTrainingGrounds:permanents",
        "radiant" => "callToChaosTrainingGrounds:radiant",
        "army" => "callToChaosTrainingGrounds:army",
        "golem" => "callToChaosTrainingGrounds:golem",
        "alternate" => "callToChaosTrainingGrounds:alternate",
        _ => "callToChaosTrainingGrounds",
    }
}

/// Kept by name across a pause like Core's (R87).
fn entry(
    name: &'static str,
    build: impl Fn(&mut EffectContext<'_>) -> Vec<Effect> + Send + Sync + 'static,
) -> Effect {
    crate::resolve::lazy_part(entry_kind(name), move |ctx, _memo| EffectPart {
        effects: build(ctx),
        memo: None,
    })
}

fn def_id_of(set: SetName, index: &str) -> Option<String> {
    crate::catalog::def_id_by_index(set, index)
}

/// Placed per R64; a full row takes fewer.
fn summon_many(set: SetName, index: &str, count: i32) -> Vec<Effect> {
    let Some(def_id) = def_id_of(set, index) else {
        return vec![];
    };
    (0..count)
        .map(|_| crate::effects::summon::summon(json_as(json!({ "defId": def_id }))))
        .collect()
}

/// Entries 3 and 6 (R3135000): independent picks (R60), never this card (R387); a full hand burns the rest
/// (§2.4). Then the mana (§2.3, past max), whatever the hand took.
fn add_cards(name: &'static str, count: i32, radiant: bool, mana: i32) -> Effect {
    entry(name, move |_ctx| {
        vec![
            crate::effects::add_to_hand::add_random_from_catalog(json_as(json!({
                "query": { "set": TG_SET },
                "count": count,
                "radiant": radiant,
                "costOverride": CHAOS_TG_CARD_COST,
            }))),
            crate::effects::gain_mana(json_as(json!({ "amount": mana }))),
        ]
    })
}

/// R2200002, R2200004, R3135000: one random shipped Call to Chaos (R380, R1420), this one once its set ships
/// (R387), at its printed price; a full hand burns it (§2.4). R673, R4845000: it may be Glitch.
fn add_random_call(radiant: bool) -> Effect {
    Effect::new("callToChaosTrainingGrounds:addCall", move |ctx| {
        // R6369000: every set's, the pick preferring the format.
        let pool = crate::catalog::query_whole(&json_as(json!({ "tags": [CHAOS_TAG] })));
        // R3563000: drawn through the run's tally. R673, R4845000: Glitch odds are `catalog::GlitchOdds`.
        let Some(def_id) = crate::catalog::pick_generated_unique(
            &mut *ctx.sink.rng,
            &pool,
            Some(&*ctx.sink.state),
            &mut ctx.draw_tally,
        )
        .map(|def| def.id.clone()) else {
            return;
        };
        let add = crate::effects::add_to_hand::add_to_hand(AddToHandArgs {
            def_id: Some(def_id),
            radiant: Some(radiant),
            ..AddToHandArgs::default()
        });
        (add.apply)(ctx);
    })
}

/// R2200002: how many of entry 9's effects `player` holds.
pub fn alternate_effects_held(state: &GameState, player: PlayerId) -> i32 {
    state.players[player]
        .mods
        .iter()
        .filter(|held| {
            matches!(
                &held.kind,
                ModifierKind::StartOfTurnEffect { resume, .. } if resume.hook == CHAOS_TG_ALTERNATE_HOOK
            )
        })
        .count() as i32
}

/// R2200002, R3135000: entry 9's step, adding when the turns begun since it was made are a positive multiple
/// of `CHAOS_TG_EVERY` (the resolving turn not counted; extra turns, R846).
#[expect(
    clippy::modulo_one,
    reason = "CHAOS_TG_EVERY is the designer's tunable and 1 now: the turns between two adds"
)]
pub fn alternate_step() -> Hook {
    hook(|ctx| {
        let now = ctx.state.players[ctx.controller].turns_started;
        let from = ctx
            .data
            .get(FROM_KEY)
            .and_then(Value::as_i64)
            .map_or(now, |from| from as i32);
        let since = now - from;
        if since > 0 && since % CHAOS_TG_EVERY == 0 {
            vec![add_random_call(ctx.data.get(RADIANT_KEY) == Some(&json!(true)))]
        } else {
            vec![]
        }
    })
}

/// 1. R2200001, R4154304: Rush Tokens (§7), then Taunt and Divine Shield for the caster's Units on the field,
///    in hand and deck (C+ #40's scope); hidden ones change silently (R440).
fn fortify(tokens: i32) -> Effect {
    entry("fortify", move |_ctx| {
        let scope = json!({
            "side": "self",
            "zones": ["field", "hand", "library"],
            "rows": ["units"],
            "types": ["Unit"],
        });
        let mut effects = summon_many(SetName::Core, RUSH_TOKEN_INDEX, tokens);
        for kind in ["Taunt", "Divine Shield"] {
            effects.push(crate::effects::grant_keyword_cards(json_as(
                json!({ "scope": scope, "keyword": { "kind": kind } }),
            )));
        }
        effects
    })
}

/// 2. R2200001, R4154304: Designs (#40) to a full hand (S #88's fill), then §6.3 Replenish (R364, R3135000).
fn designs(refresh: i32) -> Effect {
    entry("designs", move |ctx| {
        let room = room_in(ctx.state, ctx.controller, OffFieldZone::Hand);
        let mut effects: Vec<Effect> = match def_id_of(SetName::TrainingGrounds, DESIGN_INDEX) {
            None => vec![],
            Some(def_id) => (0..room)
                .map(|_| crate::effects::add_to_hand::add_to_hand(json_as(json!({ "defId": def_id }))))
                .collect(),
        };
        effects.push(crate::effects::mana::refresh_mana(json_as(
            json!({ "amount": refresh }),
        )));
        effects
    })
}

/// 4. Temporary mana past max (§2.3), then two draws (R3135000, R4154304).
fn mana_entry(gain: i32) -> Effect {
    entry("mana", move |_ctx| {
        vec![
            crate::effects::gain_mana(json_as(json!({ "amount": gain }))),
            crate::effects::draw(json_as(json!({ "count": CHAOS_TG_DRAW }))),
        ]
    })
}

/// 5. R2200000, R3135000, R4154304: independent picks (R60) of the set's permanents, summoned by type (Traps
///    face-down, §3.2) with no Cry or Tribute (R1), drawn only into an open zone (R129).
fn permanents(count: i32) -> Effect {
    entry("permanents", move |_ctx| {
        (0..count)
            .map(|_| {
                crate::effects::summon_random(json_as(json!({
                    "query": {
                        "set": TG_SET,
                        "type": ["Unit", "Field Spell", "Trap", "Field Trap"]
                    }
                })))
            })
            .collect()
    })
}

/// 6. R2200000, R3135000.
fn build_radiant() -> Effect {
    add_cards("radiant", CHAOS_TG_RADIANT_CARDS, true, CHAOS_TG_RADIANT_MANA)
}

/// 7. R2200003, R3135000, R4154304: Rush Tokens, then a `unitsHaveKeyword` modifier on the caster per
///    keyword (R1859007), so later Units have them too; Trample until #5700 (R5700055).
fn army(tokens: i32, kinds: &'static [&'static str]) -> Effect {
    entry("army", move |_ctx| {
        let mut effects = summon_many(SetName::Core, RUSH_TOKEN_INDEX, tokens);
        for kind in kinds {
            effects.push(crate::effects::player_mods::give_units_keyword(json_as(
                json!({ "keyword": { "kind": kind } }),
            )));
        }
        effects
    })
}

/// 8. The Golem token (#39.1), per R64.
fn build_golem() -> Effect {
    entry("golem", |_ctx| {
        summon_many(SetName::TrainingGrounds, GOLEM_INDEX, 1)
    })
}

/// 9. R2200002, R3135000: a rest-of-game Call each turn of the caster's, none now, stacking to
///    `CHAOS_TG_ALTERNATE_CAP`; at the cap it is nothing, no re-roll (R87's shape, as R1241).
fn alternate(radiant: bool) -> Effect {
    entry("alternate", move |ctx| {
        if alternate_effects_held(ctx.state, ctx.controller) >= CHAOS_TG_ALTERNATE_CAP {
            return vec![];
        }
        let mut data = IndexMap::new();
        data.insert(
            FROM_KEY.to_string(),
            json!(ctx.state.players[ctx.controller].turns_started),
        );
        if radiant {
            data.insert(RADIANT_KEY.to_string(), json!(true));
        }
        let label = if radiant {
            CHAOS_TG_ALTERNATE_LABEL
        } else {
            CHAOS_TG_ALTERNATE_LABEL_BEFORE_5700
        };
        vec![crate::effects::delay::for_rest_of_game(ForRestOfGameArgs {
            step: CHAOS_TG_ALTERNATE_STEP.into(),
            label: label.into(),
            hook: Some(CHAOS_TG_ALTERNATE_HOOK.into()),
            data: Some(data),
            player: None,
            at_end: None,
        })]
    })
}

// Issue #4154's cut entries, over today's and v0.6.6h's numbers (R4154304).

fn build_fortify() -> Effect {
    fortify(CHAOS_TG_RUSH_TOKENS)
}

fn build_fortify_v0_6_6h() -> Effect {
    fortify(CHAOS_TG_RUSH_TOKENS_V0_6_6H)
}

fn build_designs() -> Effect {
    designs(CHAOS_TG_REFRESH)
}

fn build_designs_v0_6_6h() -> Effect {
    designs(CHAOS_TG_REFRESH_V0_6_6H)
}

/// 3. R2200000, R3135000, R4154304.
fn build_cards() -> Effect {
    add_cards("cards", CHAOS_TG_CARDS, false, CHAOS_TG_CARDS_MANA)
}

fn build_cards_v0_6_6h() -> Effect {
    add_cards("cards", CHAOS_TG_CARDS_V0_6_6H, false, CHAOS_TG_CARDS_MANA)
}

fn build_mana() -> Effect {
    mana_entry(CHAOS_TG_MANA)
}

fn build_mana_before_5347() -> Effect {
    mana_entry(CHAOS_TG_MANA_BEFORE_5347)
}

fn build_mana_v0_6_6h() -> Effect {
    mana_entry(CHAOS_TG_MANA_V0_6_6H)
}

fn build_permanents() -> Effect {
    permanents(CHAOS_TG_PERMANENTS)
}

fn build_permanents_before_5347() -> Effect {
    permanents(CHAOS_TG_PERMANENTS_BEFORE_5347)
}

fn build_permanents_v0_6_6h() -> Effect {
    permanents(CHAOS_TG_PERMANENTS_V0_6_6H)
}

const ARMY_BEFORE_5700: &[&str] = &["Rush", "Trample", "Pierce"];

fn build_army() -> Effect {
    army(CHAOS_TG_ARMY_TOKENS, &["Rush", "Pierce"])
}

fn build_army_before_5700() -> Effect {
    army(CHAOS_TG_ARMY_TOKENS_BEFORE_5700, ARMY_BEFORE_5700)
}

fn build_army_v0_6_6h() -> Effect {
    army(CHAOS_TG_ARMY_TOKENS_V0_6_6H, ARMY_BEFORE_5700)
}

fn build_alternate() -> Effect {
    alternate(true)
}

fn build_alternate_before_5700() -> Effect {
    alternate(false)
}

/// §8.11 row 39's entries in print order; each `label` is what `chaosRolled` names to both players (R436).
/// Cut by issues #4154 (R4154304), #5347 (R5347013) and #5700 (R5700055).
pub const CHAOS_TG_EFFECTS: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "fortify",
        group: ChaosGroup::Unique,
        label: "Summon 2 Rush Tokens, then give your Units on the field, in your hand and in your deck Taunt and Divine Shield",
        build: build_fortify,
    },
    ChaosEffectDef {
        name: "designs",
        group: ChaosGroup::Unique,
        label: "Fill your hand with Goetzmann Game Designs and replenish 2 mana",
        build: build_designs,
    },
    ChaosEffectDef {
        name: "cards",
        group: ChaosGroup::Unique,
        label: "Add 3 random Training Grounds cards to your hand, which cost (1), and gain 2 mana",
        build: build_cards,
    },
    ChaosEffectDef {
        name: "mana",
        group: ChaosGroup::Unique,
        label: "Gain 4 mana and draw 2 cards",
        build: build_mana,
    },
    ChaosEffectDef {
        name: "permanents",
        group: ChaosGroup::Unique,
        label: "Summon 3 random Training Grounds permanents",
        build: build_permanents,
    },
    ChaosEffectDef {
        name: "radiant",
        group: ChaosGroup::Unique,
        label: "Add 2 random Radiant Training Grounds cards to your hand, which cost (1), and gain 1 mana",
        build: build_radiant,
    },
    ChaosEffectDef {
        name: "army",
        group: ChaosGroup::Unique,
        label: "Summon 3 Rush Tokens, and for the rest of the game your Units have Rush and Pierce",
        build: build_army,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a Training-Grounds Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "alternate",
        group: ChaosGroup::More,
        label: CHAOS_TG_ALTERNATE_LABEL,
        build: build_alternate,
    },
    // 10. Core's recursion, counting every edition's casts (R28, R87).
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];

/// R5700055, R767000: the entries before issue #5700, for `script_before_5700`'s replays.
pub const CHAOS_TG_EFFECTS_BEFORE_5700: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "fortify",
        group: ChaosGroup::Unique,
        label: "Summon 2 Rush Tokens, then give your Units on the field, in your hand and in your deck Taunt and Divine Shield",
        build: build_fortify,
    },
    ChaosEffectDef {
        name: "designs",
        group: ChaosGroup::Unique,
        label: "Fill your hand with Goetzmann Game Designs and replenish 2 mana",
        build: build_designs,
    },
    ChaosEffectDef {
        name: "cards",
        group: ChaosGroup::Unique,
        label: "Add 3 random Training Grounds cards to your hand, which cost (1), and gain 2 mana",
        build: build_cards,
    },
    ChaosEffectDef {
        name: "mana",
        group: ChaosGroup::Unique,
        label: "Gain 4 mana and draw 2 cards",
        build: build_mana,
    },
    ChaosEffectDef {
        name: "permanents",
        group: ChaosGroup::Unique,
        label: "Summon 3 random Training Grounds permanents",
        build: build_permanents,
    },
    ChaosEffectDef {
        name: "radiant",
        group: ChaosGroup::Unique,
        label: "Add 2 random Radiant Training Grounds cards to your hand, which cost (1), and gain 1 mana",
        build: build_radiant,
    },
    ChaosEffectDef {
        name: "army",
        group: ChaosGroup::Unique,
        label: "Summon 2 Rush Tokens, and for the rest of the game your Units have Rush, Trample and Pierce",
        build: build_army_before_5700,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a Training-Grounds Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "alternate",
        group: ChaosGroup::More,
        label: CHAOS_TG_ALTERNATE_LABEL_BEFORE_5700,
        build: build_alternate_before_5700,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];

/// R5347013, R767000: §8.11 row 39's entries before issue #5347, over the `_BEFORE_5347` numbers, for
/// `script_kept_5347`'s replays.
pub const CHAOS_TG_EFFECTS_BEFORE_5347: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "fortify",
        group: ChaosGroup::Unique,
        label: "Summon 2 Rush Tokens, then give your Units on the field, in your hand and in your deck Taunt and Divine Shield",
        build: build_fortify,
    },
    ChaosEffectDef {
        name: "designs",
        group: ChaosGroup::Unique,
        label: "Fill your hand with Goetzmann Game Designs and replenish 2 mana",
        build: build_designs,
    },
    ChaosEffectDef {
        name: "cards",
        group: ChaosGroup::Unique,
        label: "Add 3 random Training Grounds cards to your hand, which cost (1), and gain 2 mana",
        build: build_cards,
    },
    ChaosEffectDef {
        name: "mana",
        group: ChaosGroup::Unique,
        label: "Gain 5 mana and draw 2 cards",
        build: build_mana_before_5347,
    },
    ChaosEffectDef {
        name: "permanents",
        group: ChaosGroup::Unique,
        label: "Summon 4 random Training Grounds permanents",
        build: build_permanents_before_5347,
    },
    ChaosEffectDef {
        name: "radiant",
        group: ChaosGroup::Unique,
        label: "Add 2 random Radiant Training Grounds cards to your hand, which cost (1), and gain 1 mana",
        build: build_radiant,
    },
    ChaosEffectDef {
        name: "army",
        group: ChaosGroup::Unique,
        label: "Summon 2 Rush Tokens, and for the rest of the game your Units have Rush, Trample and Pierce",
        build: build_army_before_5700,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a Training-Grounds Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "alternate",
        group: ChaosGroup::More,
        label: CHAOS_TG_ALTERNATE_LABEL_BEFORE_5700,
        build: build_alternate_before_5700,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];

/// R4154304, R767000: §8.11 row 39's entries through v0.6.6h, over the `_V0_6_6H` numbers, for
/// `script_v0_6_6h`'s replays.
pub const CHAOS_TG_EFFECTS_V0_6_6H: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "fortify",
        group: ChaosGroup::Unique,
        label: "Summon 3 Rush Tokens, then give your Units on the field, in your hand and in your deck Taunt and Divine Shield",
        build: build_fortify_v0_6_6h,
    },
    ChaosEffectDef {
        name: "designs",
        group: ChaosGroup::Unique,
        label: "Fill your hand with Goetzmann Game Designs and replenish 3 mana",
        build: build_designs_v0_6_6h,
    },
    ChaosEffectDef {
        name: "cards",
        group: ChaosGroup::Unique,
        label: "Add 4 random Training Grounds cards to your hand, which cost (1), and gain 2 mana",
        build: build_cards_v0_6_6h,
    },
    ChaosEffectDef {
        name: "mana",
        group: ChaosGroup::Unique,
        label: "Gain 6 mana and draw 2 cards",
        build: build_mana_v0_6_6h,
    },
    ChaosEffectDef {
        name: "permanents",
        group: ChaosGroup::Unique,
        label: "Summon 5 random Training Grounds permanents",
        build: build_permanents_v0_6_6h,
    },
    ChaosEffectDef {
        name: "radiant",
        group: ChaosGroup::Unique,
        label: "Add 2 random Radiant Training Grounds cards to your hand, which cost (1), and gain 1 mana",
        build: build_radiant,
    },
    ChaosEffectDef {
        name: "army",
        group: ChaosGroup::Unique,
        label: "Summon 3 Rush Tokens, and for the rest of the game your Units have Rush, Trample and Pierce",
        build: build_army_v0_6_6h,
    },
    ChaosEffectDef {
        name: "golem",
        group: ChaosGroup::Golem,
        label: "Summon a Training-Grounds Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "alternate",
        group: ChaosGroup::More,
        label: CHAOS_TG_ALTERNATE_LABEL_BEFORE_5700,
        build: build_alternate_before_5700,
    },
    ChaosEffectDef {
        name: "recast",
        group: ChaosGroup::Other,
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];
