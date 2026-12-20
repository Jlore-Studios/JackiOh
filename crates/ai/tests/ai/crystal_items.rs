//! Vainglorious wave 2's Crystal Items (#7983): a face-up backrow card's own Spell Damage counts for its
//! controller, and Hard still spends Crystal Bit's last Durability where it wins (R7983000); the Hard AI
//! plays the Items the sweep of record watched and spends their Activates, none listed in `AI_SEARCH`
//! (R7983001); a staying card's later firings follow its controller's turn draw, so Radiant Clockwork's
//! discounts meet a refilled hand (R7983002).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, close, decision_prices_at, register_cards};

const CRYSTAL_BIT: &str = "vainglorious-053";
const SHATTERGLASS: &str = "vainglorious-055";
const ECLIPSE_PRISM: &str = "vainglorious-057";
const HEAVY_PRISM: &str = "vainglorious-058";
const FROSTBURN: &str = "vainglorious-059";
const BROKEN_MYTH: &str = "vainglorious-060";
const ALTERNATING_CURRENT: &str = "vainglorious-062";
const VOID_BATTERY: &str = "vainglorious-064";
const CLOCKWORK: &str = "vainglorious-065";
const STOCKPILE: &str = "core-005";
const LIB: &str = "stand-in (3) 3/3";
const LIBRARY: &[&str] = &[LIB, LIB, LIB, LIB, LIB, LIB];

/// A quiet board: `own` in p1's backrow and `enemy` in p2's, each side's field one 2/3.
fn board(own: Value, enemy: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "crystal-items-board",
        "p1": { "backrow": own, "field": ["stand-in (2) 2/3"], "library": LIBRARY },
        "p2": { "hand": [STOCKPILE], "backrow": enemy, "field": ["stand-in (2) 2/3"], "library": LIBRARY },
    }))
    .state()
    .clone()
}

fn face_up(def: &str, radiant: bool) -> Value {
    json!([{ "def": def, "radiant": radiant, "faceUp": true }])
}

fn score(state: &GameState, w: &EvalWeights) -> f64 {
    evaluate(state, AI, NextSwing::Enemy, w)
}

/// The AI's turn (p1) at `mana`: `hand` and `backrow`, its field empty, against `enemy`, the human at `life`
/// and holding `enemy_hand`.
fn scene(
    seed: &str,
    hand: Value,
    backrow: Value,
    enemy: Value,
    enemy_hand: Value,
    mana: i32,
    life: i32,
) -> GameState {
    register_cards();
    let mut state = scenario(json!({
        "seed": seed,
        "active": "p1",
        "turn": 7,
        "p1": { "hand": hand, "backrow": backrow, "library": LIBRARY, "mana": mana },
        "p2": { "hand": enemy_hand, "field": enemy, "library": LIBRARY },
    }))
    .state()
    .clone();
    state.players.p2.hero.health = life;
    state
}

fn line(state: &GameState, seed: &str) -> Vec<ActionBody> {
    decide(state, AI, &mut AiOptions::new(create_rng(seed, 0)))
        .expect("the AI acts")
        .line
}

/// Whether `line` plays p1's hand card `def_id`.
fn plays(line: &[ActionBody], state: &GameState, def_id: &str) -> bool {
    let ids: Vec<&str> = state
        .players
        .p1
        .hand
        .iter()
        .filter(|card| card.def_id == def_id)
        .map(|card| card.id.as_str())
        .collect();
    line.iter()
        .any(|action| matches!(action, ActionBody::Play { instance_id, .. } if ids.contains(&instance_id.as_str())))
}

/// The id of p1's backrow card `def_id`.
fn backrow_id(state: &GameState, def_id: &str) -> String {
    state
        .players
        .p1
        .backrow
        .iter()
        .flatten()
        .find(|card| card.def_id == def_id)
        .expect("the Item")
        .id
        .clone()
}

/// Whether `line` activates p1's backrow card `def_id`.
fn activates(line: &[ActionBody], state: &GameState, def_id: &str) -> bool {
    let id = backrow_id(state, def_id);
    line.iter()
        .any(|action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == id))
}

#[test]
fn r7983000_a_backrow_field_spells_spell_damage_counts_for_its_controller() {
    let lent = |radiant: bool| score(&board(face_up(SHATTERGLASS, radiant), json!([])), &AI_EVAL);
    // Radiant Shatterglass lends Spell Damage +6 where its base face lends +3.
    close(lent(true) - lent(false), 3.0 * AI_EVAL.spell_damage);
    let against = |radiant: bool| score(&board(json!([]), face_up(SHATTERGLASS, radiant)), &AI_EVAL);
    close(against(true) - against(false), -3.0 * AI_EVAL.spell_damage);
}

