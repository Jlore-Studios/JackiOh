//! §17.5, R8354000, R8354001, R8354003, R8354004, R8354005, R8354006, R8354007: the generator on the real
//! catalog, the tier checks on hand-built candidates, its seeds, and the solver's end states and long lines.

use super::generate::{
    Card, EASY, MEDIUM, Profile, Spent, card_of, check, deal, deals_on, past, set_goal, slack, submit_alone,
};
use super::lab::{Kit, answer_of};
use super::plain::{acts_when_played, acts_where_it_stands};
use super::rate::rate_lab;
use super::*;
use crate::config::{
    EASY_GOAL_SLACK, EASY_LAB, EASY_SOLUTION_CARDS, EXTREME_LAB, GENERATOR_MAX_CANDIDATES,
    GENERATOR_MAX_NODES, GENERATOR_MIN_ACCEPT_RATE, GENERATOR_SEARCH_NODES, HARD_LAB, LabProfile, MEDIUM_LAB,
    PUZZLE_BAND_HARD, PUZZLE_GENERATOR_VERSION, PUZZLE_LAB_CARDS, PUZZLE_LAB_SHARE_MAX,
    PUZZLE_LOG_MAX_ACTIONS, PUZZLE_MANA_MAX, SOLVER_NODES_EASY, SOLVER_NODES_MEDIUM, SOLVER_SOLUTION_CAP,
};
use jackioh_engine::catalog::{RULE_MADE_DEF_IDS, catalog_version, find_def, registered_catalog};
use jackioh_engine::config::PERCENT;
use jackioh_engine::position::FieldSetup;
use jackioh_engine::rng::Rng;
use jackioh_engine::wire::{ActionBody, CardType, SetName};
use serde_json::json;
use std::collections::BTreeMap;

/// Core #8, Mr. Vanilla: a 1-cost 4/4 with no text.
const VANILLA: &str = "core-008";
/// Vainglorious #204, Fireball: "Deal {damage} damage." (6) for 2.
const FIREBALL: &str = "vainglorious-204";
/// Vainglorious #205, Pyro Blast: "Deal {damage} damage." (10) for 3.
const PYRO_BLAST: &str = "vainglorious-205";
/// Vainglorious #206, Crackle: "Deal {low} to {high} damage." (2 to 6) for 1, rolled.
const CRACKLE: &str = "vainglorious-206";
/// Core #89, Corpse Eater: Rush, and "After this attacks a Unit, it may attack again".
const CORPSE_EATER: &str = "core-089";

/// Classic #73, Nurse Cleaver: Rush, Cleave, Lifesteal.
const NURSE_CLEAVER: &str = "classic-073";

/// Infinite Assault #3, Assault Trooper: a 1-cost 3/2 with Rush. With a card of its set in the game, both sides
/// keep the log of plays and deaths (R4589000).
const ASSAULTER: &str = "infiniteassault-003";

/// R8354000: each goal family's fixed Easy seed, each kept soon.
const EASY_SEEDS: [(GoalFamily, &str); 7] = [
    (GoalFamily::Lethal, "p8"),
    (GoalFamily::Mirror, "q2"),
    (GoalFamily::ClearBoard, "p1"),
    (GoalFamily::ClearAll, "p5"),
    (GoalFamily::Survive, "q1"),
    (GoalFamily::ReachHealth, "q37"),
    (GoalFamily::Win, "p2"),
];

const MEDIUM_SEEDS: [(GoalFamily, &str); 6] = [
    (GoalFamily::Lethal, "s4"),
    (GoalFamily::Mirror, "s3"),
    (GoalFamily::ClearBoard, "s7"),
    (GoalFamily::ClearAll, "s5"),
    (GoalFamily::Survive, "s0"),
    (GoalFamily::ReachHealth, "s4"),
];

const HARD_SEEDS: [(GoalFamily, &str); 4] = [
    (GoalFamily::Lethal, "h18"),
    (GoalFamily::ClearBoard, "h3"),
    (GoalFamily::ClearAll, "h2"),
    (GoalFamily::Win, "h7"),
];

/// R8354003: FNV-1a over each `EASY_SEEDS` puzzle's JSON, and over Medium's and Hard's. A change to what a seed generates bumps
/// `PUZZLE_GENERATOR_VERSION` and re-records this together: run the test and paste the value it prints.
const EASY_SWEEP_GOLDEN: u64 = 0x9dd7_ea42_8eda_e7e1;
const MEDIUM_SWEEP_GOLDEN: u64 = 0xd009_81ce_6185_35e0;
const HARD_SWEEP_GOLDEN: u64 = 0x2571_dfea_dbef_e5b8;

/// R767000: the catalog version the per-pull-request generation runs on, a carried version, so a card patch
/// to the build's catalog does not move the golden. When it is no longer carried, move it to a carried one
/// and re-record the golden.
const PINNED: &str = "v0.8.9e";
const EXTREME_SEED: &str = "x0";

/// R8354000: the daily sweep's seeds, each tried for every tier's goal families: about five minutes of the leg.
const DAILY_SWEEP_SEEDS: [&str; 2] = ["d0", "d1"];

fn generated(tier: Tier, family: GoalFamily, seed: &str) -> Generated {
    jackioh_cards::register_all();
    generate(seed, tier, family, PINNED)
        .unwrap_or_else(|refused| panic!("{seed} {tier:?} {}: {refused:?}", family.name()))
}

/// The lab's profile of `tier`.
fn lab_of(tier: Tier) -> &'static LabProfile {
    match tier {
        Tier::Easy => &EASY_LAB,
        Tier::Medium => &MEDIUM_LAB,
        Tier::Hard => &HARD_LAB,
        Tier::HallOfFame => &EXTREME_LAB,
    }
}

