//! R10440000: the boards along a long action, on shipped cards: Jogg's Box (C+ #47), The Enigmata (S+ T), a
//! chain of Deaths (IA #17 Cluster Drone) and a Glitch (R676, R677).

use std::cell::Cell;

use jackioh_engine::PlayerId::{P1, P2};
use jackioh_engine::config::TRAIL_EFFECT_STEPS;
use jackioh_engine::testkit::*;
use jackioh_engine::trail::rebuild;
use jackioh_engine::{board_of, reduce_watched, seats_swapped};
use serde_json::Value;

use super::scenario;

const BOX: &str = "classicplus-047";
const ENIGMATA: &str = "stinkyscapeplus-t-the-enigmata";
const VANILLA: &str = "core-008";
const DRONE: &str = "infiniteassault-017";
const HIT_JOB: &str = "core-016";
const TRAP: &str = "traininggrounds-013";
const GLITCH: &str = "classic-t-glitch";
const ACE: &str = "classic-065";
const SHEEPISH: &str = "core-041";

/// What a step was built from: whose, the board `view_for` gave that seat then, and what it may not read there.
struct Moment {
    viewer: PlayerId,
    board: Value,
    leaks: Vec<String>,
}

thread_local! {
    static SEEN: Cell<Option<Vec<Moment>>> = const { Cell::new(None) };
}

/// What a card could do now, which a step leaves out: it offers no play.
const OFFERS: [&str; 6] =
    ["playReason", "tradeReason", "choicesTruncated", "counteredOnPlay", "alluredOnPlay", "paretoOptimal"];

fn without_offers(mut board: Value) -> Value {
    for pile in ["hand", "graveyard"] {
        for card in board["you"][pile].as_array_mut().into_iter().flatten() {
            if let Value::Object(fields) = card {
                fields.retain(|key, _| !OFFERS.contains(&key.as_str()));
            }
        }
    }
    if let Some(jlards) = board.get_mut("jlards").and_then(Value::as_object_mut) {
        jlards.remove("premoves");
    }
    board
}

/// Every step's state, as it is built, read by the view the engine gives apart from any step.
fn look(state: &GameState, viewer: PlayerId) {
    // The probe hears its own `view_for` too.
    let Some(mut seen) = SEEN.take() else {
        return;
    };
    let view = view_for(state, viewer);
    seen.push(Moment {
        viewer,
        board: without_offers(board_of(state, &view)),
        leaks: hidden_information_violations(state, viewer, &view, &[]),
    });
    SEEN.set(Some(seen));
}

/// The first place where two boards differ.
fn apart(left: &Value, right: &Value) -> String {
    match (left, right) {
        (Value::Object(a), Value::Object(b)) if a.keys().eq(b.keys()) => a
            .iter()
            .find(|(key, value)| b[*key] != **value)
            .map_or_else(String::new, |(key, value)| format!("{key}.{}", apart(value, &b[key]))),
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a
            .iter()
            .zip(b)
            .enumerate()
            .find(|(_, (x, y))| x != y)
            .map_or_else(String::new, |(at, (x, y))| format!("{at}.{}", apart(x, y))),
        _ => {
            let short = |value: &Value| value.to_string().chars().take(200).collect::<String>();
            format!(": {} and {}", short(left), short(right))
        }
    }
}

struct Watched {
    result: ReduceResult,
    views: PerPlayer<PlayerView>,
    /// Each seat's boards, a repeat dropped as a step that changes nothing is.
    truth: PerPlayer<Vec<Value>>,
}

fn watch(state: &GameState, body: ActionBody, player: PlayerId, nonce: &str) -> Watched {
    let action = Action::new(body, player, nonce.to_string());
    SEEN.set(Some(Vec::new()));
    let hold = hold_view_probe(look);
    let result = reduce_watched(state, &action, &PLAYER_IDS);
    drop(hold);
    let seen = SEEN.take().unwrap_or_default();
    assert!(result.error.is_none(), "{:?}", result.error);
    let truth = |viewer: PlayerId| {
        let mut boards: Vec<Value> = Vec::new();
        for moment in seen.iter().filter(|moment| moment.viewer == viewer) {
            assert_eq!(moment.leaks, Vec::<String>::new(), "a step shows {viewer} a hidden card");
            if boards.last() != Some(&moment.board) {
                boards.push(moment.board.clone());
            }
        }
        boards
    };
    Watched {
        views: PerPlayer::new(view_for(&result.state, P1), view_for(&result.state, P2)),
        truth: PerPlayer::new(truth(P1), truth(P2)),
        result,
    }
}

