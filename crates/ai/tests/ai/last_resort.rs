//! Issue #4783 (R4783040): the AI keeps Classic #37 Last Hurrah and Stinkyscape+ #79 A Glimpse into the
//! Endless Sea for a last resort. A play of either is a candidate only while the AI's times are dire (its
//! life at most `AI_LAST_RESORT_DIRE_LIFE`, or the enemy's board threatening its life next turn) or it has
//! no other play, having played no card this turn; Glimpse also while a card of its own would shuffle
//! cards back into its deck. The Trade of a Tradable Last Hurrah stays a candidate.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, register_cards, scenario};

const HURRAH: &str = "classic-037";
const GLIMPSE: &str = "stinkyscapeplus-079";
const VANILLA: &str = "core-008";
/// Core #25: a (4) 7/7 with Armor 7, which 1 mana does not pay for.
const SEVEN_SEVEN: &str = "core-025";
const MENACE: &str = "core-019";
/// Classic #30 Recycle: "Shuffle your graveyard into your deck. Draw 1."
const RECYCLE: &str = "classic-030";
/// Stinkyscape+ #24 Forced Propagation: "Shuffle copies of it into your deck."
const PROPAGATION: &str = "stinkyscapeplus-024";

pub(super) fn library() -> Value {
    json!([VANILLA, VANILLA, VANILLA, VANILLA, VANILLA])
}

fn scene(seed: &str, mana: i32, health: i32, hand: Value, field: Value) -> GameState {
    scene_with_deck(seed, mana, health, hand, field, library())
}

fn scene_with_deck(seed: &str, mana: i32, health: i32, hand: Value, field: Value, deck: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed,
        "p1": { "mana": mana, "health": health, "hand": hand, "library": deck },
        "p2": { "hand": [VANILLA], "field": field, "library": library() },
    }))
    .state()
    .clone()
}

pub(super) fn in_hand(state: &GameState, def_id: &str) -> String {
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .expect("the card is in the AI's hand")
}

pub(super) fn plays(action: &ActionBody, id: &str) -> bool {
    matches!(action, ActionBody::Play { instance_id, .. } if instance_id == id)
}

pub(super) fn offered(state: &GameState, def_id: &str) -> bool {
    let id = in_hand(state, def_id);
    candidate_actions(state, AI, Prices::NONE)
        .iter()
        .any(|action| plays(action, &id))
}

pub(super) fn turn_plays(state: &GameState, seed: &str, def_id: &str) -> bool {
    let id = in_hand(state, def_id);
    play_ai_turn(state, AI, &mut AiOptions::new(create_rng(seed, 0)))
        .decisions
        .iter()
        .any(|decision| plays(&decision.action, &id))
}

#[test]
fn r4783040_the_ai_holds_last_hurrah_while_it_has_another_play() {
    let state = scene(
        "ai-hurrah-held",
        1,
        HERO_HEALTH,
        json!([HURRAH, VANILLA]),
        json!([]),
    );
    let hurrah = in_hand(&state, HURRAH);
    assert!(
        legal_actions(&state, AI)
            .iter()
            .any(|action| plays(action, &hurrah))
    );
    assert!(!offered(&state, HURRAH));
    assert!(offered(&state, VANILLA));
    let trade = ActionBody::Trade { instance_id: hurrah };
    assert!(candidate_actions(&state, AI, Prices::NONE).contains(&trade));
    // Once the Vanilla is played the hand holds nothing else, but the turn has had its play: no deck draw.
    for k in ["ai-hurrah-held-k1", "ai-hurrah-held-k2"] {
        assert!(!turn_plays(&state, k, HURRAH), "{k}");
    }
}

#[test]
fn r4783040_the_ai_plays_last_hurrah_when_its_times_are_dire() {
    // R9738000: twelve cards to draw are worth the fatigue after, up to 9 of the 10 life; five are not.
    let state = scene_with_deck(
        "ai-hurrah-dire",
        1,
        AI_LAST_RESORT_DIRE_LIFE,
        json!([HURRAH, VANILLA]),
        json!([]),
        json!(vec![VANILLA; 12]),
    );
    assert!(offered(&state, HURRAH));
    assert!(turn_plays(&state, "ai-hurrah-dire-k1", HURRAH));
    let state = scene(
        "ai-hurrah-dire",
        1,
        AI_LAST_RESORT_DIRE_LIFE + 1,
        json!([HURRAH, VANILLA]),
        json!([]),
    );
    assert!(!offered(&state, HURRAH));
}

