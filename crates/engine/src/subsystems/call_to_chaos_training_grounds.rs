//! Training Grounds #39 Call to Chaos (Training-Grounds Edition) (SPEC §8.11 row 39, R28, R87, R423, R436,
//! R2200000–R2200004, R3135000): its table of ten effects, which Core #95's subsystem (`call_to_chaos.rs`)
//! rolls, announces and resolves, so one rule serves every edition. Every entry is built when it resolves
//! (`lazy_part`), as the other editions' are (R87, R113).
//!
//! Issue #4154 cut entries 1 to 5 and 7 by a step each (R4154304). The table they had through v0.6.6h,
//! `CHAOS_TG_EFFECTS_V0_6_6H`, the same builders over the `_V0_6_6H` numbers and labels, is the one the
//! card's kept script rolls for those replays (R767000).

use indexmap::IndexMap;
use serde_json::{Value, json};

use crate::config::{
    CHAOS_TG_ALTERNATE_CAP, CHAOS_TG_ARMY_TOKENS, CHAOS_TG_ARMY_TOKENS_V0_6_6H, CHAOS_TG_CARD_COST,
    CHAOS_TG_CARDS, CHAOS_TG_CARDS_MANA, CHAOS_TG_CARDS_V0_6_6H, CHAOS_TG_DRAW, CHAOS_TG_EVERY,
    CHAOS_TG_MANA, CHAOS_TG_MANA_BEFORE_5347, CHAOS_TG_MANA_V0_6_6H, CHAOS_TG_PERMANENTS,
    CHAOS_TG_PERMANENTS_BEFORE_5347, CHAOS_TG_PERMANENTS_V0_6_6H, CHAOS_TG_RADIANT_CARDS,
    CHAOS_TG_RADIANT_MANA, CHAOS_TG_REFRESH, CHAOS_TG_REFRESH_V0_6_6H, CHAOS_TG_RUSH_TOKENS,
    CHAOS_TG_RUSH_TOKENS_V0_6_6H,
};
use crate::effects::add_to_hand::AddToHandArgs;
use crate::effects::delay::ForRestOfGameArgs;
use crate::prelude::json_as;
use crate::query::room_in;
use crate::script::{Effect, EffectContext, EffectPart, Hook, hook};
use crate::state::{GameState, ModifierKind};
use crate::subsystems::call_to_chaos::{CHAOS_TAG, ChaosEffectDef, cast_random_call_to_chaos};
use crate::wire::{PlayerId, SetName};
use crate::zones::OffFieldZone;

/// R2200000: the pool "Training Grounds cards" and "Training Grounds permanents" name, the set's
/// non-token cards, held or shipped (R2194001).
const TG_SET: &str = "Training Grounds";
/// §7: the cards this edition makes, by index.
const RUSH_TOKEN_INDEX: &str = "T-rush";
const DESIGN_INDEX: &str = "40";
const GOLEM_INDEX: &str = "39.1";

/// R2200002, R3135000, R458: the hook of entry 9's rest-of-game effect, the engine's own:
/// `work::script_step_for` answers it with `alternate_step` whatever card made it.
pub const CHAOS_TG_ALTERNATE_HOOK: &str = "@chaosTgAlternate";
/// Entry 9's step name, under `CHAOS_TG_ALTERNATE_HOOK`.
const CHAOS_TG_ALTERNATE_STEP: &str = "chaosTgAlternate";
/// Entry 9's data: the caster's `turns_started` as the effect was made.
const FROM_KEY: &str = "fromTurn";
/// R169, R3135000: entry 9's clause and its badge, in the designer's words: "At the start of every turn, add a
/// Call to Chaos to your hand", the turns the caster's own and the Call a random edition at its printed price.
pub const CHAOS_TG_ALTERNATE_LABEL: &str =
    "At the start of every turn of yours for the rest of the game, add a random Call to Chaos to your hand";

/// `callToChaosTrainingGrounds:<name>`, the kind of an entry's part (an effect's kind is a static name).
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

