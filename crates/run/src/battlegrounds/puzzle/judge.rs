//! R9971002: Submit. The log is played, the shop closes and the two warbands fight once for each of the puzzle's seeds.

use jackioh_engine::wire::Winner;
use serde::{Deserialize, Serialize};

use super::super::combat::{CombatInput, CombatResult, run_combat};
use super::super::fights::{numbers_of, parts_of};
use super::super::{BgAction, BgContent, BgDamageParts, BgSeat};
use super::{BgPuzzle, BgPuzzleGoal, ENEMY, SOLVER, Turn, judged_under};

/// The judge's answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgPuzzleVerdict {
    /// Whether every fight met the goal.
    pub solved: bool,
    /// A sentence the player can read.
    pub reason: String,
    pub fights: usize,
    /// The fights that met it.
    pub met: usize,
    /// The seed of the first that did not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub missed: Option<String>,
    /// A fight to watch (`replay_combat`), the solver its p1: the one `missed` names, else the first.
    pub watch: CombatInput,
}

/// Whether `log` solves `puzzle`. An error is no verdict: what `bg_puzzle_turn` refuses, or a warband the engine will
/// not start.
pub fn bg_puzzle_judge(
    puzzle: &BgPuzzle,
    log: &[BgAction],
    content: &BgContent,
) -> Result<BgPuzzleVerdict, String> {
    judged_under(puzzle, content, || {
        let mut turn = Turn::open(puzzle, content)?;
        turn.play(log)?;
        turn.step(|table| {
            table.close_shop(SOLVER);
            Ok(())
        })?;
        turn.fight(puzzle, broken(puzzle, &turn.state.seats[SOLVER]))
    })
}

/// What the turn did that the goal forbids.
fn broken(puzzle: &BgPuzzle, own: &BgSeat) -> Option<&'static str> {
    let BgPuzzleGoal::WinWithout { tier_up, refresh } = puzzle.goal else {
        return None;
    };
    if tier_up && own.tier > puzzle.position.solver.tier {
        Some("Your tavern went up a tier, and this puzzle is to be won without.")
    } else if refresh && own.counts.refreshes > 0 {
        Some("You refreshed the shop, and this puzzle is to be won without.")
    } else {
        None
    }
}

impl Turn<'_> {
    fn fight(&self, puzzle: &BgPuzzle, broken: Option<&str>) -> Result<BgPuzzleVerdict, String> {
        let mut input = self.fielded();
        let mut met = 0;
        let mut missed = None;
        for seed in &puzzle.seeds {
            input.seed.clone_from(seed);
            let result = run_combat(&input)?;
            if broken.is_none() && self.meets(puzzle.goal, &result) {
                met += 1;
            } else if missed.is_none() {
                missed = Some(seed.clone());
            }
        }
        let fights = puzzle.seeds.len();
        input.seed = missed.clone().unwrap_or_else(|| puzzle.seeds[0].clone());
        Ok(BgPuzzleVerdict {
            solved: met == fights,
            reason: broken.map_or_else(
                || format!("{met} of {fights} fights met the goal."),
                str::to_string,
            ),
            fights,
            met,
            missed,
            watch: input,
        })
    }

    /// The two warbands as they stand, but for the seed.
    pub(super) fn fielded(&self) -> CombatInput {
        let [ours, theirs] = [SOLVER, ENEMY].map(|seat| {
            let fielded = self.state.seats[seat].fielded.clone();
            fielded.unwrap_or_default().warband
        });
        CombatInput {
            seed: String::new(),
            numbers: numbers_of(self.content, [&ours, &theirs]),
            p1: ours,
            p2: theirs,
        }
    }

    fn meets(&self, goal: BgPuzzleGoal, result: &CombatResult) -> bool {
        let won = result.winner == Winner::P1;
        match goal {
            BgPuzzleGoal::Win | BgPuzzleGoal::WinWithout { .. } => won,
            BgPuzzleGoal::WinWith { units } => won && result.survivors.p1.len() >= units,
            BgPuzzleGoal::Survive => result.winner != Winner::P2 || self.lives_through(result),
        }
    }

    /// Whether the solver's hero has Health left after a fight it lost.
    fn lives_through(&self, result: &CombatResult) -> bool {
        let (state, tier) = (&self.state, self.state.seats[ENEMY].tier);
        let parts = parts_of(self.content, result, tier, state.round, state.seats.len());
        let damage = parts.as_ref().map_or(0, BgDamageParts::damage);
        state.seats[SOLVER].after(damage).health > 0
    }
}
