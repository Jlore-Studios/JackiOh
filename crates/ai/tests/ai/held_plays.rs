//! Issue #5691 (R5691020, R5691021): two plays the AI holds back. Classic+ #18 Gullible Treatler, which
//! Tributes itself at its controller's start of turn unless they control a Field Spell or Trap (its Radiant
//! face: unless any player does), is a candidate only while that condition holds; its Trade stays one.
//! Felinors vs Humans #37 Old Grum, a 20/20 that never defends and is summoning sick until it is Reborn, is
//! a candidate only while a card of the AI's hand would give a Unit Taunt or more stats, or while the AI has
//! no other play. R5888008: unless a card of the AI's hand or field would vanilla it or make it attack,
//! Old Grum is dead in hand, so its Trade comes first; such a card lifts R5691021's hold too.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::last_resort::{in_hand, library, offered, plays, turn_plays};
use super::support::{AI, det, register_cards, scenario};

const TREATLER: &str = "classicplus-018";
const GRUM: &str = "felinorsvshumans-037";
/// Core #8 Mr. Vanilla: a (1) 4/4 with no text.
const VANILLA: &str = "core-008";
/// Core #25: a (4) 7/7 with Armor 7, which 3 mana does not pay for.
const SEVEN_SEVEN: &str = "core-025";
/// Core #60 Bear Honeypot: a Trap.
const TRAP: &str = "core-060";
/// Core #64 Gifted Program: a Field Spell.
const FIELD_SPELL: &str = "core-064";
/// Core #18 Bread and Butter: a Field Trap.
const FIELD_TRAP: &str = "core-018";
/// Classic+ #57 Book of Stats: "Give a Unit +1/+1."
const BOOK_OF_STATS: &str = "classicplus-057";
/// Training Grounds #12 Fortify: "Give a Unit +Health, +Armor and Taunt."
const FORTIFY: &str = "traininggrounds-012";
/// Core #14 Jlockeed's Weapons: "Aura: Your Units have +Attack, Rush and First Strike."
const WEAPONS: &str = "core-014";
/// Training Grounds #2 Personal Trainer: "Cry: Give one of your other Humans +1/+1."
const TRAINER: &str = "traininggrounds-002";
/// Felinors vs Humans #135 Plagiarized: Seedling Mind: "End of turn: Gain +1/+1."
const SEEDLING: &str = "felinorsvshumans-135";

/// The AI's side with `mana`, `hand` and `backrow` over five Mr. Vanillas.
fn ai_side(mana: i32, hand: Value, backrow: Value) -> Value {
    json!({ "mana": mana, "hand": hand, "backrow": backrow, "library": library() })
}

/// The AI on its turn with `mana`, `hand` and its own `backrow`, against the human's `enemy_backrow`.
fn scene(seed: &str, mana: i32, hand: Value, backrow: Value, enemy_backrow: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed,
        "p1": ai_side(mana, hand, backrow),
        "p2": { "hand": [VANILLA], "backrow": enemy_backrow, "library": library() },
    }))
    .state()
    .clone()
}

fn face_down(def_id: &str) -> Value {
    json!({ "def": def_id, "faceUp": false })
}

#[test]
fn r5691020_the_ai_holds_gullible_treatler_while_it_controls_no_field_spell_or_trap() {
    let state = scene(
        "ai-treatler-held",
        2,
        json!([TREATLER, VANILLA]),
        json!([]),
        json!([]),
    );
    let treatler = in_hand(&state, TREATLER);
    assert!(
        legal_actions(&state, AI)
            .iter()
            .any(|action| plays(action, &treatler))
    );
    assert!(!offered(&state, TREATLER));
    assert!(offered(&state, VANILLA));
    // Its Trade stays a candidate.
    let trade = ActionBody::Trade {
        instance_id: treatler,
    };
    assert!(candidate_actions(&state, AI, Prices::NONE).contains(&trade));
    // Its only play is held all the same: it would Tribute itself at the AI's next start of turn.
    let alone = scene("ai-treatler-alone", 2, json!([TREATLER]), json!([]), json!([]));
    assert!(!offered(&alone, TREATLER));
}

