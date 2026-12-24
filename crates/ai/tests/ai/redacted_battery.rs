//! #8679 (§9.9, R185): every AI entry point that reads a redacted state, fed each kind of `ai:hidden`
//! placeholder at fixed seeds, counts no panic (#7793's counters), so a definition read on a hidden card
//! (R7985001's class) fails here per pull request rather than in the daily sweep. Each enemy board holds
//! VG #103 Crystal Hoarder, whose aura `redact`'s layer recompute runs over the hidden backrow: R7985001's
//! own instance, which this battery catches with that ruling's guard taken out.

use jackioh_ai::{
    DecisionReason, HIDDEN_DEF_ID, NodeCounter, candidate_set, create_tally_counter, decide, det_ground,
    duos_decision, duos_pool_loss, probe_world, redact, skill_miss_action_counted,
};
use jackioh_engine::duos::DuosState;
use jackioh_engine::testkit::{
    CardInstance, GameState, PLAYER_IDS, PlaceOnFieldOptions, PlayerId, Row, Value, Zone, ZoneSlot,
    create_rng, json, new_instance, place_on_field, seat_to_act,
};
use jackioh_engine::wire::DuosSeat;

use super::duos::pool_loss_state;
use super::support::{AI, TEST_BUDGET, ai_options, is_legal, random_policy_states, register_cards, scenario};

const TRAPS: [&str; 2] = ["core-041", "core-096"];
/// VG #103 Crystal Hoarder: its aura sums its controller's Spell Damage, the face-down backrow's included.
const CRYSTAL_HOARDER: &str = "vainglorious-103";
const HOARDER_LANE: i32 = 4;
const HAND: [&str; 3] = ["core-011", "core-020", "core-025"];
const LIBRARY: [&str; 4] = ["core-008", "core-011", "core-020", "core-025"];
const GAME_SEEDS: [&str; 2] = ["b8679-game-1", "b8679-game-2"];
const GAME_EVERY: usize = 9;
const GAME_ACTIONS: usize = 90;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hidden {
    EnemyBackrow,
    EnemyHand,
    OwnLibrary,
}

const KINDS: [Hidden; 3] = [Hidden::EnemyBackrow, Hidden::EnemyHand, Hidden::OwnLibrary];

/// The AI's turn 5 with plays in hand and a unit to attack with, the one placeholder kind `kind` names
/// and no other hidden card.
fn hiding(kind: Hidden) -> GameState {
    register_cards();
    let none = json!([]);
    let pick = |want: Hidden, cards: Value| {
        if want == kind { cards } else { none.clone() }
    };
    let mut state = scenario(json!({
        "seed": format!("b8679-{kind:?}"),
        "active": "p1",
        "turn": 5,
        "p1": {
            "hand": ["core-008", "core-020"],
            "field": [{ "def": "core-019", "lane": 2 }],
            "mana": 5,
            "library": pick(Hidden::OwnLibrary, json!(LIBRARY)),
        },
        "p2": {
            "hand": pick(Hidden::EnemyHand, json!(HAND)),
            "field": [
                { "def": "core-025", "lane": 3 },
                { "def": CRYSTAL_HOARDER, "lane": HOARDER_LANE },
            ],
            "backrow": pick(Hidden::EnemyBackrow, json!(TRAPS)),
        },
    }))
    .state()
    .clone();
    // R312, as a dealt deck's (R433): never shown to its owner.
    for card in &mut state.players[AI].library {
        card.known_as = None;
    }
    state
}

fn hidden(cards: &[CardInstance]) -> usize {
    cards.iter().filter(|card| card.def_id == HIDDEN_DEF_ID).count()
}

fn placeholders(state: &GameState, seat: PlayerId, kind: Hidden) -> usize {
    let public = redact(state, seat);
    let (own, enemy) = (&public.players[seat], &public.players[seat.opponent()]);
    match kind {
        Hidden::EnemyBackrow => enemy
            .backrow
            .iter()
            .flatten()
            .filter(|card| card.def_id == HIDDEN_DEF_ID)
            .count(),
        Hidden::EnemyHand => hidden(&enemy.hand),
        Hidden::OwnLibrary => hidden(&own.library),
    }
}

fn any_placeholder(state: &GameState, seat: PlayerId) -> bool {
    KINDS.iter().any(|kind| placeholders(state, seat, *kind) > 0)
}

/// `decide` on `input` searched (or answered as it must) and counted no panic.
fn decides_cleanly(input: &GameState, truth: &GameState, seat: PlayerId, seed: &str, searched: bool) {
    let decision = decide(input, seat, &mut ai_options(seed, TEST_BUDGET)).expect("the AI acts");
    assert_eq!(decision.first_sim_panic, None, "{seed}");
    assert_eq!(decision.stats.sim_panics, 0, "{seed}");
    assert_ne!(decision.reason, DecisionReason::Fallback, "{seed}");
    if searched {
        assert_eq!(decision.reason, DecisionReason::Search, "{seed}");
        assert!(
            decision.stats.determinizations >= 1,
            "{seed}: {:?}",
            decision.stats
        );
    }
    assert!(
        is_legal(truth, seat, &decision.action),
        "{seed}: {:?}",
        decision.action
    );
}

