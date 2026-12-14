//! The Assault's step holder (test-only): each accepted `AssaultAction` must match `assault_reduce`'s
//! transition and refusals (spec §16.6), and each `FightOver` the fight it reports. The seeded walks
//! (`walk_tests`) hold every step through it, as the run's walks hold every step through
//! `check_run_step`.

use super::*;
use crate::config::ASSAULT_LEVELS;

/// What one accepted step must do (§16.6): a fight starts only from a briefing, a `FightOver` only from
/// its fight with a non-negative turn count, adding the turns and, on a win, the fought level to `beaten`
/// before moving to the next level's briefing (or repelling the Assault at the top) while a loss ends
/// `Lost` on its level with the level unbeaten, and an abandon from a briefing or a fight changes only
/// the phase. Anything else — a wrong phase pair, any step on an ended attempt, a state from another
/// day, a negative count — is refused, as `assault_reduce` refuses it, and fails the holder when forced
/// in. A holder that checks only the phase would pass a fold that miscounts `turns` or `beaten`, so the
/// whole state is compared.
pub(crate) fn check_assault_step(
    prior: &AssaultState,
    day: &AssaultDay,
    action: &AssaultAction,
    next: &AssaultState,
) -> Result<(), String> {
    if prior.setup.date != day.date {
        return Err(format!(
            "walk: the attempt is for {}, not for {}",
            prior.setup.date, day.date
        ));
    }
    if matches!(
        prior.phase,
        AssaultPhase::Lost | AssaultPhase::Repelled | AssaultPhase::Abandoned
    ) {
        return Err("walk: the attempt is over".into());
    }
    let mut expected = prior.clone();
    match (&prior.phase, action) {
        (AssaultPhase::Briefing, AssaultAction::Fight) => {
            expected.phase = AssaultPhase::Fight;
        }
        (AssaultPhase::Fight, AssaultAction::FightOver { won, turns }) => {
            if *turns < 0 {
                return Err(format!("walk: a fight lasts no fewer than 0 turns, not {turns}"));
            }
            expected.turns = prior.turns + turns;
            if *won {
                expected.beaten.push(prior.level);
                if prior.level == ASSAULT_LEVELS {
                    expected.phase = AssaultPhase::Repelled;
                } else {
                    expected.level += 1;
                    expected.phase = AssaultPhase::Briefing;
                }
            } else {
                expected.phase = AssaultPhase::Lost;
            }
        }
        (AssaultPhase::Briefing | AssaultPhase::Fight, AssaultAction::Abandon) => {
            expected.phase = AssaultPhase::Abandoned;
        }
        _ => {
            return Err(format!("walk: no {action:?} while {:?}", prior.phase));
        }
    }
    if *next != expected {
        return Err(format!(
            "walk: {action:?} left {:?} at level {} with {} beaten and {} turns, not the held step",
            next.phase,
            next.level,
            next.beaten.len(),
            next.turns
        ));
    }
    Ok(())
}
