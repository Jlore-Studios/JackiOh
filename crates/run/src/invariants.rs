//! The run layer's invariant monitor (§15): every accepted step keeps these bounds and every refused action
//! leaves the state untouched. The whole-run walks (`walk_tests`) check the state side; the map fuzz test
//! (`map_fuzz_tests`) checks both on random-policy walks with illegal-action probes.

use super::*;
use crate::config::{RUN_ARTIFACT_LEVEL_MAX, RUN_DECK_MAX};

/// Every count a run holds in bounds (§15.2: no card the deck holds is dealt; §15.4: no artifact twice;
/// §15.7, §15.8; §15.10: the score terms; R2701000: the deck cap; R4067000: distinct curses). Each failure
/// names its field and has a hand-built failing state below.
pub(crate) fn check_run_invariants(state: &RunState, content: &RunContent) -> Result<(), String> {
    let max = run_max_hp(state, content);
    if matches!(state.phase, RunPhase::Dead) {
        // A lost fight leaves 0, an abandon keeps what the run had (`check_run_step` holds each to its own).
        if state.hp < 0 || state.hp > max {
            return Err(format!("walk: hp {} while dead, max {max}", state.hp));
        }
    } else if state.hp < 1 || state.hp > max {
        return Err(format!("walk: hp {} while alive, max {max}", state.hp));
    }
    if state.coins < 0 {
        return Err(format!("walk: coins {}", state.coins));
    }
    if state.tickets < 0 {
        return Err(format!("walk: tickets {}", state.tickets));
    }
    if state.deck.len() > RUN_DECK_MAX {
        return Err(format!(
            "walk: deck holds {} past {RUN_DECK_MAX}",
            state.deck.len()
        ));
    }
    for (i, card) in state.deck.iter().enumerate() {
        if state.deck[..i].iter().any(|other| other.id == card.id) {
            return Err(format!("walk: deck holds {} twice", card.id));
        }
    }
    for (i, artifact) in state.artifacts.iter().enumerate() {
        if state.artifacts[..i].iter().any(|other| other.id == artifact.id) {
            return Err(format!("walk: artifact {} twice", artifact.id));
        }
        if artifact.level < 1 || artifact.level > RUN_ARTIFACT_LEVEL_MAX {
            return Err(format!(
                "walk: artifact {} at level {}",
                artifact.id, artifact.level
            ));
        }
    }
    for (i, blessing) in state.blessings.iter().enumerate() {
        if state.blessings[..i].contains(blessing) {
            return Err(format!("walk: blessing {blessing} twice"));
        }
    }
    for (i, id) in state.curses.iter().enumerate() {
        if state.curses[..i].contains(id) {
            return Err(format!("walk: curse {id} twice"));
        }
    }
    let terms = run_score_terms(state);
    for (name, value) in [
        ("rows", terms.rows),
        ("wins", terms.wins),
        ("damage", terms.damage),
        ("healing", terms.healing),
        ("drawn", terms.drawn),
    ] {
        if value < 0 {
            return Err(format!("walk: score term {name} {value}"));
        }
    }
    Ok(())
}

