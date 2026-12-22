//! VG-L's Utility Items, scouts and boots (#7989, R7989000): Hard plays them unlisted, and with no panic
//! against VG #103 Crystal Hoarder beside a face-down card (R7985001).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, is_legal, register_cards};

const WAR_TREADS: &str = "vainglorious-108";
const SCOUT_TRAP: &str = "vainglorious-114";
const SCOUT_MINE: &str = "vainglorious-115";
const CONTRAPTION: &str = "vainglorious-116";
const AFTERSHOCK: &str = "vainglorious-117";
const EVE_OF_HARVEST: &str = "vainglorious-118";
const TRAVEL_BOOTS: &str = "vainglorious-134";
const JOURNEY_BOOTS: &str = "vainglorious-135";
const LORELAI: &str = "vainglorious-152";
const SUPERSCOUT: &str = "vainglorious-216";
/// Its aura reads its controller's Spell Damage, a face-down card's among them.
const CRYSTAL_HOARDER: &str = "vainglorious-103";
const SHEEPISH: &str = "core-041";
/// 1 mana, deal 3 damage.
const LUNAR_ECLIPSE: &str = "core-035";
const STOCKPILE: &str = "core-005";
const VANILLA: &str = "core-008";
const LIBRARY: &[&str] = &[VANILLA, STOCKPILE, VANILLA, STOCKPILE];

/// This group's thirteen cards: none may keep an "unjudged" waiver.
const GROUP: &[&str] = &[
    WAR_TREADS,
    SCOUT_TRAP,
    SCOUT_MINE,
    CONTRAPTION,
    AFTERSHOCK,
    EVE_OF_HARVEST,
    TRAVEL_BOOTS,
    JOURNEY_BOOTS,
    "vainglorious-136",
    "vainglorious-137",
    "vainglorious-140",
    LORELAI,
    SUPERSCOUT,
];

/// The AI's turn (p1) with `mana`: `hand`, `backrow` and its field `own` against the human's field `enemy`,
/// the human's hero at `life`.
fn scene(
    seed: &str,
    mana: i32,
    hand: Value,
    backrow: Value,
    own: Value,
    enemy: Value,
    life: i32,
) -> GameState {
    register_cards();
    let mut state = scenario(json!({
        "seed": seed,
        "p1": { "hand": hand, "backrow": backrow, "field": own, "library": LIBRARY, "mana": mana },
        "p2": { "hand": [STOCKPILE], "field": enemy, "library": LIBRARY },
    }))
    .state()
    .clone();
    state.players.p2.hero.health = life;
    state
}

fn decide_at(state: &GameState, seed: &str) -> Decision {
    decide(state, AI, &mut AiOptions::new(create_rng(seed, 0))).expect("the AI acts")
}

