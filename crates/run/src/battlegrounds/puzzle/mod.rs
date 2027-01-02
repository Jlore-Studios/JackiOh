//! Battlegrounds puzzles (§18.15): one shop turn from a written position, then its fight over a fixed list of seeds,
//! judged by a goal. The turn is the mode's own (`Table`), with everything it would draw written down (`Fixed`).

mod generate;
mod hall;
mod judge;
mod lessons;
mod luck;
mod position;
mod solve;

#[cfg(test)]
mod generate_tests;
#[cfg(test)]
mod hall_tests;
#[cfg(test)]
mod solve_tests;

use std::collections::VecDeque;

use jackioh_engine::catalog::catalog_version;
use jackioh_engine::replay::fnv1a32_utf16;
use jackioh_engine::wire::Keyword;
use serde::{Deserialize, Serialize};

pub use generate::{BgGenerated, BgPuzzleProof, BgPuzzleRefused, bg_puzzle_generate};
pub use hall::{BgHallIdea, BgHallPuzzle, bg_hall_of_fame};
pub use judge::{BgPuzzleVerdict, bg_puzzle_judge};
pub use lessons::{BgLessonKind, BgPuzzleLesson, bg_puzzle_told};
pub use solve::{BgSolveAnswer, BgSolveBudget, BgSolveEnd, BgSolveReport, bg_puzzle_solve};

use super::combat::CombatInput;
use super::rules::Table;
use super::shop::refresh_price;
use super::{
    BgAction, BgContent, BgOwnView, BgPair, BgPhase, BgSeat, BgShopView, BgState, BgView, bg_content_version,
    bg_view, is_zero,
};
use crate::config::{BG_ACTIONS_MAX, BG_BACKROW_UNITS, BG_LANES, BG_PUZZLE_FIGHTS};
use crate::puzzle::under_version;

/// The solver's seat, always the combat's p1, and the enemy's.
pub(super) const SOLVER: usize = 0;
const ENEMY: usize = 1;

/// What a puzzle was made under (R9971003).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgPuzzleVersion {
    pub catalog: String,
    /// `bg_content_version`.
    pub content: String,
}

/// A card a side has.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgPuzzleCard {
    /// Its content entry's id.
    pub id: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub radiant: bool,
    /// Attack and Health gained, over its face's.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub attack: i32,
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub health: i32,
    /// Keywords gained.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Keyword>>", optional))]
    pub keywords: Vec<Keyword>,
    /// In hand, a fused copy still to be played: the tier of the find it gives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub find_tier: Option<i32>,
}

/// A Unit a shop shows, with what that shop gives it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgPuzzleOffer {
    pub id: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub attack: i32,
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub health: i32,
    /// What it costs less.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub less: i32,
}

/// One shop, exactly as it is shown.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgPuzzleShop {
    pub units: Vec<BgPuzzleOffer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub spell: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub backrow: Option<String>,
}

/// What playing a fused copy finds: the next listed of its tier.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgPuzzleFind {
    pub tier: i32,
    pub options: Vec<String>,
}

/// What both sides of a position have.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgPuzzleSide {
    pub tier: i32,
    pub health: i32,
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub armor: i32,
    pub hero: String,
    /// In the order they were picked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>", optional))]
    pub augments: Vec<String>,
    /// By lane, `BG_LANES` of each.
    pub board: Vec<Option<BgPuzzleCard>>,
    pub backrow: Vec<Option<BgPuzzleCard>>,
}

