//! §17.5, R8354000, R8354001, R8354003, R8354004, R8354005, R8354006, R8354007: the generator on the real
//! catalog, the tier checks on hand-built candidates, its seeds, and the solver's end states and long lines.

use super::generate::{check, deals_on, past, submit_alone};
use super::*;
use crate::config::{
    EASY_GOAL_SLACK, EXTREME_NICHE_CARDS, EXTREME_SOLUTION_ACTIONS, GENERATOR_MAX_CANDIDATES,
    GENERATOR_MAX_NODES, GENERATOR_MIN_ACCEPT_RATE, GENERATOR_SEARCH_NODES, PUZZLE_BAND_HARD,
    PUZZLE_GENERATOR_VERSION, PUZZLE_LOG_MAX_ACTIONS, PUZZLE_NICHE_CARDS, SOLVER_NODES_EASY,
    SOLVER_NODES_MEDIUM, SOLVER_SOLUTION_CAP,
};
use jackioh_engine::catalog::{RULE_MADE_DEF_IDS, catalog_version, registered_catalog};
use jackioh_engine::wire::{ActionBody, SetName};
use serde_json::json;

/// Core #8, Mr. Vanilla: a 1-cost 4/4 with no text.
const VANILLA: &str = "core-008";
/// Core #92, Felinor Fiender: a 2-cost 5/7 with Stack, so niche (`PUZZLE_NICHE_KEYWORDS`).
const FIENDER: &str = "core-092";
/// Vainglorious #204, Fireball: "Deal {damage} damage." (6) for 2.
const FIREBALL: &str = "vainglorious-204";
/// Vainglorious #205, Pyro Blast: "Deal {damage} damage." (10) for 3.
const PYRO_BLAST: &str = "vainglorious-205";
/// Vainglorious #206, Crackle: "Deal {low} to {high} damage." (2 to 6) for 1, rolled.
const CRACKLE: &str = "vainglorious-206";
/// Core #89, Corpse Eater: Rush, and "After this attacks a Unit, it may attack again".
const CORPSE_EATER: &str = "core-089";

/// Infinite Assault #3, Assault Trooper: a 1-cost 3/2 with Rush. With a card of its set in the game, both sides
/// keep the log of plays and deaths (R4589000).
const ASSAULTER: &str = "infiniteassault-003";

/// R8354000: each goal family's fixed Easy seed, each kept within a few candidates.
const EASY_SEEDS: [(GoalFamily, &str); 6] = [
    (GoalFamily::Lethal, "p5"),
    (GoalFamily::Mirror, "p3"),
    (GoalFamily::ClearBoard, "p4"),
    (GoalFamily::Survive, "p4"),
    (GoalFamily::ReachHealth, "p6"),
    (GoalFamily::Win, "p2"),
];

const MEDIUM_SEEDS: [(GoalFamily, &str); 5] = [
    (GoalFamily::Lethal, "s3"),
    (GoalFamily::Mirror, "s2"),
    (GoalFamily::ClearBoard, "s0"),
    (GoalFamily::Survive, "s8"),
    (GoalFamily::ReachHealth, "s4"),
];

const HARD_SEEDS: [(GoalFamily, &str); 5] = [
    (GoalFamily::Lethal, "p8"),
    (GoalFamily::Mirror, "p4"),
    (GoalFamily::ClearBoard, "p3"),
    (GoalFamily::Survive, "p8"),
    (GoalFamily::ReachHealth, "p8"),
];

/// R8354003: FNV-1a over each `EASY_SEEDS` puzzle's JSON, and over Medium's and Hard's. A change to what a seed generates bumps
/// `PUZZLE_GENERATOR_VERSION` and re-records this together: run the test and paste the value it prints.
const EASY_SWEEP_GOLDEN: u64 = 0x14d7_f458_65fc_efac;
const MEDIUM_SWEEP_GOLDEN: u64 = 0xe50c_83e8_1fc2_5fd5;
const HARD_SWEEP_GOLDEN: u64 = 0xe835_6106_a2de_e259;