/// R767000: `run` under `version`'s catalog, whose cards and max mana a puzzle generated on it was judged by.
fn on<T>(version: &str, run: impl FnOnce() -> T) -> T {
    under_version(version, run).unwrap_or_else(|refused| panic!("{version}: {refused}"))
}

fn fold(mut hash: u64, text: &str) -> u64 {
    for byte in text.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// R8354000: a kept puzzle's every promise: its inputs, its stored line judged and its proof, generated on `version`.
fn assert_judged(generated: &Generated, family: GoalFamily, version: &str) {
    let puzzle = &generated.puzzle;
    assert_eq!(GoalFamily::of(puzzle.goal), family);
    assert_eq!(puzzle.generator_version, PUZZLE_GENERATOR_VERSION);
    assert_eq!(puzzle.catalog_version, version);
    let (low, high) = band(puzzle.tier);
    assert!(low <= puzzle.rating && puzzle.rating <= high, "{}", puzzle.rating);
    let solution = puzzle.solution.as_ref().expect("a stored solution");
    let verdict = judge(puzzle, &solution.log);
    assert!(verdict.solved, "{verdict:?}");
    assert_eq!(verdict.final_hash.as_deref(), Some(solution.final_hash.as_str()));
    on(version, || assert_no_idle_text(puzzle));
    match &generated.proof {
        Proof::Solver { report, features } => {
            assert_eq!(puzzle.rating, rate(features, puzzle.tier));
            assert!(report.finished, "{report:?}");
            let goal = report.goal.as_ref().expect("a goal report");
            assert!(!goal.solutions.is_empty() && !goal.drew_rng, "{goal:?}");
            let profile = if puzzle.tier == Tier::Easy { &EASY } else { &MEDIUM };
            let checked = on(version, || check(profile, &puzzle.position, puzzle.goal, report))
                .unwrap_or_else(|failed| panic!("{failed:?}"));
            assert_eq!(checked.line, solution.log);
            assert_eq!(checked.features.solution_actions, features.solution_actions);
            assert!(report.nodes_used <= GENERATOR_SEARCH_NODES, "{report:?}");
        }
        Proof::Lab { answer } => {
            let lab = lab_of(puzzle.tier);
            let again = on(version, || {
                answer_of(&puzzle.position, puzzle.goal, lab.size.proof)
            });
            assert_eq!(again, Some(*answer), "{}", puzzle.id);
            let target = if matches!(family, GoalFamily::ClearAll | GoalFamily::Win) {
                &lab.clear_all
            } else {
                &lab.target
            };
            assert_eq!(puzzle.rating, rate_lab(answer, target, puzzle.tier));
            assert!(answer.moves as usize >= target.moves, "{answer:?}");
            assert!(answer.quiet as usize >= target.quiet, "{answer:?}");
            assert!(answer.rarity >= target.rarity, "{answer:?}");
            assert!(answer.links as usize >= target.links, "{answer:?}");
            let made = solution
                .log
                .iter()
                .filter(|action| action.body != ActionBody::EndTurn);
            assert_eq!(
                made.count(),
                answer.moves as usize,
                "the stored line is a shortest one"
            );
        }
    }
}

/// R9689004: no Unit on the board has text that never does anything there, and no Trap is dealt.
fn assert_no_idle_text(puzzle: &Puzzle) {
    // Mirror's enemy row is the solver's own, cards played from the hand among it.
    let sides = [
        Some(&puzzle.position.p1),
        (puzzle.goal != Goal::Mirror).then_some(&puzzle.position.p2),
    ];
    for entry in sides
        .into_iter()
        .flatten()
        .flat_map(|side| side.field.iter().flatten())
    {
        let id = match entry {
            FieldSetup::Name(id) => id.as_str(),
            FieldSetup::Entry(entry) => entry.card.def.as_deref().expect("a card"),
        };
        let def = find_def(None, id).expect("a catalog card");
        assert!(
            acts_where_it_stands(def),
            "{}: {} reads {:?}",
            puzzle.id,
            def.name,
            def.base.text
        );
    }
}

/// Whether the lab deals `family` at `tier`: Easy's and Medium's Win break The Puzzle Box instead (R8364006, R9983015).
fn by_lab(tier: Tier, family: GoalFamily) -> bool {
    let solved = family == GoalFamily::Win && matches!(tier, Tier::Easy | Tier::Medium);
    GoalFamily::LAB.contains(&family) && !solved
}

/// R8445003: a seed's last candidate may run its searches past the cap, no more: its goal's number measured, or
/// the plan's bettered, then its goal's; or a lab board's changes.
fn most_nodes(tier: Tier, family: GoalFamily) -> u64 {
    if by_lab(tier, family) {
        2 * lab_of(tier).positions as u64
    } else {
        GENERATOR_MAX_NODES + 2 * GENERATOR_SEARCH_NODES
    }
}

#[test]
fn r8445003_a_seed_stops_at_either_cap() {
    assert!(deals_on(0, 0));
    assert!(deals_on(GENERATOR_MAX_CANDIDATES - 1, GENERATOR_MAX_NODES - 1));
    assert!(!deals_on(GENERATOR_MAX_CANDIDATES, 0));
    assert!(!deals_on(0, GENERATOR_MAX_NODES));
}

#[test]
fn r8354000_r8354001_r8354003_each_easy_goal_generates_a_judged_puzzle_and_the_sweep_is_pinned() {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for (family, seed) in EASY_SEEDS {
        let generated = generated(Tier::Easy, family, seed);
        assert_eq!(generated.puzzle.tier, Tier::Easy);
        assert_judged(&generated, family, PINNED);
        hash = fold(
            hash,
            &serde_json::to_string(&generated.puzzle).expect("serializes"),
        );
        // R8354001: the health asked for is the most any line reaches less Easy's slack at most, so past the slack
        // no line reaches it.
        if let Goal::ReachHealth { n } = generated.puzzle.goal {
            let mut out_of_reach = generated.puzzle.clone();
            out_of_reach.goal = Goal::ReachHealth {
                n: n + EASY_GOAL_SLACK + 1,
            };
            let report = solve_puzzle(&out_of_reach, SOLVER_NODES_EASY).expect("the position builds");
            assert!(report.finished, "{report:?}");
            assert!(
                report.goal.as_ref().is_some_and(|goal| goal.solutions.is_empty()),
                "a line heals past the optimum: {report:?}"
            );
        }
    }
    assert_eq!(hash, EASY_SWEEP_GOLDEN, "re-record: {hash:#x}");
}

/// R8354000, R8354003: each goal's fixed seed makes a puzzle that keeps its promises, and together they are pinned.
fn assert_sweep(tier: Tier, seeds: &[(GoalFamily, &str)], golden: u64) {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for &(family, seed) in seeds {
        let generated = generated(tier, family, seed);
        assert_eq!(generated.puzzle.tier, tier);
        assert_judged(&generated, family, PINNED);
        if let Proof::Solver { report, .. } = &generated.proof {
            assert_tight(&generated.puzzle, report);
        }
        hash = fold(
            hash,
            &serde_json::to_string(&generated.puzzle).expect("serializes"),
        );
    }
    assert_eq!(hash, golden, "re-record {tier:?}: {hash:#x}");
}

/// R8445002: one winning end state from a finished search, whose number no line betters.
fn assert_tight(puzzle: &Puzzle, report: &SolveReport) {
    let goal = report.goal.as_ref().expect("a goal report");
    assert_eq!((goal.solutions.len(), goal.more), (1, false), "{goal:?}");
    if let Some((goal, position)) = past(puzzle.goal, &puzzle.position) {
        let report = on(PINNED, || {
            solve_bounded(&position, goal, PuzzlePolicy::V1, 0, GENERATOR_SEARCH_NODES)
        })
        .expect("the position builds");
        assert!(report.finished && !report.outnumbered, "{report:?}");
        assert!(report.goal.is_some_and(|goal| goal.solutions.is_empty()));
    }
}

#[test]
fn r8354000_r8445002_r9689000_each_medium_goal_generates_a_judged_puzzle_and_the_sweep_is_pinned() {
    assert_sweep(Tier::Medium, &MEDIUM_SEEDS, MEDIUM_SWEEP_GOLDEN);
}

#[test]
fn r8354000_r9689000_r9689001_each_hard_goal_generates_a_long_puzzle_and_the_sweep_is_pinned() {
    assert_sweep(Tier::Hard, &HARD_SEEDS, HARD_SWEEP_GOLDEN);
}

#[test]
fn r8354000_generation_is_deterministic_and_round_trips() {
    let first = generated(Tier::Easy, GoalFamily::Win, "p2");
    assert_eq!(
        generated(Tier::Easy, GoalFamily::Win, "p2"),
        first,
        "the same inputs generate the same puzzle"
    );
    let text = serde_json::to_string(&first.puzzle).expect("serializes");
    let back: Puzzle = serde_json::from_str(&text).expect("deserializes");
    assert_eq!(back, first.puzzle);
    let solution = back
        .solution
        .as_ref()
        .expect("the server's copy keeps its solution");
    assert_eq!(
        judge(&back, &solution.log).final_hash.as_deref(),
        Some(solution.final_hash.as_str())
    );
    let report: Generated =
        serde_json::from_str(&serde_json::to_string(&first).expect("serializes")).expect("deserializes");
    assert_eq!(report, first);
}

fn lethal(seed: &str, p1: serde_json::Value, health: i32) -> Puzzle {
    jackioh_cards::register_all();
    Puzzle {
        id: seed.to_string(),
        catalog_version: catalog_version().to_string(),
        generator_version: PUZZLE_GENERATOR_VERSION,
        policy_version: PuzzlePolicy::V1,
        tier: Tier::Medium,
        goal: Goal::Lethal,
        position: serde_json::from_value(json!({
            "seed": seed, "turn": 9, "active": "p1", "p1": p1, "p2": { "health": health },
        }))
        .expect("a position"),
        rating: 1000,
        solution: None,
    }
}

/// The checks of `profile` that `puzzle` solved at `budget` fails, none when it passes.
fn failed(profile: &Profile, puzzle: &Puzzle, budget: u64) -> Vec<&'static str> {
    let report = solve_puzzle(puzzle, budget).expect("the position builds");
    check(profile, &puzzle.position, puzzle.goal, &report)
        .err()
        .unwrap_or_default()
}

