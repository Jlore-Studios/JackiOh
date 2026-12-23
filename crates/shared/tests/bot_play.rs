//! The reference bot's choices (SPEC §9.14, The v1 surface; R7864001): always one of `legal`, never a
//! concession, a draw offer or a stall; a prompt first, the whole hand kept, plays before attacks, the hero
//! first, and the turn ended past `BOT_PLAY_TURN_ACTIONS_MAX`; which of a match's frames leave it a list to
//! choose from; and when it waits.

use serde_json::{Value, json};

use jackioh_shared::bot_play::{
    NEVER_SENT, ReferenceBot, StandingMove, choose, game_over, retry_after_ms, standing_move,
    standing_wait_ms, turn_of,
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

fn view_frame(turn: i64) -> Value {
    json!({ "type": "view", "view": { "viewer": "p1", "turn": turn, "result": null } })
}

fn legal_frame(actions: &[Value]) -> Value {
    json!({ "type": "legal", "actions": actions })
}

fn play_of(card: &str) -> Value {
    json!({ "type": "play", "instanceId": card })
}

/// The frame answering `sent`: an `ack` or an `error` carrying its nonce.
fn answer(kind: &str, sent: &Value) -> Value {
    json!({ "type": kind, "nonce": sent["nonce"] })
}

/// A bot that heard a `view` and a list of `actions`, and what it then sent.
fn sent_from(actions: &[Value]) -> (ReferenceBot, Value) {
    let mut bot = ReferenceBot::new("t");
    bot.hear(&view_frame(1));
    bot.hear(&legal_frame(actions));
    let sent = bot.next_action().expect("an action from the list");
    assert_eq!(bot.next_action(), None, "one at a time");
    (bot, sent)
}

fn card(sent: Option<Value>) -> Option<String> {
    sent.and_then(|action| action["instanceId"].as_str().map(str::to_string))
}

#[test]
fn r7864001_a_list_that_comes_before_the_ack_gives_the_next_action() {
    let (mut bot, first) = sent_from(&[play_of("c1")]);
    // The server's order: the action's view and list, then its ack.
    bot.hear(&view_frame(1));
    bot.hear(&legal_frame(&[play_of("c2")]));
    assert_eq!(bot.next_action(), None, "still unanswered");
    bot.hear(&answer("ack", &first));
    assert_eq!(card(bot.next_action()), Some("c2".to_string()));
}

#[test]
fn r7864001_an_ack_before_the_list_never_replays_the_spent_one() {
    let (mut bot, first) = sent_from(&[play_of("c1"), play_of("c2")]);
    bot.hear(&answer("ack", &first));
    assert_eq!(bot.next_action(), None, "the list it came from is spent");
    bot.hear(&view_frame(1));
    bot.hear(&legal_frame(&[play_of("c3")]));
    assert_eq!(card(bot.next_action()), Some("c3".to_string()));
}

#[test]
fn r7864001_a_view_with_no_list_after_it_leaves_nothing_to_send() {
    let (mut bot, first) = sent_from(&[play_of("c1")]);
    // The other seat's move brings a list; this action's own view brings none.
    bot.hear(&view_frame(1));
    bot.hear(&legal_frame(&[play_of("c2")]));
    bot.hear(&view_frame(2));
    bot.hear(&answer("ack", &first));
    assert_eq!(bot.next_action(), None);
}

#[test]
fn r7864001_a_refused_action_is_not_sent_again() {
    let (mut bot, first) = sent_from(&[play_of("c1"), play_of("c2")]);
    // An answer for another nonce, or none, is not this action's.
    bot.hear(&json!({ "type": "ack", "nonce": "other" }));
    bot.hear(&json!({ "type": "error", "code": "malformed" }));
    assert_eq!(bot.next_action(), None);
    bot.hear(&answer("error", &first));
    let second = bot.next_action().expect("the rest of the list");
    assert_eq!(second["instanceId"], json!("c2"));
    // A list that came while it was on its way may hold it too.
    bot.hear(&view_frame(1));
    bot.hear(&legal_frame(&[play_of("c2"), play_of("c3")]));
    bot.hear(&answer("error", &second));
    assert_eq!(card(bot.next_action()), Some("c3".to_string()));
}

#[test]
fn r7864001_two_bots_in_one_match_never_share_a_nonce() {
    let mut nonces = Vec::new();
    for prefix in ["a", "b"] {
        let mut bot = ReferenceBot::new(prefix);
        for _ in 0..2 {
            bot.hear(&legal_frame(&[play_of("c1")]));
            let sent = bot.next_action().expect("an action");
            bot.hear(&answer("ack", &sent));
            nonces.push(sent["nonce"].as_str().expect("a nonce").to_string());
        }
    }
    assert_eq!(nonces, ["a-1", "a-2", "b-1", "b-2"]);
}

#[test]
fn r7864001_a_reconnected_bot_waits_for_a_new_list_and_never_reuses_a_nonce() {
    let (mut bot, first) = sent_from(&[play_of("c1"), play_of("c2")]);
    bot.hear(&legal_frame(&[play_of("c2")]));
    bot.reconnected();
    assert_eq!(bot.next_action(), None, "nothing from the old socket's list");
    bot.hear(&view_frame(1));
    assert_eq!(bot.next_action(), None, "nothing until the new socket lists it");
    bot.hear(&legal_frame(&[play_of("c3")]));
    let second = bot.next_action().expect("the lost action blocks nothing");
    assert_eq!(second["instanceId"], json!("c3"));
    assert_ne!(second["nonce"], first["nonce"]);
    bot.hear(&answer("ack", &first));
    bot.hear(&legal_frame(&[play_of("c4")]));
    assert_eq!(bot.next_action(), None, "the new one is still unanswered");
}