/// R767000: the catalog version the per-pull-request generation runs on, a carried version, so a card patch
/// to the build's catalog does not move the golden. When it is no longer carried, move it to a carried one
/// and re-record the golden.
const PINNED: &str = "v0.8.9e";

/// R8354000: the daily sweep's seeds, each tried for every tier's goal families: about five minutes of the leg.
const DAILY_SWEEP_SEEDS: [&str; 2] = ["d0", "d1"];

fn generated(tier: Tier, family: GoalFamily, seed: &str) -> Generated {
    jackioh_cards::register_all();
    generate(seed, tier, family, PINNED)
        .unwrap_or_else(|refused| panic!("{seed} {tier:?} {}: {refused:?}", family.name()))
}

fn families(tier: Tier) -> impl Iterator<Item = GoalFamily> {
    GoalFamily::ALL
        .into_iter()
        .filter(move |family| tier != Tier::Hard || *family != GoalFamily::Win)
}

fn fold(mut hash: u64, text: &str) -> u64 {
    for byte in text.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// R8354000: a kept puzzle's every promise: its inputs, its rating, its stored line judged, and its tier's
/// checks passed on its own report, generated on `version`.
fn assert_judged(generated: &Generated, family: GoalFamily, version: &str) {
    let puzzle = &generated.puzzle;
    assert_eq!(GoalFamily::of(puzzle.goal), family);
    assert_eq!(puzzle.generator_version, PUZZLE_GENERATOR_VERSION);
    assert_eq!(puzzle.catalog_version, version);
    let (low, high) = band(puzzle.tier);
    assert!(low <= puzzle.rating && puzzle.rating <= high, "{}", puzzle.rating);
    assert_eq!(puzzle.rating, rate(&generated.features, puzzle.tier));
    let solution = puzzle.solution.as_ref().expect("a stored solution");
    let verdict = judge(puzzle, &solution.log);
    assert!(verdict.solved, "{verdict:?}");
    assert_eq!(verdict.final_hash.as_deref(), Some(solution.final_hash.as_str()));
    assert!(generated.report.finished, "{:?}", generated.report);
    let goal = generated.report.goal.as_ref().expect("a goal report");
    assert!(!goal.solutions.is_empty() && !goal.drew_rng, "{goal:?}");
    let checked = check(puzzle.tier, &puzzle.position, puzzle.goal, &generated.report)
        .unwrap_or_else(|failed| panic!("{failed:?}"));
    assert_eq!(checked.line, solution.log);
    assert_eq!(
        checked.features.solution_actions,
        generated.features.solution_actions
    );
    assert!(
        generated.report.nodes_used <= GENERATOR_SEARCH_NODES,
        "{:?}",
        generated.report
    );
}

/// R8445003: a seed's last candidate may run its searches past the cap, no more.
const MOST_NODES: u64 = GENERATOR_MAX_NODES + SEARCHES * GENERATOR_SEARCH_NODES;
/// The searches one candidate makes: its goal's number measured, or the plan's bettered, then its goal's.
const SEARCHES: u64 = 2;

#[test]
fn r8445003_a_seed_stops_at_either_cap() {
    assert!(deals_on(0, 0, GENERATOR_MAX_NODES));
    assert!(deals_on(
        GENERATOR_MAX_CANDIDATES - 1,
        GENERATOR_MAX_NODES - 1,
        GENERATOR_MAX_NODES
    ));
    assert!(!deals_on(GENERATOR_MAX_CANDIDATES, 0, GENERATOR_MAX_NODES));
    assert!(!deals_on(0, GENERATOR_MAX_NODES, GENERATOR_MAX_NODES));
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
        if family != GoalFamily::Lethal {
            continue;
        }
        // R8354001: the enemy's health is the most any line deals less Easy's slack at most, so past the
        // slack no line is lethal.
        let puzzle = &generated.puzzle;
        let health = puzzle
            .position
            .p2
            .health
            .expect("the goal set the enemy's health");
        let mut out_of_reach = puzzle.clone();
        out_of_reach.position.p2.health = Some(health + EASY_GOAL_SLACK + 1);
        let report = solve_puzzle(&out_of_reach, SOLVER_NODES_EASY).expect("the position builds");
        assert!(report.finished, "{report:?}");
        assert!(
            report.goal.as_ref().is_some_and(|goal| goal.solutions.is_empty()),
            "a line deals more than the optimum: {report:?}"
        );
    }
    assert_eq!(hash, EASY_SWEEP_GOLDEN, "re-record: {hash:#x}");
}