const MORE: &str = "more than one winning end state";
const RNG: &str = "a winning line draws from the Rng";
const ORDER: &str = "the line's order share is over its tier's cap";
const FEW_CARDS: &str = "the line uses too few of the solution's cards";
const SUBMIT: &str = "Submit alone reaches the goal";
const UNFINISHED: &str = "the search did not finish";

/// R8354000: Medium's checks, each failing and passing on a candidate small enough to solve per pull request.
#[test]
fn r8354000_the_medium_checks_on_hand_built_candidates() {
    // Five ready 4/4s against 20 health: one answer, every order of it wins, five cards used.
    let five = lethal(
        "medium-five",
        json!({ "field": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA] }),
        20,
    );
    assert_eq!(
        failed(&MEDIUM, &five, SOLVER_NODES_MEDIUM),
        vec![ORDER, FEW_CARDS]
    );
    assert_eq!(failed(&EASY, &five, SOLVER_NODES_EASY), Vec::<&str>::new());
    assert!(failed(&EASY, &five, 1).contains(&UNFINISHED));
    // Either spell is lethal alone: two winning end states, each leaving the other spell in hand.
    let either = lethal(
        "medium-either",
        json!({ "hand": [FIREBALL, PYRO_BLAST], "mana": 3 }),
        4,
    );
    assert!(failed(&MEDIUM, &either, SOLVER_NODES_MEDIUM).contains(&MORE));
    assert!(!failed(&EASY, &either, SOLVER_NODES_EASY).contains(&MORE));
    // Every roll of Crackle kills a 2-health hero, so the winning line draws from the Rng.
    let rolled = lethal("medium-rolled", json!({ "hand": [CRACKLE], "mana": 1 }), 2);
    let medium = failed(&MEDIUM, &rolled, SOLVER_NODES_MEDIUM);
    assert!(medium.contains(&RNG) && !medium.contains(&MORE), "{medium:?}");
}