#[test]
fn r5691020_the_ai_may_play_gullible_treatler_over_its_own_field_spell_or_trap() {
    for kept in [
        face_down(TRAP),
        json!({ "def": FIELD_SPELL }),
        face_down(FIELD_TRAP),
    ] {
        let state = scene(
            "ai-treatler-kept",
            2,
            json!([TREATLER, VANILLA]),
            json!([kept.clone()]),
            json!([]),
        );
        assert!(offered(&state, TREATLER), "{kept}");
    }
    // The base face counts the AI's own alone: the enemy's trap keeps nothing.
    let state = scene(
        "ai-treatler-kept",
        2,
        json!([TREATLER, VANILLA]),
        json!([]),
        json!([face_down(TRAP)]),
    );
    assert!(!offered(&state, TREATLER));
}

#[test]
fn r5691020_the_ai_may_play_a_radiant_treatler_while_either_player_controls_a_field_spell_or_trap() {
    let radiant = json!([{ "def": TREATLER, "radiant": true }, VANILLA]);
    let state = scene(
        "ai-treatler-radiant",
        2,
        radiant.clone(),
        json!([]),
        json!([face_down(TRAP)]),
    );
    assert!(offered(&state, TREATLER));
    // R185: the enemy's trap is face-down to the AI, and every world a determinization samples keeps the play.
    let public = redact(&state, AI);
    let mut rng = create_rng("ai-treatler-radiant-worlds", 0);
    for world in 0..4 {
        let world_state = det(&public, AI, &mut rng);
        let id = in_hand(&world_state, TREATLER);
        assert!(
            candidate_set(&world_state, AI)
                .iter()
                .any(|action| plays(action, &id)),
            "world {world}"
        );
    }
    // With no Field Spell or Trap on either side, it is held.
    let state = scene("ai-treatler-radiant", 2, radiant, json!([]), json!([]));
    assert!(!offered(&state, TREATLER));
}

#[test]
fn r5691021_the_ai_holds_old_grum_while_it_has_another_play_and_nothing_to_support_it() {
    let state = scene("ai-grum-held", 3, json!([GRUM, VANILLA]), json!([]), json!([]));
    let grum = in_hand(&state, GRUM);
    assert!(
        legal_actions(&state, AI)
            .iter()
            .any(|action| plays(action, &grum))
    );
    assert!(!offered(&state, GRUM));
    assert!(offered(&state, VANILLA));
    // A card that buffs only a tag Grum lacks, or only itself, is no support.
    for other in [TRAINER, SEEDLING] {
        let state = scene("ai-grum-held", 3, json!([GRUM, other]), json!([]), json!([]));
        assert!(offered(&state, other), "{other}");
        assert!(!offered(&state, GRUM), "{other}");
    }
    // At 2 mana, once the Vanilla is played Grum costs too much: the turn never plays it.
    let tight = scene("ai-grum-tight", 2, json!([GRUM, VANILLA]), json!([]), json!([]));
    for k in ["ai-grum-tight-k1", "ai-grum-tight-k2"] {
        assert!(!turn_plays(&tight, k, GRUM), "{k}");
    }
}

/// R5888008: `state` with the AI's Trades for the turn spent (none a turn), so Old Grum, Tradable since #5888,
/// is no card the AI would rather Trade and R5691021's hold alone decides its play.
fn no_trades(mut state: GameState) -> GameState {
    state.players[AI].trades_per_turn = Some(0);
    state
}

#[test]
fn r5691021_the_ai_may_play_old_grum_holding_a_card_that_gives_a_unit_taunt_or_stats() {
    for support in [BOOK_OF_STATS, FORTIFY, WEAPONS] {
        let state = no_trades(scene(
            "ai-grum-support",
            3,
            json!([GRUM, VANILLA, support]),
            json!([]),
            json!([]),
        ));
        assert!(offered(&state, GRUM), "{support}");
        // R5888008: while its Trade is there to make, the AI trades it instead.
        let tradable = scene(
            "ai-grum-support",
            3,
            json!([GRUM, VANILLA, support]),
            json!([]),
            json!([]),
        );
        assert!(!offered(&tradable, GRUM), "{support}");
    }
}