/// What one accepted step must do beyond the state bounds (§15.6, §15.8): a lost fight ends the run at HP 0,
/// and an abandon changes nothing but the phase, which becomes `Dead` (the HP, deck, Coins, stats and rng
/// cursor stay as they were; the spec is silent on the HP, `tests.rs` pins it).
pub(crate) fn check_run_step(prior: &RunState, action: &RunAction, next: &RunState) -> Result<(), String> {
    match action {
        RunAction::FightOver { won: false, .. } => {
            if next.phase != RunPhase::Dead || next.hp != 0 {
                return Err(format!(
                    "walk: a lost fight left {:?} at hp {}",
                    next.phase, next.hp
                ));
            }
        }
        RunAction::Abandon => {
            let expected = RunState {
                phase: RunPhase::Dead,
                ..prior.clone()
            };
            if *next != expected {
                return Err(format!(
                    "walk: an abandon changed more than the phase (now {:?}, hp {} from {}, coins {} from {})",
                    next.phase, next.hp, prior.hp, next.coins, prior.coins
                ));
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RUN_STARTER_SIZE;

    fn started() -> (RunState, RunContent) {
        let content = run_placeholder_content();
        let setup = RunSetup {
            seed: run_daily_seed("2026-11-01", 1),
            starter: content.starter_access[..RUN_STARTER_SIZE].to_vec(),
            artifacts: vec!["temp-greedy".into()],
            curses: Vec::new(),
        };
        let state = run_create(&setup, &RunUnlocks::default(), &content).unwrap();
        (state, content)
    }

    #[test]
    fn invariants_a_curse_twice_fails() {
        let (mut state, content) = started();
        let id = content
            .curses
            .first()
            .expect("the placeholder names curses")
            .id
            .clone();
        state.curses.push(id.clone());
        state.curses.push(id.clone());
        let err = check_run_invariants(&state, &content).unwrap_err();
        assert!(err.contains(&id), "{err}");
    }

    #[test]
    fn invariants_a_negative_score_term_fails() {
        let (mut state, content) = started();
        state.stats.damage_dealt = -1;
        let err = check_run_invariants(&state, &content).unwrap_err();
        assert!(err.contains("damage"), "{err}");
    }

    fn lost_fight() -> RunAction {
        RunAction::FightOver {
            won: false,
            hp: 0,
            damage_dealt: 0,
            healing_done: 0,
            cards_drawn: 0,
            turns: 1,
        }
    }

    #[test]
    fn invariants_a_dead_run_at_any_hp_up_to_its_max_passes() {
        let (mut state, content) = started();
        state.phase = RunPhase::Dead;
        let max = run_max_hp(&state, &content);
        for hp in [0, 1, max] {
            state.hp = hp;
            check_run_invariants(&state, &content).unwrap_or_else(|e| panic!("hp {hp}: {e}"));
        }
    }

    #[test]
    fn invariants_a_dead_run_above_its_max_hp_fails() {
        let (mut state, content) = started();
        state.phase = RunPhase::Dead;
        state.hp = run_max_hp(&state, &content) + 1;
        let err = check_run_invariants(&state, &content).unwrap_err();
        assert!(err.contains("dead"), "{err}");
    }

    #[test]
    fn step_a_lost_fight_at_hp_zero_passes() {
        let (prior, _) = started();
        let next = RunState {
            phase: RunPhase::Dead,
            hp: 0,
            ..prior.clone()
        };
        check_run_step(&prior, &lost_fight(), &next).unwrap();
    }

    #[test]
    fn step_a_lost_fight_that_leaves_hp_fails() {
        let (prior, _) = started();
        let next = RunState {
            phase: RunPhase::Dead,
            hp: 3,
            ..prior.clone()
        };
        let err = check_run_step(&prior, &lost_fight(), &next).unwrap_err();
        assert!(err.contains("lost fight"), "{err}");
    }

    #[test]
    fn step_an_abandon_that_keeps_everything_but_the_phase_passes() {
        let (prior, _) = started();
        let next = RunState {
            phase: RunPhase::Dead,
            ..prior.clone()
        };
        check_run_step(&prior, &RunAction::Abandon, &next).unwrap();
    }

    #[test]
    fn step_an_abandon_that_moves_coins_fails() {
        let (prior, _) = started();
        let next = RunState {
            phase: RunPhase::Dead,
            coins: prior.coins + 1,
            ..prior.clone()
        };
        let err = check_run_step(&prior, &RunAction::Abandon, &next).unwrap_err();
        assert!(err.contains("abandon"), "{err}");
    }

    #[test]
    fn step_an_abandon_that_leaves_the_run_alive_fails() {
        let (prior, _) = started();
        let err = check_run_step(&prior, &RunAction::Abandon, &prior).unwrap_err();
        assert!(err.contains("abandon"), "{err}");
    }
}