/// R8367002: a goal the position already meets is no puzzle, though a line of moves meets it as well.
#[test]
fn r8367002_a_goal_submit_alone_reaches_is_dropped() {
    let mut puzzle = lethal(
        "submit-alone",
        json!({ "field": [VANILLA, VANILLA, VANILLA], "health": 20 }),
        12,
    );
    assert!(!failed(&EASY, &puzzle, SOLVER_NODES_EASY).contains(&SUBMIT));
    puzzle.goal = Goal::ReachHealth { n: 20 };
    for profile in [&EASY, &MEDIUM] {
        let failed = failed(profile, &puzzle, SOLVER_NODES_EASY);
        assert!(failed.contains(&SUBMIT), "{failed:?}");
    }
    puzzle.goal = Goal::ReachHealth { n: 21 };
    assert_eq!(
        submit_alone(&puzzle.position, puzzle.goal),
        Ok(false),
        "one more is out of its reach"
    );
}

/// `id` as the dealer reads it, at `cost`.
fn priced(id: &str, cost: i32) -> Card<'static> {
    jackioh_cards::register_all();
    Card {
        cost,
        ..card_of(registered_catalog().get(id).expect("a catalog card"))
    }
}

const DEAL_TRIES: u64 = 200;

/// R8354000: with every spell at 3 and the one Unit past any mana, each Unit stands on the field and the hand
/// holds at most three spells: 9 of the 10 mana, never 12.
#[test]
fn r8354000_an_easy_deal_never_costs_more_than_the_mana_cap() {
    let spell = 3;
    let pool = [priced(FIREBALL, spell), priced(VANILLA, 2 * PUZZLE_MANA_MAX)];
    let mut most = 0;
    for at in 0..DEAL_TRIES {
        let mut rng = Rng::new(&format!("easy-mana-{at}"), 0);
        let Ok(dealt) = deal(&pool, &EASY, GoalFamily::Mirror, &mut rng, "easy-mana") else {
            continue;
        };
        let side = &dealt.position.p1;
        let (hand, field) = (
            side.hand.as_ref().map_or(0, Vec::len),
            side.field.as_ref().map_or(0, Vec::len),
        );
        let stands_a_unit = |entry: &FieldSetup| matches!(entry, FieldSetup::Entry(unit) if unit.card.def.as_deref() == Some(VANILLA));
        assert!(side.field.iter().flatten().all(stands_a_unit), "{:?}", side.field);
        let solution = hand + field - dealt.distractors as usize;
        assert!((EASY_SOLUTION_CARDS.0..=EASY_SOLUTION_CARDS.1).contains(&solution));
        let mana = side.mana.expect("the deal sets the mana");
        assert_eq!(mana, spell * (hand as i32 - dealt.distractors as i32));
        assert!(mana <= PUZZLE_MANA_MAX, "{mana}");
        most = most.max(mana);
    }
    assert_eq!(most, spell * (PUZZLE_MANA_MAX / spell));
}

/// R8354000: a Unit the mana pays for stands on the field by the tier's percent alone: never at none, always at all.
#[test]
fn r8354000_the_field_percent_places_the_units_the_mana_pays_for() {
    let pool = [priced(VANILLA, 1)];
    for (field_percent, fields) in [(0, false), (PERCENT, true)] {
        let tier = Profile {
            field_percent,
            ..EASY
        };
        for at in 0..DEAL_TRIES {
            let mut rng = Rng::new(&format!("field-percent-{at}"), 0);
            let dealt = deal(&pool, &tier, GoalFamily::Mirror, &mut rng, "field-percent").expect("a deal");
            let side = &dealt.position.p1;
            let hand = side.hand.as_ref().map_or(0, Vec::len) - dealt.distractors as usize;
            let field = side.field.as_ref().map_or(0, Vec::len);
            assert_eq!(
                (hand > 0, field > 0),
                (!fields, fields),
                "{field_percent}: {hand} in hand, {field} on the field"
            );
        }
    }
}