#[test]
fn r7983000_eclipse_prisms_spell_damage_keeps_its_brittle_share() {
    let lent = |radiant: bool| score(&board(face_up(ECLIPSE_PRISM, radiant), json!([])), &AI_EVAL);
    // Brittle 2: the prism is worth (1 − brittleDiscount / 2) of itself, its +2 more Spell Damage with it.
    let share = 1.0 - AI_EVAL.brittle_discount / 2.0;
    close(lent(true) - lent(false), share * 2.0 * AI_EVAL.spell_damage);
}

#[test]
fn r7983000_greedy_reads_no_backrow_spell_damage() {
    let lent = |radiant: bool| score(&board(face_up(SHATTERGLASS, radiant), json!([])), &GREEDY_EVAL);
    close(lent(true), lent(false));
}

#[test]
fn r7983001_hard_plays_heavy_prism() {
    let seed = "crystal-heavy-prism";
    let state = scene(
        seed,
        json!([HEAVY_PRISM]),
        json!([]),
        json!(["stand-in (2) 2/2"]),
        json!([STOCKPILE]),
        3,
        30,
    );
    let line = line(&state, seed);
    assert!(plays(&line, &state, HEAVY_PRISM), "{line:?}");
}

#[test]
fn r7983001_hard_plays_broken_myth() {
    let seed = "crystal-broken-myth";
    let state = scene(
        seed,
        json!([BROKEN_MYTH]),
        json!([]),
        json!(["stand-in (2) 2/2"]),
        json!([STOCKPILE]),
        4,
        30,
    );
    let line = line(&state, seed);
    assert!(plays(&line, &state, BROKEN_MYTH), "{line:?}");
}

#[test]
fn r7983001_hard_plays_alternating_current() {
    let seed = "crystal-alternating-current";
    let state = scene(
        seed,
        json!([ALTERNATING_CURRENT]),
        json!([]),
        json!(["stand-in (2) 2/2"]),
        json!([STOCKPILE]),
        2,
        30,
    );
    let line = line(&state, seed);
    assert!(plays(&line, &state, ALTERNATING_CURRENT), "{line:?}");
}

/// Base Clockwork against a line that spends the same 4 crystals on two (2) Units: its discounts have a
/// (6) to cheapen.
#[test]
fn r7983001_hard_plays_clockwork() {
    let seed = "crystal-clockwork";
    let state = scene(
        seed,
        json!([
            CLOCKWORK,
            "stand-in (2) 2/2",
            "stand-in (2) 2/2",
            "stand-in (6) 6/6"
        ]),
        json!([]),
        json!(["stand-in (2) 2/2"]),
        json!([STOCKPILE]),
        4,
        30,
    );
    let line = line(&state, seed);
    assert!(plays(&line, &state, CLOCKWORK), "{line:?}");
}

/// Radiant Clockwork's 5 discounts empty a (3) and a (1) in one firing; the turn's draw refills the hand
/// before the next, so no later firing reads as nothing.
#[test]
fn r7983002_radiant_clockworks_later_firings_meet_the_turns_draw() {
    let state = scene(
        "crystal-clockwork-chain",
        json!([{ "def": CLOCKWORK, "radiant": true }, "stand-in (3) 3/3", "stand-in (1) 1/1"]),
        json!([]),
        json!(["stand-in (2) 2/2"]),
        json!([STOCKPILE]),
        4,
        30,
    );
    let prices = decision_prices_at(&state, AI);
    let entry = prices
        .turn_hooks
        .iter()
        .find(|entry| entry.def_id == CLOCKWORK && entry.radiant)
        .expect("Radiant Clockwork is priced from the hand");
    assert!(entry.price > 0.0, "{entry:?}");
    assert!(entry.later.iter().all(|gain| *gain > 0.0), "{entry:?}");
}

/// The case the sweep flagged: Radiant Clockwork against a (4) 4/5 the same crystals pay for.
#[test]
fn r7983002_hard_plays_radiant_clockwork_over_an_affordable_four_drop() {
    let seed = "crystal-clockwork-four-drop";
    let state = scene(
        seed,
        json!([{ "def": CLOCKWORK, "radiant": true }, "stand-in (4) 4/5"]),
        json!([]),
        json!(["stand-in (2) 2/2"]),
        json!([STOCKPILE]),
        4,
        30,
    );
    let line = line(&state, seed);
    assert!(plays(&line, &state, CLOCKWORK), "{line:?}");
}

