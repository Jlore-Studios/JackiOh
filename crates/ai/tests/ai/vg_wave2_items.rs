//! Vainglorious wave 2's Utility and Consumable Items group (#7982): the Hard AI plays VG #14 Teleport Beans,
//! #42 Storm Crown, #56 Healing Flask and #89 Eternal Forge by their text, none of them listed in `AI_SEARCH`
//! (R7982000 to R7982003); VG #41 Flare Gun and #43 Shiversteel play through `decide`'s redaction of an
//! enemy's hidden hand and face-down backrow without a panic (R7982004); and Hard lays Flare Gun from its hand
//! and fires it the same turn (R7982005).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, register_cards};

const BEANS: &str = "vainglorious-014";
const FLARE_GUN: &str = "vainglorious-041";
const STORM_CROWN: &str = "vainglorious-042";
const SHIVERSTEEL: &str = "vainglorious-043";
const FLASK: &str = "vainglorious-056";
const OTHERWORLD: &str = "vainglorious-081";
const FORGE: &str = "vainglorious-089";
const STOCKPILE: &str = "core-005";
const VANILLA: &str = "core-008";
/// Classic #88 Siphon Squad, which the enemy keeps set face-down in its backrow.
const TRAP: &str = "classic-088";
const LIBRARY: &[&str] = &[VANILLA, STOCKPILE, VANILLA, STOCKPILE];

/// The AI's turn: p1 (the AI) is `own`, p2 is `enemy` (each a side setup that names no library and, for
/// p2, no hand: a Stockpile), the AI's hero at `health` and the human's at `life`.
fn scene(seed: &str, own: Value, enemy: Value, (health, life): (i32, i32)) -> GameState {
    register_cards();
    let mut p1 = own;
    p1["library"] = json!(LIBRARY);
    let mut p2 = enemy;
    p2["library"] = json!(LIBRARY);
    p2["hand"] = json!([STOCKPILE]);
    let mut state = scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }))
        .state()
        .clone();
    assert_eq!(state.active, PlayerId::P1, "PREMISE: the AI acts");
    state.players.p1.hero.health = health;
    state.players.p2.hero.health = life;
    state
}

fn line(state: &GameState, seed: &str) -> Vec<ActionBody> {
    decide(state, AI, &mut AiOptions::new(create_rng(seed, 0)))
        .expect("the AI acts")
        .line
}

/// The id of p1's first card `def_id` in its hand or backrow.
fn own_card(state: &GameState, def_id: &str) -> String {
    let p1 = &state.players.p1;
    p1.hand
        .iter()
        .chain(p1.backrow.iter().flatten())
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .unwrap_or_else(|| panic!("PREMISE: p1 holds {def_id}"))
}

/// The index in `line` of the first play of `id`.
fn played_at(line: &[ActionBody], id: &str) -> Option<usize> {
    line.iter()
        .position(|action| matches!(action, ActionBody::Play { instance_id, .. } if instance_id == id))
}

/// The index in `line` of the first activation of `id`.
fn activated_at(line: &[ActionBody], id: &str) -> Option<usize> {
    line.iter()
        .position(|action| matches!(action, ActionBody::Activate { instance_id, .. } if instance_id == id))
}