impl Watched {
    /// `viewer`'s steps as its client rebuilds them, each with how many of the view's events came before it,
    /// proven to be the boards of their moments, in order.
    fn boards(&self, viewer: PlayerId) -> Vec<(usize, Value)> {
        let view = &self.views[viewer];
        let boards = rebuild(&board_of(&self.result.state, view), &view.trail);
        let truth = &self.truth[viewer];
        // One before the first event this seat reads is not sent.
        let own = &truth[truth.len() - boards.len()..];
        // Never both boards in the message: a long chain's are tens of megabytes.
        for (nth, (board, own)) in boards.iter().zip(own).enumerate() {
            assert!(
                board == own,
                "{viewer}'s step {nth} is not the board of its moment: {}",
                apart(board, own)
            );
        }
        let at: Vec<usize> = view.trail.iter().map(|step| step.at as usize).collect();
        assert!(at.is_sorted(), "{at:?}");
        assert!(at.iter().all(|at| *at <= view.events.len()), "{at:?}");
        at.into_iter().zip(boards).collect()
    }

    /// Each cast's end on `viewer`'s view: how many events came before it, and the board then.
    fn casts(&self, viewer: PlayerId) -> Vec<(usize, Value)> {
        let boards = self.boards(viewer);
        resolved_at(&self.views[viewer].events)
            .into_iter()
            .map(|at| {
                let board = boards
                    .iter()
                    .rfind(|(from, _)| *from == at)
                    .unwrap_or_else(|| panic!("the cast resolved before event {at} has no step of its own"));
                (at, board.1.clone())
            })
            .collect()
    }
}

fn resolved_at(events: &[GameEvent]) -> Vec<usize> {
    (0..events.len())
        .filter(|at| matches!(events[*at], GameEvent::CardResolved { .. }))
        .map(|at| at + 1)
        .collect()
}

fn life_of(board: &Value, viewer: PlayerId, seat: PlayerId) -> i64 {
    let side = if viewer == seat { "you" } else { "opponent" };
    board[side]["hero"]["health"].as_i64().expect("a hero has health")
}

/// `seat`'s life by the damage and healing alone, which no step is built from.
fn life_by_events(from: i32, events: &[GameEvent], seat: PlayerId) -> i64 {
    let hero = format!("hero-{seat}");
    let change: i32 = events
        .iter()
        .map(|event| match event {
            GameEvent::Damage { target_id, amount, .. } if *target_id == hero => -amount,
            GameEvent::Healed { target_id, amount, .. } if *target_id == hero => *amount,
            _ => 0,
        })
        .sum();
    i64::from(from + change)
}

fn box_game(seed: &str) -> Scenario {
    let library = vec![VANILLA; 20];
    scenario(json!({
        "seed": seed,
        "p1": { "hand": [BOX, VANILLA], "library": library, "field": [VANILLA], "health": 30 },
        "p2": { "hand": [VANILLA, VANILLA], "library": library, "field": [VANILLA], "health": 30 },
    }))
}

fn play_of(s: &Scenario, def_id: &str) -> ActionBody {
    let id = s.card(def_id).id.clone();
    legal_actions(s.state(), P1)
        .into_iter()
        .find(|body| matches!(body, ActionBody::Play { instance_id, .. } if *instance_id == id))
        .expect("the card may be played")
}

fn opened(seed: &str) -> Watched {
    let s = box_game(seed);
    watch(s.state(), play_of(&s, BOX), P1, "box")
}

#[test]
fn r10440000_each_cast_of_a_box_ends_on_the_board_of_that_moment() {
    let tells_life = |box_: &Watched| {
        let life = |seat: PlayerId| {
            let told = life_by_events(30, &box_.result.events, seat);
            told == i64::from(box_.result.state.players[seat].hero.health) && told < 30
        };
        box_.result.state.pending.is_none() && life(P1) && life(P2)
    };
    let seed = seed_where("trail-box", |seed| tells_life(&opened(seed)));
    let box_ = opened(&seed);
    for viewer in PLAYER_IDS {
        let casts = box_.casts(viewer);
        assert!(casts.len() > 10, "the Box and its casts: {}", casts.len());
        let events = &box_.views[viewer].events;
        for (at, board) in &casts {
            for seat in PLAYER_IDS {
                assert_eq!(
                    life_of(board, viewer, seat),
                    life_by_events(30, &events[..*at], seat),
                    "{seat}'s life after event {at}"
                );
            }
        }
        let graveyards: Vec<usize> = casts
            .iter()
            .map(|(_, board)| {
                board[if viewer == P1 { "you" } else { "opponent" }]["graveyard"]
                    .as_array()
                    .map_or(0, Vec::len)
            })
            .collect();
        assert!(graveyards.first() < graveyards.last(), "the graveyard fills: {graveyards:?}");
    }
}

