//! Duos co-op's AI seats (#936, B26–B31): `duos_decide` answers a seat's mulligan and prompts with the 1v1
//! `decide`, plays its turn with it, makes the passes `duos_passes` names before ending it, owes nothing off
//! its turn, and reads only its own team's knowledge. B32's gate plays whole games in `ai_slow.rs`.
//!
//! States come from `duos_scenario` or `duos_create` + `duos_begin`; exact costs set hand and mana by hand.

use std::cell::Cell;

use jackioh_ai::{
    AI_EVAL, AI_GATE_BUDGET, AiOptions, DUOS_PASS_MAX_FOLLOWUPS, DecisionReason, NextSwing, Prices,
    SearchBudget, decide, duos_decide, duos_decision, duos_greedy_action, duos_passes, duos_pool_loss,
    evaluate_priced, face_threat, greedy_action, starting_life,
};
use jackioh_engine::config::{
    DUOS_HUMAN_TEAM, DUOS_OWN_HEALTH, DUOS_PASS_COST, DUOS_POOL_HEALTH, DUOS_POOL_HEALTH_HARD, HAND_CAP,
    HAND_CAP_MAX, duos_ai_team,
};
use jackioh_engine::duos::{
    DuosState, duos_begin, duos_create, duos_legal_actions, duos_reduce, duos_scenario, duos_view_for,
};
use jackioh_engine::testkit::{
    AI_DIFFICULTY, ActionBody, ActionType, COIN_DEF_ID, DECK_SIZE, Difficulty, Keyword, MAX_MANA,
    PlaceOnFieldOptions, PlayerId, PlayerState, Position, Row, Slumber, UNIT_ZONES, Value, Zone, ZoneRef,
    ZoneSlot, can_pay, create_rng, def_of, effective_life, enters_giga, find_instance_mut, hand_cap_of,
    has_infinite_mana, is_play_of, lock_zone, new_instance, place_on_field, plays_in, query_cost,
};
use jackioh_engine::wire::{
    DUOS_SEATS, DuosAction, DuosActionBody, DuosCreateOptions, DuosDecks, DuosHandicaps, DuosSeat,
    DuosTeamRules, PerTeam, Team,
};

use super::support::register_cards;

const A1: DuosSeat = DuosSeat::A1;
const A2: DuosSeat = DuosSeat::A2;
const B1: DuosSeat = DuosSeat::B1;
const B2: DuosSeat = DuosSeat::B2;

/// `DECK_SIZE` Core cards, each playable on turn 1 onto an empty board, so B9 ends no seat early.
const CHEAP: [&str; DECK_SIZE as usize] = [
    "core-003", "core-004", "core-005", "core-007", "core-008", "core-010", "core-011", "core-015",
    "core-018", "core-023", "core-031", "core-035", "core-039", "core-041", "core-044", "core-048",
    "core-051", "core-060", "core-062", "core-067", "core-071", "core-075", "core-081", "core-086",
    "core-096",
];
const ONE_DROP: &str = "core-008";
const OTHER_ONE_DROP: &str = "core-011";
const TWO_DROP: &str = "core-020";
const BIG: &str = "core-025";
const OTHER_BIGS: [&str; 3] = ["classic-086", "core-052", "core-043"];
const REMINISCE: &str = "core-072";
const TURN_STEPS: usize = 40;
const SMALL_PASS_CAP: i32 = 2;
/// Spiteful Stab, a 3-cost Spell: 4 damage to a full-health Duos hero (R72).
const STAB: &str = "core-070";
const MID: &str = "core-019";
/// Juhan Biggest Bat, a 3-cost 9/6 Unit with Stack (§6.2): playable onto an occupied unit zone.
const STACK_UNIT: &str = "classicplus-004";
/// Keymaster Keenus, a 4-cost 1/1 Unit with Equip (R1086): playable fused onto a Unit.
const EQUIP_UNIT: &str = "meditative-065";
/// Classic #28 Second Wind, a Field Spell: "You have +1 mana per turn" (R4440052).
const SECOND_WIND: &str = "classic-028";
/// S+ #56 Impact Reactor: Dormant 2 turns, then infinite mana (R3548004).
const REACTOR: &str = "stinkyscapeplus-056";

fn cheap() -> Vec<String> {
    CHEAP.iter().map(|id| id.to_string()).collect()
}

fn decks() -> DuosDecks {
    DuosDecks {
        a1: cheap(),
        a2: cheap(),
        b1: cheap(),
        b2: cheap(),
    }
}

fn core_deck(size: i32) -> Vec<String> {
    (1..=size).map(|n| format!("core-{n:03}")).collect()
}

fn create_options(seed: &str, teams: Option<PerTeam<DuosTeamRules>>) -> DuosCreateOptions {
    DuosCreateOptions {
        seed: seed.to_string(),
        decks: decks(),
        catalog: None,
        teams,
        handicaps: None,
        dealt: None,
    }
}

fn mulligans(seed: &str) -> DuosState {
    register_cards();
    let state = duos_begin(&duos_create(&create_options(seed, None))).state;
    assert_eq!(state.round, 0, "{seed}: the mulligans are open");
    state
}

fn round_one(seed: &str, teams: Option<PerTeam<DuosTeamRules>>) -> DuosState {
    register_cards();
    let state = duos_scenario(seed, decks(), teams);
    assert_eq!(state.round, 1, "{seed}: round 1 is open");
    assert_eq!(state.round_seats, vec![A1, A2], "{seed}");
    assert_eq!(state.ended, vec![false, false], "{seed}");
    state
}

/// Round 2 open, team B's, after A1 and A2 ended round 1 (B5); team B plays by `b`.
fn round_two(seed: &str, b: DuosTeamRules) -> DuosState {
    let teams = PerTeam {
        a: DUOS_HUMAN_TEAM,
        b,
    };
    let state = round_one(seed, Some(teams));
    let state = apply(&state, A1, end_turn());
    let state = apply(&state, A2, end_turn());
    assert_eq!(state.round, 2, "{seed}: round 2 is open");
    assert_eq!(state.round_seats, vec![B1, B2], "{seed}");
    assert_eq!(state.ended, vec![false, false], "{seed}");
    state
}

fn team_a(a: DuosTeamRules) -> Option<PerTeam<DuosTeamRules>> {
    Some(PerTeam {
        a,
        b: DUOS_HUMAN_TEAM,
    })
}

fn opts(seed: &str) -> AiOptions<'static> {
    AiOptions::new(create_rng(seed, 0))
}

fn owes(state: &DuosState, seat: DuosSeat) -> bool {
    let mut options = opts(&format!("owes:{seat}"));
    duos_decide(state, seat, &mut options).is_some()
}

fn decided_alone(state: &DuosState, seat: DuosSeat, seed: &str) -> ActionBody {
    decide(&state.duels[seat.duel()], seat.player(), &mut opts(seed))
        .unwrap_or_else(|| panic!("{seat}: the 1v1 decide owes nothing"))
        .action
}

fn json_of<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("serializes")
}

fn duel(body: ActionBody) -> DuosActionBody {
    DuosActionBody::Duel { body }
}

fn end_turn() -> DuosActionBody {
    duel(ActionBody::EndTurn)
}

fn pass(instance_id: &str) -> DuosActionBody {
    DuosActionBody::Pass {
        instance_id: instance_id.to_string(),
    }
}

fn is_pass(body: &DuosActionBody) -> bool {
    matches!(body, DuosActionBody::Pass { .. })
}

fn is_mulligan(body: &DuosActionBody) -> bool {
    matches!(body, DuosActionBody::Duel { body } if body.action_type() == ActionType::Mulligan)
}

thread_local! {
    static NONCES: Cell<u32> = const { Cell::new(0) };
}

fn apply(state: &DuosState, seat: DuosSeat, body: DuosActionBody) -> DuosState {
    let count = NONCES.with(|nonces| {
        nonces.set(nonces.get() + 1);
        nonces.get()
    });
    let shown = json_of(&body);
    let action = DuosAction {
        seat,
        nonce: format!("duos-ai-{count}"),
        body,
        judged: Vec::new(),
    };
    let result = duos_reduce(state, &action);
    if let Some(error) = &result.error {
        panic!("{seat}'s {shown} refused: {error}");
    }
    result.state
}

fn side(state: &mut DuosState, seat: DuosSeat) -> &mut PlayerState {
    &mut state.duels[seat.duel()].players[seat.player()]
}

fn give(state: &mut DuosState, seat: DuosSeat, def_id: &str) -> String {
    let player = seat.player();
    let game = &mut state.duels[seat.duel()];
    let card = new_instance(game, def_id, player, Zone::Hand { player });
    let id = card.id.clone();
    game.players[player].hand.push(card);
    id
}

fn set_hand(state: &mut DuosState, seat: DuosSeat, defs: &[&str]) -> Vec<String> {
    side(state, seat).hand.clear();
    defs.iter().map(|def_id| give(state, seat, def_id)).collect()
}

fn bury(state: &mut DuosState, seat: DuosSeat, def_id: &str) {
    let player = seat.player();
    let game = &mut state.duels[seat.duel()];
    let card = new_instance(game, def_id, player, Zone::Graveyard { player });
    game.players[player].graveyard.push(card);
}

fn fill_hand(state: &mut DuosState, seat: DuosSeat, size: i32) {
    while (side(state, seat).hand.len() as i32) < size {
        give(state, seat, ONE_DROP);
    }
}

fn set_mana(state: &mut DuosState, seat: DuosSeat, current: i32) {
    side(state, seat).mana.current = current;
}

fn full_refresh_next_turn(state: &mut DuosState, seat: DuosSeat) {
    side(state, seat).mana.max = MAX_MANA;
    side(state, seat).turns_started = MAX_MANA;
}

/// Locks every unit zone of `seat`'s (R688).
fn lock_units(state: &mut DuosState, seat: DuosSeat) {
    let player = seat.player();
    for lane in 1..=UNIT_ZONES {
        let slot = ZoneRef {
            player,
            row: Row::Units,
            lane,
        };
        lock_zone(&mut state.duels[seat.duel()], slot);
    }
}

fn fill_units(state: &mut DuosState, seat: DuosSeat, def_id: &str) {
    let player = seat.player();
    let game = &mut state.duels[seat.duel()];
    for lane in 1..=UNIT_ZONES {
        let row = Row::Units;
        let mut unit = new_instance(game, def_id, player, Zone::Field { player, row, lane });
        let slot = ZoneSlot { player, row, lane };
        let placed = place_on_field(game, &mut unit, slot, PlaceOnFieldOptions::default());
        assert!(placed, "{seat}'s unit zone {lane} takes the unit");
        find_instance_mut(game, &unit.id)
            .expect("the placed unit")
            .position = Some(Position::Atk);
    }
}