/// R8354001: over seeds that roll each slack, the goal's number is the optimum less the slack: `most` more the
/// solver's hero is healed, and one more than the `most` the enemy's turn takes from it. A best line one point over
/// nothing is a goal, and one of nothing is none.
#[test]
fn r8354001_each_goals_number_is_the_optimum_less_its_slack() {
    jackioh_cards::register_all();
    let start = 20;
    let unit = |def: &str, attack: i32| json!([{ "def": def, "lane": 1, "statsOverride": { "attack": attack, "health": 9 } }]);
    let position =
        |own: serde_json::Value, enemy: serde_json::Value| -> jackioh_engine::position::GamePosition {
            serde_json::from_value(json!({
                "seed": "goal-number", "turn": 9, "active": "p1",
                "p1": { "field": own, "health": start },
                "p2": { "field": enemy, "health": start },
            }))
            .expect("a position")
        };
    let mut slacks = std::collections::BTreeSet::new();
    for at in 0..12 {
        let stream = format!("slack-{at}");
        let slack = slack(&mut Rng::new(&stream, 0));
        slacks.insert(slack);
        let goal = |family: GoalFamily, own: serde_json::Value, enemy: serde_json::Value| {
            let mut spent = Spent { nodes: 0 };
            set_goal(
                position(own, enemy),
                family,
                &mut Rng::new(&stream, 0),
                &mut spent,
            )
        };
        for most in [1, 4] {
            let (healed, _) =
                goal(GoalFamily::ReachHealth, unit(NURSE_CLEAVER, most), json!([])).expect("a goal");
            let n = (start + most - slack).max(start + 1);
            assert_eq!(healed, Goal::ReachHealth { n }, "{most} healed, slack {slack}");
            let (_, set) = goal(GoalFamily::Survive, json!([]), unit(VANILLA, most)).expect("a goal");
            assert_eq!(
                set.p1.health,
                Some(most + 1 + slack),
                "{most} taken, slack {slack}"
            );
        }
        for (family, own, enemy) in [
            (GoalFamily::ReachHealth, unit(NURSE_CLEAVER, 0), json!([])),
            (GoalFamily::Survive, json!([]), unit(VANILLA, 0)),
        ] {
            assert!(
                goal(family, own, enemy).is_err(),
                "{family:?}: nothing to ask for"
            );
        }
    }
    assert_eq!(slacks, (0..=EASY_GOAL_SLACK).collect());
}

/// R8354006: Fireball and Pyro Blast are both needed for 16, and either order wins: one answer, one solution.
#[test]
fn r8354006_two_orders_of_one_answer_are_one_solution() {
    let both = lethal(
        "r8354006",
        json!({ "hand": [FIREBALL, PYRO_BLAST], "mana": 5 }),
        16,
    );
    let report = solve_puzzle(&both, SOLVER_NODES_EASY).expect("the position builds");
    assert!(report.finished, "{report:?}");
    let goal = report.goal.expect("a goal report");
    assert_eq!((goal.solutions.len(), goal.more), (1, false), "{goal:?}");
    let order = goal.order_share.expect("an order share");
    assert_eq!(order.won, order.tried, "every order of the two spells wins");
    // Two 4/4s each kill a 1/1, two cards, and a 4/4 is played, in two orders: the graveyards and the records
    // differ in order only. One 1/1 left standing is another end state.
    let small = json!({ "attack": 1, "health": 1 });
    let position: jackioh_engine::position::GamePosition = serde_json::from_value(json!({
        "seed": "r8354006-order", "turn": 9, "active": "p1",
        "p1": { "hand": [FIREBALL, PYRO_BLAST, VANILLA], "mana": 6,
                "field": [{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }] },
        "p2": { "health": 30, "field": [
            { "lane": 1, "def": VANILLA, "statsOverride": small },
            { "lane": 2, "def": ASSAULTER, "statsOverride": small },
        ] },
    }))
    .expect("a position");
    let fold_line = |bodies: &[serde_json::Value]| {
        let mut state = jackioh_engine::puzzle::build_puzzle_game(
            &position,
            jackioh_engine::puzzle::PuzzleStop::AfterSubmit,
        )
        .expect("the position builds");
        for (at, body) in bodies.iter().enumerate() {
            let body: ActionBody = serde_json::from_value(body.clone()).expect("an action");
            let action =
                jackioh_engine::wire::Action::new(body, jackioh_engine::wire::PlayerId::P1, format!("o{at}"));
            let result = jackioh_engine::reduce::reduce(&state, &action);
            assert!(result.error.is_none(), "{:?}", result.error);
            state = result.state;
        }
        end_state_key(&state)
    };
    let fireball =
        json!({ "type": "play", "instanceId": "c1", "targets": [{ "pick": "hero", "player": "p2" }] });
    let pyro = json!({ "type": "play", "instanceId": "c2", "targets": [{ "pick": "hero", "player": "p2" }] });
    let vanilla = json!({ "type": "play", "instanceId": "c3", "zone": { "row": "units", "lane": 3 } });
    let first = json!({ "type": "attack", "attackerId": "c4", "targetId": "c6" });
    let second = json!({ "type": "attack", "attackerId": "c5", "targetId": "c7" });
    let face = json!({ "type": "attack", "attackerId": "c5", "targetId": "hero-p2" });
    let submit = json!({ "type": "endTurn" });
    let one = fold_line(&[
        fireball.clone(),
        pyro.clone(),
        first.clone(),
        second.clone(),
        vanilla.clone(),
        submit.clone(),
    ]);
    let other = fold_line(&[
        second,
        first.clone(),
        vanilla.clone(),
        pyro.clone(),
        fireball.clone(),
        submit.clone(),
    ]);
    assert_eq!(one, other, "two orders of one answer");
    let apart = fold_line(&[fireball, pyro, first, face, vanilla, submit]);
    assert_ne!(one, apart, "a 1/1 left standing is another end state");
}

