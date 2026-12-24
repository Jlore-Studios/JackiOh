//! Vainglorious wave 2's Power Items the sweep of record watched (#7981, `training/history/sweep-2026-12-19.md`):
//! VG #22 Sorrow Blade (R7981000), #23 Bonesaw (R7981001), #26 Tyrant's Monocle (R7981002), #28 Tension Bow
//! (R7981003) and #29 Serpent Mask (R7981004), each read by what the AI already had, and #30 Thieves Gloves,
//! whose hand copy is priced in each zone its play can take (R7981005).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, act, budget_counter, decision_prices_at, every_card, register_cards};

/// VG #22 Sorrow Blade: a 9/3 Field Spell, Animated on your turn; Choose one: First Strike and Rush, or Equip.
const SORROW_BLADE: &str = "vainglorious-022";
/// VG #23 Bonesaw: a 3/6 Field Spell, Animated on your turn, Pierce; Choose one: First Strike and Rush, or Equip.
const BONESAW: &str = "vainglorious-023";
/// VG #26 Tyrant's Monocle: "Aura: Your Units have Crit +25."
const MONOCLE: &str = "vainglorious-026";
/// VG #28 Tension Bow; Radiant: "Your first attack each turn deals 1 more damage, crits and has Trample."
const TENSION_BOW: &str = "vainglorious-028";
/// VG #29 Serpent Mask: "Aura: Your Units have Lifesteal."
const SERPENT_MASK: &str = "vainglorious-029";
/// VG #30 Thieves Gloves: "Start of turn: Exile the cards beside this and replace each with a random Item."
const GLOVES: &str = "vainglorious-030";
const BLANK_FIELD_SPELL: &str = "stand-in (0) Field Spell";
const LIB: &str = "stand-in (3) 3/3";
const LIBRARY: &[&str] = &[LIB, LIB, LIB, LIB, LIB, LIB];

fn board(seed: &str, p1: Value, p2: Value) -> GameState {
    register_cards();
    let mut p1 = p1;
    p1["library"] = json!(LIBRARY);
    let mut p2 = p2;
    p2["library"] = json!(LIBRARY);
    scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn instance_of(state: &GameState, def_id: &str) -> String {
    every_card(state)
        .into_iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .unwrap_or_else(|| panic!("{def_id} is in the scene"))
}

fn hard_turn(state: &GameState, seed: &str) -> AiTurnResult {
    play_ai_turn(state, AI, &mut AiOptions::new(create_rng(seed, 0)))
}

/// The zone the AI's turn played `instance` into, if it played it.
fn played(turn: &AiTurnResult, instance: &str) -> Option<Option<ZoneChoice>> {
    turn.actions.iter().find_map(|action| match &action.body {
        ActionBody::Play {
            instance_id, zone, ..
        } if instance_id == instance => Some(*zone),
        _ => None,
    })
}

fn won(turn: &AiTurnResult) -> bool {
    turn.state
        .result
        .as_ref()
        .and_then(|result| result.winner.player())
        == Some(AI)
}

fn enemy_units(state: &GameState) -> usize {
    units_on_field_of(state, HUMAN).len()
}

fn eval(state: &GameState) -> f64 {
    evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, Prices::NONE)
}

#[test]
fn r7981000_hard_plays_sorrow_blade_to_kill_a_unit_its_first_strike_survives() {
    // A 5/5 the Blade's 9 kills, its First Strike keeping it from striking back.
    let state = board(
        "vg-power-sorrow-blade",
        json!({ "hand": [SORROW_BLADE], "mana": 4 }),
        json!({ "field": [{ "def": "stand-in (0) 2/2", "lane": 3, "statsOverride": { "attack": 5, "health": 5 } }] }),
    );
    let blade = instance_of(&state, SORROW_BLADE);
    let turn = hard_turn(&state, "vg-power-sorrow-blade");
    assert!(played(&turn, &blade).is_some(), "{:?}", turn.actions);
    assert_eq!(enemy_units(&turn.state), 0, "{:?}", turn.actions);
}

#[test]
fn r7981001_hard_plays_bonesaw_to_kill_a_unit_with_its_rush() {
    let state = board(
        "vg-power-bonesaw",
        json!({ "hand": [BONESAW], "mana": 4 }),
        json!({ "field": [{ "def": "stand-in (0) 2/2", "lane": 3 }] }),
    );
    let bonesaw = instance_of(&state, BONESAW);
    let turn = hard_turn(&state, "vg-power-bonesaw");
    assert!(played(&turn, &bonesaw).is_some(), "{:?}", turn.actions);
    assert_eq!(enemy_units(&turn.state), 0, "{:?}", turn.actions);
}

