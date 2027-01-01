//! Issue #5691 (R5691020, R5691021): two plays the AI holds back. Classic+ #18 Gullible Treatler, which
//! Tributes itself at its controller's start of turn unless they control a Field Spell or Trap (Radiant:
//! unless any player does), is a candidate only while that condition holds; its Trade stays one.
//! Felinors vs Humans #37 Old Grum, a 20/20 that never defends and is summoning sick until Reborn, is a
//! candidate only while a card of the AI's hand would give a Unit Taunt or more stats, or the AI has no
//! other play. R5888008: a hand or field card that would vanilla it or make it attack lifts R5691021's hold
//! too. Old Grum is Tradable (issue #9131), and that hold never drops its Trade (R7403000).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::last_resort::{in_hand, library, offered, plays, turn_plays};
use super::support::{AI, det, register_cards, scenario};

const TREATLER: &str = "classicplus-018";
const GRUM: &str = "felinorsvshumans-037";
const VANILLA: &str = "core-008";
/// Core #25: a (4) 7/7 with Armor 7, which 3 mana does not pay for.
const SEVEN_SEVEN: &str = "core-025";
/// Core #60 Bear Honeypot: a Trap.
const TRAP: &str = "core-060";
/// Core #64 Gifted Program, a Field Spell.
const FIELD_SPELL: &str = "core-064";
/// Core #18 Bread and Butter, a Field Trap.
const FIELD_TRAP: &str = "core-018";
/// Classic+ #57 Book of Stats: "Give a Unit +1/+1."
const BOOK_OF_STATS: &str = "classicplus-057";
/// Training Grounds #12 Fortify: "Give a Unit +Health, +Armor and Taunt."
const FORTIFY: &str = "traininggrounds-012";
/// Core #14 Jlockeed's Weapons: "Aura: Your Units have +Attack, Rush and First Strike."
const WEAPONS: &str = "core-014";
/// Training Grounds #2 Personal Trainer: "Cry: Give another friendly Human +1/+1."
const TRAINER: &str = "traininggrounds-002";
/// Felinors vs Humans #135 Plagiarized: Seedling Mind: "End of turn: Gain +1/+1."
const SEEDLING: &str = "felinorsvshumans-135";

fn ai_side(mana: i32, hand: Value, backrow: Value) -> Value {
    json!({ "mana": mana, "hand": hand, "backrow": backrow, "library": library() })
}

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
    let trade = ActionBody::Trade {
        instance_id: treatler,
    };
    assert!(candidate_actions(&state, AI, Prices::NONE).contains(&trade));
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
    // R185: the enemy's trap is face-down to the AI, and every sampled world keeps the play.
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
    for other in [TRAINER, SEEDLING] {
        let state = scene("ai-grum-held", 3, json!([GRUM, other]), json!([]), json!([]));
        assert!(offered(&state, other), "{other}");
        assert!(!offered(&state, GRUM), "{other}");
    }
    let tight = scene("ai-grum-tight", 2, json!([GRUM, VANILLA]), json!([]), json!([]));
    for k in ["ai-grum-tight-k1", "ai-grum-tight-k2"] {
        assert!(!turn_plays(&tight, k, GRUM), "{k}");
    }
}

/// `state` with the AI's Trades spent, so R5691021's hold alone decides Old Grum's play.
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
        let tradable = scene(
            "ai-grum-support",
            3,
            json!([GRUM, VANILLA, support]),
            json!([]),
            json!([]),
        );
        assert!(offered(&tradable, GRUM), "{support}");
    }
}

/// Stinkyscape+ #23 GIGA-ify: "… If it's a Unit, give it +1/+1. Make it GIGA …"; Radiant: "Give each that's a Unit +2/+2".
const GIGA_IFY: &str = "stinkyscapeplus-023";
/// Stinkyscape+ #41 Mend Projector, a Field Spell: "End of turn: Heal all your Units to full and give them +Health."
const MEND_PROJECTOR: &str = "stinkyscapeplus-041";
/// Classic+ #50 Adaptive Growth: "… Otherwise, give all Units +1/+1." (Radiant: "give your Units").
const ADAPTIVE_GROWTH: &str = "classicplus-050";
/// Stinkyscape #23 Warp Disruptor, a Field Spell: "Aura: Units can't be in Defense Position and have +Attack."
const WARP_DISRUPTOR: &str = "stinkyscape-023";
/// Stinkyscape+ #74 Galaxia, a Unit: "Aura: The first Unit you play each turn gets +Attack" (both faces).
const GALAXIA: &str = "stinkyscapeplus-074";
/// Meditative #35 RCTA (CN), a Spell: "Give a non-CN permanent the CN tag and +2/+2." (both faces).
const RCTA: &str = "meditative-035";
/// Infinite Assault #87 Swarm Shield, a Trap: "Summon three Workers. Give them Taunt."
const SWARM_SHIELD: &str = "infiniteassault-087";