/// R8354007: the nodes the walk's first dive takes to the cap, and some to spare.
const R8354007_BUDGET: u64 = 1_000;

/// R8354007: on `PINNED`'s catalog (#10232 took the line off the card) a 1/99 Corpse Eater may attack again
/// after each attack on a Unit, and three 0/99 walls take 297 hits, so the walk's first dive meets the judge's
/// log cap: it cuts the line there, never walks past it, and reports the search unfinished.
#[test]
fn r8354007_a_line_past_the_log_cap_is_cut() {
    let eater = json!({ "def": CORPSE_EATER, "lane": 1, "statsOverride": { "attack": 1, "health": 99 } });
    let mut looping = lethal("r8354007", json!({ "field": [eater] }), 30);
    let wall = json!({ "attack": 0, "health": 99 });
    looping.position.p2.field = serde_json::from_value(json!([
        { "def": VANILLA, "lane": 1, "statsOverride": wall },
        { "def": VANILLA, "lane": 2, "statsOverride": wall },
        { "def": VANILLA, "lane": 3, "statsOverride": wall },
    ]))
    .expect("a field");
    looping.catalog_version = PINNED.to_string();
    let report = on(PINNED, || solve_puzzle(&looping, R8354007_BUDGET)).expect("the position builds");
    assert_eq!(
        report.tree.max_depth as usize, PUZZLE_LOG_MAX_ACTIONS,
        "{report:?}"
    );
    assert!(report.truncated && !report.finished, "{report:?}");
}

#[test]
fn r8354000_the_pool_leaves_out_rule_made_craft_market_and_autopilot_cards() {
    jackioh_cards::register_all();
    let pool = puzzle_pool(registered_catalog());
    assert!(pool.len() > 100, "only {} cards in the pool", pool.len());
    for def in &pool {
        assert!(!def.token, "{} is a token", def.id);
        assert!(
            !RULE_MADE_DEF_IDS.contains(&def.id.as_str()),
            "{} is rule-made",
            def.id
        );
        for face in [&def.base, &def.radiant] {
            let text = face.text.to_lowercase();
            assert!(
                !text.contains("craft") && !text.contains("market"),
                "{}: {text}",
                def.id
            );
        }
    }
    // R1183003: a turn the AI plays would run its search at every node of the solver's.
    for piloted in ["meditativeplus-018", "stinkyscape-046", "stinkyscape-047"] {
        assert!(registered_catalog().contains_key(piloted), "PREMISE: {piloted}");
        assert!(
            pool.iter().all(|def| def.id != piloted),
            "{piloted} is in the pool"
        );
    }
    // Meditative #17 True Craft a Card and #42 CN Flea Market open prompts the solver cannot list.
    for left_out in ["meditative-017", "meditative-042"] {
        assert!(
            pool.iter().all(|def| def.id != left_out),
            "{left_out} is in the pool"
        );
    }
}

#[test]
fn r9269000_r9689000_a_tier_deals_only_its_goals_and_an_unknown_version_is_refused() {
    jackioh_cards::register_all();
    for tier in [Tier::Hard, Tier::HallOfFame] {
        for family in GoalFamily::ALL {
            if GoalFamily::LAB.contains(&family) {
                continue;
            }
            let refused = generate("s0", tier, family, catalog_version()).expect_err("refused");
            assert!(
                refused.reason.contains(&format!("no {} goal", family.name())),
                "{refused:?}"
            );
            assert_eq!(refused.candidates, 0);
        }
    }
    assert_eq!(GoalFamily::of_tier(Tier::Easy), GoalFamily::ALL);
    assert_eq!(GoalFamily::of_tier(Tier::Medium), GoalFamily::ALL);
    assert_eq!(GoalFamily::of_tier(Tier::Hard), GoalFamily::LAB);
    let refused =
        generate("s0", Tier::Easy, GoalFamily::Lethal, "v0.0.0-never-shipped").expect_err("refused");
    assert!(refused.reason.contains("v0.0.0-never-shipped"), "{refused:?}");
    assert_eq!(refused.nodes, 0);
}

#[test]
fn r8354000_goal_families_name_their_goals() {
    for family in GoalFamily::ALL {
        let goal = match family {
            GoalFamily::Lethal => Goal::Lethal,
            GoalFamily::Mirror => Goal::Mirror,
            GoalFamily::ClearBoard => Goal::ClearBoard,
            GoalFamily::ClearAll => Goal::ClearAll,
            GoalFamily::Survive => Goal::Survive,
            GoalFamily::ReachHealth => Goal::ReachHealth { n: 1 },
            GoalFamily::Win => Goal::Win,
        };
        assert_eq!(GoalFamily::of(goal), family);
        assert_eq!(
            serde_json::to_value(family).expect("serializes"),
            json!(family.name())
        );
    }
}

#[test]
fn r8354004_puzzle_day_seed_names_the_day_and_tier_and_refuses_bad_dates() {
    assert_eq!(
        puzzle_day_seed("2026-12-19", Tier::Easy).as_deref(),
        Ok("puzzle-2026-12-19-easy")
    );
    assert_eq!(
        puzzle_day_seed("2028-02-29", Tier::Medium).as_deref(),
        Ok("puzzle-2028-02-29-medium")
    );
    assert_eq!(
        puzzle_day_seed("2026-01-31", Tier::Hard).as_deref(),
        Ok("puzzle-2026-01-31-hard")
    );
    for bad in [
        "2026-02-29",
        "2026-13-01",
        "2026-00-10",
        "2026-1-01",
        "20261219",
        "2026-12-32",
        "",
    ] {
        let refused = puzzle_day_seed(bad, Tier::Easy).expect_err(bad);
        assert_eq!(
            Err(refused),
            crate::assault_day_seed(bad),
            "{bad}: refused as the Assault's day is"
        );
    }
    assert!(puzzle_day_seed("2026-12-19", Tier::HallOfFame).is_err());
}