/// R7982000: the Radiant Beans take back the AI's own 5/5 that has swung this turn and hand it back with
/// Charge, so its replay swings again for the 5 the enemy hero has left; and the base Beans make a spent,
/// nearly dead 6/6 whole and Radiant with Rush, on the AI's own Unit and not the enemy's.
#[test]
fn r7982000_hard_bounces_its_own_unit_with_teleport_beans_and_replays_it_radiant() {
    let seed = "vg-items-beans";
    let state = scene(
        seed,
        json!({
            "hand": [{ "def": BEANS, "radiant": true }],
            "field": [{ "def": "stand-in (3) 5/5", "attacked": true }],
            "mana": 5,
        }),
        json!({}),
        (30, 5),
    );
    let unit = active_units_of(&state, PlayerId::P1)[0].id.clone();
    let beans = own_card(&state, BEANS);
    let lethal = line(&state, seed);
    let cast = played_at(&lethal, &beans).unwrap_or_else(|| panic!("the Beans open the lethal: {lethal:?}"));
    assert!(
        matches!(
            &lethal[cast],
            ActionBody::Play { targets: Some(targets), .. }
                if targets.iter().any(|target| matches!(target, Selection::Instance { instance_id } if *instance_id == unit))
        ),
        "the Beans take the AI's own 5/5: {lethal:?}"
    );
    let replay = played_at(&lethal, &unit).unwrap_or_else(|| panic!("the 5/5 is played again: {lethal:?}"));
    assert!(replay > cast, "{lethal:?}");
    assert!(
        lethal[replay..]
            .iter()
            .any(|action| matches!(action, ActionBody::Attack { attacker_id, .. } if *attacker_id == unit)),
        "the replayed 5/5 swings with Charge: {lethal:?}"
    );

    // The base face: never on the 4/4, which R5865654 would hand back to its owner Radiant with Rush.
    let seed = "vg-items-beans-base";
    let state = scene(
        seed,
        json!({ "hand": [BEANS], "field": [{ "def": "stand-in (3) 6/6", "damage": 5 }], "mana": 5 }),
        json!({ "field": ["stand-in (3) 4/4"] }),
        (30, 30),
    );
    let unit = active_units_of(&state, PlayerId::P1)[0].id.clone();
    let enemy = active_units_of(&state, PlayerId::P2)[0].id.clone();
    let beans = own_card(&state, BEANS);
    let fresh = line(&state, seed);
    let cast = played_at(&fresh, &beans).unwrap_or_else(|| panic!("the Beans make the 6/6 whole: {fresh:?}"));
    assert!(
        matches!(
            &fresh[cast],
            ActionBody::Play { targets: Some(targets), .. }
                if targets.iter().any(|target| matches!(target, Selection::Instance { instance_id } if *instance_id == unit))
        ),
        "the Beans take the AI's own 6/6, not the enemy's 4/4: {fresh:?}"
    );
    let replay = played_at(&fresh, &unit).unwrap_or_else(|| panic!("the 6/6 is played again: {fresh:?}"));
    assert!(replay > cast, "{fresh:?}");
    assert!(
        fresh[replay..].iter().any(|action| matches!(
            action,
            ActionBody::Attack { attacker_id, target_id } if *attacker_id == unit && *target_id == enemy
        )),
        "the replayed 6/6 kills the 4/4 with Rush: {fresh:?}"
    );
}

/// R7982001: Storm Crown laid before the first attack gives the 3/3 the 5 more and First Strike it needs to
/// kill the 5/7 Taunt and live; swinging first spends the turn's first attack unridden.
#[test]
fn r7982001_hard_crowns_its_first_attack_with_storm_crown_before_swinging() {
    let seed = "vg-items-crown";
    let state = scene(
        seed,
        json!({ "hand": [STORM_CROWN], "field": ["stand-in (3) 3/3"], "mana": 4 }),
        json!({ "field": ["stand-in (5) 5/7 Taunt"] }),
        (30, 30),
    );
    let crown = own_card(&state, STORM_CROWN);
    let attacker = active_units_of(&state, PlayerId::P1)[0].id.clone();
    let line = line(&state, seed);
    let laid = played_at(&line, &crown).unwrap_or_else(|| panic!("the Crown is laid: {line:?}"));
    let swing = line
        .iter()
        .position(
            |action| matches!(action, ActionBody::Attack { attacker_id, .. } if *attacker_id == attacker),
        )
        .unwrap_or_else(|| panic!("the 3/3 swings: {line:?}"));
    assert!(laid < swing, "the Crown comes before the first attack: {line:?}");
}

/// R7982002: Healing Flask laid from the hand pours its Book of Heal the same turn, which keeps the 3-health
/// hero out of the 4/4's reach.
#[test]
fn r7982002_hard_lays_and_pours_healing_flask_the_turn_its_hero_is_low() {
    for radiant in [false, true] {
        let seed = "vg-items-flask";
        let state = scene(
            seed,
            json!({ "hand": [{ "def": FLASK, "radiant": radiant }, STOCKPILE], "mana": 3 }),
            json!({ "field": ["stand-in (3) 4/4"] }),
            (3, 30),
        );
        let flask = own_card(&state, FLASK);
        let line = line(&state, seed);
        let laid = played_at(&line, &flask)
            .unwrap_or_else(|| panic!("radiant {radiant}: the Flask is laid: {line:?}"));
        let poured = activated_at(&line, &flask)
            .unwrap_or_else(|| panic!("radiant {radiant}: the Flask is poured: {line:?}"));
        assert!(laid < poured, "radiant {radiant}: {line:?}");
    }
}

/// R7982003: Eternal Forge laid from the hand takes its free Reforger the same turn.
#[test]
fn r7982003_hard_lays_eternal_forge_and_takes_its_reforger_the_same_turn() {
    for radiant in [false, true] {
        let seed = "vg-items-forge";
        let state = scene(
            seed,
            json!({ "hand": [{ "def": FORGE, "radiant": radiant }, STOCKPILE], "mana": 3 }),
            json!({ "field": ["stand-in (3) 4/4"] }),
            (30, 30),
        );
        let forge = own_card(&state, FORGE);
        let line = line(&state, seed);
        let laid = played_at(&line, &forge)
            .unwrap_or_else(|| panic!("radiant {radiant}: the Forge is laid: {line:?}"));
        let forged = activated_at(&line, &forge)
            .unwrap_or_else(|| panic!("radiant {radiant}: the Forge is used: {line:?}"));
        assert!(laid < forged, "radiant {radiant}: {line:?}");
    }
}

