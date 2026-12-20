//! R7066000: a lost AI plays for its outs.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, ai_options, budget_counter, det};

const W: f64 = AI_EVAL.win - 6.0;
const L: f64 = -AI_EVAL.win + 6.0;

/// IA #107 Recursive Call: (2) 1 damage to a random enemy.
const CALL: &str = "infiniteassault-107";
/// FvH #149 Plagiarized: Inevitable: a Field Spell that buffs Units the AI lacks, (4) since Stinkyscape++ Balance
/// Changes VI (#8341) and dealt here at (3), as R7066000 observed it, so the AI's 3 crystals pay one card or the
/// other.
const INEVITABLE: &str = "felinorsvshumans-149";
/// Inevitable's (4) less 1.
const INEVITABLE_COST_MOD: i32 = -1;
const VANILLA: &str = "core-008";
/// Core #1 Big D-fender: (2) 0/7, a wall.
const D_FENDER: &str = "core-001";
const SEEDS: usize = 100;
/// R4595000: the sets both decks are dealt from, so each seed's worlds stay the ones R7066000 observed: the
/// ten shipped then. A later set's release (Vainglorious, R8144000) would otherwise widen every hidden card's
/// pool and move them.
const DEALT_SETS: [SetName; 10] = [
    SetName::Core,
    SetName::Classic,
    SetName::ClassicPlus,
    SetName::Meditative,
    SetName::MeditativePlus,
    SetName::Stinkyscape,
    SetName::TrainingGrounds,
    SetName::StinkyscapePlus,
    SetName::FelinorsVsHumans,
    SetName::StinkyscapePlusPlus,
];

/// AI on 8 health, 3 crystals; two 4/4s and a hero on 1: the Call wins one roll in three.
fn lost_turn(extra_hand: &[&str]) -> GameState {
    jackioh_cards::register_all();
    let mut hand = vec![
        json!(CALL),
        json!({ "def": INEVITABLE, "costMod": INEVITABLE_COST_MOD }),
    ];
    hand.extend(extra_hand.iter().map(|def| json!(def)));
    let mut state = scenario(json!({
        "seed": "r7066000", "turn": 5, "active": "p1",
        "p1": { "health": 8, "hand": hand, "mana": 3,
                "library": ["core-011", "core-011", "core-011", "core-011"] },
        "p2": { "health": 1, "field": [VANILLA, VANILLA], "library": ["core-011", "core-011", "core-011"] },
    }))
    .state()
    .clone();
    for player in PLAYER_IDS {
        state.players[player].deck_sets = Some(DEALT_SETS.to_vec());
    }
    state
}

fn hand_id(state: &GameState, def: &str) -> String {
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == def)
        .map(|card| card.id.clone())
        .unwrap_or_else(|| panic!("{def} is not in hand"))
}

fn plays(state: &GameState, action: &ActionBody, def: &str) -> bool {
    let id = hand_id(state, def);
    matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == id)
}

fn play_of(state: &GameState, def: &str) -> ActionBody {
    candidate_actions(state, AI, Prices::NONE)
        .into_iter()
        .find(|action| plays(state, action, def))
        .unwrap_or_else(|| panic!("{def} is not a candidate"))
}

/// A seed's decision and both lines' replied scores on decide's first worlds.
struct Run {
    seed: String,
    out: Vec<f64>,
    sure: Vec<f64>,
    decision: Decision,
}

fn runs(state: &GameState) -> Vec<Run> {
    let public = redact(state, AI);
    (0..SEEDS)
        .map(|n| {
            let seed = format!("r7066000-{n}");
            with_pool_shift(0, || {
                let mut rng = create_rng(&seed, 0);
                let worlds: Vec<GameState> = (0..AI_BUDGET.determinizations)
                    .map(|_| search_world(det(&public, AI, &mut rng), AI))
                    .collect();
                let first = worlds.first().expect("a world");
                let out = vec![play_of(first, CALL)];
                let sure = vec![play_of(first, INEVITABLE)];
                let score = |line: &[ActionBody], world: &GameState| {
                    let counter = budget_counter();
                    let hidden = hidden_card_ids(world, AI);
                    replay_line(
                        world,
                        AI,
                        line,
                        &counter,
                        Some(&hidden),
                        Prices::NONE,
                        ReplayFill::OFF,
                    )
                    .unwrap_or_else(|| panic!("{seed}: the counter ran out"))
                    .score
                };
                let decision = decide(state, AI, &mut ai_options(&seed, AI_BUDGET))
                    .unwrap_or_else(|| panic!("{seed}: no decision"));
                Run {
                    out: worlds.iter().map(|world| score(&out, world)).collect(),
                    sure: worlds.iter().map(|world| score(&sure, world)).collect(),
                    seed: seed.clone(),
                    decision,
                }
            })
        })
        .collect()
}