#[test]
fn r7981002_tyrants_monocle_is_worth_its_crit_on_the_units_it_reaches() {
    let scene = |monocle: bool, units: bool| {
        let backrow = if monocle {
            json!([{ "def": MONOCLE, "faceUp": true, "lane": 1 }])
        } else {
            json!([])
        };
        let field = if units {
            json!([{ "def": "stand-in (0) 4/9", "lane": 1 }, { "def": "stand-in (0) 4/9", "lane": 2 }])
        } else {
            json!([])
        };
        board(
            "vg-power-monocle",
            json!({ "backrow": backrow, "field": field }),
            json!({}),
        )
    };
    let bare = eval(&scene(true, false)) - eval(&scene(false, false));
    let reached = eval(&scene(true, true)) - eval(&scene(false, true));
    assert!(
        reached > bare,
        "R5865500's crit reading adds the aura's worth on each Unit: {reached} over {bare}"
    );

    // With two attackers on the field Hard sets it.
    let state = board(
        "vg-power-monocle-play",
        json!({
            "hand": [MONOCLE],
            "mana": 3,
            "field": [{ "def": "stand-in (0) 4/9", "lane": 1 }, { "def": "stand-in (0) 4/9", "lane": 2 }],
        }),
        json!({ "field": [{ "def": "stand-in (0) 2/2", "lane": 3 }] }),
    );
    let monocle = instance_of(&state, MONOCLE);
    let turn = hard_turn(&state, "vg-power-monocle-play");
    assert!(played(&turn, &monocle).is_some(), "{:?}", turn.actions);
}

#[test]
fn r7981003_hard_sets_a_radiant_tension_bow_for_the_crit_and_trample_that_win() {
    // The 5/5 must hit the 1/1 Taunt: with the Radiant Bow it deals (5 + 1) × 2 = 12 and tramples 11 over,
    // and the enemy hero has 10. Without the Bow it kills the Taunt and nothing more.
    let state = board(
        "vg-power-tension-bow",
        json!({
            "hand": [{ "def": TENSION_BOW, "radiant": true }],
            "mana": 3,
            "field": [{ "def": "stand-in (0) 2/2", "lane": 3, "statsOverride": { "attack": 5, "health": 5 } }],
        }),
        json!({
            "health": 10,
            "field": [{ "def": "stand-in (1) 0/30 Taunt", "lane": 3, "statsOverride": { "attack": 1, "health": 1 } }],
        }),
    );
    let bow = instance_of(&state, TENSION_BOW);
    let turn = hard_turn(&state, "vg-power-tension-bow");
    assert!(played(&turn, &bow).is_some(), "{:?}", turn.actions);
    assert!(won(&turn), "{:?}", turn.actions);
}

#[test]
fn r7981004_hard_sets_serpent_mask_before_its_units_attack() {
    // The AI's hero is low; the Mask's Lifesteal heals it by its Units' hits on the open enemy hero.
    let state = board(
        "vg-power-serpent-mask",
        json!({
            "hand": [SERPENT_MASK],
            "mana": 2,
            "health": 6,
            "field": [{ "def": "stand-in (0) 4/9", "lane": 1 }, { "def": "stand-in (0) 4/9", "lane": 2 }],
        }),
        json!({ "hand": [LIB] }),
    );
    let mask = instance_of(&state, SERPENT_MASK);
    let turn = hard_turn(&state, "vg-power-serpent-mask");
    assert!(played(&turn, &mask).is_some(), "{:?}", turn.actions);
    assert!(
        turn.state.players[AI].hero.health > 6,
        "its Units' hits healed the hero: {:?}",
        turn.actions
    );
}

mod r7981005_thieves_gloves_is_priced_by_the_zone_it_takes {
    use super::*;

    /// The AI's backrow: a blank 0-cost Field Spell in `lane`, every other zone open; the Gloves in hand.
    fn gloves_scene(lane: i32) -> GameState {
        board(
            "vg-power-gloves",
            json!({
                "hand": [GLOVES],
                "mana": 3,
                "backrow": [{ "def": BLANK_FIELD_SPELL, "faceUp": true, "lane": lane }],
            }),
            json!({ "hand": [LIB] }),
        )
    }

    fn gloves_prices(state: &GameState) -> Vec<TurnHookPrice> {
        turn_hook_prices(state, AI, &budget_counter())
            .into_iter()
            .filter(|entry| entry.def_id == GLOVES)
            .collect()
    }

