//! §17.5, R8354000, R8354001, R8354004, R8354005: the generator on the real catalog, its seeds, and the end
//! state of a game that ended mid-action.

use super::*;
use crate::config::{
    EASY_GOAL_SLACK, EASY_SOLUTION_CARDS, PUZZLE_GENERATOR_VERSION, PUZZLE_NICHE_CARDS, SOLVER_NODES_EASY,
};
use jackioh_engine::catalog::{RULE_MADE_DEF_IDS, catalog_version, registered_catalog};
use jackioh_engine::wire::ActionBody;
use serde_json::json;

/// R8354000: an Easy Lethal puzzle from a fixed seed (kept on its second candidate).
const EASY_LETHAL_SEED: &str = "s0";

fn easy_lethal() -> Generated {
    jackioh_cards::register_all();
    generate(
        EASY_LETHAL_SEED,
        Tier::Easy,
        GoalFamily::Lethal,
        catalog_version(),
    )
    .expect("the seed generates")
}

#[test]
fn r8354000_r8354001_a_fixed_seed_generates_a_judged_puzzle_at_the_optimum() {
    let generated = easy_lethal();
    let puzzle = &generated.puzzle;
    assert_eq!(puzzle.tier, Tier::Easy);
    assert_eq!(puzzle.goal, Goal::Lethal);
    assert_eq!(puzzle.generator_version, PUZZLE_GENERATOR_VERSION);
    assert_eq!(puzzle.catalog_version, catalog_version());
    assert!(band(Tier::Easy).0 <= puzzle.rating && puzzle.rating <= band(Tier::Easy).1);
    assert_eq!(puzzle.rating, rate(&generated.features, Tier::Easy));
    let solution = puzzle.solution.as_ref().expect("a stored solution");
    let verdict = judge(puzzle, &solution.log);
    assert!(verdict.solved, "{verdict:?}");
    assert_eq!(verdict.final_hash.as_deref(), Some(solution.final_hash.as_str()));
    // R8354000: Easy's checks: a finished search, no winning line drawing from the Rng, its dealt cards used.
    assert!(generated.report.finished, "{:?}", generated.report);
    let goal = generated.report.goal.as_ref().expect("a goal report");
    assert!(!goal.solutions.is_empty() && !goal.drew_rng, "{goal:?}");
    let hand = puzzle.position.p1.hand.as_ref().map_or(0, Vec::len);
    let field = puzzle.position.p1.field.as_ref().map_or(0, Vec::len);
    assert!(hand + field >= EASY_SOLUTION_CARDS.0, "{:?}", puzzle.position);
    // R8354001: the enemy's health is the most any line deals less Easy's slack at most, so past the slack no
    // line is lethal.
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

#[test]
fn r8354000_generation_is_deterministic_and_round_trips() {
    let first = easy_lethal();
    assert_eq!(easy_lethal(), first, "the same inputs generate the same puzzle");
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
fn r8354000_hall_of_fame_and_unknown_versions_are_refused() {
    jackioh_cards::register_all();
    let refused =
        generate("s0", Tier::HallOfFame, GoalFamily::Lethal, catalog_version()).expect_err("refused");
    assert!(refused.reason.contains("Hall of Fame"), "{refused:?}");
    assert_eq!(refused.candidates, 0);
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