#[test]
fn r5691021_the_ai_may_play_old_grum_with_nothing_else_to_spend_its_mana_on() {
    // The 7/7 costs 4 and the AI has 3: Grum is its only play (its Trade spent, R5888008).
    let state = no_trades(scene(
        "ai-grum-alone",
        3,
        json!([GRUM, SEVEN_SEVEN]),
        json!([]),
        json!([]),
    ));
    assert!(offered(&state, GRUM));
    // A held Treatler is no other play.
    let state = no_trades(scene(
        "ai-grum-alone",
        3,
        json!([GRUM, TREATLER]),
        json!([]),
        json!([]),
    ));
    assert!(!offered(&state, TREATLER));
    assert!(offered(&state, GRUM));
    // Once the Vanilla is played Grum is the only play left, and the turn may spend the rest of its mana on it.
    register_cards();
    let mut s = scenario(json!({
        "seed": "ai-grum-last",
        "p1": ai_side(3, json!([GRUM, VANILLA]), json!([])),
        "p2": { "hand": [VANILLA], "library": library() },
    }));
    s.state_mut().players[AI].trades_per_turn = Some(0);
    assert!(!offered(s.state(), GRUM));
    s.play(VANILLA, json!({ "zone": 5 }));
    assert!(offered(s.state(), GRUM));
}

/// Classic+ #9 Silence: "Tradable. Vanilla a Unit."
const SILENCE: &str = "classicplus-009";
/// Stinkyscape+ #19 Normalization Module: "Activate: Vanilla a Unit."
const NORMALIZER: &str = "stinkyscapeplus-019";
/// Classic #78 Mutate Spell: "… your Unit, it attacks a random enemy …"
const MUTATE: &str = "classic-078";

fn grum_of(state: &GameState) -> CardInstance {
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == GRUM)
        .cloned()
        .expect("Old Grum in the AI's hand")
}

/// Where the Trade of Old Grum and the first play stand among the search's candidates.
fn trade_and_play(state: &GameState) -> (usize, usize) {
    let grum = grum_of(state).id;
    let candidates = candidate_actions(state, AI, Prices::NONE);
    let trade = candidates
        .iter()
        .position(|action| matches!(action, ActionBody::Trade { instance_id } if *instance_id == grum))
        .expect("Old Grum's Trade is a candidate");
    let play = candidates
        .iter()
        .position(|action| matches!(action, ActionBody::Play { .. }))
        .expect("a play is a candidate");
    (trade, play)
}

#[test]
fn r5888008_old_grum_is_dead_in_hand_and_traded_first_until_a_card_of_the_ais_frees_it() {
    // Its (2) is paid for, but with nothing to vanilla it or make it attack it is dead in hand.
    let state = scene("ai-grum-dead", 3, json!([GRUM, VANILLA]), json!([]), json!([]));
    assert!(dead_in_hand(&state, AI, &grum_of(&state)));
    let (trade, play) = trade_and_play(&state);
    assert!(trade < play, "Old Grum's Trade first: {trade} vs {play}");
    // A card in hand that vanillas a Unit frees it: alive, its Trade after the plays and its play offered
    // (R5691021's hold lifted).
    let freed = scene(
        "ai-grum-silence",
        3,
        json!([GRUM, VANILLA, SILENCE]),
        json!([]),
        json!([]),
    );
    assert!(!dead_in_hand(&freed, AI, &grum_of(&freed)));
    let (trade, play) = trade_and_play(&freed);
    assert!(trade > play, "after the plays: {trade} vs {play}");
    assert!(offered(&freed, GRUM));
    // So does a card of its field that makes its Unit attack, or vanillas one.
    let mutate = scene(
        "ai-grum-mutate",
        3,
        json!([GRUM, VANILLA]),
        json!([{ "def": MUTATE }]),
        json!([]),
    );
    assert!(!dead_in_hand(&mutate, AI, &grum_of(&mutate)));
    register_cards();
    let normalizer = scenario(json!({
        "seed": "ai-grum-normalizer",
        "p1": { "mana": 3, "hand": [GRUM, VANILLA], "field": [NORMALIZER], "library": library() },
        "p2": { "hand": [VANILLA], "library": library() },
    }))
    .state()
    .clone();
    assert!(!dead_in_hand(&normalizer, AI, &grum_of(&normalizer)));
}

#[test]
fn r5888008_the_ai_trades_an_old_grum_nothing_frees() {
    let state = scene("ai-grum-trade", 3, json!([GRUM, VANILLA]), json!([]), json!([]));
    let grum = in_hand(&state, GRUM);
    for k in ["ai-grum-trade-k1", "ai-grum-trade-k2"] {
        let turn = play_ai_turn(&state, AI, &mut AiOptions::new(create_rng(k, 0)));
        assert!(
            turn.decisions.iter().any(
                |decision| matches!(&decision.action, ActionBody::Trade { instance_id } if *instance_id == grum)
            ),
            "{k}: {:?}",
            turn.decisions.iter().map(|decision| &decision.action).collect::<Vec<_>>()
        );
    }
}
