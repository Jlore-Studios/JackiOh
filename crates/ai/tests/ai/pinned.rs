//! #1240: pinned slow positions from improve cycles (#1058, Meditative+ #15 #1337): costly steps (§10.7,
//! `surcharge_nodes`), autopilot owed turns, determinism, node budgets while blind to hidden cards (R185).

use jackioh_ai::{
    AI_BUDGET, AI_EVAL, AI_SEARCH, AI_WON_SCORE_SHARE, AiOptions, DUOS_GATE_BUDGET, Decision, DecisionReason,
    Prices, SearchBudget, StoppedBy, candidate_set, decide, decide_jlards_at, duos_decision,
    hidden_instance_ids, jlards_tier, play_ai_turn, redact, simulate, surcharge_nodes,
};
use jackioh_engine::duos::{DuosState, duos_legal_actions};
use jackioh_engine::set_row;
use jackioh_engine::testkit::{
    ActionBody, Difficulty, GameState, PLAYER_IDS, PlayerId, Selection, Value, create_rng, cursor_where,
    find_instance, hash_state, legal_actions, newest_shipped_set, preview_sets, seat_to_act, subsystems,
};
use jackioh_engine::wire::{CATALOG_SETS, DuosSeat, HELD_SINGLE_PLAYER_SETS, SINGLE_PLAYER_SETS, SetName};

use super::support::{TEST_BUDGET, budget_counter, register_cards};

const IMPROVE_DEV_154: &str = include_str!("../fixtures/pinned-improve-dev-154.json");
const IMPROVE_DEV_200: &str = include_str!("../fixtures/pinned-improve-dev-200.json");
const AUTOPILOT_DRAW: &str = include_str!("../fixtures/pinned-autopilot-draw.json");
/// #5044: the enemy commander's decision on the 2026-11-28 Assault's level 9 (turn 16).
const ASSAULT_ROOT_CUT: &str = include_str!("../fixtures/pinned-assault-root-cut.json");
/// #6741: a 1v1 mid-game (turn 10, p2 to act) from decks dealt Stinkyscape++ cards, the newest shipped set.
const STINKYSCAPE_PLUS_PLUS: &str = include_str!("../fixtures/pinned-spp-1v1-t10.json");
/// R8144000: the Stinkyscape++ position with p2's Precision Miner mk4 (c40) dealt as Vainglorious #68 Angry
/// Alex, a (1) 4/1 Rush its last crystal pays for, once Vainglorious is the newest shipped set.
const VAINGLORIOUS: &str = include_str!("../fixtures/pinned-vg-1v1-t10.json");
/// The Vainglorious card the position deals p2, and the hand card it stands as.
const ANGRY_ALEX: &str = "vainglorious-068";
const ANGRY_ALEX_ID: &str = "c40";
/// R9663000: the same position with VG+ #17 Itembin Oomen for that card.
const VAINGLORIOUS_PLUS: &str = include_str!("../fixtures/pinned-vgp-1v1-t10.json");
const ITEMBIN_OOMEN: &str = "vaingloriousplus-017";

/// R9185000: the sweep of record's game `sweep:hard:stinkyscapeplus-081:radiant:5` at its first fallback
/// (turn 13, p1 to act at 7 mana), captured on the sweep's commit, 7b5492f. It is decided with every set
/// previewed, as the sweep plays, but Battlegrounds, whose cards no duel deals (R9249052): they would only thin
/// the hands the seat guesses at. It stays out of `all()`, whose positions are decided without.
const X_COST_WIDTH: &str = include_str!("../fixtures/pinned-x-cost-width.json");
/// The X-cost card its hand holds, Core #24 Efficiency Dividend.
const EFFICIENCY_DIVIDEND: &str = "core-024";

/// The fused Zephyrs the seat holds on improve-dev:200's position (R77, R179).
const FUSED_ZEPHYRS: &str = "t-10:core-097+core-068";
/// What the twin's hidden cards become: any card the true state's hidden ones are not.
const STAND_IN: &str = "core-005";

const IMPROVE_DEV_154_HAND: usize = 5;

const OFFLOADING: &str = "meditativeplus-018";