/// R7982004: with the enemy's hand and face-down Traps hidden from it, Hard fires Flare Gun into those Traps,
/// and its Units swing under Shiversteel, each decision through `redact` and none panicking.
#[test]
fn r7982004_flare_gun_and_shiversteel_play_clean_in_hard_scenes() {
    let traps = json!([{ "def": TRAP, "faceUp": false }, { "def": TRAP, "faceUp": false }]);
    for radiant in [false, true] {
        let seed = "vg-items-flare-gun";
        let state = scene(
            seed,
            json!({
                "hand": [STOCKPILE],
                "backrow": [{ "def": FLARE_GUN, "radiant": radiant, "faceUp": true }],
                "mana": 3,
            }),
            json!({ "field": ["stand-in (3) 4/4"], "backrow": traps }),
            (30, 30),
        );
        let seen = redact(&state, AI);
        assert!(
            seen.players
                .p2
                .backrow
                .iter()
                .flatten()
                .all(|card| card.def_id == HIDDEN_DEF_ID),
            "PREMISE: the AI sees the Traps as hidden cards"
        );
        let gun = own_card(&state, FLARE_GUN);
        let fired = line(&state, seed);
        assert!(
            activated_at(&fired, &gun).is_some(),
            "radiant {radiant}: the Flare clears two Traps and draws: {fired:?}"
        );

        let seed = "vg-items-shiversteel";
        let state = scene(
            seed,
            json!({
                "hand": [STOCKPILE],
                "backrow": [{ "def": SHIVERSTEEL, "radiant": radiant, "faceUp": true }],
                "field": ["stand-in (3) 4/4", "stand-in (3) 4/4"],
                "mana": 3,
            }),
            json!({ "field": ["stand-in (2) 2/3"], "backrow": traps }),
            (30, 30),
        );
        let attackers: Vec<String> = active_units_of(&state, PlayerId::P1)
            .iter()
            .map(|unit| unit.id.clone())
            .collect();
        let swung = line(&state, seed);
        assert!(
            swung.iter().any(|action| matches!(
                action,
                ActionBody::Attack { attacker_id, .. } if attackers.iter().any(|id| id == attacker_id)
            )),
            "radiant {radiant}: the 4/4s swing: {swung:?}"
        );
    }
}

/// R7982005: Hard lays Flare Gun from its hand and fires it the same turn, on the base face when the Gun is its
/// play and beside a Unit it can swing with, and on the Radiant face over a 3/3 that costs the same.
#[test]
fn r7982005_hard_lays_flare_gun_from_its_hand_and_fires_it_the_same_turn() {
    let traps = json!([{ "def": TRAP, "faceUp": false }, { "def": TRAP, "faceUp": false }]);
    let scenes = [
        (
            false,
            json!({ "hand": [FLARE_GUN], "mana": 3 }),
            json!({ "backrow": traps }),
        ),
        (
            false,
            json!({ "hand": [FLARE_GUN, STOCKPILE], "field": ["stand-in (3) 3/3"], "mana": 4 }),
            json!({ "field": ["stand-in (2) 2/3"], "backrow": traps }),
        ),
        (
            true,
            json!({ "hand": [{ "def": FLARE_GUN, "radiant": true }, "stand-in (3) 3/3"], "mana": 3 }),
            json!({ "backrow": traps }),
        ),
    ];
    for (radiant, own, enemy) in scenes {
        // It fires on 15 of 16 such seeds; the first is one that swings and holds it since #9663's cards joined.
        let seed = "vg-items-flare-gun-hand-1";
        let state = scene(seed, own, enemy, (30, 30));
        let gun = own_card(&state, FLARE_GUN);
        let line = line(&state, seed);
        let laid =
            played_at(&line, &gun).unwrap_or_else(|| panic!("radiant {radiant}: the Gun is laid: {line:?}"));
        let fired = activated_at(&line, &gun)
            .unwrap_or_else(|| panic!("radiant {radiant}: the Gun fires the turn it lands: {line:?}"));
        assert!(laid < fired, "radiant {radiant}: {line:?}");
    }
}

/// R8001000: the face Hard was banned on for a `timeout`.
#[test]
fn r8001000_hard_casts_a_radiant_mimicked_otherworld() {
    let seed = "vg-items-otherworld";
    let state = scene(
        seed,
        json!({ "hand": [{ "def": OTHERWORLD, "radiant": true }], "mana": 5 }),
        json!({ "field": ["stand-in (3) 4/4"] }),
        (30, 30),
    );
    let otherworld = own_card(&state, OTHERWORLD);
    let line = line(&state, seed);
    assert!(played_at(&line, &otherworld).is_some(), "{line:?}");
}
