//! R8618000: the AI's reads of its redacted state (R185, §10.8) never ask the catalog for its own hidden
//! card. Every one of the 31 `error` rows of the 2026-12-19 sweep of record (R8388000) was
//! `unknown defId "ai:hidden"`, which R7985001 removed. These tests hold that whole class shut: each
//! non-token card of the catalog stands on both sides beside hidden cards, and every read the search and the
//! greedy seat start from runs over it with no panic.

use std::panic::{AssertUnwindSafe, catch_unwind};

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, decision_prices_at, is_legal, register_cards};

/// Core #41 Sheepish, a Trap: set face-down, `redact` reads it as the `ai:hidden` placeholder.
const SHEEPISH: &str = "core-041";
const VANILLA: &str = "core-008";
/// VG #103 Crystal Hoarder, whose aura counts its controller's Spell Damage, a face-down card's among them.
const CRYSTAL_HOARDER: &str = "vainglorious-103";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA];
/// The lane each side's copy of the scanned card takes, when it stands in a unit zone.
const UNIT_LANE: i32 = 3;
/// The share of the catalog's non-token cards, in percent, whose scene the harness must build for the scan
/// to stand for the catalog.
const SCENES_BUILT_MIN_PERCENT: usize = 90;

/// A standing entry for `def`: a Unit in `UNIT_LANE`, any other standing card face-up in its backrow row
/// (R33), so the seat reads its text.
fn standing(def: &CardDef) -> Value {
    if def.type_ == CardType::Unit {
        json!({ "def": def.id, "lane": UNIT_LANE })
    } else {
        json!({ "def": def.id, "faceUp": true })
    }
}

/// The AI (p1) on its own turn with `def` in hand and, unless it is a Spell (which stands nowhere, §3.2),
/// standing on both sides; each side also has a face-down Trap with another buried under it (B5 E21), and
/// the opponent a card in hand and a library. The opponent's Traps, hand and library are hidden from the AI,
/// so its redacted copy holds them as placeholders beside both copies of `def`.
fn beside_hidden_cards(def: &CardDef) -> GameState {
    let stands = def.type_ != CardType::Spell;
    let mut field = Vec::new();
    if stands {
        field.push(standing(def));
    }
    let side = |hand: Value| {
        json!({
            "hand": hand,
            "field": field,
            "backrow": [SHEEPISH, { "def": SHEEPISH, "stack": true }],
            "library": LIBRARY,
        })
    };
    scenario(json!({
        "seed": format!("r8618000-{}", def.id),
        "p1": side(json!([def.id])),
        "p2": side(json!([VANILLA])),
    }))
    .state()
    .clone()
}

/// The reads one decision starts from: the redaction (whose layer recompute ran VG #103's aura, R7985001),
/// the evaluation of the redacted state, the search's probe-world prices, and the greedy seat's whole move.
fn read_as_the_ai(state: &GameState) {
    let public = redact(state, AI);
    evaluate(&public, AI, NextSwing::Enemy, &AI_EVAL);
    decision_prices_at(state, AI);
    greedy_action(state, AI, &mut create_rng("r8618000-greedy", 0));
}

/// Every non-token card of the catalog, in its order, on both sides beside hidden cards: no read panics.
/// A card whose scene the harness refuses (a deck rule, a zone it cannot stand in) is skipped and counted;
/// the scan fails if it reads too few cards to mean anything.
#[test]
fn r8618000_every_card_beside_a_hidden_card_reads_with_no_panic() {
    register_cards();
    let defs: Vec<&CardDef> = registered_catalog().values().filter(|def| !def.token).collect();
    let mut read = 0usize;
    let mut refused: Vec<&str> = Vec::new();
    let mut panicked: Vec<String> = Vec::new();
    for def in &defs {
        let Ok(state) = catch_unwind(AssertUnwindSafe(|| beside_hidden_cards(def))) else {
            refused.push(def.id.as_str());
            continue;
        };
        read += 1;
        if let Err(payload) = catch_unwind(AssertUnwindSafe(|| read_as_the_ai(&state))) {
            panicked.push(format!("{}: {}", def.id, panic_message(payload.as_ref())));
        }
    }
    assert!(
        panicked.is_empty(),
        "{} card(s) panicked:\n{}",
        panicked.len(),
        panicked.join("\n")
    );
    assert!(
        read * 100 >= defs.len() * SCENES_BUILT_MIN_PERCENT,
        "only {read} of {} cards built a scene; refused: {refused:?}",
        defs.len()
    );
}

/// VG #103 Crystal Hoarder beside face-down Traps on both sides, the scene behind the record's bans.
fn facing_a_hoarder(seed: &str) -> GameState {
    register_cards();
    let backrow = json!([SHEEPISH, { "def": SHEEPISH, "stack": true }]);
    scenario(json!({
        "seed": seed,
        "p1": { "hand": [VANILLA], "backrow": backrow, "library": LIBRARY },
        "p2": {
            "hand": [VANILLA],
            "field": [{ "def": CRYSTAL_HOARDER, "lane": UNIT_LANE }],
            "backrow": backrow,
            "library": LIBRARY,
        },
    }))
    .state()
    .clone()
}

/// The search and the greedy seat (the record's `controller greedy threw` rows) each choose a legal move
/// facing a Hoarder and hidden Traps, and neither catches a panic. (A sweep's tiers are handicaps on the
/// game, §9.9, not on the search, so one search stands for both.)
#[test]
fn r8618000_the_ai_and_greedy_face_a_hoarder_and_two_hidden_traps_with_no_panic() {
    let seed = "r8618000-hoarder";
    let state = facing_a_hoarder(seed);
    let decision = decide(&state, AI, &mut AiOptions::new(create_rng(seed, 0))).expect("the AI acts");
    assert_eq!(decision.first_sim_panic, None);
    assert_eq!(decision.stats.sim_panics, 0);
    assert!(is_legal(&state, AI, &decision.action));

    let tally = create_tally_counter();
    let action = greedy_action_counted(&state, AI, &mut create_rng(seed, 0), &tally).expect("greedy acts");
    assert_eq!(tally.sim_panics(), 0);
    assert!(is_legal(&state, AI, &action));
}