/// Its hand of a (3) and a (1), which one firing empties, read as a Clockwork worth less than its base face
/// before the turn's draw was counted.
#[test]
fn r7983002_hard_plays_radiant_clockwork_on_a_short_hand() {
    let seed = "crystal-clockwork-short-hand";
    let state = scene(
        seed,
        json!([{ "def": CLOCKWORK, "radiant": true }, "stand-in (3) 3/3", "stand-in (1) 1/1"]),
        json!([]),
        json!(["stand-in (2) 2/2"]),
        json!([STOCKPILE]),
        4,
        30,
    );
    let line = line(&state, seed);
    assert!(plays(&line, &state, CLOCKWORK), "{line:?}");
}

#[test]
fn r7983000_hard_still_spends_crystal_bits_last_durability_for_lethal() {
    let seed = "crystal-bit-lethal";
    // Crystal Bit's 1 damage, plus its own Spell Damage +1, is the 2 the enemy hero has left.
    let state = scene(
        seed,
        json!([STOCKPILE]),
        face_up(CRYSTAL_BIT, false),
        json!(["stand-in (3) 3/6 Taunt"]),
        json!([STOCKPILE]),
        1,
        2,
    );
    let line = line(&state, seed);
    assert!(activates(&line, &state, CRYSTAL_BIT), "{line:?}");
}

#[test]
fn r7983001_frostburns_tax_scores_above_the_untaxed_hand() {
    let state = scene(
        "crystal-frostburn-tax",
        json!([]),
        face_up(FROSTBURN, false),
        json!([]),
        json!(["stand-in (2) 2/2", "stand-in (1) 1/1"]),
        3,
        30,
    );
    let frostburn = backrow_id(&state, FROSTBURN);
    let chill = legal_actions(&state, AI)
        .into_iter()
        .find(
            |action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == frostburn),
        )
        .expect("Frostburn's Activate is legal");
    let after = act(&state, AI, chill);
    let taxed: i32 = after.players[HUMAN].hand.iter().map(|card| card.cost_mod).sum();
    assert_eq!(taxed, 2, "Spell Damage +1 improves the (1) to (2)");
    let mut untaxed = after.clone();
    for card in &mut untaxed.players[HUMAN].hand {
        card.cost_mod = 0;
    }
    // A dearer enemy hand card is an open Nerf (R5246000), at `enemy_hand_nerf` a crystal.
    close(
        score(&after, &AI_EVAL) - score(&untaxed, &AI_EVAL),
        f64::from(taxed) * AI_EVAL.enemy_hand_nerf,
    );
}

#[test]
fn r7983001_hard_plays_frostburn_and_taxes() {
    let seed = "crystal-frostburn";
    let state = scene(
        seed,
        json!([FROSTBURN]),
        json!([]),
        json!(["stand-in (2) 2/2"]),
        json!(["stand-in (2) 2/2", "stand-in (3) 3/3"]),
        3,
        30,
    );
    let line = line(&state, seed);
    assert!(plays(&line, &state, FROSTBURN), "{line:?}");
    assert!(
        line.iter()
            .any(|action| matches!(action, ActionBody::Activate { .. })),
        "the tax is free once it lands: {line:?}"
    );
}

#[test]
fn r7983001_hard_plays_void_battery_from_hand() {
    let seed = "crystal-void-battery";
    let state = scene(
        seed,
        json!([VOID_BATTERY]),
        json!([]),
        json!(["stand-in (2) 2/2"]),
        json!([STOCKPILE]),
        4,
        30,
    );
    let line = line(&state, seed);
    assert!(plays(&line, &state, VOID_BATTERY), "{line:?}");
}

/// R7405000 reads a staying Field Spell with a `resume` as one that may fuse; Void Battery's Discover fuses
/// nothing, and its hand price is kept.
#[test]
fn r7983001_void_batterys_discover_is_priced_from_the_hand() {
    let state = scene(
        "crystal-void-battery-price",
        json!([VOID_BATTERY]),
        json!([]),
        json!(["stand-in (2) 2/2"]),
        json!([STOCKPILE]),
        4,
        30,
    );
    let prices = decision_prices_at(&state, AI);
    let price = prices
        .activations
        .iter()
        .find(|entry| entry.def_id == VOID_BATTERY && entry.controller == AI)
        .map(|entry| entry.price);
    assert!(price.is_some_and(|price| price > 0.0), "{:?}", prices.activations);
}