/// One entry, built as it resolves (`lazy_part`), kept by name across a pause like Core's (R87).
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

/// `count` summons of a card by index, placed per R64; a full row takes fewer.
fn summon_many(set: SetName, index: &str, count: i32) -> Vec<Effect> {
    let Some(def_id) = def_id_of(set, index) else {
        return vec![];
    };
    (0..count)
        .map(|_| crate::effects::summon::summon(json_as(json!({ "defId": def_id }))))
        .collect()
}

/// Entries 3 and 6 (R3135000): N independent picks (R60) of the set's non-token cards, never this one
/// (R387), each costing `CHAOS_TG_CARD_COST`; a full hand burns the rest (§2.4). Then `mana` mana is gained
/// (§2.3: this turn's, past max if it comes to that), whatever the hand took.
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

/// R2200002, R2200004, R3135000: one random Call to Chaos of the sets that ship (R380, R1420), this edition
/// among them once its set ships (R387), added at its printed price; a full hand burns it (§2.4).
/// R673, R4845000: a card generated into a hand, so it is Glitch instead on the match's odds.
fn add_random_call() -> Effect {
    Effect::new("callToChaosTrainingGrounds:addCall", |ctx| {
        let pool = crate::catalog::query(&json_as(json!({ "tags": [CHAOS_TAG] })));
        // R3563000: the pick draws through the run's tally, unique while `UNIQUE_RANDOM_DRAWS` holds.
        // R673, R4845000: a card generated into a hand may be Glitch (`catalog::GlitchOdds` is the state).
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
            ..AddToHandArgs::default()
        });
        (add.apply)(ctx);
    })
}

/// R2200002: how many of entry 9's rest-of-game effects `player` holds.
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

/// R2200002, R3135000: entry 9's step at the start of each of its player's turns: it adds only when the
/// turns begun since the effect was made are a positive multiple of `CHAOS_TG_EVERY`, 1 now, so on each of
/// them, the turn the entry resolved in not counted (extra turns, R846).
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
            vec![add_random_call()]
        } else {
            vec![]
        }
    })
}

/// 1. R2200001, R4154304: `tokens` base Rush Tokens (§7), then Taunt and Divine Shield for the caster's Unit
///    cards on the field, in hand and in the deck (C+ #40's scope); a hidden card changes silently (R440).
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

/// 2. R2200001, R4154304: Goetzmann Game Designs (#40) until the hand is full (S #88 Siva 2's fill), then
///    §6.3 Replenish `refresh` (R364, R3135000).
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

/// 4. Temporary mana that may pass max (§2.3), then two draws (R3135000, R4154304: `gain` mana).
fn mana_entry(gain: i32) -> Effect {
    entry("mana", move |_ctx| {
        vec![
            crate::effects::gain_mana(json_as(json!({ "amount": gain }))),
            crate::effects::draw(json_as(json!({ "count": CHAOS_TG_DRAW }))),
        ]
    })
}

/// 5. R2200000, R3135000, R4154304: `count` independent picks (R60) of the set's non-token permanents, each
///    summoned by its type (a Trap or Field Trap face-down, §3.2) with no Cry and no Tribute (R1), drawn
///    only when its zone is open (R129).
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

/// 6. R2200000, R3135000: two random Radiant Training Grounds cards at (1), then 1 mana.
fn build_radiant() -> Effect {
    add_cards("radiant", CHAOS_TG_RADIANT_CARDS, true, CHAOS_TG_RADIANT_MANA)
}

/// 7. R2200003, R3135000, R4154304: `tokens` base Rush Tokens, then three `unitsHaveKeyword` modifiers on the
///    caster (R1859007), so Units that arrive later have them too, kept when the card is gone.
fn army(tokens: i32) -> Effect {
    entry("army", move |_ctx| {
        let mut effects = summon_many(SetName::Core, RUSH_TOKEN_INDEX, tokens);
        for kind in ["Rush", "Trample", "Pierce"] {
            effects.push(crate::effects::player_mods::give_units_keyword(json_as(
                json!({ "keyword": { "kind": kind } }),
            )));
        }
        effects
    })
}