/// The ids of the AI's cards of `def_id` in hand, on its field and in its backrow.
fn ids_of(state: &GameState, def_id: &str) -> Vec<String> {
    let player = &state.players[AI];
    let hand = player.hand.iter();
    let units = player.units.iter().flatten().flat_map(|pile| pile.iter());
    let backrow = player.backrow.iter().flatten();
    hand.chain(units)
        .chain(backrow)
        .filter(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .collect()
}

/// Whether `line` plays the AI's `def_id` from its hand.
fn plays(line: &[ActionBody], state: &GameState, def_id: &str) -> bool {
    let ids = ids_of(state, def_id);
    line.iter()
        .any(|action| matches!(action, ActionBody::Play { instance_id, .. } if ids.contains(instance_id)))
}

/// Whether `line` activates the AI's `def_id`.
fn activates(line: &[ActionBody], state: &GameState, def_id: &str) -> bool {
    let ids = ids_of(state, def_id);
    line.iter()
        .any(|action| matches!(action, ActionBody::Activate { instance_id, .. } if ids.contains(instance_id)))
}

/// Hard's line, checked free of a caught panic and opening on a legal action.
fn clean_line(state: &GameState, seed: &str) -> Vec<ActionBody> {
    let decision = decide_at(state, seed);
    assert_eq!(decision.first_sim_panic, None, "no panic caught");
    assert_eq!(decision.stats.sim_panics, 0);
    assert!(is_legal(state, AI, &decision.action));
    decision.line
}

/// A Crystal Hoarder beside a face-down Trap, which the AI's redacted copy reads as `ai:hidden`.
fn hoarder_and_hidden(seed: &str, hand: Value) -> GameState {
    register_cards();
    scenario(json!({
        "seed": seed,
        "p1": { "hand": hand, "mana": 3, "library": LIBRARY },
        "p2": {
            "hand": [VANILLA],
            "field": [{ "def": CRYSTAL_HOARDER, "lane": 3 }],
            "backrow": [SHEEPISH],
            "library": LIBRARY,
        },
    }))
    .state()
    .clone()
}

/// R7989000, R7985001: the record banned VG #114 for `error` at Hard, the search's `ai:hidden` panic; Hard
/// sets it against the Hoarder and the hidden card, on both faces, and catches no panic.
#[test]
fn r7989000_hard_sets_scout_trap_facing_a_hoarder_and_a_hidden_card_with_no_panic() {
    for radiant in [false, true] {
        let seed = "vg-l-scout-trap-hidden";
        let state = hoarder_and_hidden(seed, json!([{ "def": SCOUT_TRAP, "radiant": radiant }]));
        let line = clean_line(&state, seed);
        assert!(
            plays(&line, &state, SCOUT_TRAP),
            "radiant {radiant}: the Trap set: {line:?}"
        );
    }
}

/// R7989000, R7985001: as VG #114, VG #134 Travel Boots, which the record banned for 18 such errors at Hard.
#[test]
fn r7989000_hard_plays_travel_boots_facing_a_hoarder_and_a_hidden_card_with_no_panic() {
    for radiant in [false, true] {
        let seed = "vg-l-travel-boots-hidden";
        let state = hoarder_and_hidden(
            seed,
            json!([{ "def": TRAVEL_BOOTS, "radiant": radiant }, "stand-in (1) 2/2"]),
        );
        let line = clean_line(&state, seed);
        assert!(
            plays(&line, &state, TRAVEL_BOOTS),
            "radiant {radiant}: the Boots played: {line:?}"
        );
    }
}

/// R7989000: VG #114 Scout Trap and VG #115 Scout Mine are set with mana to spare and nothing else to play.
#[test]
fn r7989000_hard_sets_scout_trap_and_scout_mine_with_spare_mana() {
    for scout in [SCOUT_TRAP, SCOUT_MINE] {
        let seed = "vg-l-scout-set";
        let state = scene(
            seed,
            6,
            json!([scout]),
            json!([]),
            json!([]),
            json!(["stand-in (2) 3/3"]),
            30,
        );
        let line = clean_line(&state, seed);
        assert!(plays(&line, &state, scout), "{scout} set: {line:?}");
    }
}

/// R7989000: VG #108 War Treads' Radiant Activate gives a fresh Unit Charge, for lethal.
#[test]
fn r7989000_hard_activates_war_treads_for_a_lethal_charge() {
    let seed = "vg-l-war-treads";
    let state = scene(
        seed,
        6,
        json!(["stand-in (1) 4/4"]),
        json!([{ "def": WAR_TREADS, "radiant": true, "faceUp": true }]),
        json!([]),
        json!([]),
        4,
    );
    let line = clean_line(&state, seed);
    assert!(
        activates(&line, &state, WAR_TREADS),
        "Charge opens the 4 damage the hero has left: {line:?}"
    );
}

/// R7989000: VG #117 Aftershock's Activate hits a random enemy, here only the hero, at 2 Health: lethal.
#[test]
fn r7989000_hard_activates_aftershock_for_lethal() {
    let seed = "vg-l-aftershock";
    let state = scene(
        seed,
        6,
        json!([STOCKPILE]),
        json!([{ "def": AFTERSHOCK, "faceUp": true }]),
        json!([]),
        json!([]),
        2,
    );
    let line = clean_line(&state, seed);
    assert!(
        activates(&line, &state, AFTERSHOCK),
        "2 damage to the hero at 2: {line:?}"
    );
}

/// R7989000: VG #135 Journey Boots gives its ready 3/3 Windfury, two hits for the 6 the hero has left.
#[test]
fn r7989000_hard_activates_journey_boots_for_a_lethal_windfury() {
    let seed = "vg-l-journey-boots";
    let state = scene(
        seed,
        6,
        json!([STOCKPILE]),
        json!([{ "def": JOURNEY_BOOTS, "faceUp": true }]),
        json!(["stand-in (1) 3/3"]),
        json!([]),
        6,
    );
    let line = clean_line(&state, seed);
    assert!(
        activates(&line, &state, JOURNEY_BOOTS),
        "Windfury doubles the 3/3's hit: {line:?}"
    );
}

/// R7989000: VG #152 Lorelai bounces the Taunt that stands between its 5/5 and the 5 the hero has left.
#[test]
fn r7989000_hard_activates_lorelai_to_bounce_a_taunt_for_lethal() {
    let seed = "vg-l-lorelai";
    let state = scene(
        seed,
        6,
        json!([STOCKPILE]),
        json!([]),
        json!([LORELAI, "stand-in (1) 5/5"]),
        json!(["stand-in (1) 0/9 Taunt"]),
        5,
    );
    let line = clean_line(&state, seed);
    assert!(
        activates(&line, &state, LORELAI),
        "the bounce opens the hero to the 5/5: {line:?}"
    );
}

/// R7989000: VG #216 Superscout 2000's Activate summons a free Scout into an empty backrow.
#[test]
fn r7989000_hard_activates_superscout_2000_for_a_free_scout() {
    let seed = "vg-l-superscout";
    let state = scene(
        seed,
        6,
        json!([STOCKPILE]),
        json!([{ "def": SUPERSCOUT, "faceUp": true }]),
        json!([]),
        json!(["stand-in (2) 3/3"]),
        30,
    );
    let line = clean_line(&state, seed);
    assert!(activates(&line, &state, SUPERSCOUT), "a free Scout: {line:?}");
}

/// R7989000: VG #116 Contraption's Activate is a free fused card for the hand.
#[test]
fn r7989000_hard_activates_contraption_for_a_free_card() {
    let seed = "vg-l-contraption";
    let state = scene(
        seed,
        6,
        json!([STOCKPILE]),
        json!([{ "def": CONTRAPTION, "faceUp": true }]),
        json!([]),
        json!(["stand-in (2) 3/3"]),
        30,
    );
    let line = clean_line(&state, seed);
    assert!(activates(&line, &state, CONTRAPTION), "a free card: {line:?}");
}

/// R7989000: VG #118 Eve of Harvest's Spell Damage +1 makes the Lunar Eclipse in hand lethal at 4.
#[test]
fn r7989000_hard_plays_eve_of_harvest_ahead_of_a_lethal_spell() {
    let seed = "vg-l-eve";
    let state = scene(
        seed,
        3,
        json!([EVE_OF_HARVEST, LUNAR_ECLIPSE]),
        json!([]),
        json!([]),
        json!([]),
        4,
    );
    let line = clean_line(&state, seed);
    assert!(
        plays(&line, &state, EVE_OF_HARVEST),
        "3 damage plus 1 for the 4 left: {line:?}"
    );
}

/// R7989000: VG #134 Travel Boots' aura gives a fresh 3/3 Rush, which kills the enemy's 3/1 at once.
#[test]
fn r7989000_hard_plays_travel_boots_to_rush_a_fresh_unit() {
    let seed = "vg-l-travel-boots";
    let state = scene(
        seed,
        2,
        json!([TRAVEL_BOOTS, "stand-in (1) 3/3"]),
        json!([]),
        json!([]),
        json!(["stand-in (3) 3/1"]),
        30,
    );
    let line = clean_line(&state, seed);
    assert!(
        plays(&line, &state, TRAVEL_BOOTS),
        "Rush trades the 3/3 into the 3/1: {line:?}"
    );
}

/// R8001000: a fresh 4/4 with the Treads' Rush kills the 9/4 and, Immune, lives.
#[test]
fn r8001000_hard_plays_war_treads_to_rush_a_fresh_unit() {
    let seed = "vg-l-war-treads-hand";
    let state = scene(
        seed,
        4,
        json!([WAR_TREADS, "core-019", "stand-in (1) 4/4"]),
        json!([]),
        json!([]),
        json!(["stand-in (3) 9/4"]),
        30,
    );
    let line = clean_line(&state, seed);
    assert!(
        plays(&line, &state, WAR_TREADS) && activates(&line, &state, WAR_TREADS),
        "the Rush trades for nothing: {line:?}"
    );
}

/// R8001000: the face banned for a `timeout`.
#[test]
fn r8001000_easy_plays_a_radiant_eve_of_harvest_ahead_of_a_spell() {
    let seed = "vg-l-eve-radiant";
    let state = scene(
        seed,
        3,
        json!([{ "def": EVE_OF_HARVEST, "radiant": true }, LUNAR_ECLIPSE]),
        json!([]),
        json!([]),
        json!([]),
        5,
    );
    let line = clean_line(&state, seed);
    assert!(
        plays(&line, &state, EVE_OF_HARVEST),
        "3 damage plus 2 for the 5 left: {line:?}"
    );
}

/// R7989000: no waiver of this group's cards still reads "unjudged".
#[test]
fn r7989000_no_waiver_of_the_group_reads_unjudged() {
    let tables: &[(&str, &[(&str, &str)])] = &[
        ("TURN_SCORER_WAIVED", TURN_SCORER_WAIVED),
        ("ACTIVATION_LINE_WAIVED", ACTIVATION_LINE_WAIVED),
        ("LAUNCH_DEATH_WAIVED", LAUNCH_DEATH_WAIVED),
        ("PLAGUE_BOMB_WAIVED", PLAGUE_BOMB_WAIVED),
        ("DISCOUNT_WAIVED", DISCOUNT_WAIVED),
        ("CLEAR_WAIVED", CLEAR_WAIVED),
        ("EXPENSIVE_WAIVED", EXPENSIVE_WAIVED),
        ("ATTACK_TRAP_WAIVED", ATTACK_TRAP_WAIVED),
        ("LAST_RESORT_WAIVED", LAST_RESORT_WAIVED),
        ("LAST_RESORT_REFILLED_WAIVED", LAST_RESORT_REFILLED_WAIVED),
        ("HELD_WHILE_DOOMED_WAIVED", HELD_WHILE_DOOMED_WAIVED),
        ("HELD_UNSUPPORTED_WAIVED", HELD_UNSUPPORTED_WAIVED),
        ("TRADED_UNFREED_WAIVED", TRADED_UNFREED_WAIVED),
    ];
    for (name, table) in tables {
        for (id, reason) in table.iter() {
            assert!(
                !(GROUP.contains(id) && reason.starts_with("unjudged")),
                "{name}: {id} still reads {reason:?}"
            );
        }
    }
}