struct Pinned {
    state: GameState,
    seat: PlayerId,
    rng_seed: String,
    rng_cursor: u32,
}

fn pinned(text: &str) -> Pinned {
    register_cards();
    let fixture: Value = serde_json::from_str(text).expect("a pinned fixture is JSON");
    Pinned {
        state: serde_json::from_value(fixture["state"].clone()).expect("the fixture's state"),
        seat: serde_json::from_value(fixture["seat"].clone()).expect("the fixture's seat"),
        rng_seed: fixture["rngSeed"]
            .as_str()
            .expect("the fixture's rngSeed")
            .to_string(),
        rng_cursor: fixture["rngCursor"]
            .as_u64()
            .and_then(|cursor| u32::try_from(cursor).ok())
            .expect("the fixture's rngCursor"),
    }
}

fn all() -> [Pinned; 6] {
    [
        pinned(IMPROVE_DEV_154),
        pinned(IMPROVE_DEV_200),
        pinned(AUTOPILOT_DRAW),
        pinned(STINKYSCAPE_PLUS_PLUS),
        pinned(VAINGLORIOUS),
        pinned(VAINGLORIOUS_PLUS),
    ]
}

fn decide_on(state: &GameState, at: &Pinned) -> Decision {
    let mut options = AiOptions::with_budget(create_rng(&at.rng_seed, at.rng_cursor), AI_BUDGET);
    decide(state, at.seat, &mut options).expect("the seat has a decision to make")
}

fn plays(state: &GameState, seat: PlayerId) -> Vec<(String, ActionBody)> {
    legal_actions(state, seat)
        .into_iter()
        .filter_map(|action| {
            let ActionBody::Play { instance_id, .. } = &action else {
                return None;
            };
            let id = instance_id.clone();
            Some((id, action))
        })
        .collect()
}

#[test]
fn a_play_judged_by_pareto_optimality_on_improve_dev_154_pays_per_card_held() {
    let Pinned { state, seat, .. } = pinned(IMPROVE_DEV_154);
    assert!(
        subsystems::watching(&state, seat),
        "the other side's Pareto Optimality judges the seat"
    );
    let held = state.players[seat].hand.len();
    assert_eq!(held, IMPROVE_DEV_154_HAND);
    let plays = plays(&state, seat);
    assert!(!plays.is_empty(), "the seat has a play to judge");
    for (_, play) in plays {
        assert_eq!(
            surcharge_nodes(&state, seat, &play),
            AI_SEARCH.judged_card_nodes as usize * held,
            "{play:?}"
        );
    }
}

#[test]
fn a_fused_zephyrs_on_improve_dev_200_pays_what_zephyrs_does() {
    let Pinned { state, seat, .. } = pinned(IMPROVE_DEV_200);
    assert!(
        state.players[seat]
            .hand
            .iter()
            .any(|card| card.def_id == FUSED_ZEPHYRS),
        "the seat holds the fused Zephyrs"
    );
    let fused: Vec<ActionBody> = plays(&state, seat)
        .into_iter()
        .filter(|(id, _)| find_instance(&state, id).is_some_and(|card| card.def_id == FUSED_ZEPHYRS))
        .map(|(_, play)| play)
        .collect();
    assert!(!fused.is_empty(), "the fused Zephyrs can be played");
    for play in fused {
        assert_eq!(
            surcharge_nodes(&state, seat, &play),
            AI_SEARCH.expensive_def_nodes as usize,
            "{play:?}"
        );
    }
}