/// R8354000, R8354003, R8445002: a Medium or Hard goal's fixed seed makes a puzzle `judge` solves with its stored
/// line, with one winning end state from a finished search, whose number no line betters.
fn assert_tight_sweep(tier: Tier, seeds: [(GoalFamily, &str); 5], golden: u64) {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for (family, seed) in seeds {
        let generated = generated(tier, family, seed);
        assert_eq!(generated.puzzle.tier, tier);
        assert_judged(&generated, family, PINNED);
        let goal = generated.report.goal.as_ref().expect("a goal report");
        assert_eq!((goal.solutions.len(), goal.more), (1, false), "{goal:?}");
        if let Some((goal, position)) = past(generated.puzzle.goal, &generated.puzzle.position) {
            let report = solve_bounded(&position, goal, PuzzlePolicy::V1, 0, GENERATOR_SEARCH_NODES)
                .expect("the position builds");
            assert!(report.finished && !report.outnumbered, "{report:?}");
            assert!(report.goal.is_some_and(|goal| goal.solutions.is_empty()));
        }
        hash = fold(
            hash,
            &serde_json::to_string(&generated.puzzle).expect("serializes"),
        );
    }
    assert_eq!(hash, golden, "re-record {tier:?}: {hash:#x}");
}

#[test]
fn r8354000_r8445002_each_medium_goal_generates_a_judged_puzzle_and_the_sweep_is_pinned() {
    assert_tight_sweep(Tier::Medium, MEDIUM_SEEDS, MEDIUM_SWEEP_GOLDEN);
}

#[test]
fn r8354000_r8445002_each_hard_goal_generates_a_judged_puzzle_and_the_sweep_is_pinned() {
    assert_tight_sweep(Tier::Hard, HARD_SEEDS, HARD_SWEEP_GOLDEN);
}

#[test]
fn r8354000_generation_is_deterministic_and_round_trips() {
    let first = generated(Tier::Easy, GoalFamily::Mirror, "p3");
    assert_eq!(
        generated(Tier::Easy, GoalFamily::Mirror, "p3"),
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

/// The checks `tier` fails on `puzzle` solved at `budget`, none when it passes.
fn failed(tier: Tier, puzzle: &Puzzle, budget: u64) -> Vec<&'static str> {
    let report = solve_puzzle(puzzle, budget).expect("the position builds");
    check(tier, &puzzle.position, puzzle.goal, &report)
        .err()
        .unwrap_or_default()
}

const MORE: &str = "more than one winning end state";
const RNG: &str = "a winning line draws from the Rng";
const ORDER: &str = "the line's order share is over its tier's cap";
const FEW_CARDS: &str = "the line uses too few of the solution's cards";
const SUBMIT: &str = "Submit alone reaches the goal";
const FEW_ACTIONS: &str = "the line takes too few actions";
const NO_NICHE: &str = "the line plays too few niche cards";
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
        failed(Tier::Medium, &five, SOLVER_NODES_MEDIUM),
        vec![ORDER, FEW_CARDS]
    );
    assert_eq!(failed(Tier::Easy, &five, SOLVER_NODES_EASY), Vec::<&str>::new());
    assert!(failed(Tier::Easy, &five, 1).contains(&UNFINISHED));
    // Either spell is lethal alone: two winning end states, each leaving the other spell in hand.
    let either = lethal(
        "medium-either",
        json!({ "hand": [FIREBALL, PYRO_BLAST], "mana": 3 }),
        4,
    );
    assert!(failed(Tier::Medium, &either, SOLVER_NODES_MEDIUM).contains(&MORE));
    assert!(!failed(Tier::Easy, &either, SOLVER_NODES_EASY).contains(&MORE));
    // Every roll of Crackle kills a 2-health hero, so the winning line draws from the Rng.
    let rolled = lethal("medium-rolled", json!({ "hand": [CRACKLE], "mana": 1 }), 2);
    let medium = failed(Tier::Medium, &rolled, SOLVER_NODES_MEDIUM);
    assert!(medium.contains(&RNG) && !medium.contains(&MORE), "{medium:?}");
    assert!(!failed(Tier::Hard, &rolled, SOLVER_NODES_MEDIUM).contains(&RNG));
}