#[test]
fn r8354004_puzzle_rush_seed() {
    assert_eq!(puzzle_rush_seed("run-7", 0), "puzzle-rush-run-7-0");
    assert_eq!(puzzle_rush_seed("run-7", 12), "puzzle-rush-run-7-12");
    assert_ne!(puzzle_rush_seed("run-7", 1), puzzle_rush_seed("run-71", 1));
}

/// R8354005: five ready 4/4s against a 20-health hero: every winning line attacks with all five, and the game
/// ends inside whichever attack lands last. Settled, those end states are one.
#[test]
fn r8354005_the_last_hit_does_not_split_a_solution() {
    jackioh_cards::register_all();
    let vanilla = "core-008";
    let puzzle = Puzzle {
        id: "r8354005".to_string(),
        catalog_version: catalog_version().to_string(),
        generator_version: PUZZLE_GENERATOR_VERSION,
        policy_version: PuzzlePolicy::V1,
        tier: Tier::Medium,
        goal: Goal::Lethal,
        position: serde_json::from_value(json!({
            "seed": "r8354005", "turn": 9, "active": "p1",
            "p1": { "field": [vanilla, vanilla, vanilla, vanilla, vanilla] },
            "p2": { "health": 20 },
        }))
        .expect("a position"),
        rating: 1000,
        solution: None,
    };
    let report = solve_puzzle(&puzzle, SOLVER_NODES_EASY).expect("the position builds");
    assert!(report.finished, "{report:?}");
    let goal = report.goal.expect("a goal report");
    assert_eq!(goal.solutions.len(), 1, "{goal:?}");
    assert!(!goal.more);
    let line = goal.line.expect("a winning line");
    assert_eq!(
        line.iter()
            .filter(|action| matches!(action.body, ActionBody::Attack { .. }))
            .count(),
        5
    );
}

/// R8354000: each tier's acceptance over a wider sweep of seeds, with what they spent.
#[test]
#[ignore = "daily: every tier's goal families over DAILY_SWEEP_SEEDS; r8354000_r8354001_r8354003_each_easy_goal_generates_a_judged_puzzle_and_the_sweep_is_pinned and Medium's and Hard's like it keep the generator's rules per pull request"]
fn daily_generator_acceptance_rates() {
    jackioh_cards::register_all();
    for tier in [Tier::Easy, Tier::Medium, Tier::Hard] {
        let (mut kept, mut tried, mut candidates, mut nodes) = (0u32, 0u32, 0u32, 0u64);
        for seed in DAILY_SWEEP_SEEDS {
            for &family in GoalFamily::of_tier(tier) {
                tried += 1;
                match generate(seed, tier, family, catalog_version()) {
                    Ok(generated) => {
                        assert_judged(&generated, family, catalog_version());
                        kept += 1;
                        candidates += generated.candidates;
                        nodes += generated.nodes;
                        assert!(
                            generated.nodes <= most_nodes(tier, family),
                            "{seed}: {}",
                            generated.nodes
                        );
                    }
                    Err(refused) => {
                        println!(
                            "[puzzle-gen] {tier:?} {seed} {}: refused: {}",
                            family.name(),
                            refused.reason
                        );
                        candidates += refused.candidates;
                        nodes += refused.nodes;
                        assert!(
                            refused.nodes <= most_nodes(tier, family),
                            "{seed}: {}",
                            refused.nodes
                        );
                    }
                }
            }
        }
        let rate = kept * 100 / tried;
        println!(
            "[puzzle-gen] {tier:?}: {kept} of {tried} seeds kept ({rate}%), {candidates} candidates, {nodes} nodes"
        );
        assert!(
            rate >= GENERATOR_MIN_ACCEPT_RATE,
            "{tier:?} kept {rate}% of its seeds"
        );
    }
}

/// Stinkyscape++ #39, a Terminus Unit: its Death wins the game when nothing else of its controller's is left.
const CODA_AETERNA: &str = "stinkyscapeplusplus-039";

/// PB #4 and PB #16.
const MANA_KEY: &str = "puzzlebox-004";
const THE_PUZZLE_BOX: &str = "puzzlebox-016";

/// The Puzzle Box cards in `made`'s position.
fn boxed(made: &Generated) -> Vec<String> {
    let position = serde_json::to_string(&made.puzzle.position).expect("serializes");
    registered_catalog()
        .values()
        .filter(|def| def.set == SetName::PuzzleBox && position.contains(&format!("\"{}\"", def.id)))
        .map(|def| def.id.clone())
        .collect()
}

/// Whether any line still wins once the Mana Key leaves the hand.
fn wins_without_the_key(made: &Generated) -> bool {
    let mut puzzle = serde_json::to_value(&made.puzzle).expect("serializes");
    let hand = puzzle["position"]["p1"]["hand"].as_array_mut().expect("a hand");
    let held = hand.len();
    hand.retain(|card| !card.to_string().contains(MANA_KEY));
    assert_eq!(hand.len() + 1, held, "one Mana Key");
    let puzzle: Puzzle = serde_json::from_value(puzzle).expect("a puzzle");
    let report = solve_bounded(
        &puzzle.position,
        puzzle.goal,
        puzzle.policy_version,
        SOLVER_SOLUTION_CAP,
        SOLVER_NODES_MEDIUM,
    )
    .expect("the position builds");
    assert!(report.finished, "{report:?}");
    report.goal.is_some_and(|goal| !goal.solutions.is_empty())
}