#[test]
fn an_end_turn_into_the_hidden_cognitive_offloading_leaves_its_autopilot_turn_owed() {
    let Pinned { mut state, seat, .. } = pinned(AUTOPILOT_DRAW);
    let opponent = seat.opponent();
    let at = state.players[opponent]
        .library
        .iter()
        .position(|card| card.def_id == OFFLOADING)
        .expect("the other side's library holds Cognitive Offloading");
    assert!(
        hidden_instance_ids(&state, seat).contains(&state.players[opponent].library[at].id),
        "hidden from the seat"
    );
    let library = &mut state.players[opponent].library;
    let card = library.remove(at);
    library.insert(0, card);
    let held: Vec<String> = state.players[opponent]
        .hand
        .iter()
        .map(|card| card.id.clone())
        .collect();
    let line = simulate(
        &state,
        seat,
        &ActionBody::EndTurn,
        &budget_counter(),
        Prices::NONE,
    )
    .expect("the counter gives the step a node")
    .expect("End turn is accepted");
    assert_eq!(line.active, opponent, "the line passed the turn");
    assert_eq!(
        subsystems::autopilot::due(&line),
        Some(opponent),
        "the other side's turn is owed to the autopilot, not played inside the step"
    );
    assert!(
        held.iter()
            .all(|id| line.players[opponent].hand.iter().any(|card| card.id == *id)),
        "nothing was played from the other side's hand"
    );
}

/// #7023: whether `def_id` is a card of `segment`'s set. The dash keeps `stinkyscapeplus` from
/// matching `stinkyscapeplusplus-…`, as the hold check's `"defId":"<segment>-` prefix does.
fn in_set_segment(def_id: &str, segment: &str) -> bool {
    def_id
        .strip_prefix(segment)
        .is_some_and(|rest| rest.starts_with('-'))
}