/// Grants Flying to card `id` in `seat`'s hand (no card prints it, §6.1); a pass keeps it (`passed_card`).
fn grant_flying(state: &mut DuosState, seat: DuosSeat, id: &str) {
    let card = side(state, seat)
        .hand
        .iter_mut()
        .find(|card| card.id == id)
        .expect("the card is in hand");
    card.granted_keywords.push(Keyword::Flying);
}

fn cost(def_id: &str) -> i32 {
    query_cost(def_of(None, def_id))
}

fn duel_play_of(state: &DuosState, seat: DuosSeat, id: &str) -> Option<ActionBody> {
    duos_legal_actions(state, seat)
        .into_iter()
        .find_map(|legal| match legal {
            DuosActionBody::Duel { body } if is_play_of(&body, id) => Some(body),
            _ => None,
        })
}

fn ai_answers(state: &DuosState, seat: DuosSeat, seed: &str) -> DuosState {
    let body = duos_decide(state, seat, &mut opts(&format!("{seed}:{seat}")))
        .unwrap_or_else(|| panic!("{seed}: {seat} owes an action"));
    apply(state, seat, body)
}

fn passing(
    seed: &str,
    teams: Option<PerTeam<DuosTeamRules>>,
    hand: &[&str],
    a1_mana: i32,
    a2_mana: i32,
) -> (DuosState, Vec<String>) {
    let mut state = round_one(seed, teams);
    let ids = set_hand(&mut state, A1, hand);
    set_mana(&mut state, A1, a1_mana);
    set_mana(&mut state, A2, a2_mana);
    (state, ids)
}

fn choice_state(seed: &str) -> DuosState {
    let mut state = round_one(seed, None);
    set_hand(&mut state, A1, &[ONE_DROP, OTHER_ONE_DROP, TWO_DROP, BIG]);
    set_mana(&mut state, A1, cost(TWO_DROP));
    set_mana(&mut state, A2, cost(BIG));
    state
}

fn prompt_state(seed: &str) -> DuosState {
    let mut state = round_one(seed, None);
    let reminisce = set_hand(&mut state, A1, &[REMINISCE]).remove(0);
    bury(&mut state, A1, ONE_DROP);
    set_mana(&mut state, A1, cost(REMINISCE));
    let play = duel_play_of(&state, A1, &reminisce).expect("Reminisce is legal");
    let state = apply(&state, A1, duel(play));
    let holder = state.duels[0].pending.as_ref().map(|pending| pending.player_id);
    assert_eq!(holder, Some(PlayerId::P1), "Reminisce asks A1 to choose");
    state
}

/// Swaps the first hand card of `seat`'s that is not The Coin (public deal, R244) for `def_id`: a change only
/// its team sees.
fn swap_hidden_hand_card(state: &mut DuosState, seat: DuosSeat, def_id: &str) {
    let card = side(state, seat)
        .hand
        .iter_mut()
        .find(|card| card.def_id != COIN_DEF_ID && card.def_id != def_id)
        .unwrap_or_else(|| panic!("{seat} holds a hidden hand card"));
    card.def_id = def_id.to_string();
}

/// Plays `seat`'s turn with `duos_decide` until it owes nothing, at most TURN_STEPS actions; returns the
/// state, the actions as JSON and whether the seat stopped owing.
fn play_turn(mut state: DuosState, seat: DuosSeat, seed: &str) -> (DuosState, Vec<Value>, bool) {
    let mut options = opts(seed);
    let mut taken: Vec<Value> = Vec::new();
    for _ in 0..TURN_STEPS {
        let Some(body) = duos_decide(&state, seat, &mut options) else {
            return (state, taken, true);
        };
        assert!(!matches!(body, DuosActionBody::Concede), "never concedes");
        taken.push(json_of(&body));
        state = apply(&state, seat, body);
    }
    (state, taken, false)
}

// B26: the mulligan and prompts go to the 1v1 decide

#[test]
fn b26_each_seat_answers_its_own_open_mulligan_with_the_1v1_decide() {
    let state = mulligans("duos-ai-mulligan");
    for seat in DUOS_SEATS {
        let seed = format!("duos-ai-mulligan:{seat}");
        let expected = decided_alone(&state, seat, &seed);
        assert_eq!(expected.action_type(), ActionType::Mulligan, "{seat}");
        let got = duos_decide(&state, seat, &mut opts(&seed));
        assert_eq!(json_of(&got), json_of(&Some(duel(expected))), "{seat}");
        apply(&state, seat, got.expect("an answer"));
    }
}

#[test]
fn b26_a_seat_owes_nothing_once_its_mulligan_is_in_nor_while_the_other_duels_are_open() {
    let seed = "duos-ai-mulligan-wait";
    let state = mulligans(seed);
    let state = ai_answers(&state, A1, seed);
    assert!(!owes(&state, A1), "A1 has answered its mulligan");
    assert!(owes(&state, B1), "B1's mulligan is still open");

    let state = ai_answers(&state, B1, seed);
    assert_eq!(state.round, 0);
    assert!(!owes(&state, A1), "A1 waits for duel 1's mulligans");
    assert!(!owes(&state, B1), "B1 waits for duel 1's mulligans");
    assert!(owes(&state, A2), "A2's mulligan is open");
    assert!(owes(&state, B2), "B2's mulligan is open");

    let state = ai_answers(&state, A2, seed);
    let state = ai_answers(&state, B2, seed);
    assert_eq!(state.round, 1, "all four mulligans resolved");
    assert!(owes(&state, A1));
    assert!(owes(&state, A2));
    assert!(!owes(&state, B1), "B1 owes nothing in team A's round");
    assert!(!owes(&state, B2), "B2 owes nothing in team A's round");
}

#[test]
fn b26_the_seat_answers_the_prompt_it_holds_with_the_1v1_decide() {
    let seed = "duos-ai-prompt";
    let state = prompt_state(seed);
    let expected = decided_alone(&state, A1, seed);
    let got = duos_decide(&state, A1, &mut opts(seed));
    assert_eq!(json_of(&got), json_of(&Some(duel(expected))));
    apply(&state, A1, got.expect("an answer"));
}

#[test]
fn b26_an_ended_seat_still_answers_the_prompt_it_holds() {
    let seed = "duos-ai-prompt-ended";
    let mut state = prompt_state(seed);
    // B6: a seat that has ended its turn may still answer a prompt it holds.
    state.ended[0] = true;
    let expected = decided_alone(&state, A1, seed);
    let got = duos_decide(&state, A1, &mut opts(seed));
    assert_eq!(json_of(&got), json_of(&Some(duel(expected))));
}

#[test]
fn b26_the_enemy_team_owes_nothing_in_team_as_round() {
    let state = round_one("duos-ai-enemy-round", None);
    assert!(!owes(&state, B1), "B1 owes nothing in round 1");
    assert!(!owes(&state, B2), "B2 owes nothing in round 1");
}

#[test]
fn b26_a_seat_that_has_ended_owes_nothing_while_its_teammate_plays_on() {
    let seed = "duos-ai-ended";
    let state = round_one(seed, None);
    let state = apply(&state, A1, end_turn());
    assert!(state.ended[0], "A1 has ended");
    assert_eq!(state.round, 1, "A2 has not, so round 1 goes on");
    assert!(decide(&state.duels[0], PlayerId::P1, &mut opts(seed)).is_some());

    assert!(!owes(&state, A1), "A1 has ended");
    assert!(owes(&state, A2), "A2 still owes its turn");
}

#[test]
fn b26_a_finished_game_owes_nothing() {
    let state = round_one("duos-ai-over", None);
    let state = apply(&state, A1, DuosActionBody::Concede);
    let state = apply(&state, A2, DuosActionBody::Concede);
    assert!(state.result.is_some(), "team A conceded (B11)");
    for seat in DUOS_SEATS {
        assert!(!owes(&state, seat), "{seat} owes nothing once the game is over");
    }
}

// B27: its own turn is the 1v1 decide's, and its passes come before the turn's end

#[test]
fn b27_while_decide_still_plays_the_seat_plays_that_move_and_passes_nothing_yet() {
    let seed = "duos-ai-plays";
    let mut state = round_one(seed, None);
    set_hand(&mut state, A1, &[ONE_DROP, OTHER_ONE_DROP, BIG]);
    set_mana(&mut state, A1, cost(ONE_DROP));
    set_mana(&mut state, A2, cost(BIG));
    let expected = decided_alone(&state, A1, seed);
    assert_ne!(expected, ActionBody::EndTurn, "the 1v1 AI plays a one-drop");

    let got = duos_decide(&state, A1, &mut opts(seed));
    assert!(!got.as_ref().is_some_and(is_pass), "no pass yet");
    assert_eq!(json_of(&got), json_of(&Some(duel(expected))));
}

#[test]
fn b27_when_decide_would_end_the_turn_the_seat_makes_its_pass_first_then_ends() {
    let seed = "duos-ai-pass-then-end";
    let mut state = round_one(seed, None);
    let big = set_hand(&mut state, A1, &[BIG]).remove(0);
    set_mana(&mut state, A1, DUOS_PASS_COST);
    set_mana(&mut state, A2, cost(BIG));
    give(&mut state, A2, ONE_DROP);
    let would = decided_alone(&state, A1, seed);
    assert_eq!(would, ActionBody::EndTurn, "A1 can play nothing");

    let (state, taken, finished) = play_turn(state, A1, seed);
    assert!(finished, "{taken:?}");
    let first = json_of(&pass(&big));
    assert_eq!(taken.first(), Some(&first), "the pass comes first: {taken:?}");
    let end = json_of(&end_turn());
    assert!(
        taken[1..].iter().all(|body| *body == end),
        "then only the turn's end: {taken:?}"
    );
    assert!(state.ended[0], "A1 has ended its turn");
    assert_eq!(state.round, 1, "A2 has not");
    let hand = &state.duels[1].players.p1.hand;
    assert!(
        hand.iter().any(|card| card.def_id == BIG),
        "A2 holds the passed card"
    );
}

#[test]
fn b27_a_whole_ai_turn_plays_then_passes_then_ends() {
    let state = round_one("duos-ai-whole-turn", None);
    let (state, taken, finished) = play_turn(state, A1, "duos-ai-whole-turn");
    assert!(finished, "A1's turn ends within {TURN_STEPS} actions: {taken:?}");
    assert!(state.ended[0], "A1 has ended its turn");
    assert!(!state.ended[1], "A2 has not");
    assert_eq!(state.round, 1);
    let end = json_of(&end_turn());
    if let Some(first) = taken.iter().position(|body| body["kind"] == "pass") {
        let tail = &taken[first..];
        assert!(
            tail.iter().all(|body| body["kind"] == "pass" || *body == end),
            "{taken:?}"
        );
    }
}