#[test]
fn r5691021_the_ai_may_play_old_grum_holding_a_card_whose_text_gives_by_it_or_them_or_all_units() {
    for support in [
        GIGA_IFY,
        MEND_PROJECTOR,
        ADAPTIVE_GROWTH,
        WARP_DISRUPTOR,
        GALAXIA,
        RCTA,
    ] {
        for radiant in [false, true] {
            let state = no_trades(scene(
                "ai-grum-support-by-pronoun",
                3,
                json!([GRUM, VANILLA, { "def": support, "radiant": radiant }]),
                json!([]),
                json!([]),
            ));
            assert!(offered(&state, GRUM), "{support} radiant {radiant}");
        }
    }
}

#[test]
fn r5691021_a_trap_that_gives_taunt_to_the_tokens_it_summons_supports_no_old_grum() {
    let state = no_trades(scene(
        "ai-grum-token-taunt",
        3,
        json!([GRUM, VANILLA, SWARM_SHIELD]),
        json!([]),
        json!([]),
    ));
    assert!(!offered(&state, GRUM));
}

#[test]
fn r5691021_the_ai_may_play_old_grum_with_nothing_else_to_spend_its_mana_on() {
    let state = no_trades(scene(
        "ai-grum-alone",
        3,
        json!([GRUM, SEVEN_SEVEN]),
        json!([]),
        json!([]),
    ));
    assert!(offered(&state, GRUM));
    let state = no_trades(scene(
        "ai-grum-alone",
        3,
        json!([GRUM, TREATLER]),
        json!([]),
        json!([]),
    ));
    assert!(!offered(&state, TREATLER));
    assert!(offered(&state, GRUM));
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

/// Whether the search holds a Trade of Old Grum.
fn trades_grum(state: &GameState) -> bool {
    let grum = grum_of(state).id;
    candidate_actions(state, AI, Prices::NONE)
        .iter()
        .any(|action| matches!(action, ActionBody::Trade { instance_id } if *instance_id == grum))
}

#[test]
fn r5888008_r7867003_r7403000_old_grum_may_be_traded_and_a_card_of_the_ais_that_frees_it_lifts_its_hold() {
    let state = scene("ai-grum-dead", 3, json!([GRUM, VANILLA]), json!([]), json!([]));
    assert!(
        !dead_in_hand(&state, AI, &grum_of(&state)),
        "the crystals pay for it, so it is no dead card"
    );
    assert!(!offered(&state, GRUM), "R5691021's hold: another play stands");
    assert!(trades_grum(&state), "R7403000: the hold leaves its Trade");
    let freed = scene(
        "ai-grum-silence",
        3,
        json!([GRUM, VANILLA, SILENCE]),
        json!([]),
        json!([]),
    );
    assert!(!trades_grum(&freed), "R7403000: a freed one is kept for its play");
    assert!(offered(&freed, GRUM));
    let mutate = scene(
        "ai-grum-mutate",
        3,
        json!([GRUM, VANILLA]),
        json!([{ "def": MUTATE }]),
        json!([]),
    );
    assert!(offered(&mutate, GRUM));
    register_cards();
    let normalizer = scenario(json!({
        "seed": "ai-grum-normalizer",
        "p1": { "mana": 3, "hand": [GRUM, VANILLA], "field": [NORMALIZER], "library": library() },
        "p2": { "hand": [VANILLA], "library": library() },
    }))
    .state()
    .clone();
    assert!(offered(&normalizer, GRUM));
}

/// R10742019: each listed side a candidate plays `treant` onto.
fn treant_sides(actions: &[ActionBody], treant: &str) -> Vec<PlayerId> {
    let mut sides: Vec<PlayerId> = actions
        .iter()
        .filter_map(|action| match action {
            ActionBody::Play {
                instance_id,
                zone: Some(zone),
                ..
            } if instance_id == treant => Some(zone.player.unwrap_or(AI)),
            _ => None,
        })
        .collect();
    sides.sort();
    sides.dedup();
    sides
}

#[test]
fn r10742019_the_ai_plays_a_base_gold_treant_across_alone() {
    const GOLD_TREANT: &str = "vainglorious-141";
    let across = AI.opponent();
    for (radiant, listed, tried) in [
        (false, vec![AI, across], vec![across]),
        (true, vec![AI], vec![AI]),
    ] {
        let state = scene(
            "ai-gold-treant",
            2,
            json!([{ "def": GOLD_TREANT, "radiant": radiant }, VANILLA]),
            json!([]),
            json!([]),
        );
        let treant = in_hand(&state, GOLD_TREANT);
        assert_eq!(
            treant_sides(&legal_actions(&state, AI), &treant),
            listed,
            "radiant {radiant}"
        );
        assert_eq!(
            treant_sides(&candidate_set(&state, AI), &treant),
            tried,
            "radiant {radiant}"
        );
    }
}