/// R9971000: a shop as it opens, and the enemy its warband meets. What it does not write has not happened.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgPuzzlePosition {
    pub round: i32,
    pub gold: i32,
    pub solver: BgPuzzleSide,
    pub enemy: BgPuzzleSide,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgPuzzleCard>>", optional))]
    pub hand: Vec<BgPuzzleCard>,
    pub shop: BgPuzzleShop,
    /// What each Refresh shows, in order; past the last there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgPuzzleShop>>", optional))]
    pub refreshes: Vec<BgPuzzleShop>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgPuzzleFind>>", optional))]
    pub finds: Vec<BgPuzzleFind>,
    /// What the rounds waited take off the solver's next tier.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub tier_up_less: i32,
    /// Refreshes the solver has for nothing.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub free_refreshes: i32,
    /// The solver's combats won in a row, or lost if negative, and those won in all.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub streak: i32,
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub wins: i32,
    /// Tavern spells the solver cast in the rounds before.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub spells_cast: i32,
}

/// R9971002: what the fight must come to, in every one of the puzzle's fights.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum BgPuzzleGoal {
    Win,
    /// A win with so many Units left at least, the summoned ones among them.
    WinWith {
        units: usize,
    },
    /// A win, a tie, or a loss that leaves the hero above 0 Health.
    Survive,
    /// A win without what is `true`: going up a tavern tier, refreshing.
    WinWithout {
        #[serde(default)]
        tier_up: bool,
        #[serde(default)]
        refresh: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgPuzzle {
    pub version: BgPuzzleVersion,
    pub position: BgPuzzlePosition,
    pub goal: BgPuzzleGoal,
    /// The seed of each fight it is judged by (`bg_puzzle_seeds`).
    pub seeds: Vec<String>,
}

/// The version of a puzzle made now, on `content`.
pub fn bg_puzzle_version(content: &BgContent) -> BgPuzzleVersion {
    BgPuzzleVersion {
        catalog: catalog_version().to_string(),
        content: bg_content_version(content),
    }
}

/// The `BG_PUZZLE_FIGHTS` seeds of the puzzle called `name`.
pub fn bg_puzzle_seeds(name: &str) -> Vec<String> {
    (1..=BG_PUZZLE_FIGHTS)
        .map(|fight| format!("{fight}-puzzle-{name}"))
        .collect()
}

/// R9973002: the seeds of a generated puzzle, named by its position, which its solver is shown anyway: named by the
/// generator's seed, they would let anyone who has the generator make the answer.
pub fn bg_position_seeds(position: &BgPuzzlePosition) -> Vec<String> {
    bg_puzzle_seeds(&fnv1a32_utf16(
        &serde_json::to_string(position).unwrap_or_default(),
    ))
}

/// R9971001: `puzzle`'s shop after `log`, for `bg_view` to show to seat 0; the log is empty at the start, and less its
/// last action it is Undo. An error is a puzzle this build does not take, or names the first action refused, from 0.
pub fn bg_puzzle_turn(puzzle: &BgPuzzle, log: &[BgAction], content: &BgContent) -> Result<BgState, String> {
    judged_under(puzzle, content, || {
        let mut turn = Turn::open(puzzle, content)?;
        turn.play(log)?;
        Ok(turn.state)
    })
}

/// R9974000: all that a puzzle's screen draws after a log. The solver may see the enemy whole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgPuzzleTable {
    pub view: BgView,
    /// The enemy's own side, its warband, backrow and augments.
    pub enemy: BgOwnView,
    /// The shop the next Refresh shows, whatever gold is left; absent when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub next: Option<BgShopView>,
}

/// R9974000: `puzzle`'s table after `log`; an error as `bg_puzzle_turn`'s.
pub fn bg_puzzle_table(
    puzzle: &BgPuzzle,
    log: &[BgAction],
    content: &BgContent,
) -> Result<BgPuzzleTable, String> {
    judged_under(puzzle, content, || {
        let mut turn = Turn::open(puzzle, content)?;
        turn.play(log)?;
        Ok(BgPuzzleTable {
            view: bg_view(&turn.state, content, SOLVER),
            enemy: bg_view(&turn.state, content, ENEMY).own,
            next: turn.next_shop(),
        })
    })
}