#[test]
fn b28_a_card_the_seat_cannot_afford_and_its_teammate_can_is_passed() {
    let seed = "duos-ai-pass";
    let (state, ids) = passing(seed, None, &[BIG], DUOS_PASS_COST, cost(BIG));
    let playable = !plays_in(&state.duels[0], PlayerId::P1, &ids[0]).is_empty();
    assert!(!playable, "A1 cannot afford it");
    let free_zone = state.duels[1].players.p1.units.iter().any(Option::is_none);
    assert!(free_zone, "A2 has a unit zone free");
    assert_eq!(duos_passes(&state, A1), ids);
    let got = duos_decide(&state, A1, &mut opts(seed));
    assert_eq!(json_of(&got), json_of(&Some(pass(&ids[0]))));
}

#[test]
fn b28_a_card_the_seat_can_afford_but_has_no_zone_for_is_passed() {
    let (mut state, ids) = passing("duos-ai-pass-no-zone", None, &[BIG], cost(BIG), cost(BIG));
    lock_units(&mut state, A1);
    let playable = !plays_in(&state.duels[0], PlayerId::P1, &ids[0]).is_empty();
    assert!(!playable, "the locks close every unit zone of A1's");
    assert_eq!(duos_passes(&state, A1), ids);
}

#[test]
fn b28_a_card_the_seat_can_play_itself_is_not_passed() {
    let hand = [ONE_DROP, BIG];
    let (state, ids) = passing("duos-ai-keep-playable", None, &hand, DUOS_PASS_COST, cost(BIG));
    assert!(!plays_in(&state.duels[0], PlayerId::P1, &ids[0]).is_empty());
    assert!(!duos_passes(&state, A1).contains(&ids[0]));
}

#[test]
fn b28_nothing_is_passed_to_a_teammate_that_has_ended() {
    let seed = "duos-ai-teammate-ended";
    let state = round_one(seed, None);
    let mut state = apply(&state, A2, end_turn());
    assert!(state.ended[1], "A2 has ended");
    assert_eq!(state.round, 1, "A1 has not");
    set_hand(&mut state, A1, &[BIG]);
    set_mana(&mut state, A1, DUOS_PASS_COST);
    set_mana(&mut state, A2, cost(BIG));
    assert!(duos_passes(&state, A1).is_empty());
    let got = duos_decide(&state, A1, &mut opts(seed));
    assert_eq!(json_of(&got), json_of(&Some(end_turn())));
}

#[test]
fn b28_nothing_is_passed_to_a_teammate_whose_hand_is_full() {
    let (mut state, _) = passing("duos-ai-teammate-full", None, &[BIG], DUOS_PASS_COST, cost(BIG));
    let cap = hand_cap_of(&state.duels[1], PlayerId::P1);
    fill_hand(&mut state, A2, cap);
    assert!(duos_passes(&state, A1).is_empty());
}

#[test]
fn b28_nothing_is_passed_to_a_teammate_that_cannot_afford_it() {
    let seed = "duos-ai-teammate-poor";
    let (state, _) = passing(seed, None, &[BIG], DUOS_PASS_COST, cost(BIG) - 1);
    assert!(duos_passes(&state, A1).is_empty());
    let got = duos_decide(&state, A1, &mut opts(seed));
    assert_eq!(json_of(&got), json_of(&Some(end_turn())));
}

/// Ceaseless Void (Core #100): its price counts its own duel's draws, plays, deaths and exiles (R55).
const VOID: &str = "core-100";

fn price_void(state: &mut DuosState, duel: usize, price: i32) {
    let counters = &mut state.duels[duel].counters;
    counters.drawn = cost(VOID) - price;
    counters.played = 0;
    counters.destroyed = 0;
    counters.exiled = 0;
}

#[test]
fn r1168000_b28_a_card_is_priced_in_the_teammates_duel_where_it_would_be_played() {
    register_cards();
    let price = cost(MID);
    let (mut dear_there, _) = passing("duos-ai-priced-there", None, &[VOID], DUOS_PASS_COST, price);
    price_void(&mut dear_there, 0, price);
    price_void(&mut dear_there, 1, price + 1);
    assert!(duos_passes(&dear_there, A1).is_empty());
    let (mut cheap_there, ids) = passing("duos-ai-priced-there", None, &[VOID], DUOS_PASS_COST, price);
    price_void(&mut cheap_there, 0, price + 1);
    price_void(&mut cheap_there, 1, price);
    assert_eq!(duos_passes(&cheap_there, A1), ids);
}

#[test]
fn b28_nothing_is_passed_to_a_teammate_with_no_zone_for_it() {
    let seed = "duos-ai-teammate-no-zone";
    let (mut state, _) = passing(seed, None, &[BIG], DUOS_PASS_COST, cost(BIG));
    lock_units(&mut state, A2);
    let probe = give(&mut state, A2, ONE_DROP);
    let playable = !plays_in(&state.duels[1], PlayerId::P1, &probe).is_empty();
    assert!(!playable, "the locks close every unit zone of A2's");
    assert!(duos_passes(&state, A1).is_empty());
}

/// Round 1: A1 holds only `def_id` at pass mana, A2 at its mana, empty hand, every unit zone full.
fn full_row_state(seed: &str, def_id: &str, flying: bool) -> (DuosState, String, bool) {
    let mut state = round_one(seed, None);
    let id = set_hand(&mut state, A1, &[def_id]).remove(0);
    if flying {
        grant_flying(&mut state, A1, &id);
    }
    set_mana(&mut state, A1, DUOS_PASS_COST);
    set_hand(&mut state, A2, &[]);
    set_mana(&mut state, A2, cost(def_id));
    fill_units(&mut state, A2, ONE_DROP);
    assert!(
        plays_in(&state.duels[0], PlayerId::P1, &id).is_empty(),
        "A1 cannot afford it"
    );
    let full = state.duels[1].players.p1.units.iter().all(Option::is_some);
    assert!(full, "every unit zone of A2's holds a unit");
    let mut probe = state.clone();
    let copy = give(&mut probe, A2, def_id);
    if flying {
        grant_flying(&mut probe, A2, &copy);
    }
    let offered = !plays_in(&probe.duels[1], PlayerId::P1, &copy).is_empty();
    (state, id, offered)
}

#[test]
fn b28_a_stack_unit_is_passed_onto_a_teammates_full_unit_row() {
    let (state, id, offered) = full_row_state("duos-ai-pass-stack", STACK_UNIT, false);
    assert!(offered, "A2 may stack it onto a unit");
    assert_eq!(duos_passes(&state, A1), vec![id]);
}

#[test]
fn b28_a_flying_unit_is_passed_into_a_teammates_backrow_past_its_full_unit_row() {
    let (state, id, offered) = full_row_state("duos-ai-pass-flying", BIG, true);
    assert!(offered, "A2 may fly it into its backrow");
    assert_eq!(duos_passes(&state, A1), vec![id]);
}

#[test]
fn b28_an_equip_unit_is_passed_onto_a_host_on_a_teammates_full_unit_row() {
    let (state, id, offered) = full_row_state("duos-ai-pass-equip", EQUIP_UNIT, false);
    assert!(offered, "A2 may equip it onto a unit");
    assert_eq!(duos_passes(&state, A1), vec![id]);
}

#[test]
fn b28_a_unit_a_teammates_full_unit_row_has_no_place_for_is_not_passed() {
    let (state, _, offered) = full_row_state("duos-ai-pass-no-place", BIG, false);
    assert!(!offered, "A2 has no place for it");
    assert!(duos_passes(&state, A1).is_empty());
}

#[test]
fn b28_a_seat_without_the_mana_for_a_paid_pass_passes_nothing() {
    let seed = "duos-ai-no-mana";
    let (state, _) = passing(seed, None, &[BIG], DUOS_PASS_COST - 1, cost(BIG));
    assert!(duos_passes(&state, A1).is_empty());
    let got = duos_decide(&state, A1, &mut opts(seed));
    assert_eq!(json_of(&got), json_of(&Some(end_turn())));
}

#[test]
fn b28_off_its_own_turn_a_seat_passes_nothing() {
    let mut state = round_one("duos-ai-off-turn", None);
    set_hand(&mut state, B1, &[BIG]);
    set_mana(&mut state, B1, DUOS_PASS_COST);
    set_mana(&mut state, B2, cost(BIG));
    assert!(duos_passes(&state, B1).is_empty());
}

#[test]
fn b28_passes_stop_at_the_teams_pass_cap() {
    register_cards();
    let rules = DuosTeamRules {
        pass_cap: SMALL_PASS_CAP,
        ..DUOS_HUMAN_TEAM
    };
    let mut hand = vec![ONE_DROP, BIG];
    hand.extend(OTHER_BIGS);
    for def_id in &hand[1..] {
        assert_eq!(cost(def_id), cost(BIG), "{def_id}");
    }
    let seed = "duos-ai-pass-cap";
    let (state, ids) = passing(
        seed,
        team_a(rules),
        &hand,
        cost(BIG) - 1,
        SMALL_PASS_CAP * cost(BIG),
    );
    let passable = &ids[1..];

    let first = duos_passes(&state, A1);
    assert_eq!(first.len(), SMALL_PASS_CAP as usize, "{first:?}");
    assert!(first.iter().all(|id| passable.contains(id)), "{first:?}");
    let state = apply(&state, A1, pass(&first[0]));

    let second = duos_passes(&state, A1);
    assert_eq!(second.len(), 1, "one pass left: {second:?}");
    assert!(passable.contains(&second[0]), "{second:?}");
    assert_ne!(second[0], first[0]);
    let state = apply(&state, A1, pass(&second[0]));

    assert!(!state.ended[0], "A1 can still play its one-drop");
    assert!(duos_passes(&state, A1).is_empty(), "the pass cap is reached");
}

#[test]
fn b28_never_more_passes_than_the_teammates_free_hand_slots() {
    let mut hand = vec![BIG];
    hand.extend(OTHER_BIGS);
    let (mut state, ids) = passing("duos-ai-free-slots", None, &hand, cost(BIG) - 1, cost(BIG));
    let cap = hand_cap_of(&state.duels[1], PlayerId::P1);
    fill_hand(&mut state, A2, cap - 1);
    let passes = duos_passes(&state, A1);
    assert_eq!(passes.len(), 1, "one free slot: {passes:?}");
    assert!(ids.contains(&passes[0]));
}

#[test]
fn b28_with_free_passes_a_card_the_teammate_can_afford_next_turn_is_passed() {
    let free = DuosTeamRules {
        pass_cost: 0,
        ..DUOS_HUMAN_TEAM
    };
    assert!(cost(BIG) <= MAX_MANA);
    let mut state = round_one("duos-ai-free-next-turn", team_a(free));
    let ids = set_hand(&mut state, A1, &[BIG]);
    set_mana(&mut state, A1, 0);
    assert!(side(&mut state, A1).mana.max + 1 < cost(BIG));
    set_mana(&mut state, A2, 0);
    full_refresh_next_turn(&mut state, A2);
    assert_eq!(duos_passes(&state, A1), ids);
}