/// R8367002: a goal the position already meets is no puzzle, though a line of moves meets it as well.
#[test]
fn r8367002_a_goal_submit_alone_reaches_is_dropped() {
    let mut puzzle = lethal(
        "submit-alone",
        json!({ "field": [VANILLA, VANILLA, VANILLA], "health": 20 }),
        12,
    );
    assert!(!failed(Tier::Easy, &puzzle, SOLVER_NODES_EASY).contains(&SUBMIT));
    puzzle.goal = Goal::ReachHealth { n: 20 };
    for tier in [Tier::Easy, Tier::Medium, Tier::Hard] {
        let failed = failed(tier, &puzzle, SOLVER_NODES_EASY);
        assert!(failed.contains(&SUBMIT), "{tier:?}: {failed:?}");
    }
    puzzle.goal = Goal::ReachHealth { n: 21 };
    assert_eq!(
        submit_alone(&puzzle.position, puzzle.goal),
        Ok(false),
        "one more is out of its reach"
    );
}

/// R8354000: Hard's own checks, its fewest actions and its niche card.
#[test]
fn r8354000_the_hard_checks_on_hand_built_candidates() {
    let plain = lethal(
        "hard-plain",
        json!({ "field": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA] }),
        20,
    );
    let hard = failed(Tier::Hard, &plain, SOLVER_NODES_MEDIUM);
    assert!(
        hard.contains(&FEW_ACTIONS) && hard.contains(&NO_NICHE),
        "{hard:?}"
    );
    let niche = lethal(
        "hard-niche",
        json!({ "field": [FIENDER, VANILLA, VANILLA, VANILLA, VANILLA] }),
        21,
    );
    let hard = failed(Tier::Hard, &niche, SOLVER_NODES_MEDIUM);
    assert!(
        hard.contains(&FEW_ACTIONS) && !hard.contains(&NO_NICHE),
        "{hard:?}"
    );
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

/// R8354007: a 1/99 Corpse Eater may attack again after each attack on a Unit, and three 0/99 walls take 297
/// hits, so the walk's first dive meets the judge's log cap: it cuts the line there, never walks past it, and
/// reports the search unfinished.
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
    let report = solve_puzzle(&looping, R8354007_BUDGET).expect("the position builds");
    assert_eq!(
        report.tree.max_depth as usize, PUZZLE_LOG_MAX_ACTIONS,
        "{report:?}"
    );
    assert!(report.truncated && !report.finished, "{report:?}");
}

#[test]
fn r8354000_the_pool_leaves_out_rule_made_craft_and_market_cards() {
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
    // Meditative #17 True Craft a Card and #42 CN Flea Market open prompts the solver cannot list.
    for left_out in ["meditative-017", "meditative-042"] {
        assert!(
            pool.iter().all(|def| def.id != left_out),
            "{left_out} is in the pool"
        );
    }
}