impl Run {
    fn won(&self) -> Vec<bool> {
        self.out.iter().map(|score| *score > won_floor()).collect()
    }

    /// No win off world 0: the AI is lost.
    fn lost(&self) -> bool {
        self.won().iter().skip(1).all(|won| !won)
    }

    fn takes_out(&self, state: &GameState) -> bool {
        plays(state, &self.decision.action, CALL)
    }
}

fn won_floor() -> f64 {
    AI_EVAL.win * AI_WON_SCORE_SHARE
}

fn k() -> usize {
    AI_BUDGET.determinizations
}

/// The premise: the sure play loses on every world but, rarely, world 0.
fn every_sure_line_loses(runs: &[Run]) {
    for run in runs {
        assert!(
            run.sure.iter().skip(1).all(|score| *score < -won_floor()),
            "{}: the sure play survives somewhere: {:?}",
            run.seed,
            run.sure
        );
    }
}

#[test]
fn r7066000_the_lost_check_reads_every_world_but_a_lone_world_zero_win() {
    assert!(plays_for_outs(&[vec![L, L, L], vec![L - 1.0, L, L + 2.0]]));
    assert!(plays_for_outs(&[vec![W, L, L], vec![L, L, L]]));
    assert!(!plays_for_outs(&[vec![W, W, L], vec![L, L, L]]));
    assert!(!plays_for_outs(&[vec![L, W, L], vec![L, L, L]]));
    assert!(!plays_for_outs(&[vec![L, L, L], vec![L, 12.0, L]]));
    assert!(!plays_for_outs(&[vec![-40.0, L, L]]));
    assert!(!plays_for_outs(&[vec![L], vec![L]]));
    assert!(!plays_for_outs(&[vec![L, L], vec![L]]));
    assert!(!plays_for_outs(&[]));
}

#[test]
fn r7066000_a_lost_ranking_takes_the_most_worlds_not_lost() {
    let mut rng = create_rng("r7066000", 0);
    let rows = vec![vec![W, L, L], vec![L + 0.8; 3]];
    assert_eq!(pick_finalist(&finalist_means(&rows), 0.0, &mut rng), 1);
    assert_eq!(pick_out(&rows, 0.0, &mut rng), 0);
    assert_eq!(
        pick_out(&[vec![L, L + 50.0, L], vec![L, L, -30.0]], 0.0, &mut rng),
        1
    );
    let mut long = vec![L; 12];
    for world in [2, 5, 7, 9, 11] {
        long[world] = W;
    }
    assert_eq!(pick_out(&[vec![W, L, L], long.clone()], 0.0, &mut rng), 1);
    let mut short = vec![L; 12];
    short[4] = W;
    assert_eq!(pick_out(&[short, vec![L, W, L]], 0.0, &mut rng), 1);
    assert_eq!(pick_out(&[vec![L, L, L], vec![L + 2.0, L, L]], 0.0, &mut rng), 1);
    assert_eq!(pick_out(&[vec![L, L], vec![L, L]], 0.0, &mut rng), 0);
    assert_eq!(rng.cursor(), 0);
    for _ in 0..50 {
        assert_ne!(
            pick_out(&[vec![L, L, L], long.clone(), long.clone()], 1e7, &mut rng),
            0
        );
    }
    assert!(rng.cursor() > 0);
}

#[test]
fn r7066000_the_ai_takes_a_one_in_three_random_out_on_most_seeds() {
    // Observed: 98 of 100 (the decide before R7066000: 68).
    let state = lost_turn(&[]);
    let runs = runs(&state);
    every_sure_line_loses(&runs);
    let taken = runs.iter().filter(|run| run.takes_out(&state)).count();
    assert!(taken >= 90, "the out was taken on {taken} of {SEEDS} seeds");
}