#[test]
fn b28_with_paid_passes_a_card_the_teammate_can_afford_only_next_turn_is_kept() {
    let mut state = round_one("duos-ai-paid-next-turn", None);
    set_hand(&mut state, A1, &[BIG]);
    set_mana(&mut state, A1, DUOS_PASS_COST);
    set_mana(&mut state, A2, 0);
    full_refresh_next_turn(&mut state, A2);
    assert!(duos_passes(&state, A1).is_empty());
}

fn assert_team_a_decides_alike(base: &DuosState, variant: &DuosState, seed: &str) {
    for seat in [A1, A2] {
        let (seen, seen_too) = (duos_view_for(base, seat), duos_view_for(variant, seat));
        assert_eq!(json_of(&seen), json_of(&seen_too), "{seat} sees no difference");
        let (mut first, mut second) = (opts(seed), opts(seed));
        let from_base = duos_decide(base, seat, &mut first);
        let from_variant = duos_decide(variant, seat, &mut second);
        assert!(from_base.is_some(), "{seat} owes its turn");
        assert_eq!(json_of(&from_base), json_of(&from_variant), "{seat}");
        assert_eq!(first.rng.cursor(), second.rng.cursor(), "{seat}");
        assert_eq!(duos_passes(base, seat), duos_passes(variant, seat), "{seat}");
    }
}

#[test]
fn b29_a_hidden_card_in_the_opponents_hand_does_not_change_the_decision() {
    let seed = "duos-ai-hidden-across";
    let base = choice_state(seed);
    let mut variant = choice_state(seed);
    swap_hidden_hand_card(&mut variant, B1, OTHER_BIGS[2]);
    let hand = |state: &DuosState| json_of(&state.duels[0].players.p2.hand);
    assert_ne!(hand(&base), hand(&variant), "B1's hands differ");
    assert_team_a_decides_alike(&base, &variant, seed);
}

#[test]
fn b29_a_hidden_card_in_the_teammates_opponents_hand_does_not_change_the_decision() {
    let seed = "duos-ai-hidden-diagonal";
    let base = choice_state(seed);
    let mut variant = choice_state(seed);
    swap_hidden_hand_card(&mut variant, B2, BIG);
    let hand = |state: &DuosState| json_of(&state.duels[1].players.p2.hand);
    assert_ne!(hand(&base), hand(&variant), "B2's hands differ");
    assert_team_a_decides_alike(&base, &variant, seed);
}

#[test]
fn b30_the_easy_ai_team_plays_the_human_teams_rules() {
    assert_eq!(duos_ai_team(Difficulty::Easy), DUOS_HUMAN_TEAM);
}

#[test]
fn b30_medium_passes_free_and_hard_passes_free_with_the_hard_pool() {
    let medium = DuosTeamRules {
        pass_cost: 0,
        ..DUOS_HUMAN_TEAM
    };
    assert_eq!(duos_ai_team(Difficulty::Medium), medium);
    let hard = duos_ai_team(Difficulty::Hard);
    assert_eq!(hard.pass_cost, 0);
    assert_eq!(hard.pool_health, DUOS_POOL_HEALTH_HARD);
    let expected = DuosTeamRules {
        pass_cost: 0,
        pool_health: DUOS_POOL_HEALTH_HARD,
        ..DUOS_HUMAN_TEAM
    };
    assert_eq!(hard, expected);
}

#[test]
fn b30_a_medium_or_hard_ai_seat_with_no_mana_left_still_passes() {
    for difficulty in [Difficulty::Medium, Difficulty::Hard] {
        let seed = format!("duos-ai-free-pass:{difficulty}");
        let mut state = round_two(&seed, duos_ai_team(difficulty));
        let ids = set_hand(&mut state, B1, &[BIG]);
        set_mana(&mut state, B1, 0);
        set_mana(&mut state, B2, cost(BIG));
        assert_eq!(duos_passes(&state, B1), ids, "{difficulty}");
        let got = duos_decide(&state, B1, &mut opts(&seed));
        assert_eq!(json_of(&got), json_of(&Some(pass(&ids[0]))), "{difficulty}");
    }
}

#[test]
fn b30_a_free_passing_ai_seat_keeps_a_card_its_teammate_cannot_afford_now_or_next_turn() {
    let seed = "duos-ai-free-pass-poor";
    let mut state = round_two(seed, duos_ai_team(Difficulty::Medium));
    set_hand(&mut state, B1, &[BIG]);
    set_mana(&mut state, B1, 0);
    set_mana(&mut state, B2, 0);
    assert!(side(&mut state, B2).mana.max + 1 < cost(BIG));
    assert!(duos_passes(&state, B1).is_empty());
}

#[test]
fn b30_an_easy_ai_seat_with_no_mana_left_passes_nothing() {
    let seed = "duos-ai-easy-no-pass";
    let mut state = round_two(seed, duos_ai_team(Difficulty::Easy));
    set_hand(&mut state, B1, &[BIG]);
    set_mana(&mut state, B1, 0);
    set_mana(&mut state, B2, cost(BIG));
    assert!(duos_passes(&state, B1).is_empty());
    let got = duos_decide(&state, B1, &mut opts(seed));
    assert_eq!(json_of(&got), json_of(&Some(end_turn())));
}

#[test]
fn b30_hard_ai_seats_keep_their_handicap_and_their_pool_and_answer_their_mulligans() {
    register_cards();
    let hard = AI_DIFFICULTY[Difficulty::Hard];
    let decks = DuosDecks {
        a1: core_deck(DECK_SIZE),
        a2: core_deck(DECK_SIZE),
        b1: core_deck(hard.deck_size),
        b2: core_deck(hard.deck_size),
    };
    let teams = PerTeam {
        a: DUOS_HUMAN_TEAM,
        b: duos_ai_team(Difficulty::Hard),
    };
    let handicaps = DuosHandicaps {
        a1: None,
        a2: None,
        b1: Some(hard),
        b2: Some(hard),
    };
    let options = DuosCreateOptions {
        seed: "duos-ai-hard".to_string(),
        decks,
        catalog: None,
        teams: Some(teams),
        handicaps: Some(handicaps),
        dealt: None,
    };
    let state = duos_begin(&duos_create(&options)).state;
    for seat in [B1, B2] {
        let ai = &state.duels[seat.duel()].players[seat.player()];
        assert_eq!(ai.handicap, Some(hard), "{seat}");
        let pool = ai.duos.as_ref().map(|life| (life.pool, life.pool_cap));
        let full = (DUOS_POOL_HEALTH_HARD, DUOS_POOL_HEALTH_HARD);
        assert_eq!(pool, Some(full), "{seat}");
        let body = duos_decide(&state, seat, &mut opts(&format!("duos-ai-hard:{seat}")))
            .unwrap_or_else(|| panic!("{seat} owes its mulligan"));
        assert!(is_mulligan(&body), "{seat}: {}", json_of(&body));
        apply(&state, seat, body);
    }
}

#[test]
fn b31_the_same_state_and_options_give_the_same_action_twice() {
    let mulligan = mulligans("duos-ai-same-mulligan");
    let choice = choice_state("duos-ai-same-choice");
    let dealt = round_one("duos-ai-same-dealt", None);
    let cases = [
        (&mulligan, A1),
        (&mulligan, B2),
        (&choice, A1),
        (&choice, A2),
        (&dealt, A1),
    ];
    for (at, (state, seat)) in cases.into_iter().enumerate() {
        let seed = format!("duos-ai-same:{at}");
        let (mut first, mut second) = (opts(&seed), opts(&seed));
        let once = duos_decide(state, seat, &mut first);
        let twice = duos_decide(state, seat, &mut second);
        assert!(once.is_some(), "case {at}: {seat} owes an action");
        assert_eq!(json_of(&once), json_of(&twice), "case {at}: {seat}");
        assert_eq!(first.rng.cursor(), second.rng.cursor(), "case {at}: {seat}");
        let passes = duos_passes(state, seat);
        assert_eq!(passes, duos_passes(state, seat), "case {at}: {seat}");
    }
}

// #1385: where an action came from, for the gate (§13.7)

#[test]
fn duos_decision_marks_a_starved_search_as_a_fallback_and_its_own_moves_as_none() {
    let seed = "duos-ai-decision-starved";
    let state = choice_state(seed);
    let starved = SearchBudget {
        nodes: 0,
        lethal_nodes: 0,
        ..AI_GATE_BUDGET
    };
    for (budget, expected) in [(starved, true), (AI_GATE_BUDGET, false)] {
        let mut options = AiOptions::with_budget(create_rng(seed, 0), budget);
        let got = duos_decision(&state, A1, &mut options).expect("A1 owes an action");
        assert_eq!(got.fallback, expected, "{budget:?}");
        let mut plain = AiOptions::with_budget(create_rng(seed, 0), budget);
        let sent = duos_decide(&state, A1, &mut plain);
        assert_eq!(json_of(&Some(got.body)), json_of(&sent), "{budget:?}");
        assert_eq!(options.rng.cursor(), plain.rng.cursor(), "{budget:?}");
    }

    let mulligan = mulligans("duos-ai-decision-planned");
    for seat in DUOS_SEATS {
        let mut options = opts(&format!("duos-ai-decision-planned:{seat}"));
        let got = duos_decision(&mulligan, seat, &mut options)
            .unwrap_or_else(|| panic!("{seat} owes its mulligan"));
        assert!(!got.fallback, "{seat}: {got:?}");
    }
}

#[test]
fn r6382000_duos_decision_carries_the_1v1_decision_it_read() {
    let seed = "r6382000-decision";
    let state = choice_state(seed);
    let starved = SearchBudget {
        nodes: 0,
        lethal_nodes: 0,
        ..AI_GATE_BUDGET
    };
    let mut options = AiOptions::with_budget(create_rng(seed, 0), starved);
    let got = duos_decision(&state, A1, &mut options).expect("A1 owes an action");
    let read = got.decision.expect("decide answered");
    assert_eq!(read.reason, DecisionReason::Fallback, "{read:?}");
    assert!(got.fallback);

    let mut options = AiOptions::with_budget(create_rng(seed, 0), AI_GATE_BUDGET);
    let got = duos_decision(&state, A1, &mut options).expect("A1 owes an action");
    let read = got.decision.clone().expect("decide answered");
    assert!(read.stats.nodes > 0, "{read:?}");
    assert_eq!(got.sim_panics, read.stats.sim_panics);
    match (&read.action, &got.body) {
        (ActionBody::EndTurn, DuosActionBody::Pass { .. }) => {}
        (action, body) => assert_eq!(body, &duel(action.clone()), "{read:?}"),
    }
}