/// The skill miss on `input` scored its candidates one ply ahead and counted no panic.
fn misses_cleanly(input: &GameState, seat: PlayerId, seed: &str, scored: bool) {
    let tally = create_tally_counter();
    let picked = skill_miss_action_counted(input, seat, &mut create_rng(seed, 0), &tally);
    assert!(picked.is_some(), "{seed}");
    assert_eq!(tally.first_sim_panic(), None, "{seed}");
    assert_eq!(tally.sim_panics(), 0, "{seed}");
    if scored {
        let public = redact(input, seat);
        let listed = candidate_set(&probe_world(&public, seat, &det_ground(&public, seat)), seat);
        assert!(listed.len() >= 2, "{seed}: the miss scores {listed:?}");
    }
}

/// Both inputs the AI is handed: the true state, and one already redacted (the worker's and the arena's).
fn inputs(state: &GameState, seat: PlayerId) -> [(&'static str, GameState); 2] {
    [("true", state.clone()), ("redacted", redact(state, seat))]
}

#[test]
fn the_ai_counts_no_panic_over_each_placeholder_kind() {
    for kind in KINDS {
        let state = hiding(kind);
        // The true state goes in before any `redact` of the battery's own, so a panicking one is met in
        // the entry points.
        let seed = format!("b8679-{kind:?}-true");
        decides_cleanly(&state, &state, AI, &seed, true);
        misses_cleanly(&state, AI, &seed, true);
        assert!(
            placeholders(&state, AI, kind) >= 2,
            "{kind:?}: the seat sees placeholders"
        );
        let seed = format!("b8679-{kind:?}-redacted");
        let redacted = redact(&state, AI);
        decides_cleanly(&redacted, &state, AI, &seed, true);
        misses_cleanly(&redacted, AI, &seed, true);
    }
}

#[test]
fn the_ai_counts_no_panic_over_a_real_games_placeholders_from_either_seat() {
    let mut seats: Vec<PlayerId> = Vec::new();
    for game in GAME_SEEDS {
        for (at, state) in random_policy_states(game, GAME_EVERY, GAME_ACTIONS)
            .iter()
            .enumerate()
        {
            // No seat acts in a finished game, whose active seat `seat_to_act` still names.
            let Some(seat) = seat_to_act(state).filter(|_| state.result.is_none()) else {
                continue;
            };
            if !any_placeholder(state, seat) {
                continue;
            }
            for (input_kind, input) in inputs(state, seat) {
                let seed = format!("{game}-{at}-{input_kind}");
                decides_cleanly(&input, state, seat, &seed, false);
                misses_cleanly(&input, seat, &seed, false);
            }
            seats.push(seat);
        }
    }
    for player in PLAYER_IDS {
        assert!(
            seats.contains(&player),
            "{player:?} among the seats checked: {seats:?}"
        );
    }
}

/// `def_id` placed in `row` zone `lane` of `seat`'s own duel: a Trap set face-down, a Unit.
fn place(state: &mut DuosState, seat: DuosSeat, def_id: &str, row: Row, lane: i32) {
    let player = seat.player();
    let game = &mut state.duels[seat.duel()];
    let mut card = new_instance(game, def_id, player, Zone::Field { player, row, lane });
    let slot = ZoneSlot { player, row, lane };
    assert!(place_on_field(
        game,
        &mut card,
        slot,
        PlaceOnFieldOptions::default()
    ));
}

#[test]
fn duos_pool_loss_reads_a_redacted_enemy_board_with_no_panic() {
    let seed = "b8679-duos";
    let (mut state, _) = pool_loss_state(seed, 0, true);
    for (lane, trap) in TRAPS.iter().enumerate() {
        place(&mut state, DuosSeat::A2, trap, Row::Backrow, lane as i32 + 1);
    }
    place(
        &mut state,
        DuosSeat::A2,
        CRYSTAL_HOARDER,
        Row::Units,
        HOARDER_LANE,
    );
    let mut options = ai_options(seed, TEST_BUDGET);
    let got = duos_decision(&state, DuosSeat::B1, &mut options).expect("B1 owes an action");
    assert_eq!(got.pool_panic, None, "{got:?}");
    assert_eq!(got.pass_panic, None, "{got:?}");
    assert_eq!(got.first_sim_panic, None, "{got:?}");
    assert_eq!(got.sim_panics, 0, "{got:?}");
    assert!(!got.fallback, "{got:?}");
    // A panicking count reads 0; A2's Mr. Vanilla (4) and Hoarder (2, no Spell Damage) threaten the spent B2.
    assert_eq!(duos_pool_loss(&state, DuosSeat::B1), 6);

    let mate = DuosSeat::B2;
    let mate_duel = &state.duels[mate.duel()];
    for kind in [Hidden::EnemyBackrow, Hidden::EnemyHand] {
        assert!(
            placeholders(mate_duel, mate.player(), kind) > 0,
            "{kind:?}: B2 sees placeholders"
        );
    }
}