fn enigmata(seed: &str) -> Watched {
    let library = vec![VANILLA; 40];
    let s = scenario(json!({
        "seed": seed,
        "p1": { "hand": [ENIGMATA], "library": library, "mana": 5, "health": 30 },
        "p2": { "library": library, "health": 30 },
    }));
    watch(s.state(), play_of(&s, ENIGMATA), P1, "play")
}

fn boxes_in(events: &[GameEvent]) -> Vec<usize> {
    (0..events.len())
        .filter(|at| matches!(&events[*at], GameEvent::CardResolved { def_id, .. } if def_id == BOX))
        .map(|at| at + 1)
        .collect()
}

#[test]
fn r10440000_three_enigmata_boxes_in_one_action_each_have_their_steps() {
    let seed = seed_where("trail-enigmata", |seed| boxes_in(&enigmata(seed).result.events).len() >= 3);
    let chain = enigmata(&seed);
    for viewer in PLAYER_IDS {
        let boxes = boxes_in(&chain.views[viewer].events);
        let casts = chain.casts(viewer);
        let mut from = 0;
        for (nth, at) in boxes.iter().enumerate() {
            let own = casts.iter().filter(|(cast, _)| *cast > from && cast <= at).count();
            assert!(own > 1, "Box {nth} steps after each of its casts: {own}");
            from = *at;
        }
    }
}

#[test]
fn r10440000_past_the_effect_cap_every_cast_keeps_its_step() {
    let steps = |chain: &Watched| chain.views[P1].trail.len();
    let seed = seed_where("trail-cap", |seed| {
        let chain = enigmata(seed);
        steps(&chain) > TRAIL_EFFECT_STEPS + resolved_at(&chain.views[P1].events).len() / 2
            && chain.result.events.len() > 1_000
    });
    let chain = enigmata(&seed);
    let casts = chain.casts(P1);
    let turns =
        chain.views[P1].events.iter().filter(|event| matches!(event, GameEvent::TurnStarted { .. })).count();
    assert!(
        steps(&chain) <= TRAIL_EFFECT_STEPS + casts.len() + turns,
        "{} steps for {} casts and {turns} turns",
        steps(&chain),
        casts.len()
    );
}