/// R9974000: `puzzle` submitted after `log`, in its combat: the one fight of the puzzle's `seed`, for `bg_view` and
/// `BgFightView::of` to show to seat 0.
pub fn bg_puzzle_fight(
    puzzle: &BgPuzzle,
    log: &[BgAction],
    seed: &str,
    content: &BgContent,
) -> Result<BgState, String> {
    judged_under(puzzle, content, || {
        if !puzzle.seeds.iter().any(|listed| listed == seed) {
            return Err("That is none of this puzzle's fights.".into());
        }
        let mut turn = Turn::open(puzzle, content)?;
        turn.play(log)?;
        turn.close()?;
        let input = CombatInput {
            seed: seed.to_string(),
            ..turn.fielded()
        };
        let pair = BgPair {
            a: SOLVER,
            b: ENEMY,
            ghost: false,
        };
        let seats = &turn.state.seats;
        let tiers = [seats[SOLVER].tier, seats[ENEMY].tier];
        let table = Table::new(&turn.state, content, turn.state.steps, "");
        let fight = table.fought(pair, tiers, input, seats.len());
        Ok(BgState {
            phase: BgPhase::Combat,
            fights: vec![fight],
            ..turn.state
        })
    })
}

/// R9971003: `run` under `puzzle`'s own catalog, refused where this build cannot answer as the one it was made on.
fn judged_under<T>(
    puzzle: &BgPuzzle,
    content: &BgContent,
    run: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let BgPuzzleVersion {
        catalog,
        content: made_on,
    } = &puzzle.version;
    if *made_on != bg_content_version(content) {
        return Err("This puzzle was made for other Battlegrounds cards than this version has.".into());
    }
    under_version(catalog, run)
        .map_err(|refusal| format!("This version cannot play a puzzle of catalog {catalog} ({refusal})."))?
}

/// What a puzzle's turn deals in place of a draw. Never part of `BgState`, which is saved and sent.
#[derive(Clone, Debug, Default)]
pub(super) struct Fixed {
    refreshes: VecDeque<BgPuzzleShop>,
    finds: Vec<BgPuzzleFind>,
}

impl Fixed {
    pub(super) fn is_dealt_out(&self) -> bool {
        self.refreshes.is_empty()
    }

    /// The next refresh.
    pub(super) fn refreshed(&mut self) -> Option<BgPuzzleShop> {
        self.refreshes.pop_front()
    }

    /// The next find of `tier`: nothing once they are out.
    pub(super) fn found(&mut self, tier: i32) -> Vec<String> {
        let next = self.finds.iter().position(|find| find.tier == tier);
        next.map_or(Vec::new(), |at| self.finds.remove(at).options)
    }
}

/// A puzzle being played: the mode's state, and what it still deals.
#[derive(Clone)]
pub(super) struct Turn<'c> {
    content: &'c BgContent,
    pub(super) state: BgState,
    fixed: Fixed,
}

impl<'c> Turn<'c> {
    /// The solver's side of it, for a search that copies it at every step. The shop goes by the same rules without the
    /// pool, which only a draw reads, and without the enemy.
    fn alone(&self) -> Turn<'c> {
        let mut turn = self.clone();
        turn.state.pool.clear();
        // Nobody's statistics: what a bot is offered is not counted.
        turn.state.seats[SOLVER].bot = Some(1);
        turn.state.seats[ENEMY] = BgSeat {
            tier: self.state.seats[ENEMY].tier,
            ..BgSeat::default()
        };
        turn
    }

    /// The turn after one step, this one left as it is.
    fn after<T>(
        &self,
        run: impl FnOnce(&mut Table<'_>) -> Result<T, String>,
    ) -> Result<(T, Turn<'c>), String> {
        let mut table = Table::new(&self.state, self.content, self.state.steps + 1, "");
        table.fixed = Some(self.fixed.clone());
        let out = run(&mut table)?;
        if table.drew() {
            return Err("That leaves something to luck, which no puzzle does.".into());
        }
        let after = Turn {
            content: self.content,
            fixed: table.fixed.take().unwrap_or_default(),
            state: table.done(),
        };
        Ok((out, after))
    }
}