/// 8. The Training-Grounds Golem token (#39.1), placed per R64.
fn build_golem() -> Effect {
    entry("golem", |_ctx| {
        summon_many(SetName::TrainingGrounds, GOLEM_INDEX, 1)
    })
}

/// 9. R2200002, R3135000: the rest-of-game effect that adds a random Call to Chaos at its printed price at
///    the start of each of its caster's turns, none when the entry resolves, stacking up to
///    `CHAOS_TG_ALTERNATE_CAP`; a roll of it at the cap resolves into nothing, with no re-roll (R87's
///    shape, as R1241).
fn build_alternate() -> Effect {
    entry("alternate", |ctx| {
        if alternate_effects_held(ctx.state, ctx.controller) >= CHAOS_TG_ALTERNATE_CAP {
            return vec![];
        }
        let mut data = IndexMap::new();
        data.insert(
            FROM_KEY.to_string(),
            json!(ctx.state.players[ctx.controller].turns_started),
        );
        vec![crate::effects::delay::for_rest_of_game(ForRestOfGameArgs {
            step: CHAOS_TG_ALTERNATE_STEP.into(),
            label: CHAOS_TG_ALTERNATE_LABEL.into(),
            hook: Some(CHAOS_TG_ALTERNATE_HOOK.into()),
            data: Some(data),
            player: None,
            at_end: None,
        })]
    })
}

// The entries that issue #4154 cut, each built over today's number and over v0.6.6h's (R4154304).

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

/// 3. R2200000, R3135000, R4154304: three random Training Grounds cards at (1), then 2 mana.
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

fn build_army() -> Effect {
    army(CHAOS_TG_ARMY_TOKENS)
}

fn build_army_v0_6_6h() -> Effect {
    army(CHAOS_TG_ARMY_TOKENS_V0_6_6H)
}

/// §8.11 row 39's ten entries, in the order the card prints them. Each `label` is the clause as the card
/// prints it, which `chaosRolled` names to both players (R436). Issue #4154 cut entries 1 to 5 and 7 a step
/// each (R4154304), and issue #5347 entries 4 and 5 about a fifth (R5347013).
pub const CHAOS_TG_EFFECTS: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "fortify",
        label: "Summon 2 Rush Tokens, then give your Units on the field, in your hand and in your deck Taunt and Divine Shield",
        build: build_fortify,
    },
    ChaosEffectDef {
        name: "designs",
        label: "Fill your hand with Goetzmann Game Designs and replenish 2 mana",
        build: build_designs,
    },
    ChaosEffectDef {
        name: "cards",
        label: "Add 3 random Training Grounds cards to your hand, which cost (1), and gain 2 mana",
        build: build_cards,
    },
    ChaosEffectDef {
        name: "mana",
        label: "Gain 4 mana and draw 2 cards",
        build: build_mana,
    },
    ChaosEffectDef {
        name: "permanents",
        label: "Summon 3 random Training Grounds permanents",
        build: build_permanents,
    },
    ChaosEffectDef {
        name: "radiant",
        label: "Add 2 random Radiant Training Grounds cards to your hand, which cost (1), and gain 1 mana",
        build: build_radiant,
    },
    ChaosEffectDef {
        name: "army",
        label: "Summon 2 Rush Tokens, and for the rest of the game your Units have Rush, Trample and Pierce",
        build: build_army,
    },
    ChaosEffectDef {
        name: "golem",
        label: "Summon a Training-Grounds Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "alternate",
        label: CHAOS_TG_ALTERNATE_LABEL,
        build: build_alternate,
    },
    // 10. Core's recursion, the chain counting casts of every edition (R28, R87).
    ChaosEffectDef {
        name: "recast",
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];