#[test]
fn r10440000_a_chain_of_deaths_steps_through_each_death() {
    let s = scenario(json!({
        "seed": "trail-deaths",
        "p1": { "hand": [HIT_JOB], "field": [DRONE], "mana": 10 },
        "p2": { "field": [DRONE, DRONE] },
    }));
    let first = s.state().players[P2].units[0].as_ref().expect("a Drone stands")[0].id.clone();
    let body = legal_actions(s.state(), P1)
        .into_iter()
        .find(|body| {
            matches!(body, ActionBody::Play { targets: Some(targets), .. }
                if targets.iter().any(|target| matches!(target, Selection::Instance { instance_id } if *instance_id == first)))
        })
        .expect("Hit Job may take the Drone");
    let chain = watch(s.state(), body, P1, "kill");
    let events = &chain.views[P1].events;
    let deaths: Vec<(usize, String)> = events
        .iter()
        .enumerate()
        .filter_map(|(at, event)| match event {
            GameEvent::Destroyed { instance_id, .. } => Some((at, instance_id.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(deaths.len(), 3, "each Death makes the next: {deaths:?}");
    let boards = chain.boards(P1);
    let stands = |board: &Value, id: &str| {
        ["you", "opponent"].iter().any(|side| board[side]["units"].to_string().contains(&format!("\"{id}\"")))
    };
    for pair in deaths.windows(2) {
        let [(at, gone), (next, coming)] = pair else { unreachable!("windows of two") };
        let between = boards.iter().find(|(from, board)| from > at && from <= next && !stands(board, gone));
        let (_, board) =
            between.unwrap_or_else(|| panic!("no step between the deaths of {gone} and {coming}"));
        assert!(stands(board, coming), "{coming} still stands as {gone} dies");
    }
}

#[test]
fn r10440000_no_step_shows_a_seat_a_card_it_could_not_read() {
    let library = vec![VANILLA; 20];
    let hand = vec![VANILLA; 9];
    for seed in 0..25 {
        let mut mine = hand.clone();
        mine[0] = BOX;
        let s = scenario(json!({
            "seed": format!("trail-hidden-{seed}"),
            "p1": { "hand": mine, "library": library, "field": [VANILLA], "health": 30 },
            "p2": { "hand": hand, "library": library, "field": [VANILLA, { "def": TRAP, "faceDown": true }], "health": 30 },
        }));
        // `watch` holds each step's own state to `hidden_information_violations`; `boards`, the step to that state.
        let box_ = watch(s.state(), play_of(&s, BOX), P1, "box");
        for viewer in PLAYER_IDS {
            for (at, board) in box_.boards(viewer) {
                let theirs = &board["opponent"];
                assert!(theirs.get("ownLibrary").is_none(), "seed {seed}, step {at}");
                for never in ["pending", "result", "events", "causes", "hiddenTargets"] {
                    assert!(board.get(never).is_none(), "a step holds no {never}");
                }
            }
        }
    }
}

/// §19.6: `premoves` is an offer too, and names face-down targets only `hiddenTargets` places (R10370006).
#[test]
fn r10440000_a_step_of_a_jlards_game_holds_no_premoves() {
    let s = super::jlards::game(json!({
        "seed": "trail-jlards",
        "p1": { "field": [VANILLA], "library": vec![VANILLA; 10] },
        "p2": { "hand": [VANILLA], "library": vec![VANILLA; 10], "backrow": [{ "def": TRAP, "faceUp": false }] },
    }));
    let ended = watch(s.state(), ActionBody::EndTurn, P1, "end");
    let newest = ended.views[P1].jlards.as_ref().expect("the mode");
    assert!(newest.premoves.is_some(), "the waiting player's newest view offers them");
    for viewer in PLAYER_IDS {
        let boards = ended.boards(viewer);
        assert!(boards.iter().any(|(_, board)| board["active"] == "p2"), "{viewer} has a step of p2's turn");
        for (at, board) in boards {
            assert!(board["jlards"]["piles"].is_array(), "{viewer}'s step at {at} holds the shop");
            assert!(board["jlards"].get("premoves").is_none(), "{viewer}'s step at {at} offers a premove");
        }
    }
}

#[test]
fn r10440000_a_glitch_that_swaps_seats_sends_no_steps() {
    let played = |seed: &str| {
        let s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [GLITCH, VANILLA], "library": [VANILLA, VANILLA], "mana": 10 },
            "p2": { "hand": [VANILLA], "library": [VANILLA, VANILLA] },
        }));
        watch(s.state(), play_of(&s, GLITCH), P1, "glitch")
    };
    let swaps = |result: &ReduceResult| seats_swapped(&result.state);
    let glitch = played(&seed_where("trail-glitch", |seed| swaps(&played(seed).result)));
    assert!(glitch.truth[P1].len() > 1, "steps were taken before it");
    for viewer in PLAYER_IDS {
        assert_eq!(glitch.views[viewer].trail, vec![]);
        assert_eq!(glitch.views[opponent_of(viewer)].trail, vec![]);
    }
}

/// R2652000: a face-down Ace in the Hole that flips tails tells its opponent of no flip, so its game's steps are
/// a game's with no coin.
#[test]
fn r10440000_a_step_that_shows_a_seat_nothing_is_not_sent() {
    let ended = |def: &str, seed: &str| {
        let s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [VANILLA],
                "backrow": [{ "def": def, "faceUp": false }],
                "library": [VANILLA, VANILLA],
            },
            "p2": { "hand": [VANILLA], "library": [VANILLA, VANILLA] },
        }));
        watch(s.state(), ActionBody::EndTurn, P1, "end")
    };
    let flips = |events: &[GameEvent]| events.iter().any(|event| matches!(event, GameEvent::Rolled { .. }));
    let seed = seed_where("trail-withheld", |seed| {
        let chain = ended(ACE, seed);
        flips(&chain.result.events) && !flips(&chain.views[P2].events)
    });
    let (ace, plain) = (ended(ACE, &seed), ended(SHEEPISH, &seed));
    assert!(flips(&ace.views[P1].events), "its controller reads the flip");
    assert!(!ace.views[P2].trail.is_empty());
    // A face-down card's cost shows, and the two traps' differ.
    let told = |chain: &Watched| {
        let mut boards = chain.boards(P2);
        for (_, board) in &mut boards {
            board["opponent"]["backrow"] = Value::Null;
        }
        boards
    };
    assert_eq!(told(&ace), told(&plain), "the same steps, holding the same boards");
}