impl Turn<'_> {
    pub(super) fn open<'c>(puzzle: &BgPuzzle, content: &'c BgContent) -> Result<Turn<'c>, String> {
        check_goal(puzzle.goal)?;
        check_seeds(&puzzle.seeds)?;
        Ok(Turn {
            content,
            state: position::state_of(&puzzle.position, content)?,
            fixed: Fixed {
                refreshes: puzzle.position.refreshes.clone().into(),
                finds: puzzle.position.finds.clone(),
            },
        })
    }

    /// One step by the mode's rules. Any draw in it is refused: `luck` lets in no card that makes one.
    pub(super) fn step<T>(
        &mut self,
        run: impl FnOnce(&mut Table<'_>) -> Result<T, String>,
    ) -> Result<T, String> {
        let (out, after) = self.after(run)?;
        *self = after;
        Ok(out)
    }

    /// The shop a Refresh made now would show, as if there were gold for it.
    fn next_shop(&self) -> Option<BgShopView> {
        let mut after = self.clone();
        let refreshed = after.step(|table| {
            let price = refresh_price(table.content, table.seat(SOLVER));
            let own = table.seat_mut(SOLVER);
            own.gold = own.gold.max(price);
            table.refresh(SOLVER)
        });
        refreshed.ok()?;
        let shop = bg_view(&after.state, self.content, SOLVER).own.shop;
        (!shop.closed).then_some(shop)
    }

    /// Submit's first half: the shop closes as a round's does.
    fn close(&mut self) -> Result<(), String> {
        self.step(|table| {
            table.close_shop(SOLVER);
            Ok(())
        })
    }

    fn play(&mut self, log: &[BgAction]) -> Result<(), String> {
        if log.len() > BG_ACTIONS_MAX as usize {
            return Err(format!("A puzzle takes {BG_ACTIONS_MAX} actions at most."));
        }
        for (at, action) in log.iter().enumerate() {
            let played = if is_a_move(action) {
                self.step(|table| table.act(SOLVER, action))
            } else {
                Err("That is no move in a puzzle.".into())
            };
            played.map_err(|error| format!("action {at}: {error}"))?;
        }
        Ok(())
    }
}

/// A puzzle has no next round to freeze a shop for, nobody to be Ready for, and its hero and augments are picked.
fn is_a_move(action: &BgAction) -> bool {
    match action {
        BgAction::Buy { .. }
        | BgAction::Play { .. }
        | BgAction::Sell { .. }
        | BgAction::Move { .. }
        | BgAction::Refresh { .. }
        | BgAction::TierUp { .. }
        | BgAction::HeroPower { .. }
        | BgAction::PickFind { .. } => true,
        BgAction::PickHero { .. }
        | BgAction::Freeze { .. }
        | BgAction::PickAugment { .. }
        | BgAction::SwapAugment { .. }
        | BgAction::Ready { .. }
        | BgAction::Concede => false,
    }
}

fn check_goal(goal: BgPuzzleGoal) -> Result<(), String> {
    let most = BG_LANES + BG_BACKROW_UNITS;
    match goal {
        BgPuzzleGoal::WinWith { units } if !(1..=most).contains(&units) => Err(format!(
            "A goal asks for 1 to {most} Units left: this one asks for {units}."
        )),
        BgPuzzleGoal::WinWithout {
            tier_up: false,
            refresh: false,
        } => Err("The goal forbids nothing: say what to win without.".into()),
        _ => Ok(()),
    }
}

fn check_seeds(seeds: &[String]) -> Result<(), String> {
    let mut apart: Vec<&String> = seeds.iter().collect();
    apart.sort();
    apart.dedup();
    if !(1..=BG_PUZZLE_FIGHTS).contains(&seeds.len()) || apart.len() < seeds.len() {
        return Err(format!(
            "A puzzle has 1 to {BG_PUZZLE_FIGHTS} fights, each with a seed of its own."
        ));
    }
    Ok(())
}
