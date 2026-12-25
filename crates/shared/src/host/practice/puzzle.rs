//! R8355000–R8355002: a puzzle as the practice machine plays it. Its game is built from the puzzle's
//! position under the puzzle's catalog version (R767000), never dealt; undo and reset fold the position
//! again; the report is the judge's verdict (R8352004). `host.rs` only branches here.

use std::panic::{AssertUnwindSafe, catch_unwind};

use jackioh_engine::{
    Action, ActionBody, CreateGameOptions, GameState, ShippedCatalog, catalog_for, with_shipped,
};
use jackioh_run::puzzle::{Puzzle, Verdict, judge};

use super::types::PracticeConfig;

/// R8355000: the catalog a puzzle config plays under in `build` (`None`, the build's own), or why it
/// cannot start: a puzzle mixed with another mode, or a version this build does not carry.
pub(super) fn catalog_at_start(
    config: &PracticeConfig,
    puzzle: &Puzzle,
    build: &str,
) -> Result<Option<&'static ShippedCatalog>, String> {
    if config.is_lesson()
        || config.is_run()
        || config.is_assault()
        || config.is_sandbox()
        || config.is_earning()
        || config.daily_deal.is_some()
    {
        return Err(
            "a puzzle is a mode of its own: no lesson, fight, sandbox, seed or deal rides it".to_string(),
        );
    }
    catalog_for(&puzzle.catalog_version, build).map_err(|refusal| {
        format!(
            "this build cannot play catalog version {} ({refusal})",
            puzzle.catalog_version
        )
    })
}

/// R8355000: the config the host keeps: the solver is the position's active player and the solution is
/// dropped, so the host's JSON never carries it.
pub(super) fn kept_config(config: &PracticeConfig, puzzle: &Puzzle) -> PracticeConfig {
    let mut kept = config.clone();
    kept.human_seat = puzzle.position.active;
    kept.puzzle = Some(Puzzle {
        solution: None,
        ..puzzle.clone()
    });
    kept
}

/// What the host keeps as its options: nothing is dealt, so only the seed is the position's.
pub(super) fn placeholder_options(puzzle: &Puzzle) -> CreateGameOptions {
    CreateGameOptions {
        seed: puzzle.position.seed.clone(),
        ..CreateGameOptions::default()
    }
}

/// The carried catalog a puzzle host's `catalog` names, if any.
pub(super) fn shipped_of(config: &PracticeConfig, catalog: &str) -> Option<&'static ShippedCatalog> {
    config
        .puzzle
        .as_ref()
        .and_then(|_| jackioh_engine::shipped_catalog(catalog))
}

/// `run` under `shipped`, or as it stands when there is none (a caller's own pin is left alone).
pub(super) fn under<T>(shipped: Option<&'static ShippedCatalog>, run: impl FnOnce() -> T) -> T {
    match shipped {
        Some(_) => with_shipped(shipped, run),
        None => run(),
    }
}

/// R8355001: the position built and `log` folded, each action accepted. `Err` is why not.
pub(super) fn refold(puzzle: &Puzzle, log: &[Action]) -> Result<GameState, String> {
    let built = catch_unwind(AssertUnwindSafe(|| {
        jackioh_engine::puzzle::build_puzzle_game(&puzzle.position, puzzle.stop())
    }))
    .map_err(|payload| jackioh_ai::panic_message(&*payload))?;
    let mut state = built.map_err(|why| format!("the puzzle's position is refused: {why}"))?;
    for action in log {
        let result = catch_unwind(AssertUnwindSafe(|| jackioh_engine::reduce(&state, action)))
            .map_err(|payload| jackioh_ai::panic_message(&*payload))?;
        if let Some(error) = result.error {
            return Err(format!("{} no longer folds: {error}", action.nonce));
        }
        state = result.state;
    }
    Ok(state)
}

/// R9269002: whether Submit after `log` solves the puzzle, by the judge. An empty log is the opening, which
/// never says so.
pub(super) fn submit_solves(puzzle: &Puzzle, log: &[Action]) -> bool {
    let Some(last) = log.last() else {
        return false;
    };
    // Only asked, never played, so its nonce need only be one the log does not hold.
    let mut submit = last.clone();
    submit.body = ActionBody::EndTurn;
    submit.nonce.push_str("-submit");
    let mut log = log.to_vec();
    log.push(submit);
    verdict(puzzle, &log).solved
}

/// R8355002: the judge's verdict on `log`. The judge picks the puzzle's catalog itself, against the
/// build's, so it runs outside any pin.
pub(super) fn verdict(puzzle: &Puzzle, log: &[Action]) -> Verdict {
    with_shipped(None, || judge(puzzle, log))
}
