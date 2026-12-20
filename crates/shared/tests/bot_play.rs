//! The reference bot's choices (SPEC §9.14, The v1 surface; R7864001): always one of `legal`, never a
//! concession, a draw offer or a stall; a prompt first, the whole hand kept, plays before attacks, the hero
//! first, and the turn ended past `BOT_PLAY_TURN_ACTIONS_MAX`; and when it waits.

use serde_json::{Value, json};

use jackioh_shared::bot_play::{
    NEVER_SENT, StandingMove, choose, game_over, retry_after_ms, standing_move, standing_wait_ms, turn_of,
};
use jackioh_shared::config::{BOT_PLAY_RETRY_MS, BOT_PLAY_TURN_ACTIONS_MAX};

fn view(viewer: &str) -> Value {
    json!({ "viewer": viewer, "turn": 3, "result": null })
}

#[test]
fn r7864001_the_reference_bot_sends_only_what_legal_lists_and_never_concedes_or_stalls() {
    let legal = vec![
        json!({ "type": "concede" }),
        json!({ "type": "offerDraw" }),
        json!({ "type": "switchPosition", "instanceId": "u1" }),
    ];
    assert_eq!(choose(&legal, &view("p1"), 0), None, "nothing it sends");
    let legal = vec![json!({ "type": "concede" }), json!({ "type": "endTurn" })];
    assert_eq!(choose(&legal, &view("p1"), 0), Some(json!({ "type": "endTurn" })));
    for kind in NEVER_SENT {
        let legal = vec![json!({ "type": kind }), json!({ "type": "endTurn" })];
        assert_eq!(choose(&legal, &view("p1"), 0), Some(json!({ "type": "endTurn" })), "{kind}");
    }
}

#[test]
fn r7864001_a_prompt_first_then_plays_then_attacks_on_the_hero_then_the_turn_ends() {
    let play = json!({ "type": "play", "instanceId": "c1" });
    let at_unit = json!({ "type": "attack", "attackerId": "u1", "targetId": "u9" });
    let at_hero = json!({ "type": "attack", "attackerId": "u1", "targetId": "p2" });
    let answer = json!({ "type": "answer", "choiceId": "k1", "selection": [] });
    let end = json!({ "type": "endTurn" });
    let all = vec![end.clone(), at_unit.clone(), at_hero.clone(), play.clone(), answer.clone()];
    assert_eq!(choose(&all, &view("p1"), 0), Some(answer));
    assert_eq!(choose(&all[..4], &view("p1"), 0), Some(play));
    assert_eq!(choose(&all[..3], &view("p1"), 0), Some(at_hero));
    assert_eq!(choose(&all[..2], &view("p1"), 0), Some(at_unit));
    assert_eq!(choose(&all[..1], &view("p1"), 0), Some(end.clone()));
    // Past the turn's most actions, the turn ends whatever else is open.
    assert_eq!(choose(&all, &view("p1"), BOT_PLAY_TURN_ACTIONS_MAX), Some(end));
}

#[test]
fn r7864001_it_keeps_the_most_cards_and_plays_on_past_a_draw_offer() {
    let legal = vec![
        json!({ "type": "mulligan", "keep": [] }),
        json!({ "type": "mulligan", "keep": ["c1", "c2", "c3"] }),
        json!({ "type": "mulligan", "keep": ["c1"] }),
    ];
    assert_eq!(choose(&legal, &view("p2"), 0), Some(legal[1].clone()));
    let legal = vec![
        json!({ "type": "answerDraw", "accept": true }),
        json!({ "type": "answerDraw", "accept": false }),
    ];
    assert_eq!(choose(&legal, &view("p2"), 0), Some(legal[1].clone()));
}

#[test]
fn r7864001_it_plays_only_while_its_standing_admits_and_waits_out_a_429() {
    assert_eq!(standing_move("probation"), StandingMove::Qualify);
    assert_eq!(standing_move("good"), StandingMove::Play);
    assert_eq!(standing_move("watch"), StandingMove::Play);
    assert_eq!(standing_move("throttled"), StandingMove::Wait);
    assert_eq!(standing_move("suspended"), StandingMove::Wait);
    assert_eq!(standing_move("disabled"), StandingMove::Stop);
    assert_eq!(standing_move("something new"), StandingMove::Stop);
    assert_eq!(
        retry_after_ms(&json!({ "error": { "code": "rate_limited", "details": { "retryAfterMs": 2_500 } } })),
        2_500
    );
    assert_eq!(
        retry_after_ms(&json!({ "error": { "code": "rate_limited", "details": { "retryAfterMs": 0 } } })),
        BOT_PLAY_RETRY_MS
    );
    assert_eq!(retry_after_ms(&json!({ "error": { "code": "rate_limited" } })), BOT_PLAY_RETRY_MS);
    let suspended = json!({ "standing": "suspended", "suspendedUntil": 10 * BOT_PLAY_RETRY_MS });
    assert_eq!(standing_wait_ms(&suspended, BOT_PLAY_RETRY_MS), 9 * BOT_PLAY_RETRY_MS);
    assert_eq!(
        standing_wait_ms(&json!({ "standing": "throttled", "suspendedUntil": null }), 0),
        BOT_PLAY_RETRY_MS
    );
    assert_eq!(turn_of(&view("p1")), 3);
    assert!(!game_over(&view("p1")));
    assert!(game_over(&json!({ "result": { "winner": "p1" } })));
}
