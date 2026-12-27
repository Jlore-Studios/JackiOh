//! R9131020 (#9131): the AI trades M #26 Alternate Fate by the field cards around it (`dead_in_hand`), and
//! takes the deals of VG #190 Deal with the Devil more readily (`deals_taken`).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, ai_options, close, register_cards};

const FATE: &str = "meditative-026";
const DEVIL: &str = "vainglorious-190";
/// VG #216 Superscout 2000, a Field Spell.
const FIELD_SPELL: &str = "vainglorious-216";
/// VG #115 Scout Mine, a Trap.
const TRAP: &str = "vainglorious-115";
const VANILLA: &str = "core-008";
const COIN: &str = "core-t-coin";
const LIBRARY: [&str; 6] = [VANILLA; 6];
const DEALS: [&str; 4] = ["Metal Flesh", "Midas's Touch", "Crowdsourced Help", "Payday Loan"];

const UNREAD: EvalWeights = EvalWeights {
    deal_taken: 0.0,
    ..AI_EVAL
};

fn fate_board(mine: &[&str], theirs: &[&str]) -> GameState {
    register_cards();
    scenario(json!({
        "seed": "r9131020",
        "p1": { "mana": 6, "hand": [FATE, VANILLA], "backrow": mine, "library": LIBRARY },
        "p2": { "hand": [VANILLA], "field": [VANILLA], "backrow": theirs, "library": LIBRARY },
    }))
    .state()
    .clone()
}

fn fate_of(state: &GameState) -> CardInstance {
    let held = state.players[AI].hand.iter().find(|card| card.def_id == FATE);
    held.cloned().expect("Alternate Fate in the AI's hand")
}

fn offers_the_trade(state: &GameState) -> bool {
    let id = fate_of(state).id;
    candidate_actions(state, AI, Prices::NONE)
        .iter()
        .any(|action| matches!(action, ActionBody::Trade { instance_id } if *instance_id == id))
}

#[test]
fn r9131020_alternate_fate_is_traded_beside_a_field_spell_or_when_the_enemy_shows_none() {
    for (mine, theirs, traded) in [
        (vec![], vec![], true),
        (vec![FIELD_SPELL], vec![FIELD_SPELL], true),
        (vec![], vec![TRAP], true),
        (vec![], vec![FIELD_SPELL], false),
        (vec![TRAP], vec![FIELD_SPELL], false),
    ] {
        let state = fate_board(&mine, &theirs);
        assert_eq!(
            dead_in_hand(&state, AI, &fate_of(&state)),
            traded,
            "{mine:?} against {theirs:?}"
        );
        assert_eq!(offers_the_trade(&state), traded, "{mine:?} against {theirs:?}");
    }
}

#[test]
fn r9131020_another_tradable_card_is_not_traded_by_the_field_cards() {
    let state = fate_board(&[FIELD_SPELL], &[]);
    let mut other = fate_of(&state);
    other.def_id = "vainglorious-214".to_string();
    assert!(!dead_in_hand(&state, AI, &other));
}

fn devil_board(health: i32) -> Scenario {
    register_cards();
    let mut s = scenario(json!({
        "seed": "r9131020",
        "p1": { "mana": 1, "health": health, "hand": [DEVIL, VANILLA], "field": [VANILLA], "library": LIBRARY },
        "p2": { "hand": [VANILLA], "field": [VANILLA], "library": LIBRARY },
    }));
    s.state_mut().players[AI].auto_end_turn = Some(false);
    s
}

#[test]
fn r9131020_each_deal_taken_counts_for_its_taker_alone_and_a_discarded_card_none() {
    let read =
        |state: &GameState, seat: PlayerId, w: &EvalWeights| evaluate(state, seat, NextSwing::Enemy, w);
    for deal in DEALS {
        let mut s = devil_board(30);
        s.play(DEVIL, json!({ "modes": [deal] }));
        let state = s.state();
        assert_eq!(deals_taken(&state.players[AI]), 1, "{deal}");
        close(
            read(state, AI, &AI_EVAL) - read(state, AI, &UNREAD),
            AI_EVAL.deal_taken,
        );
        close(
            read(state, HUMAN, &AI_EVAL) - read(state, HUMAN, &UNREAD),
            -AI_EVAL.deal_taken,
        );
    }
    let mut s = devil_board(30);
    let side = &mut s.state_mut().players[AI];
    let at = side
        .hand
        .iter()
        .position(|card| card.def_id == DEVIL)
        .expect("held");
    let unplayed = side.hand.remove(at);
    side.graveyard.push(unplayed);
    assert_eq!(deals_taken(side), 0);
}

#[test]
fn r9131020_the_ai_takes_a_deal_at_a_middling_health() {
    let s = devil_board(20);
    let decision = decide(s.state(), AI, &mut ai_options("vg-iv-deal", AI_BUDGET)).expect("a decision");
    let id = s.card(DEVIL).id.clone();
    assert!(
        matches!(&decision.action, ActionBody::Play { instance_id, .. } if *instance_id == id),
        "{:?}",
        decision.action
    );
}

/// R9157000: fused into, it is still Alternate Fate to the AI.
#[test]
fn r9157000_alternate_fate_with_a_card_fused_in_is_still_traded() {
    register_cards();
    for (theirs, traded) in [(vec![], true), (vec![FIELD_SPELL], false)] {
        let mut s = scenario(json!({
            "seed": "r9157000",
            "p1": { "mana": 6, "hand": [FATE, VANILLA], "library": LIBRARY },
            "p2": { "hand": [VANILLA], "field": [VANILLA], "backrow": theirs, "library": LIBRARY },
        }));
        let fused = s.fuse_in(FATE, COIN);
        assert_ne!(fused.def_id, FATE);
        assert_eq!(dead_in_hand(s.state(), AI, &fused), traded, "against {theirs:?}");
    }
}

#[test]
fn r9157000_a_deal_taken_with_a_card_fused_in_counts() {
    let mut s = devil_board(30);
    let fused = s.fuse_in(DEVIL, COIN);
    s.play(&fused, json!({ "modes": [DEALS[0]] }));
    let side = &s.state().players[AI];
    let buried = side.graveyard.iter().find(|card| card.id == fused.id);
    assert_eq!(buried.expect("it was cast").def_id, fused.def_id);
    assert_eq!(deals_taken(side), 1);
}