#[test]
fn r4783040_the_ai_may_play_last_hurrah_facing_lethal_on_the_board() {
    let state = scene(
        "ai-hurrah-lethal",
        1,
        20,
        json!([HURRAH, VANILLA]),
        json!([MENACE, MENACE, MENACE]),
    );
    assert!(face_threat(&state, HUMAN) >= 20);
    assert!(offered(&state, HURRAH));
    let state = scene(
        "ai-hurrah-lethal",
        1,
        20,
        json!([HURRAH, VANILLA]),
        json!([MENACE]),
    );
    assert!(!offered(&state, HURRAH));
}

#[test]
fn r4783040_the_ai_plays_last_hurrah_when_it_has_no_other_play() {
    let state = scene(
        "ai-hurrah-no-play",
        1,
        HERO_HEALTH,
        json!([HURRAH, SEVEN_SEVEN]),
        json!([]),
    );
    assert!(offered(&state, HURRAH));
    assert!(turn_plays(&state, "ai-hurrah-no-play-k1", HURRAH));
}

#[test]
fn r4783040_the_ai_holds_glimpse_while_it_has_another_play() {
    let state = scene(
        "ai-glimpse-held",
        5,
        HERO_HEALTH,
        json!([GLIMPSE, VANILLA]),
        json!([]),
    );
    assert!(!offered(&state, GLIMPSE));
    for k in ["ai-glimpse-held-k1", "ai-glimpse-held-k2"] {
        assert!(!turn_plays(&state, k, GLIMPSE), "{k}");
    }
    let dire = scene(
        "ai-glimpse-held",
        5,
        AI_LAST_RESORT_DIRE_LIFE,
        json!([GLIMPSE, VANILLA]),
        json!([]),
    );
    assert!(offered(&dire, GLIMPSE));
}

#[test]
fn r4783040_the_ai_may_play_glimpse_holding_a_card_that_shuffles_cards_back_into_its_deck() {
    for refill in [RECYCLE, PROPAGATION] {
        let state = scene(
            "ai-glimpse-refill",
            5,
            HERO_HEALTH,
            json!([GLIMPSE, VANILLA, refill]),
            json!([]),
        );
        assert!(offered(&state, GLIMPSE), "{refill}");
    }
    let state = scene(
        "ai-glimpse-refill",
        5,
        HERO_HEALTH,
        json!([HURRAH, VANILLA, RECYCLE]),
        json!([]),
    );
    assert!(!offered(&state, HURRAH));
}

/// Classic #28 Second Wind: "discard your hand and exile your deck", then Flashback on its graveyard.
const SECOND_WIND: &str = "classic-028";

/// Whether Hard casts a base Second Wind on turn 9 with 4 mana and 12 cards in its deck, on each of four
/// seeds.
fn winds(field: Value, theirs: Value, graveyard: Value) -> [bool; 4] {
    register_cards();
    let library = [VANILLA; 12];
    let state = scenario(json!({
        "seed": "r9738000-wind", "active": AI, "turn": 9,
        "p1": {
            "mana": 4, "hand": [SECOND_WIND], "field": field, "library": library, "graveyard": graveyard,
        },
        "p2": { "hand": [VANILLA], "field": theirs, "library": library },
    }))
    .state()
    .clone();
    ["r9738000-a", "r9738000-b", "r9738000-c", "r9738000-d"].map(|seed| turn_plays(&state, seed, SECOND_WIND))
}

/// R9738000: before it, the AI emptied its deck here on every seed.
#[test]
fn r9738000_hard_keeps_its_deck_when_ahead() {
    let ahead = winds(json!([VANILLA, VANILLA, VANILLA]), json!([VANILLA]), json!([]));
    assert_eq!(ahead, [false; 4]);
}

/// R9738000: the damage to come is a price, not a ban: with a graveyard to flash back, the card is worth it.
#[test]
fn r9738000_hard_still_casts_second_wind_with_a_graveyard_to_play() {
    let even = winds(
        json!([VANILLA]),
        json!([VANILLA]),
        json!(["core-005", "core-005", "core-011"]),
    );
    assert_eq!(even, [true; 4]);
}