#[test]
fn duos_decision_counts_the_panics_its_1v1_search_caught() {
    // #1429: A1 holds The Coin and a one-drop it can pay for, and The Coin's play panics.
    let (state, _) = passing("duos-ai-sim-panics", None, &[COIN_DEF_ID, ONE_DROP], 1, 1);
    super::sim_panics::install_panicking_coin();
    let got = duos_decision(&state, A1, &mut opts("duos-ai-sim-panics")).expect("A1 owes an action");
    assert!(got.sim_panics >= 1, "{got:?}");
    assert_eq!(
        got.first_sim_panic.as_deref(),
        Some(super::sim_panics::COIN_PANIC)
    );
}

// R964000: a seat's life is its own HP and its team's pool

#[test]
fn r964000_every_seat_starts_at_its_own_hp_and_its_teams_pool() {
    let hard = PerTeam {
        a: DUOS_HUMAN_TEAM,
        b: duos_ai_team(Difficulty::Hard),
    };
    let cases = [
        (round_one("r964000", None), DUOS_POOL_HEALTH),
        (round_one("r964000-hard", Some(hard)), DUOS_POOL_HEALTH_HARD),
    ];
    for (state, team_b_pool) in &cases {
        for seat in DUOS_SEATS {
            let pool = if seat.team() == Team::B {
                *team_b_pool
            } else {
                DUOS_POOL_HEALTH
            };
            let duel = &state.duels[seat.duel()];
            assert_eq!(
                starting_life(duel, seat.player()),
                DUOS_OWN_HEALTH + pool,
                "{seat}"
            );
            assert_eq!(
                effective_life(duel, seat.player()),
                DUOS_OWN_HEALTH + pool,
                "{seat}"
            );
        }
    }
}

// R1127000: the Duos AI passes the card that gives its teammate the best next play

/// Round 1: A1 holds BIG (4) and the Stab (3) at pass mana, A2 is at BIG mana with an empty hand, B2 at an
/// effective life of 3: the Stab deals 4 and wins, the 7/7 only threatens.
fn winning_pass_state(seed: &str) -> (DuosState, String, String) {
    let mut state = round_one(seed, None);
    let ids = set_hand(&mut state, A1, &[BIG, STAB]);
    set_mana(&mut state, A1, DUOS_PASS_COST);
    set_mana(&mut state, A2, cost(BIG));
    state.duels[1].players[PlayerId::P1].hand.clear();
    state.duels[1].players[PlayerId::P2].hero.health = 2;
    state.duels[1].players[PlayerId::P2]
        .duos
        .as_mut()
        .expect("a duel holds Duos life")
        .pool = 1;
    (state, ids[0].clone(), ids[1].clone())
}

#[test]
fn r1127000_passes_the_cheaper_card_that_wins_the_teammate_the_game_first() {
    let seed = "duos-ai-best-pass";
    let (state, big, stab) = winning_pass_state(seed);
    assert_eq!(
        effective_life(&state.duels[1], PlayerId::P2),
        3,
        "B2's effective life"
    );
    assert!(
        plays_in(&state.duels[0], PlayerId::P1, &big).is_empty(),
        "A1 cannot play BIG"
    );
    assert!(
        plays_in(&state.duels[0], PlayerId::P1, &stab).is_empty(),
        "A1 cannot play the Stab"
    );
    assert_eq!(duos_passes(&state, A1), vec![stab.clone()]);
    let got = duos_decide(&state, A1, &mut opts(seed));
    assert_eq!(json_of(&got), json_of(&Some(pass(&stab))));
}

/// The Stab's follow-up panics: the step is skipped as before, and the pass count reports it (#1429).
#[test]
fn r1127000_a_follow_up_that_panics_is_skipped_and_counted_as_a_pass_panic() {
    use jackioh_engine::testkit::{CardScripts, Effect, Script, hook, register_scripts, registered_scripts};
    const STAB_PANIC: &str = "ai-test #1429: the Stab's follow-up panicked";
    let seed = "duos-ai-best-pass";
    let (state, ..) = winning_pass_state(seed);
    let script = || Script {
        cry: Some(hook(|_ctx| -> Vec<Effect> { panic!("{STAB_PANIC}") })),
        ..Script::default()
    };
    let mut scripts = registered_scripts();
    let swapped = CardScripts {
        base: script(),
        radiant: script(),
    };
    scripts.insert(STAB.to_string(), swapped);
    register_scripts(scripts);
    let got = duos_decision(&state, A1, &mut opts(seed)).expect("A1 acts");
    // A skip, not an escape: an escaped panic would name no pass.
    assert!(matches!(got.body, DuosActionBody::Pass { .. }), "{:?}", got.body);
    assert!(!got.fallback);
    assert_eq!(got.pass_panic.as_deref(), Some(STAB_PANIC));
}

#[test]
fn r1127000_hidden_opponent_cards_leave_the_pass_order_unchanged() {
    let seed = "duos-ai-best-pass-hidden";
    let base = winning_pass_state(seed).0;
    let mut across = winning_pass_state(seed).0;
    swap_hidden_hand_card(&mut across, B1, OTHER_BIGS[2]);
    let mut diagonal = winning_pass_state(seed).0;
    swap_hidden_hand_card(&mut diagonal, B2, BIG);
    for variant in [&across, &diagonal] {
        for seat in [A1, A2] {
            let (seen, seen_too) = (duos_view_for(&base, seat), duos_view_for(variant, seat));
            assert_eq!(json_of(&seen), json_of(&seen_too), "{seat} sees no difference");
            let (mut first, mut second) = (opts(seed), opts(seed));
            let from_base = duos_decide(&base, seat, &mut first);
            let from_variant = duos_decide(variant, seat, &mut second);
            assert!(from_base.is_some(), "{seat} owes its turn");
            assert_eq!(json_of(&from_base), json_of(&from_variant), "{seat}");
            assert_eq!(first.rng.cursor(), second.rng.cursor(), "{seat}");
            assert_eq!(duos_passes(&base, seat), duos_passes(variant, seat), "{seat}");
        }
    }
}

#[test]
fn r1127000_pass_limits_still_cap_a_scored_list() {
    let rules = DuosTeamRules {
        pass_cap: SMALL_PASS_CAP,
        ..DUOS_HUMAN_TEAM
    };
    let mut hand = vec![ONE_DROP, BIG];
    hand.extend(OTHER_BIGS);
    let seed = "duos-ai-best-pass-cap";
    register_cards();
    let (state, ids) = passing(seed, team_a(rules), &hand, cost(BIG) - 1, cost(BIG));
    assert!(
        !plays_in(&state.duels[0], PlayerId::P1, &ids[0]).is_empty(),
        "A1 keeps its one-drop"
    );
    let passes = duos_passes(&state, A1);
    assert_eq!(passes.len(), SMALL_PASS_CAP as usize, "{passes:?}");
    assert!(passes.iter().all(|id| ids[1..].contains(id)), "{passes:?}");
}

#[test]
fn r1127000_free_pass_next_turn_cards_keep_cost_order() {
    let free = DuosTeamRules {
        pass_cost: 0,
        ..DUOS_HUMAN_TEAM
    };
    let mut state = round_one("duos-ai-best-pass-later", team_a(free));
    let ids = set_hand(&mut state, A1, &[MID, BIG]);
    set_mana(&mut state, A1, 0);
    set_mana(&mut state, A2, 0);
    full_refresh_next_turn(&mut state, A2);
    assert_eq!(duos_passes(&state, A1), vec![ids[1].clone(), ids[0].clone()]);
}

fn stand_in_backrow(state: &mut DuosState, seat: DuosSeat, def_id: &str) {
    let player = seat.player();
    let game = &mut state.duels[seat.duel()];
    let (row, lane) = (Row::Backrow, 1);
    let mut card = new_instance(game, def_id, player, Zone::Field { player, row, lane });
    let slot = ZoneSlot { player, row, lane };
    let placed = place_on_field(game, &mut card, slot, PlaceOnFieldOptions::default());
    assert!(placed, "{seat}'s backrow zone {lane} takes {def_id}");
}

/// A fresh GIGA Reactor in `seat`'s backrow lane 1, awake or Dormant 2 more turns.
fn stand_reactor(state: &mut DuosState, seat: DuosSeat, awake: bool) {
    let player = seat.player();
    let game = &mut state.duels[seat.duel()];
    let (row, lane) = (Row::Backrow, 1);
    let mut card = new_instance(game, REACTOR, player, Zone::Field { player, row, lane });
    card.giga = enters_giga(game, &card).then_some(true);
    assert_eq!(card.giga, Some(true), "the Reactor stands GIGA");
    let slot = ZoneSlot { player, row, lane };
    let placed = place_on_field(game, &mut card, slot, PlaceOnFieldOptions::default());
    assert!(placed, "{seat}'s backrow zone {lane} takes the Reactor");
    let slumber = (!awake).then_some(Slumber { turns: Some(2) });
    find_instance_mut(game, &card.id)
        .expect("the placed Reactor")
        .slumber = slumber;
    assert_eq!(has_infinite_mana(game, player), awake, "{seat}'s infinite mana");
}

/// R6148000, R1168000, R3548004: a teammate a crystal short is passed the card once its Reactor is awake.
#[test]
fn r6148000_a_teammate_with_an_awake_reactor_is_passed_a_card_its_crystals_cannot_pay_for() {
    // `cost` reads the catalog before `passing` registers it.
    register_cards();
    let seed = "duos-ai-teammate-reactor";
    let (mut state, ids) = passing(seed, None, &[BIG], DUOS_PASS_COST, cost(BIG) - 1);
    assert!(
        duos_passes(&state, A1).is_empty(),
        "PREMISE: A2's crystals are short"
    );
    stand_reactor(&mut state, A2, true);
    assert!(can_pay(&state.duels[1], PlayerId::P1, cost(BIG)));
    assert_eq!(duos_passes(&state, A1), ids);
    let got = duos_decide(&state, A1, &mut opts(seed));
    assert_eq!(json_of(&got), json_of(&Some(pass(&ids[0]))));
}

/// R6148000, R3548004: with its Reactor still Dormant the teammate is passed nothing.
#[test]
fn r6148000_a_teammate_with_a_dormant_reactor_is_passed_nothing() {
    // `cost` reads the catalog before `passing` registers it.
    register_cards();
    let seed = "duos-ai-teammate-dormant-reactor";
    let (mut state, _) = passing(seed, None, &[BIG], DUOS_PASS_COST, cost(BIG) - 1);
    stand_reactor(&mut state, A2, false);
    assert!(duos_passes(&state, A1).is_empty());
    let got = duos_decide(&state, A1, &mut opts(seed));
    assert_eq!(json_of(&got), json_of(&Some(end_turn())));
}

