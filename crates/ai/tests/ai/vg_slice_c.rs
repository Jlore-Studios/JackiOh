//! VG slice C's cards in search (#5865): the AI uses Celeste's Activate on the pick that kills (R5865707)
//! and Baptiste's potion on the Unit it can finish (R5865701).

use jackioh_engine::testkit::{ActionType, json};

use super::support::{HUMAN, in_graveyard, run_puzzle, trace};

const CELESTE: &str = "vainglorious-018";
const STAR: &str = "vainglorious-018-1";
const BAPTISTE: &str = "vainglorious-073";
/// Dies to Celeste's 4 damage or Baptiste's potion; out of reach of anything else of the AI's.
const FOUR_HEALTH: &str = "stand-in (3) 5/4";

#[test]
fn r5865707_the_ai_tributes_the_star_between_two_enemies_it_kills() {
    let run = run_puzzle(
        "vg-celeste-pop",
        json!({
            "p1": { "field": [{ "def": CELESTE, "lane": 5 }] },
            "p2": {
                "field": [{ "def": FOUR_HEALTH, "lane": 1 }, { "def": STAR, "lane": 2, "row": "units" }, { "def": FOUR_HEALTH, "lane": 3 }],
                "hand": ["core-005"],
            },
        }),
    );
    let used = run
        .turn
        .actions
        .iter()
        .filter(|action| action.action_type() == ActionType::Activate)
        .count();
    assert_eq!(used, 1, "{}", trace(&run.turn));
    assert!(!in_graveyard(&run.start, HUMAN, FOUR_HEALTH));
    let dead = run.end.players[HUMAN]
        .graveyard
        .iter()
        .filter(|card| card.def_id == FOUR_HEALTH)
        .count();
    assert_eq!(dead, 2, "{}", trace(&run.turn));
}

#[test]
fn r5865701_the_ai_casts_baptistes_potion_at_the_unit_it_finishes() {
    let run = run_puzzle(
        "vg-baptiste",
        json!({
            "p1": { "field": [{ "def": BAPTISTE, "lane": 5 }] },
            "p2": { "field": [{ "def": FOUR_HEALTH, "lane": 1 }], "hand": ["core-005"] },
        }),
    );
    let used = run
        .turn
        .actions
        .iter()
        .filter(|action| action.action_type() == ActionType::Activate)
        .count();
    assert_eq!(used, 1, "{}", trace(&run.turn));
    assert!(in_graveyard(&run.end, HUMAN, FOUR_HEALTH), "{}", trace(&run.turn));
}