#[test]
fn r8354000_every_niche_card_is_in_the_pool() {
    jackioh_cards::register_all();
    let pool = puzzle_pool(registered_catalog());
    for id in PUZZLE_NICHE_CARDS {
        let def = pool
            .iter()
            .find(|def| def.id == id)
            .unwrap_or_else(|| panic!("{id} is not in the pool"));
        assert!(is_niche(def), "{id}");
    }
    let niche = pool.iter().filter(|def| is_niche(def)).count();
    assert!(
        niche > PUZZLE_NICHE_CARDS.len(),
        "the tags and keywords add niche cards: {niche}"
    );
    assert!(
        pool.iter().any(|def| def.id == "meditative-020" && is_niche(def)),
        "a Wincon card is niche"
    );
}

#[test]
fn r8354000_win_past_medium_and_unknown_versions_are_refused() {
    jackioh_cards::register_all();
    for tier in [Tier::Hard, Tier::HallOfFame] {
        let refused = generate("s0", tier, GoalFamily::Win, catalog_version()).expect_err("refused");
        assert!(refused.reason.contains("no Win goal"), "{refused:?}");
        assert_eq!(refused.candidates, 0);
    }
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
            for family in families(tier) {
                tried += 1;
                match generate(seed, tier, family, catalog_version()) {
                    Ok(generated) => {
                        assert_judged(&generated, family, catalog_version());
                        kept += 1;
                        candidates += generated.candidates;
                        nodes += generated.nodes;
                        assert!(generated.nodes <= MOST_NODES, "{seed}: {}", generated.nodes);
                    }
                    Err(refused) => {
                        println!(
                            "[puzzle-gen] {tier:?} {seed} {}: refused: {}",
                            family.name(),
                            refused.reason
                        );
                        candidates += refused.candidates;
                        nodes += refused.nodes;
                        assert!(refused.nodes <= MOST_NODES, "{seed}: {}", refused.nodes);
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
fn r8363005_a_hard_plan_needs_its_puzzle_box_card_and_an_easy_deal_has_none() {
    jackioh_cards::register_all();
    let made = generate("h5", Tier::Hard, GoalFamily::Lethal, PINNED).expect("a Hard puzzle");
    assert_judged(&made, GoalFamily::Lethal, PINNED);
    assert_eq!(boxed(&made), [MANA_KEY]);
    assert!(!wins_without_the_key(&made));
    for (family, seed) in EASY_SEEDS {
        assert_eq!(boxed(&generated(Tier::Easy, family, seed)), Vec::<String>::new());
    }
}

#[test]
fn r8364006_a_medium_win_puzzle_breaks_the_puzzle_box() {
    jackioh_cards::register_all();
    let made = generate("w3", Tier::Medium, GoalFamily::Win, PINNED).expect("a Medium puzzle");
    assert_judged(&made, GoalFamily::Win, PINNED);
    assert_eq!(boxed(&made), [MANA_KEY, THE_PUZZLE_BOX]);
    assert!(!wins_without_the_key(&made));
}

#[test]
fn r8365000_an_extreme_deal_is_longer_than_hard_and_uses_two_niche_cards() {
    jackioh_cards::register_all();
    let made = generate("x1", Tier::HallOfFame, GoalFamily::Lethal, PINNED).expect("an Extreme puzzle");
    assert_judged(&made, GoalFamily::Lethal, PINNED);
    assert!(made.features.solution_actions as usize >= EXTREME_SOLUTION_ACTIONS);
    assert!(
        made.features.niche_cards as usize >= EXTREME_NICHE_CARDS,
        "{:?}",
        made.features
    );
    assert!(made.puzzle.rating > PUZZLE_BAND_HARD.1, "{}", made.puzzle.rating);
}