/// R6148000: with free passes, a seat with its own awake Reactor keeps a card dearer than its next refresh.
#[test]
fn r6148000_a_free_passing_seat_with_an_awake_reactor_keeps_a_card_dearer_than_its_next_refresh() {
    let mut state = round_two("duos-ai-own-reactor", duos_ai_team(Difficulty::Medium));
    let ids = set_hand(&mut state, B1, &[BIG]);
    set_mana(&mut state, B1, 0);
    assert!(side(&mut state, B1).mana.max + 1 < cost(BIG));
    set_mana(&mut state, B2, 0);
    full_refresh_next_turn(&mut state, B2);
    assert_eq!(
        duos_passes(&state, B1),
        ids,
        "PREMISE: without the Reactor B1 passes it"
    );
    stand_reactor(&mut state, B1, true);
    assert!(duos_passes(&state, B1).is_empty());
}

/// R6148000: the seat's own Dormant Reactor counts for nothing, so the dear card still goes.
#[test]
fn r6148000_a_free_passing_seat_with_a_dormant_reactor_still_passes_a_card_dearer_than_its_next_refresh() {
    let mut state = round_two("duos-ai-own-dormant-reactor", duos_ai_team(Difficulty::Medium));
    let ids = set_hand(&mut state, B1, &[BIG]);
    set_mana(&mut state, B1, 0);
    set_mana(&mut state, B2, 0);
    full_refresh_next_turn(&mut state, B2);
    stand_reactor(&mut state, B1, false);
    assert_eq!(duos_passes(&state, B1), ids);
}

/// R6148000: with free passes, an ended teammate with an awake Reactor is passed a card for next turn.
#[test]
fn r6148000_an_ended_teammate_with_an_awake_reactor_is_passed_a_card_for_next_turn() {
    let state = round_two("duos-ai-ended-reactor", duos_ai_team(Difficulty::Medium));
    let mut state = apply(&state, B2, end_turn());
    assert!(state.ended[1], "B2 has ended");
    let ids = set_hand(&mut state, B1, &[BIG]);
    set_mana(&mut state, B1, 0);
    set_mana(&mut state, B2, 0);
    assert!(
        duos_passes(&state, B1).is_empty(),
        "PREMISE: B2's plain next refresh is short"
    );
    stand_reactor(&mut state, B2, true);
    assert_eq!(duos_passes(&state, B1), ids);
}

/// R1127000, R4440052: the teammate's next refresh is read as its turn's start gives it, Classic #28
/// Second Wind's +1 mana included, so with free passes the Menace is affordable to A2 next turn, not A1.
#[test]
fn r1127000_free_pass_next_turn_counts_the_teammates_mana_per_turn() {
    let free = DuosTeamRules {
        pass_cost: 0,
        ..DUOS_HUMAN_TEAM
    };
    let mut state = round_one("duos-ai-best-pass-later", team_a(free));
    let ids = set_hand(&mut state, A1, &[MID, BIG]);
    for seat in [A1, A2] {
        set_mana(&mut state, seat, 0);
        side(&mut state, seat).turns_started = cost(MID) - 2;
    }
    assert!(
        duos_passes(&state, A1).is_empty(),
        "PREMISE: A2's plain refresh is short"
    );
    stand_in_backrow(&mut state, A2, SECOND_WIND);
    assert_eq!(duos_passes(&state, A1), vec![ids[0].clone()]);
}

#[test]
fn r1127000_the_passed_card_is_scored_under_the_teammates_next_id_not_the_one_it_held() {
    let seed = "duos-ai-best-pass-ids";
    let (mut state, first, second) = winning_pass_state(seed);
    let (big, stab) = (second, first);
    let hand = &mut state.duels[0].players[PlayerId::P1].hand;
    hand[0].id = big.clone();
    hand[1].id = stab.clone();
    let one_drop = give(&mut state, A2, ONE_DROP);
    assert_eq!(one_drop, stab, "the Stab's id names A2's one-drop");
    assert_eq!(duos_passes(&state, A1), vec![stab.clone()], "not {big}");
}

#[test]
fn r1127000_a_passed_fused_card_is_scored_with_its_match_made_definitions_along() {
    let seed = "duos-ai-best-pass-fused";
    let (mut state, big, stab) = winning_pass_state(seed);
    // A Fuse of a crafted card and BIG, minted in A1's duel alone (R77, R102): its defs live only in duel 0's
    // `transient_defs`.
    let crafted = "craft:#duos-ai";
    let fused = format!("t-1:{crafted}+{BIG}");
    let mut crafted_def = def_of(None, BIG).clone();
    crafted_def.id = crafted.to_string();
    let mut fused_def = def_of(None, BIG).clone();
    fused_def.id = fused.clone();
    state.duels[0]
        .transient_defs
        .insert(crafted.to_string(), crafted_def);
    state.duels[0].transient_defs.insert(fused.clone(), fused_def);
    let fusion = give(&mut state, A1, &fused);
    assert!(
        plays_in(&state.duels[0], PlayerId::P1, &fusion).is_empty(),
        "A1 cannot play the fusion"
    );
    assert_eq!(duos_passes(&state, A1), vec![stab.clone()], "not {big}");
}

// R1723000: the Duos AI passes a card only when the trade is worth it

fn trade_state(seed: &str, teams: Option<PerTeam<DuosTeamRules>>, a2_hand: &[&str]) -> (DuosState, String) {
    let mut state = round_one(seed, teams);
    let big = set_hand(&mut state, A1, &[BIG]).remove(0);
    set_mana(&mut state, A1, DUOS_PASS_COST);
    set_hand(&mut state, A2, a2_hand);
    set_mana(&mut state, A2, cost(BIG));
    (state, big)
}

#[test]
fn r1723000_a_card_the_teammate_cannot_use_better_than_its_own_play_is_kept() {
    let seed = "duos-ai-trade-keep";
    let (state, big) = trade_state(seed, None, &[BIG]);
    assert!(plays_in(&state.duels[0], PlayerId::P1, &big).is_empty());
    assert_eq!(decided_alone(&state, A1, seed), ActionBody::EndTurn);
    assert!(duos_passes(&state, A1).is_empty());
    assert_eq!(
        json_of(&duos_decide(&state, A1, &mut opts(seed))),
        json_of(&Some(end_turn()))
    );
}

#[test]
fn r1723000_a_free_pass_that_only_moves_a_card_between_hands_is_kept_too() {
    let seed = "duos-ai-trade-keep-free";
    let free = DuosTeamRules {
        pass_cost: 0,
        ..DUOS_HUMAN_TEAM
    };
    let (state, _) = trade_state(seed, team_a(free), &[BIG]);
    assert!(duos_passes(&state, A1).is_empty());
}

#[test]
fn r1723000_a_profitable_pass_still_fires() {
    let seed = "duos-ai-trade-pass";
    let (state, big) = trade_state(seed, None, &[]);
    assert_eq!(duos_passes(&state, A1), vec![big.clone()]);
    assert_eq!(
        json_of(&duos_decide(&state, A1, &mut opts(seed))),
        json_of(&Some(pass(&big)))
    );
}

#[test]
fn r1723000_a_card_the_teammate_can_play_after_its_own_best_play_is_passed() {
    let seed = "duos-ai-trade-both";
    let (mut state, big) = trade_state(seed, None, &[BIG]);
    set_mana(&mut state, A2, cost(BIG) + cost(BIG));
    assert_eq!(duos_passes(&state, A1), vec![big]);
}

/// R1723000: the card's play after the teammate's own best play is a real engine step when first
/// listed: with two of A2's unit zones open its own BIG takes the first, leaving the passed BIG one play.
#[test]
fn r1723000_a_card_with_one_play_left_after_the_teammates_best_play_is_passed() {
    let seed = "duos-ai-trade-both";
    let (mut state, big) = trade_state(seed, None, &[BIG]);
    set_mana(&mut state, A2, cost(BIG) + cost(BIG));
    let player = A2.player();
    for lane in 3..=UNIT_ZONES {
        let slot = ZoneRef {
            player,
            row: Row::Units,
            lane,
        };
        lock_zone(&mut state.duels[A2.duel()], slot);
    }
    let own = state.duels[A2.duel()].players[player].hand[0].id.clone();
    assert_eq!(
        plays_in(&state.duels[A2.duel()], player, &own).len(),
        2,
        "PREMISE: one play per open zone"
    );
    assert_eq!(duos_passes(&state, A1), vec![big]);
}

// R2827000: the Duos AI passes a card it can play itself when its teammate does clearly more with it

#[test]
fn r2827000_passes_a_playable_card_whose_teammate_wins_with_it() {
    let seed = "duos-ai-playable-pass";
    let (mut state, _big, stab) = winning_pass_state(seed);
    set_mana(&mut state, A1, cost(STAB));
    assert!(
        !plays_in(&state.duels[0], PlayerId::P1, &stab).is_empty(),
        "A1 can play the Stab itself"
    );
    assert_eq!(duos_passes(&state, A1).first(), Some(&stab));
}

#[test]
fn r2827000_keeps_a_playable_card_the_teammate_gains_nothing_from() {
    let seed = "duos-ai-playable-keep";
    let mut state = round_one(seed, None);
    let ids = set_hand(&mut state, A1, &[ONE_DROP]);
    set_mana(&mut state, A1, cost(ONE_DROP));
    set_hand(&mut state, A2, &[ONE_DROP]);
    set_mana(&mut state, A2, cost(ONE_DROP));
    assert!(
        !plays_in(&state.duels[0], PlayerId::P1, &ids[0]).is_empty(),
        "A1 can play it itself"
    );
    assert!(duos_passes(&state, A1).is_empty());
}

/// Round 1: A1 holds only the Stab at `a1_mana`, A2 at its mana, empty hand, hero at `a2_health`: the Stab
/// deals 4 from a full-health Duos hero, 7 from one at 5 (R72).
fn stab_pass_state(seed: &str, a1_mana: i32, a2_health: i32) -> (DuosState, String) {
    let mut state = round_one(seed, None);
    let stab = set_hand(&mut state, A1, &[STAB]).remove(0);
    set_mana(&mut state, A1, a1_mana);
    set_hand(&mut state, A2, &[]);
    set_mana(&mut state, A2, cost(STAB));
    state.duels[1].players[PlayerId::P1].hero.health = a2_health;
    (state, stab)
}

#[test]
fn r2827000_keeps_a_playable_card_its_teammate_uses_no_better_than_it_would() {
    let seed = "duos-ai-playable-even";
    register_cards();
    let (state, stab) = stab_pass_state(seed, DUOS_PASS_COST, DUOS_OWN_HEALTH);
    assert!(plays_in(&state.duels[0], PlayerId::P1, &stab).is_empty());
    assert_eq!(duos_passes(&state, A1), vec![stab]);
    let (state, stab) = stab_pass_state(seed, cost(STAB), DUOS_OWN_HEALTH);
    assert!(
        !plays_in(&state.duels[0], PlayerId::P1, &stab).is_empty(),
        "A1 can play the Stab itself"
    );
    assert!(duos_passes(&state, A1).is_empty());
}