/// #7023: the acting side of an action: the instance it plays with, never the ones it aims at. A
/// Play names its card face-down or not (there is no `Set` variant: a face-down Trap is `Play`
/// with `face_down` set); an attack names its attacker; a prompt answer, which carries no acting
/// instance, names its chosen instances. Targets, tributes and plague payers never count: removal
/// aimed at a newest-set enemy is not a move with a new card.
fn acting_instances(action: &ActionBody) -> Vec<&str> {
    match action {
        ActionBody::Play { instance_id, .. }
        | ActionBody::Activate { instance_id, .. }
        | ActionBody::ActivatePower { instance_id, .. }
        | ActionBody::Trade { instance_id }
        | ActionBody::SwitchPosition { instance_id } => vec![instance_id.as_str()],
        ActionBody::Attack { attacker_id, .. } => vec![attacker_id.as_str()],
        ActionBody::Answer { selection, .. } => selection
            .iter()
            .filter_map(|pick| match pick {
                Selection::Instance { instance_id } => Some(instance_id.as_str()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// #7023: the actions of `actions` that play with a newest-set card (`find_instance` resolves each
/// acting instance, so units count without depending on serialization shape).
fn newest_set_moves(state: &GameState, actions: &[ActionBody]) -> Vec<ActionBody> {
    let segment = set_row(newest_shipped_set()).segment;
    actions
        .iter()
        .filter(|action| {
            acting_instances(action)
                .into_iter()
                .any(|id| find_instance(state, id).is_some_and(|card| in_set_segment(&card.def_id, segment)))
        })
        .cloned()
        .collect()
}

fn holds_the_newest_set(state: &GameState) -> bool {
    let prefix = format!("\"defId\":\"{}-", set_row(newest_shipped_set()).segment);
    PLAYER_IDS.into_iter().any(|player| {
        let side = &state.players[player];
        [
            serde_json::to_value(&side.hand),
            serde_json::to_value(&side.units),
            serde_json::to_value(&side.backrow),
        ]
        .into_iter()
        .any(|zone| zone.expect("a zone serializes").to_string().contains(&prefix))
    })
}

/// #7023: the pinned position holding the newest set, which the pin below and its probes share.
fn newest_set_pin() -> Pinned {
    all()
        .into_iter()
        .find(|at| holds_the_newest_set(&at.state))
        .unwrap_or_else(|| {
            panic!(
                "no pinned position holds a card of {:?}, the newest shipped set: pin one dealt its \
                 cards (a fixtures/pinned-*.json and an entry in all())",
                newest_shipped_set()
            )
        })
}

/// #6741, #6853, #7023: the decision path meets the newest shipped set (the last of `SHIPPED_SETS`,
/// R1371) on every pull request, not only in the daily sweep: some pinned position holds one of the
/// set's cards in a hand, a lane or the backrow, the board offers the seat a legal move with one of
/// the set's cards which the AI's candidate set considers, and the AI decides on it. A card the AI
/// never touches fails this instead of slipping to the daily sweep. The next set's release fails
/// this until its pin is added.
#[test]
fn a_newest_shipped_set_position_is_pinned_and_decides() {
    let newest = newest_shipped_set();
    let at = newest_set_pin();
    let legal = legal_actions(&at.state, at.seat);
    let playable = newest_set_moves(&at.state, &legal);
    assert!(
        !playable.is_empty(),
        "no pinned position offers {newest:?} a legal move with a newest-set card: pin one whose \
         board does"
    );
    let considered = newest_set_moves(&at.state, &candidate_set(&at.state, at.seat));
    assert!(
        !considered.is_empty(),
        "the AI's candidates name no {newest:?} card (legal newest-set moves: {playable:?}): re-pin \
         a turn where the new card is genuinely contested"
    );
    let decision = decide_on(&at.state, &at);
    assert!(legal.contains(&decision.action), "{:?} is legal", decision.action);
}

/// #7023: the new predicate fails where the old hold-only check passed: the pinned cards held but
/// with no legal action naming one, the daily sweep's `neverPlayed` blind spot.
#[test]
fn newest_set_pin_fails_when_no_legal_action_names_the_set() {
    let at = newest_set_pin();
    assert!(
        holds_the_newest_set(&at.state),
        "the pin holds the set for the old check"
    );
    let legal = legal_actions(&at.state, at.seat);
    let named = newest_set_moves(&at.state, &legal);
    assert!(!named.is_empty(), "the pin has a newest-set move to strip");
    let stripped: Vec<ActionBody> = legal
        .into_iter()
        .filter(|action| !named.contains(action))
        .collect();
    assert!(
        newest_set_moves(&at.state, &stripped).is_empty(),
        "stripping the set's legal actions must fail the predicate"
    );
}

/// #7023: the new predicate fails on a board whose newest-set cards sit only in the library, where
/// no move can name them.
#[test]
fn newest_set_pin_fails_when_the_set_sits_only_in_the_library() {
    let segment = set_row(newest_shipped_set()).segment;
    let at = newest_set_pin();
    let mut buried = at.state.clone();
    for player in PLAYER_IDS {
        let side = &mut buried.players[player];
        let mut shelved = Vec::new();
        side.hand.retain(|card| {
            if in_set_segment(&card.def_id, segment) {
                shelved.push(card.clone());
                false
            } else {
                true
            }
        });
        for lane in side.units.iter_mut() {
            if let Some(pile) = lane {
                pile.retain(|card| {
                    if in_set_segment(&card.def_id, segment) {
                        shelved.push(card.clone());
                        false
                    } else {
                        true
                    }
                });
                if pile.is_empty() {
                    *lane = None;
                }
            }
        }
        for slot in side.backrow.iter_mut() {
            if slot
                .as_ref()
                .is_some_and(|card| in_set_segment(&card.def_id, segment))
            {
                shelved.push(slot.take().expect("the slot holds the card"));
            }
        }
        side.library.extend(shelved);
    }
    assert!(
        PLAYER_IDS.into_iter().any(|player| buried.players[player]
            .library
            .iter()
            .any(|card| in_set_segment(&card.def_id, segment))),
        "the probe shelved newest-set cards into a library"
    );
    assert!(
        newest_set_moves(&buried, &legal_actions(&buried, at.seat)).is_empty(),
        "a library-only newest-set board offers no named move"
    );
}

/// #6741: the Stinkyscape++ fixture is a 1v1 mid-game, p2 to act on turn 10.
#[test]
fn the_stinkyscape_plus_plus_fixture_is_p2_to_act_on_turn_10() {
    let at = pinned(STINKYSCAPE_PLUS_PLUS);
    assert_eq!(at.state.turn, 10);
    assert_eq!(seat_to_act(&at.state), Some(at.seat));
}

/// R8144000, R9663000: the Vainglorious fixtures are the Stinkyscape++ one with p2's Precision Miner mk4 swapped.
#[test]
fn the_vainglorious_fixtures_are_p2_to_act_on_turn_10_holding_their_card() {
    for (fixture, dealt) in [(VAINGLORIOUS, ANGRY_ALEX), (VAINGLORIOUS_PLUS, ITEMBIN_OOMEN)] {
        let at = pinned(fixture);
        assert_eq!(at.state.turn, 10);
        assert_eq!(seat_to_act(&at.state), Some(at.seat));
        let card = find_instance(&at.state, ANGRY_ALEX_ID).expect("the card is dealt");
        assert_eq!(card.def_id, dealt);
        assert!(
            at.state.players[at.seat]
                .hand
                .iter()
                .any(|card| card.id == ANGRY_ALEX_ID)
        );
        let mut spp = pinned(STINKYSCAPE_PLUS_PLUS).state;
        let mut theirs = at.state.clone();
        for state in [&mut spp, &mut theirs] {
            state.opening = None;
            for card in state.players[at.seat].hand.iter_mut() {
                if card.id == ANGRY_ALEX_ID {
                    card.def_id = String::new();
                    card.known_as = None;
                }
            }
        }
        assert_eq!(theirs, spp, "only {dealt} differs");
    }
}

#[test]
fn every_pinned_decision_is_deterministic_legal_and_within_the_budget() {
    for at in all() {
        let first = decide_on(&at.state, &at);
        assert_eq!(
            decide_on(&at.state, &at),
            first,
            "the same state and stream decide alike"
        );
        assert!(first.stats.nodes <= AI_BUDGET.nodes, "{:?}", first.stats);
        assert!(
            legal_actions(&at.state, at.seat).contains(&first.action),
            "{:?} is legal on the true state",
            first.action
        );
    }
}

#[test]
fn equivalent_visible_states_of_every_pinned_position_choose_alike() {
    for at in all() {
        let hidden = hidden_instance_ids(&at.state, at.seat);
        let mut twin = at.state.clone();
        let opponent = &mut twin.players[at.seat.opponent()];
        for card in opponent.hand.iter_mut().chain(opponent.library.iter_mut()) {
            if hidden.contains(&card.id) {
                card.def_id = STAND_IN.to_string();
            }
        }
        assert_ne!(twin, at.state, "the twin's hidden cards differ");
        assert_eq!(
            hash_state(&redact(&twin, at.seat)),
            hash_state(&redact(&at.state, at.seat)),
            "the seat sees the same state"
        );
        assert_eq!(decide_on(&twin, &at), decide_on(&at.state, &at));
    }
}

/// R2575000: improve-dev:200's position is a fat one (a long hand, a full board): its allowance scales
/// from at most `AI_SEARCH.fat_budget_nodes`, so the doubled budget decides there as 600 did.
#[test]
fn r2575000_a_fat_state_decides_at_ai_budget_as_it_did_at_600_nodes() {
    let at = pinned(IMPROVE_DEV_200);
    let before = SearchBudget {
        nodes: 600,
        lethal_nodes: 150,
        ..AI_BUDGET
    };
    let mut options = AiOptions::with_budget(create_rng(&at.rng_seed, at.rng_cursor), before);
    let old = decide(&at.state, at.seat, &mut options).expect("the seat has a decision to make");
    let new = decide_on(&at.state, &at);
    assert_eq!(new.action, old.action);
    assert_eq!(
        new.stats.nodes, old.stats.nodes,
        "{:?} against {:?}",
        new.stats, old.stats
    );
}

/// R6833000: the Duos gate's slowest seat, pinned from a measured `gate --duos` run in the
/// pinned fixtures' shape: the pre-decision state, the seat and its stream. It stays out of `all()`:
/// that array is decided with the 1v1 `decide` at `AI_BUDGET`, while a Duos seat decides through the
/// wrapper at `DUOS_GATE_BUDGET`.
const PINNED_DUOS_GATE_SLOWEST: &str = include_str!("../fixtures/pinned-duos-gate-slowest.json");

fn duos_pinned() -> (DuosState, DuosSeat, String, u32) {
    register_cards();
    let fixture: Value = serde_json::from_str(PINNED_DUOS_GATE_SLOWEST).expect("the Duos fixture is JSON");
    (
        serde_json::from_value(fixture["state"].clone()).expect("the fixture's Duos state"),
        serde_json::from_value(fixture["seat"].clone()).expect("the fixture's seat"),
        fixture["rngSeed"]
            .as_str()
            .expect("the fixture's rngSeed")
            .to_string(),
        fixture["rngCursor"]
            .as_u64()
            .and_then(|cursor| u32::try_from(cursor).ok())
            .expect("the fixture's rngCursor"),
    )
}

/// R6833000: the pinned Duos seat decides on the run's stream at `DUOS_GATE_BUDGET`: a decision, never
/// a fallback, deterministic and legal on the true state.
#[test]
fn r6833000_duos_pinned_position_decides() {
    let (state, seat, rng_seed, rng_cursor) = duos_pinned();
    let decide_at = |cursor: u32| {
        duos_decision(
            &state,
            seat,
            &mut AiOptions::with_budget(create_rng(&rng_seed, cursor), DUOS_GATE_BUDGET),
        )
    };
    let first = decide_at(rng_cursor).expect("the pinned seat has a decision to make");
    assert!(
        !first.fallback,
        "the pinned seat decides, never falls back: {:?}",
        first.body
    );
    assert!(
        decide_at(rng_cursor).is_some_and(|decision| decision.body == first.body),
        "the same stream decides alike"
    );
    assert!(
        duos_legal_actions(&state, seat).contains(&first.body),
        "{:?} is legal on the true state",
        first.body
    );
}

/// R10836000: the slowest Hard decision of a measured `jlards-sim --games 8 --a hard --b hard`
/// run on `main`, in the pinned fixtures' shape: the pre-decision state, the seat and its stream.
/// It stays out of `all()`: that array is decided with the 1v1 `decide` at `AI_BUDGET`, while a
/// Jlards seat decides through its own wrapper at the Hard tier's budget.
const PINNED_JLARDS_SLOWEST: &str = include_str!("../fixtures/pinned-jlards-slowest.json");

/// R10374000-R10374003 (§19.6/§19.7, R185): a Hard-tier Jlards mid-game from a real `play_jlards`
/// game, folded from its log where the shop is open and both sides have bought: a Buy the mode's own
/// path prices (`decide_jlards_at` over per-decision `JlardsPrices`, R10374001's hidden-deck surface).
/// It stays out of `all()`: that array is decided with the 1v1 `decide` at `AI_BUDGET`, while a Jlards
/// seat decides through its own wrapper at the Hard tier's budget.
const PINNED_JLARDS_1V1_HARD: &str = include_str!("../fixtures/pinned-jlards-1v1-hard.json");

fn jlards_pinned() -> Pinned {
    pinned(PINNED_JLARDS_1V1_HARD)
}

fn decide_jlards_on(state: &GameState, at: &Pinned) -> Decision {
    let tier = jlards_tier(Difficulty::Hard);
    let mut options = AiOptions::with_budget(create_rng(&at.rng_seed, at.rng_cursor), tier.budget);
    decide_jlards_at(state, at.seat, &mut options, &tier).expect("the seat has a decision to make")
}

/// The pinned Jlards seat decides the same way twice on its stream, inside the tier's budget, and
/// legally on the true state.
#[test]
fn pinned_jlards_position_decides_deterministically_legally_and_within_budget() {
    let at = jlards_pinned();
    assert_eq!(seat_to_act(&at.state), Some(at.seat));
    let first = decide_jlards_on(&at.state, &at);
    assert_eq!(
        decide_jlards_on(&at.state, &at),
        first,
        "the same state and stream decide alike"
    );
    assert!(first.stats.nodes <= AI_BUDGET.nodes, "{:?}", first.stats);
    assert!(
        legal_actions(&at.state, at.seat).contains(&first.action),
        "{:?} is legal on the true state",
        first.action
    );
}

/// R10836000: the pinned slowest Hard seat decides on the run's stream at the Hard tier's
/// budget: a search decision, never a fallback, deterministic and legal on the true state, within
/// `AI_BUDGET` nodes.
#[test]
fn r10836000_jlards_pinned_slowest_position_decides() {
    let at = pinned(PINNED_JLARDS_SLOWEST);
    assert_eq!(seat_to_act(&at.state), Some(at.seat));
    let first = decide_jlards_on(&at.state, &at);
    assert_ne!(
        first.reason,
        DecisionReason::Fallback,
        "the pinned slowest decision searched: {:?}",
        first.action
    );
    assert_eq!(
        decide_jlards_on(&at.state, &at),
        first,
        "the same state and stream decide alike"
    );
    assert!(first.stats.nodes <= AI_BUDGET.nodes, "{:?}", first.stats);
    assert!(
        legal_actions(&at.state, at.seat).contains(&first.action),
        "{:?} is legal on the true state",
        first.action
    );
}

/// The twin swaps the hidden cards for the stand-in yet redacts to the same hash, and the seat
/// decides alike blind to them, score, line and stats included.
#[test]
fn equivalent_visible_states_of_the_pinned_jlards_position_choose_alike() {
    let at = jlards_pinned();
    let hidden = hidden_instance_ids(&at.state, at.seat);
    let mut twin = at.state.clone();
    let opponent = &mut twin.players[at.seat.opponent()];
    for card in opponent.hand.iter_mut().chain(opponent.library.iter_mut()) {
        if hidden.contains(&card.id) {
            card.def_id = STAND_IN.to_string();
        }
    }
    assert_ne!(twin, at.state, "the twin's hidden cards differ");
    assert_eq!(
        hash_state(&redact(&twin, at.seat)),
        hash_state(&redact(&at.state, at.seat)),
        "the seat sees the same state"
    );
    assert_eq!(
        decide_jlards_on(&twin, &at),
        decide_jlards_on(&at.state, &at),
        "the seat decides alike blind to the hidden cards"
    );
}

#[test]
fn r2575000_a_state_of_ordinary_width_spends_past_600_nodes() {
    let at = pinned(IMPROVE_DEV_154);
    let decision = decide_on(&at.state, &at);
    assert!(decision.stats.nodes > 600, "{:?}", decision.stats);
}

/// R5044000: #5044's position at the test budget. The lethal search leaves part of the 150 nodes (72 on
/// the pinned stream); the root holds two moves, a play of Meditative #21 whose simulation draws every
/// one of them, then End turn. The beam simulates End turn first, so the cut play still leaves it a line.
#[test]
fn r5044000_a_root_move_that_spends_the_last_node_leaves_the_beam_its_end_turn() {
    let mut at = pinned(ASSAULT_ROOT_CUT);
    // R5183000: Armor 1 wears off with the first hit, putting the seat's attacks in lethal reach; this
    // much more health keeps #5044's budget case.
    const HEALTH_PAST_THE_WEAR: i32 = 6;
    at.state.players.p1.hero.health += HEALTH_PAST_THE_WEAR;
    // The world a cursor of the AI's stream deals moves with every card or keyword joining a random pool
    // (R5236011's Nerf menu, #848), and it decides whether #5044's budget case is there. So the cursor is
    // the first of the stream, from the pinned one on, whose world holds it, judged by three decisions on
    // that world, never by whether the test budget's own beam kept a line (#5344):
    // - at `AI_BUDGET.nodes`, no lethal and no won or lost line for the seat;
    // - at the test budget with a root of End turn alone, End turn's simulation fits what the lethal
    //   search leaves, which R5044000 needs;
    // - at the test budget with a host that wraps up once the root is tried (R4801000), the budget still
    //   stops the decision and leaves no node to reply to a line with (R3498000).
    fn wraps_up_at_once() -> bool {
        true
    }
    let decide_at = |cursor: u32, budget: SearchBudget, wrap_up: Option<&dyn Fn() -> bool>| {
        decide(
            &at.state,
            at.seat,
            &mut AiOptions {
                wrap_up,
                ..AiOptions::with_budget(create_rng(&at.rng_seed, at.rng_cursor + cursor), budget)
            },
        )
    };
    let world_budget = SearchBudget {
        nodes: AI_BUDGET.nodes,
        ..TEST_BUDGET
    };
    let end_turn_alone = SearchBudget {
        root_branching: 0,
        ..TEST_BUDGET
    };
    let cursor = cursor_where(&at.rng_seed, |cursor| {
        decide_at(cursor, world_budget, None).is_some_and(|d| {
            d.reason != DecisionReason::Lethal && d.stats.score.abs() <= AI_EVAL.win * AI_WON_SCORE_SHARE
        }) && decide_at(cursor, end_turn_alone, None).is_some_and(|d| d.stats.lines > 0)
            && decide_at(cursor, TEST_BUDGET, Some(&wraps_up_at_once))
                .is_some_and(|d| d.stats.stopped_by == StoppedBy::Budget && d.stats.replied == 0)
    });
    let d = decide_at(cursor, TEST_BUDGET, None).expect("a decision");
    assert_ne!(
        d.reason,
        DecisionReason::Fallback,
        "the beam was left no line: {:?} after {} nodes",
        d.action,
        d.stats.nodes
    );
    assert!(d.stats.lines > 0, "{:?}", d.stats);
    assert_eq!(
        d.stats.stopped_by,
        StoppedBy::Budget,
        "the root cut: {:?}",
        d.stats
    );
}

/// R9185000: the seeds the position is decided on beside its captured stream, named before any was run.
const X_COST_SEEDS: [&str; 4] = ["r9185000:1", "r9185000:2", "r9185000:3", "r9185000:4"];

/// R9185000: one X-cost card's plays cut this decision to 150 nodes and its pricing probes left the beam
/// none, so it ended the turn unsearched on every seed, with a winning turn in hand. The turn is played out,
/// since the AI decides again after each step.
#[test]
fn r9185000_the_x_cost_position_never_falls_back() {
    const WINS_NEEDED: usize = 4;
    let at = pinned(X_COST_WIDTH);
    let sets = CATALOG_SETS
        .iter()
        .chain(&SINGLE_PLAYER_SETS)
        .chain(&HELD_SINGLE_PLAYER_SETS);
    let dealt: Vec<SetName> = sets
        .filter(|set| !matches!(set, SetName::Battlegrounds | SetName::JloreJlards))
        .copied()
        .collect();
    let _preview = preview_sets(&dealt);
    assert_eq!((at.state.turn, seat_to_act(&at.state)), (13, Some(at.seat)));
    assert!(
        at.state.players[at.seat]
            .hand
            .iter()
            .any(|card| in_set_segment(&card.def_id, "infiniteassault")),
        "PREMISE: the hand holds Infinite Assault cards, which only a preview lets the seat's worlds deal"
    );
    let dividend_plays = plays(&at.state, at.seat)
        .into_iter()
        .filter(|(id, _)| find_instance(&at.state, id).is_some_and(|card| card.def_id == EFFICIENCY_DIVIDEND))
        .count();
    assert!(
        dividend_plays > 100,
        "PREMISE: Efficiency Dividend lists {dividend_plays} plays"
    );
    let captured = (at.rng_seed.as_str(), at.rng_cursor);
    let mut lost = Vec::new();
    for (seed, cursor) in std::iter::once(captured).chain(X_COST_SEEDS.map(|seed| (seed, 0))) {
        let mut options = AiOptions::with_budget(create_rng(seed, cursor), AI_BUDGET);
        let turn = play_ai_turn(&at.state, at.seat, &mut options);
        let first = turn.decisions.first().expect("the seat has a decision to make");
        assert_ne!(first.action, ActionBody::EndTurn, "{seed}: {:?}", first.stats);
        for decision in &turn.decisions {
            assert_ne!(
                decision.reason,
                DecisionReason::Fallback,
                "{seed}: {:?}",
                decision.stats
            );
        }
        let won = turn
            .state
            .result
            .as_ref()
            .is_some_and(|result| result.winner.player() == Some(at.seat));
        if !won {
            lost.push(seed);
        }
    }
    let seeds = 1 + X_COST_SEEDS.len();
    assert!(
        seeds - lost.len() >= WINS_NEEDED,
        "the AI misses the win on {lost:?}"
    );
}