/// R5347013, R767000: §8.11 row 39's ten entries as they were before issue #5347 cut entries 4 and 5: the same
/// names and builders over the `_BEFORE_5347` numbers, each `label` the clause the card printed then. The
/// card's kept script (`script_kept_5347`) rolls it for those replays.
pub const CHAOS_TG_EFFECTS_BEFORE_5347: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "fortify",
        label: "Summon 2 Rush Tokens, then give your Units on the field, in your hand and in your deck Taunt and Divine Shield",
        build: build_fortify,
    },
    ChaosEffectDef {
        name: "designs",
        label: "Fill your hand with Goetzmann Game Designs and replenish 2 mana",
        build: build_designs,
    },
    ChaosEffectDef {
        name: "cards",
        label: "Add 3 random Training Grounds cards to your hand, which cost (1), and gain 2 mana",
        build: build_cards,
    },
    ChaosEffectDef {
        name: "mana",
        label: "Gain 5 mana and draw 2 cards",
        build: build_mana_before_5347,
    },
    ChaosEffectDef {
        name: "permanents",
        label: "Summon 4 random Training Grounds permanents",
        build: build_permanents_before_5347,
    },
    ChaosEffectDef {
        name: "radiant",
        label: "Add 2 random Radiant Training Grounds cards to your hand, which cost (1), and gain 1 mana",
        build: build_radiant,
    },
    ChaosEffectDef {
        name: "army",
        label: "Summon 2 Rush Tokens, and for the rest of the game your Units have Rush, Trample and Pierce",
        build: build_army,
    },
    ChaosEffectDef {
        name: "golem",
        label: "Summon a Training-Grounds Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "alternate",
        label: CHAOS_TG_ALTERNATE_LABEL,
        build: build_alternate,
    },
    ChaosEffectDef {
        name: "recast",
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];

/// R4154304, R767000: §8.11 row 39's ten entries as they were through v0.6.6h, before issue #4154 cut entries 1
/// to 5 and 7: the same names and builders over the `_V0_6_6H` numbers, each `label` the clause the card
/// printed then. The card's kept script (`script_v0_6_6h`) rolls it for those replays.
pub const CHAOS_TG_EFFECTS_V0_6_6H: &[ChaosEffectDef] = &[
    ChaosEffectDef {
        name: "fortify",
        label: "Summon 3 Rush Tokens, then give your Units on the field, in your hand and in your deck Taunt and Divine Shield",
        build: build_fortify_v0_6_6h,
    },
    ChaosEffectDef {
        name: "designs",
        label: "Fill your hand with Goetzmann Game Designs and replenish 3 mana",
        build: build_designs_v0_6_6h,
    },
    ChaosEffectDef {
        name: "cards",
        label: "Add 4 random Training Grounds cards to your hand, which cost (1), and gain 2 mana",
        build: build_cards_v0_6_6h,
    },
    ChaosEffectDef {
        name: "mana",
        label: "Gain 6 mana and draw 2 cards",
        build: build_mana_v0_6_6h,
    },
    ChaosEffectDef {
        name: "permanents",
        label: "Summon 5 random Training Grounds permanents",
        build: build_permanents_v0_6_6h,
    },
    ChaosEffectDef {
        name: "radiant",
        label: "Add 2 random Radiant Training Grounds cards to your hand, which cost (1), and gain 1 mana",
        build: build_radiant,
    },
    ChaosEffectDef {
        name: "army",
        label: "Summon 3 Rush Tokens, and for the rest of the game your Units have Rush, Trample and Pierce",
        build: build_army_v0_6_6h,
    },
    ChaosEffectDef {
        name: "golem",
        label: "Summon a Training-Grounds Golem",
        build: build_golem,
    },
    ChaosEffectDef {
        name: "alternate",
        label: CHAOS_TG_ALTERNATE_LABEL,
        build: build_alternate,
    },
    ChaosEffectDef {
        name: "recast",
        label: "Cast a random Call to Chaos",
        build: cast_random_call_to_chaos,
    },
];