#[test]
fn r2827000_passes_a_playable_card_its_hurt_teammate_hits_harder_with() {
    let seed = "duos-ai-playable-hurt";
    register_cards();
    let (state, stab) = stab_pass_state(seed, cost(STAB), 5);
    assert!(
        !plays_in(&state.duels[0], PlayerId::P1, &stab).is_empty(),
        "A1 can play the Stab itself"
    );
    // A2's duel goes worse than A1's: the hurdle weighs what the card gains each, not the two duels.
    assert!(effective_life(&state.duels[1], PlayerId::P1) < effective_life(&state.duels[0], PlayerId::P1));
    assert_eq!(duos_passes(&state, A1), vec![stab]);
}

// R4932000: past the bound, the pass's scores weigh the teammate's best-valued cards

/// `trade_state` with A2's hand size `cap` (R1143) and `held` cards.
fn crowded_trade_state(seed: &str, cap: i32, held: usize, last: Option<&str>) -> (DuosState, String) {
    let mut hand = vec![ONE_DROP; held - usize::from(last.is_some())];
    hand.extend(last);
    let (mut state, big) = trade_state(seed, None, &hand);
    side(&mut state, A2).hand_cap = Some(cap);
    (state, big)
}

#[test]
fn r4932000_a_teammates_card_past_the_bound_is_weighed_at_any_hand_size() {
    let seed = "duos-ai-crowded-mate";
    for cap in [HAND_CAP, HAND_CAP + 2, HAND_CAP_MAX] {
        let held = usize::try_from(cap - 1).expect("a hand size above 0");
        assert!(
            held > DUOS_PASS_MAX_FOLLOWUPS,
            "cap {cap}: more cards than the bound"
        );
        let (crowded, big) = crowded_trade_state(seed, cap, held, Some(BIG));
        assert!(
            plays_in(&crowded.duels[0], PlayerId::P1, &big).is_empty(),
            "cap {cap}: A1 cannot play BIG"
        );
        let mate_big = &crowded.duels[1].players[PlayerId::P1].hand[held - 1];
        assert_eq!(mate_big.def_id, BIG, "cap {cap}");
        assert!(
            !plays_in(&crowded.duels[1], PlayerId::P1, &mate_big.id).is_empty(),
            "cap {cap}: A2 can play its own BIG"
        );
        let (bare, bare_big) = crowded_trade_state(seed, cap, held, None);
        assert_eq!(
            duos_passes(&bare, A1),
            vec![bare_big],
            "cap {cap}: one-drops alone"
        );
        let (alone, _) = crowded_trade_state(seed, cap, 1, Some(BIG));
        assert!(
            duos_passes(&alone, A1).is_empty(),
            "cap {cap}: A2's own BIG alone"
        );
        assert!(
            duos_passes(&crowded, A1).is_empty(),
            "cap {cap}: A2's own BIG past the bound"
        );
    }
}

#[test]
fn r4932000_a_teammate_hand_the_bound_holds_whole_is_scored_as_before() {
    let seed = "duos-ai-crowded-mate-within";
    let held = DUOS_PASS_MAX_FOLLOWUPS;
    let lowered = i32::try_from(held).expect("a small bound") + 1;
    for cap in [lowered, HAND_CAP, HAND_CAP_MAX] {
        let (state, _) = crowded_trade_state(seed, cap, held, Some(BIG));
        assert_eq!(
            state.duels[1].players[PlayerId::P1].hand[held - 1].def_id,
            BIG,
            "cap {cap}"
        );
        assert!(duos_passes(&state, A1).is_empty(), "cap {cap}");
        let (bare, big) = crowded_trade_state(seed, cap, held, None);
        assert_eq!(duos_passes(&bare, A1), vec![big], "cap {cap}");
    }
}

#[test]
fn r4932000_the_room_a_passed_cards_plays_leave_takes_the_teammates_best_valued_cards_in_any_order() {
    let seed = "duos-ai-mate-room";
    for a2_hand in [&[STAB, BIG][..], &[BIG, STAB], &[BIG]] {
        let (mut state, ..) = winning_pass_state(seed);
        let big = set_hand(&mut state, A1, &[BIG]).remove(0);
        set_hand(&mut state, A2, a2_hand);
        assert!(
            plays_in(&state.duels[0], PlayerId::P1, &big).is_empty(),
            "{a2_hand:?}: A1 cannot play BIG"
        );
        assert!(duos_passes(&state, A1).is_empty(), "{a2_hand:?}");
    }
}

// #1760: the Duos gate's greedy team plays each seat's duel with the 1v1 greedy baseline

fn greedy_alone(state: &DuosState, seat: DuosSeat, seed: &str) -> ActionBody {
    greedy_action(&state.duels[seat.duel()], seat.player(), &mut create_rng(seed, 0))
        .unwrap_or_else(|| panic!("{seat}: the 1v1 greedy baseline owes nothing"))
}

#[test]
fn b32_a_greedy_seat_answers_its_mulligan_with_the_1v1_greedy_baseline() {
    let state = mulligans("duos-greedy-mulligan");
    for seat in DUOS_SEATS {
        let seed = format!("duos-greedy-mulligan:{seat}");
        let expected = greedy_alone(&state, seat, &seed);
        assert_eq!(expected.action_type(), ActionType::Mulligan, "{seat}");
        let got = duos_greedy_action(&state, seat, &mut create_rng(&seed, 0));
        assert_eq!(json_of(&got), json_of(&Some(duel(expected))), "{seat}");
        apply(&state, seat, got.expect("the seat owes its mulligan"));
    }
}

#[test]
fn b32_a_greedy_seat_plays_its_turn_with_the_1v1_greedy_baseline() {
    let seed = "duos-greedy-turn";
    let state = round_one(seed, None);
    let expected = greedy_alone(&state, A1, seed);
    let got = duos_greedy_action(&state, A1, &mut create_rng(seed, 0));
    assert_eq!(json_of(&got), json_of(&Some(duel(expected))));
    apply(&state, A1, got.expect("A1 owes its turn"));
}

#[test]
fn b32_a_greedy_seat_ends_its_turn_where_the_ai_would_pass() {
    let seed = "duos-greedy-no-pass";
    let mut state = round_one(seed, None);
    set_hand(&mut state, A1, &[BIG]);
    set_mana(&mut state, A1, DUOS_PASS_COST);
    set_mana(&mut state, A2, cost(BIG));
    give(&mut state, A2, ONE_DROP);
    assert!(!duos_passes(&state, A1).is_empty(), "the AI would pass BIG");

    let got = duos_greedy_action(&state, A1, &mut create_rng(seed, 0));
    assert_eq!(json_of(&got), json_of(&Some(end_turn())));
}

#[test]
fn b32_a_whole_greedy_turn_sends_no_pass() {
    let seed = "duos-greedy-whole-turn";
    let mut state = round_one(seed, None);
    let mut rng = create_rng(seed, 0);
    let mut taken: Vec<DuosActionBody> = Vec::new();
    let mut finished = false;
    for _ in 0..TURN_STEPS {
        let Some(body) = duos_greedy_action(&state, A1, &mut rng) else {
            finished = true;
            break;
        };
        assert!(
            !is_pass(&body) && !matches!(body, DuosActionBody::Concede),
            "{}",
            json_of(&body)
        );
        taken.push(body.clone());
        state = apply(&state, A1, body);
    }
    assert!(
        finished,
        "A1's turn ends within {TURN_STEPS} actions: {:?}",
        json_of(&taken)
    );
    assert!(state.ended[0], "A1 has ended its turn");
}

#[test]
fn b32_a_greedy_seat_owes_nothing_off_its_turn_or_once_the_game_is_over() {
    let seed = "duos-greedy-owes";
    let state = round_one(seed, None);
    for seat in [B1, B2] {
        assert!(
            duos_greedy_action(&state, seat, &mut create_rng(seed, 0)).is_none(),
            "{seat} is not in team A's round"
        );
    }

    let state = apply(&state, A1, DuosActionBody::Concede);
    let state = apply(&state, A2, DuosActionBody::Concede);
    assert!(state.result.is_some(), "team A conceded (B11)");
    for seat in DUOS_SEATS {
        assert!(
            duos_greedy_action(&state, seat, &mut create_rng(seed, 0)).is_none(),
            "{seat} owes nothing once the game is over"
        );
    }
}

// R4188000

const WALLED: &str = "stand-in (1) 5/20";
/// Five 1-cost Units that can never stand in Defense Position: they fill B1's turn and wall nothing.
const NO_WALLS: [&str; 5] = [
    "stand-in (1) 1/1 Can't Defend",
    "stand-in (1) 1/2 Can't Defend",
    "stand-in (1) 2/1 Can't Defend",
    "stand-in (1) 1/3 Can't Defend",
    "stand-in (1) 2/2 Can't Defend",
];
const POOL: i32 = 8;
const PROBE: f64 = 1000.0;

fn field_unit(state: &mut DuosState, seat: DuosSeat, def_id: &str, lane: i32) -> String {
    let player = seat.player();
    let game = &mut state.duels[seat.duel()];
    let row = Row::Units;
    let mut unit = new_instance(game, def_id, player, Zone::Field { player, row, lane });
    let slot = ZoneSlot { player, row, lane };
    let placed = place_on_field(game, &mut unit, slot, PlaceOnFieldOptions::default());
    assert!(placed, "{seat}'s unit zone {lane} takes the unit");
    find_instance_mut(game, &unit.id)
        .expect("the placed unit")
        .position = Some(Position::Atk);
    unit.id
}

/// `seat` at `own` HP, or spent, and its team's pool at `pool` in both duels and the wrapper's (§13.4, B15).
fn set_life(state: &mut DuosState, seat: DuosSeat, own: i32, spent: bool, pool: i32) {
    state.teams[seat.team()].pool = pool;
    side(state, seat)
        .duos
        .as_mut()
        .expect("a duel holds Duos life")
        .spent = spent;
    side(state, seat).hero.health = own;
    for at in [seat, seat.teammate()] {
        let life = side(state, at).duos.as_mut().expect("a duel holds Duos life");
        life.pool = pool;
        if life.spent {
            side(state, at).hero.health = pool;
        }
    }
}

/// Round 2: B1 at 5 own HP with BIG in Attack Position and five cannot-defend Units in hand, mana for all,
/// against A1's two `WALLED` (10 face damage vs 13 of B1's life); B2 at `mate_own` HP or spent against A2's
/// Mr. Vanilla (4); pool `POOL`. Returns the state and BIG's id.
pub(super) fn pool_loss_state(seed: &str, mate_own: i32, mate_spent: bool) -> (DuosState, String) {
    let mut state = round_two(seed, DUOS_HUMAN_TEAM);
    let big = field_unit(&mut state, B1, BIG, 1);
    field_unit(&mut state, A1, WALLED, 1);
    field_unit(&mut state, A1, WALLED, 2);
    field_unit(&mut state, A2, ONE_DROP, 1);
    set_hand(&mut state, B1, &NO_WALLS);
    set_mana(&mut state, B1, NO_WALLS.len() as i32);
    set_life(&mut state, B1, 5, false, POOL);
    set_life(&mut state, B2, mate_own, mate_spent, POOL);
    (state, big)
}