    #[test]
    fn r7981005_a_hand_gloves_is_priced_in_each_zone_beside_a_taken_one() {
        let lanes = |prices: &[TurnHookPrice]| prices.iter().map(|entry| entry.lane).collect::<Vec<_>>();
        // The blank in the midlane: lanes 2 and 4 have it beside them; lanes 1 and 5 have nothing beside.
        let prices = gloves_prices(&gloves_scene(3));
        assert_eq!(lanes(&prices), vec![Some(2), Some(4)], "{prices:?}");
        // At the edge: lane 4 alone. Priced in the first entry zone, lane 1, the Gloves read nothing here.
        let prices = gloves_prices(&gloves_scene(5));
        assert_eq!(lanes(&prices), vec![Some(4)], "{prices:?}");
    }

    #[test]
    fn r7981005_a_lane_price_reaches_only_a_gloves_standing_in_that_lane() {
        let scene = |lane: i32| {
            board(
                "vg-power-gloves-lane",
                json!({
                    "backrow": [
                        { "def": GLOVES, "faceUp": true, "lane": lane },
                        { "def": BLANK_FIELD_SPELL, "faceUp": true, "lane": 3 },
                    ],
                }),
                json!({}),
            )
        };
        let priced = |lane: i32| Prices {
            turn_hooks: vec![TurnHookPrice {
                def_id: GLOVES.to_string(),
                radiant: false,
                grants: Vec::new(),
                controller: AI,
                price: 10.0,
                opponent_turn: 0.0,
                later: Vec::new(),
                priced_on: (0, AI),
                lane: Some(lane),
            }],
            ..Prices::default()
        };
        let with = |state: &GameState, prices: &Prices| {
            evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, prices)
        };
        let at_two = scene(2);
        assert!(
            with(&at_two, &priced(2)) > with(&at_two, Prices::NONE),
            "its own lane's price is read"
        );
        assert_eq!(
            with(&at_two, &priced(4)),
            with(&at_two, Prices::NONE),
            "another lane's price is not"
        );
    }

    /// `state` after the AI sets the Gloves in backrow `lane`.
    fn set_in(state: &GameState, lane: i32) -> GameState {
        let gloves = instance_of(state, GLOVES);
        let play = legal_actions(state, AI)
            .into_iter()
            .find(|action| {
                matches!(action, ActionBody::Play { instance_id, zone: Some(zone), .. }
                    if instance_id == &gloves && zone.row == Row::Backrow && zone.lane == lane)
            })
            .unwrap_or_else(|| panic!("the Gloves can be set in lane {lane}"));
        act(state, AI, play)
    }

    #[test]
    fn r7981005_a_set_gloves_reads_the_price_of_the_zone_it_took() {
        // The blank at the edge: only lane 4 is beside it. Priced in the first entry zone, lane 1, as before,
        // the two plays read alike; now the play beside the blank reads lane 4's price and the other none.
        let state = gloves_scene(5);
        let prices = decision_prices_at(&state, AI);
        let beside = prices
            .turn_hooks
            .iter()
            .find(|entry| entry.def_id == GLOVES)
            .expect("lane 4 is priced");
        assert_eq!(beside.lane, Some(4));
        assert!(
            beside.price != 0.0,
            "the blank's exile and the Item's summon move the evaluation"
        );
        let eval = |state: &GameState| evaluate_priced(state, AI, NextSwing::Enemy, &AI_EVAL, &prices);
        let gain = eval(&set_in(&state, 4)) - eval(&set_in(&state, 1));
        assert_eq!(
            gain.total_cmp(&0.0),
            beside.price.total_cmp(&0.0),
            "lane 4 reads its own price: {gain} for {beside:?}"
        );
    }

    #[test]
    fn r7981005_hard_sets_the_gloves_where_its_hook_is_worth_most() {
        let state = gloves_scene(5);
        let prices = gloves_prices(&state);
        let beside = prices.first().expect("lane 4 is priced");
        let gloves = instance_of(&state, GLOVES);
        let turn = hard_turn(&state, "vg-power-gloves");
        let zone = played(&turn, &gloves)
            .flatten()
            .unwrap_or_else(|| panic!("the Gloves is set: {:?}", turn.actions));
        // The random Item's roll decides the sign: a 0-cost blank swapped for an Item worth more is a gain.
        if beside.price > 0.0 {
            assert_eq!(zone.lane, 4, "{zone:?}, {prices:?}");
        } else {
            assert_ne!(zone.lane, 4, "{zone:?}, {prices:?}");
        }
    }
}