#[test]
fn r7066000_a_lone_world_zero_win_is_played_when_the_ai_is_lost() {
    let state = lost_turn(&[]);
    let runs = runs(&state);
    every_sure_line_loses(&runs);
    // Observed: 12 seeds (the decide before R7066000 played none).
    let mut lone = 0;
    for run in runs.iter().filter(|run| run.won() == [true, false, false]) {
        let seed = &run.seed;
        for world in 1..k() {
            assert!(
                run.sure[world] > run.out[world],
                "{seed}: the out scores better on world {world}: {:?} vs {:?}",
                run.out,
                run.sure
            );
        }
        lone += 1;
        assert!(
            run.takes_out(&state),
            "{seed}: a lost AI passed up its only out: {:?} ({:?})",
            run.decision.action,
            run.decision.reason
        );
    }
    assert!(lone >= 5, "only {lone} seeds win on world 0 alone");
}

#[test]
fn r7066000_extra_worlds_stay_within_the_node_budget() {
    let state = lost_turn(&[]);
    let runs = runs(&state);
    every_sure_line_loses(&runs);
    // Observed: 32 lost seeds; 3 to 7 worlds at `SMALL_NODES`.
    let lost: Vec<&Run> = runs.iter().filter(|run| run.lost()).collect();
    assert!(lost.len() >= 10, "only {} lost seeds", lost.len());
    for run in &lost {
        let stats = &run.decision.stats;
        assert!(stats.nodes <= AI_BUDGET.nodes, "{}: {stats:?}", run.seed);
        assert!(stats.determinizations > k(), "{}: {stats:?}", run.seed);
        assert!(!run.decision.fell_short(), "{}: {stats:?}", run.seed);
    }
    let small = SearchBudget {
        nodes: SMALL_NODES,
        lethal_nodes: SMALL_NODES / 4,
        ..AI_BUDGET
    };
    let unbounded = SearchBudget {
        nodes: usize::MAX,
        ..AI_BUDGET
    };
    let mut cut = 0;
    for run in &lost {
        let tight = decide(&state, AI, &mut ai_options(&run.seed, small)).expect("a decision");
        assert!(
            tight.stats.nodes <= small.nodes,
            "{}: {:?}",
            run.seed,
            tight.stats
        );
        assert!(!tight.fell_short(), "{}: {:?}", run.seed, tight.stats);
        cut += usize::from(tight.stats.determinizations < k() + AI_LOST_EXTRA_WORLDS);
        let free = decide(&state, AI, &mut ai_options(&run.seed, unbounded)).expect("a decision");
        assert!(
            free.stats.determinizations <= k() + AI_LOST_EXTRA_WORLDS,
            "{}: {:?}",
            run.seed,
            free.stats
        );
    }
    assert!(cut > 0, "the small budget never bound the extra worlds");
}

const SMALL_NODES: usize = 80;

#[test]
fn r7066000_a_lost_decision_draws_only_its_worlds_from_the_ai_stream() {
    let state = lost_turn(&[]);
    let public = redact(&state, AI);
    let mut extra = 0;
    for n in 0..20 {
        let seed = format!("r7066000-{n}");
        let mut options = ai_options(&seed, AI_BUDGET);
        let decision = decide(&state, AI, &mut options).expect("a decision");
        let mut alone = create_rng(&seed, 0);
        for _ in 0..decision.stats.determinizations {
            determinize(&public, AI, &mut alone, DeterminizeOptions::default());
        }
        assert_eq!(options.rng.cursor(), alone.cursor(), "{seed}: a draw of its own");
        let again = decide(&state, AI, &mut ai_options(&seed, AI_BUDGET)).expect("a decision");
        assert_eq!(again, decision, "{seed}: the same seed decides the same");
        extra += usize::from(decision.stats.determinizations > k());
    }
    assert!(extra > 0, "no seed drew an extra world");
}

#[test]
fn r7066000_a_wall_that_survives_keeps_the_three_worlds() {
    // The D-fender in Defense Position survives a hit; it leaves too few crystals for the Call.
    let state = lost_turn(&[D_FENDER]);
    for n in 0..20 {
        let seed = format!("r7066000-{n}");
        let decision = decide(&state, AI, &mut ai_options(&seed, AI_BUDGET)).expect("a decision");
        assert_eq!(
            decision.stats.determinizations,
            k(),
            "{seed}: {:?} {:?}",
            decision.action,
            decision.stats
        );
        // As before: the wall, unless the roll wins on two worlds or three.
        let rolls = plays(&state, &decision.action, CALL) && decision.stats.score > AI_EVAL.win / 4.0;
        assert!(
            plays(&state, &decision.action, D_FENDER) || rolls,
            "{seed}: {:?} {:?}",
            decision.action,
            decision.stats
        );
    }
}