fn reads_lethal(state: &DuosState, prices: &Prices) -> bool {
    let duel = &state.duels[B1.duel()];
    let mut probed = AI_EVAL;
    probed.lethal_threat += PROBE;
    evaluate_priced(duel, B1.player(), NextSwing::Enemy, &probed, prices)
        != evaluate_priced(duel, B1.player(), NextSwing::Enemy, &AI_EVAL, prices)
}

#[test]
fn r4188000_a_seat_counts_what_its_teammates_enemy_takes_off_the_pool_and_walls() {
    let seed = "duos-ai-r4188000";
    let (state, big) = pool_loss_state(seed, 0, true);
    assert_eq!(face_threat(&state.duels[0], PlayerId::P1), 10);
    assert_eq!(effective_life(&state.duels[0], PlayerId::P2), 13);
    assert_eq!(face_threat(&state.duels[1], PlayerId::P1), 4);
    assert_eq!(effective_life(&state.duels[1], PlayerId::P2), POOL, "B2 is spent");
    assert_eq!(duos_pool_loss(&state, B1), 4, "B2 has no own HP to take A2's 4");

    let lost = Prices {
        pool_loss: Some((B1.player(), 4)),
        ..Prices::default()
    };
    assert!(reads_lethal(&state, &lost), "10 against 13 less 4");
    assert!(!reads_lethal(&state, Prices::NONE), "10 against 13");

    let wall = ActionBody::SwitchPosition {
        instance_id: big.clone(),
    };
    assert_eq!(duos_decide(&state, B1, &mut opts(seed)), Some(duel(wall.clone())));
    let mut walled = state.duels[0].clone();
    find_instance_mut(&mut walled, &big).expect("BIG stands").position = Some(Position::Def);
    assert!(
        face_threat(&walled, PlayerId::P1) < 13 - 4,
        "BIG's Taunt holds one attacker off"
    );
    assert_ne!(
        decided_alone(&state, B1, seed),
        wall,
        "the 1v1 decision, reading 13, does not wall"
    );
}

#[test]
fn r4188000_a_teammate_whose_own_hp_takes_the_whole_threat_costs_the_pool_nothing() {
    let seed = "duos-ai-r4188000-own-hp";
    let (state, _) = pool_loss_state(seed, DUOS_OWN_HEALTH, false);
    assert_eq!(duos_pool_loss(&state, B1), 0);
    let mut options = opts(seed);
    let mut plain = opts(seed);
    let alone = decide(&state.duels[0], PlayerId::P2, &mut plain).expect("the 1v1 decide plays");
    assert_ne!(alone.action, ActionBody::EndTurn, "no pass stands in for it");
    assert_eq!(duos_decide(&state, B1, &mut options), Some(duel(alone.action)));
    assert_eq!(options.rng.cursor(), plain.rng.cursor());
}

#[test]
fn r4188000_own_hp_takes_its_part_first_and_the_pool_caps_the_loss() {
    let (mut state, _) = pool_loss_state("duos-ai-r4188000-parts", 2, false);
    assert_eq!(duos_pool_loss(&state, B1), 4 - 2);
    set_life(&mut state, B2, 0, true, 3);
    assert_eq!(effective_life(&state.duels[1], PlayerId::P2), 3);
    assert_eq!(duos_pool_loss(&state, B1), 3, "no more than the pool holds");
}

#[test]
fn r4188000_nothing_is_counted_when_the_teammates_duel_does_not_turn_to_the_enemy_next() {
    let seed = "duos-ai-r4188000-next";
    let (mut state, _) = pool_loss_state(seed, 0, true);
    side(&mut state, B2).extra_turns = Some(1);
    assert_eq!(duos_pool_loss(&state, B1), 0, "R846: B2 takes the next turn too");

    let mut state = round_one(seed, None);
    field_unit(&mut state, A2, ONE_DROP, 1);
    set_life(&mut state, B2, 0, true, POOL);
    assert_eq!(face_threat(&state.duels[1], PlayerId::P1), 4);
    assert_eq!(duos_pool_loss(&state, B1), 0, "duel 1 is on A2's turn");
}

#[test]
fn r4188000_a_hidden_card_in_the_teammates_opponents_hand_or_backrow_changes_neither_loss_nor_decision() {
    let seed = "duos-ai-r4188000-hidden";
    let (mut state, _) = pool_loss_state(seed, 0, true);
    let player = A2.player();
    let game = &mut state.duels[A2.duel()];
    let row = Row::Backrow;
    let mut trap = new_instance(game, "core-041", player, Zone::Field { player, row, lane: 1 });
    let slot = ZoneSlot { player, row, lane: 1 };
    assert!(place_on_field(
        game,
        &mut trap,
        slot,
        PlaceOnFieldOptions::default()
    ));

    let mut variant = state.clone();
    swap_hidden_hand_card(&mut variant, A2, BIG);
    find_instance_mut(&mut variant.duels[A2.duel()], &trap.id)
        .expect("the face-down card")
        .def_id = "core-096".to_string();
    assert_ne!(state.duels[1], variant.duels[1]);

    assert_eq!(duos_pool_loss(&state, B1), duos_pool_loss(&variant, B1));
    let mut options = opts(seed);
    let mut other = opts(seed);
    assert_eq!(
        duos_decide(&state, B1, &mut options),
        duos_decide(&variant, B1, &mut other)
    );
    assert_eq!(options.rng.cursor(), other.rng.cursor());
}

// B32 (#1429): a panic in the pool-loss count is flagged on the decision, which plays on counting none

const POOL_PANIC: &str = "ai-test B32: the teammate's enemy's aura panicked";
/// A Unit no deck holds (stand-ins stay out of every pool), so its aura runs only where it is placed.
const POOL_PANICKER: &str = "stand-in (1) 0/3";

#[test]
fn duos_decision_flags_a_pool_loss_panic_and_plays_on_as_if_the_pool_lost_nothing() {
    use jackioh_engine::testkit::{CardScripts, Script, aura_hook, register_scripts, registered_scripts};

    let seed = "duos-ai-b32-pool-panic";
    let (mut state, big) = pool_loss_state(seed, 0, true);
    field_unit(&mut state, A2, POOL_PANICKER, 2);
    let calm_loss = duos_pool_loss(&state, B1);
    assert!(calm_loss > 0, "A2's board threatens the spent B2: {calm_loss}");
    let calm = duos_decision(&state, B1, &mut opts(seed)).expect("B1 owes an action");
    assert_eq!(calm.pool_panic, None, "{calm:?}");
    let wall = duel(ActionBody::SwitchPosition { instance_id: big });
    assert_eq!(calm.body, wall, "R4188000: counting the loss, B1 walls");

    // The panicker's aura runs whenever duel 1's layers are read, as `face_threat` does there.
    register_cards();
    let mut scripts = registered_scripts().clone();
    let face = || Script {
        aura: Some(aura_hook(|_read| panic!("{POOL_PANIC}"))),
        ..Script::default()
    };
    scripts.insert(
        POOL_PANICKER.to_string(),
        CardScripts {
            base: face(),
            radiant: face(),
        },
    );
    register_scripts(scripts);

    assert_eq!(duos_pool_loss(&state, B1), 0, "a panicking count counts none");
    let mut options = opts(seed);
    let got = duos_decision(&state, B1, &mut options).expect("B1 still owes an action");
    assert_eq!(got.pool_panic.as_deref(), Some(POOL_PANIC), "{got:?}");
    assert!(!got.fallback, "{got:?}");
    assert_eq!(got.sim_panics, 0, "duel 0's search never reads duel 1: {got:?}");
    assert_eq!(got.first_sim_panic, None, "{got:?}");

    let mut plain = opts(seed);
    let alone = decide(&state.duels[B1.duel()], B1.player(), &mut plain).expect("the 1v1 decide plays");
    assert_ne!(duel(alone.action.clone()), wall, "the 1v1 decision does not wall");
    assert_eq!(
        got.decision.as_ref().map(|decided| &decided.action),
        Some(&alone.action)
    );
    assert_ne!(alone.action, ActionBody::EndTurn, "no pass stands in for it");
    assert_eq!(got.body, duel(alone.action));
    assert_eq!(options.rng.cursor(), plain.rng.cursor());
}

// B32 (#1429): a panic in the pass count is flagged on the decision, which ends the turn passing nothing

const PASS_PANIC: &str = "ai-test B32: the teammate's own aura panicked";

#[test]
fn duos_decision_flags_a_pass_count_panic_and_ends_the_turn_passing_nothing() {
    use jackioh_engine::testkit::{CardScripts, Script, aura_hook, register_scripts, registered_scripts};

    let seed = "duos-ai-b32-pass-panic";
    let mut state = round_one(seed, None);
    let big = set_hand(&mut state, A1, &[BIG]).remove(0);
    set_mana(&mut state, A1, DUOS_PASS_COST);
    set_mana(&mut state, A2, cost(BIG));
    give(&mut state, A2, ONE_DROP);
    field_unit(&mut state, A2, POOL_PANICKER, 2);
    // R846: A2 takes the next turn too, so the pool-loss count stops before it reads duel 1.
    side(&mut state, A2).extra_turns = Some(1);
    let calm = duos_decision(&state, A1, &mut opts(seed)).expect("A1 owes an action");
    assert_eq!(calm.body, pass(&big), "B27: A1 passes before it ends");
    assert_eq!(
        (calm.pass_panic.as_deref(), calm.pool_panic.as_deref()),
        (None, None),
        "{calm:?}"
    );

    // The panicker's aura runs whenever duel 1's layers are read, as the pass count's probe does there.
    register_cards();
    let mut scripts = registered_scripts().clone();
    let face = || Script {
        aura: Some(aura_hook(|_read| panic!("{PASS_PANIC}"))),
        ..Script::default()
    };
    scripts.insert(
        POOL_PANICKER.to_string(),
        CardScripts {
            base: face(),
            radiant: face(),
        },
    );
    register_scripts(scripts);

    assert_eq!(
        duos_passes(&state, A1),
        Vec::<String>::new(),
        "a panicking count passes none"
    );
    let got = duos_decision(&state, A1, &mut opts(seed)).expect("A1 still owes an action");
    assert_eq!(got.body, end_turn(), "{got:?}");
    assert_eq!(got.pass_panic.as_deref(), Some(PASS_PANIC), "{got:?}");
    assert!(!got.fallback, "{got:?}");
    assert_eq!(got.sim_panics, 0, "duel 0's search never reads duel 1: {got:?}");
    assert_eq!(got.pool_panic, None, "{got:?}");
    assert_eq!(
        got.decision.as_ref().map(|decided| &decided.action),
        Some(&ActionBody::EndTurn)
    );
}