#[test]
fn r8363005_an_easy_deal_from_the_pool_holds_no_puzzle_box_card() {
    for (family, seed) in EASY_SEEDS {
        if GoalFamily::LAB.contains(&family) {
            continue;
        }
        assert_eq!(boxed(&generated(Tier::Easy, family, seed)), Vec::<String>::new());
    }
}

#[test]
fn r8364006_a_medium_win_puzzle_breaks_the_puzzle_box() {
    jackioh_cards::register_all();
    let made = generate("s7", Tier::Medium, GoalFamily::Win, PINNED).expect("a Medium puzzle");
    assert_judged(&made, GoalFamily::Win, PINNED);
    assert_eq!(boxed(&made), [MANA_KEY, THE_PUZZLE_BOX]);
    assert!(!wins_without_the_key(&made));
}

#[test]
#[ignore = "daily: an Extreme board takes a minute to deal; the Hard sweep beside it holds the lab's promises per pull request"]
fn r8365000_an_extreme_deal_is_longer_than_hard() {
    jackioh_cards::register_all();
    let made = generate(
        EXTREME_SEED,
        Tier::HallOfFame,
        GoalFamily::Lethal,
        catalog_version(),
    )
    .expect("a puzzle");
    assert_judged(&made, GoalFamily::Lethal, catalog_version());
    const { assert!(EXTREME_LAB.target.moves > HARD_LAB.target.moves) };
    assert!(made.puzzle.rating >= PUZZLE_BAND_HARD.1, "{}", made.puzzle.rating);
}

/// The seeds each lab goal of a tier has in the daily sweep of what cards its puzzles hold.
const DAILY_SHARE_SEEDS: [(Tier, usize); 3] = [(Tier::Easy, 30), (Tier::Medium, 12), (Tier::Hard, 3)];

/// R9983013: no card is in more than `PUZZLE_LAB_SHARE_MAX` percent of a sweep's puzzles.
#[test]
#[ignore = "daily: a puzzle takes seconds to deal, and a sweep needs a hundred; r9983013_no_card_is_in_more_than_a_third_of_a_quick_sweep holds quick ones per pull request"]
fn r9983013_no_card_is_in_more_than_a_third_of_the_puzzles() {
    jackioh_cards::register_all();
    let (mut puzzles, mut held) = (0, BTreeMap::new());
    for (tier, seeds) in DAILY_SHARE_SEEDS {
        for family in GoalFamily::LAB.into_iter().filter(|family| by_lab(tier, *family)) {
            for at in 0..seeds {
                let Ok(made) = generate(&format!("share-{at}"), tier, family, catalog_version()) else {
                    continue;
                };
                puzzles += 1;
                let position = serde_json::to_string(&made.puzzle.position).expect("serializes");
                for id in PUZZLE_LAB_CARDS {
                    if position.contains(&format!("\"{id}\"")) {
                        *held.entry(id).or_insert(0) += 1;
                    }
                }
            }
        }
    }
    let most = held.iter().max_by_key(|(_, count)| **count).expect("a card");
    println!(
        "[puzzle-gen] {puzzles} puzzles, {} cards, the most met {most:?}",
        held.len()
    );
    assert!(
        most.1 * PERCENT as usize <= PUZZLE_LAB_SHARE_MAX * puzzles,
        "{most:?} of {puzzles}"
    );
}

/// R9983015: the solver holds Coda Aeterna, and what is left of the turn is to have nothing but it to lose.
#[test]
fn r9983015_a_hard_win_puzzle_is_won_by_coda_aeterna() {
    let (family, seed) = HARD_SEEDS[3];
    assert_eq!(family, GoalFamily::Win);
    let made = generated(Tier::Hard, family, seed);
    assert_judged(&made, family, PINNED);
    let hand = serde_json::to_string(&made.puzzle.position.p1.hand).expect("serializes");
    assert!(hand.contains(CODA_AETERNA), "{hand}");
    assert!(matches!(made.proof, Proof::Lab { .. }));
    let mut without = made.puzzle.clone();
    let hand = without.position.p1.hand.as_mut().expect("a hand");
    hand.retain(|card| {
        !serde_json::to_string(card)
            .expect("serializes")
            .contains(CODA_AETERNA)
    });
    assert_eq!(
        on(PINNED, || answer_of(
            &without.position,
            Goal::Win,
            HARD_LAB.size.proof
        )),
        None
    );
}

/// R9689004: the lab stands a Unit on its boards only when its text can act there, and holds the others in hand,
/// where theirs does.
#[test]
fn r9689004_no_unit_of_the_lab_has_idle_text() {
    jackioh_cards::register_all();
    let kit = Kit::new().expect("the kit reads the catalog");
    let mut held = 0;
    for (_, piece) in kit
        .all()
        .filter(|(_, piece)| PUZZLE_LAB_CARDS.contains(&piece.id))
    {
        let def = find_def(None, piece.id).expect("a catalog card");
        if def.type_ == CardType::Unit {
            assert_eq!(piece.stands(), acts_where_it_stands(def), "{}", def.name);
            assert!(
                piece.stands() || piece.held() && acts_when_played(def),
                "{}",
                def.name
            );
            held += usize::from(!piece.stands());
        }
    }
    assert!(held > 0, "a Cry is held");
}
