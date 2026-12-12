//! The run layer's invariant monitor (§15): every accepted step keeps these bounds and every refused action
//! leaves the state untouched. The whole-run walks (`walk_tests`) check the state side; the map fuzz test
//! (`map_fuzz_tests`) checks both on random-policy walks with illegal-action probes.

use super::*;
use crate::config::{
    RUN_ARTIFACT_LEVEL_MAX, RUN_COINS, RUN_DECK_MAX, RUN_REWARD_PACKS, RUN_TICKETS, RUN_WIN_MAX_HP,
};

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
/// a won fight holds the deterministic skeleton to what the fight reported (R3584000, §15.6-§15.7),
/// and an abandon changes nothing but the phase, which becomes `Dead` (the HP, deck, Coins, stats and rng
/// cursor stay as they were; the spec is silent on the HP, `tests.rs` pins it).
pub(crate) fn check_run_step(
    prior: &RunState,
    content: &RunContent,
    action: &RunAction,
    next: &RunState,
) -> Result<(), String> {
    match action {
        RunAction::FightOver { won: false, .. } => {
            if next.phase != RunPhase::Dead || next.hp != 0 {
                return Err(format!(
                    "walk: a lost fight left {:?} at hp {}",
                    next.phase, next.hp
                ));
            }
        }
        RunAction::FightOver { won: true, .. } => {
            check_won_step(prior, content, action, next)?;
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

/// A won fight's deterministic skeleton (R3584000, §15.6-§15.7): the collections and the map position are
/// untouched, the max bonus rises by `RUN_WIN_MAX_HP` with HP refilled to the new max, the win and the
/// report's counters land exactly, and the phase is a `Reward` with four packs. The rolled artifact and
/// the pack contents stay shape-only: the run rng draws them (CLAUDE.md rule 4), so pinning them would
/// flake the walks across seeds.
fn check_won_step(
    prior: &RunState,
    content: &RunContent,
    action: &RunAction,
    next: &RunState,
) -> Result<(), String> {
    let RunAction::FightOver {
        won: true,
        hp,
        damage_dealt,
        healing_done,
        cards_drawn,
        turns,
    } = action
    else {
        return Err("walk: a won fight step holds no won report".into());
    };
    let (hp, damage_dealt, healing_done, cards_drawn, turns) =
        (*hp, *damage_dealt, *healing_done, *cards_drawn, *turns);
    let kind = match run_node(prior) {
        Some(node) if node.kind.is_fight() => node.kind,
        _ => return Err("walk: a won fight stands on no fight node".into()),
    };
    if next.deck != prior.deck {
        return Err(format!(
            "walk: a won fight moved the deck ({} cards from {})",
            next.deck.len(),
            prior.deck.len()
        ));
    }
    if next.artifacts != prior.artifacts {
        return Err("walk: a won fight moved the artifacts".into());
    }
    if next.blessings != prior.blessings {
        return Err("walk: a won fight moved the blessings".into());
    }
    if next.curses != prior.curses {
        return Err("walk: a won fight moved the curses".into());
    }
    if next.map != prior.map || next.row != prior.row || next.col != prior.col {
        return Err("walk: a won fight moved the run on the map".into());
    }
    let packs = match &next.phase {
        RunPhase::Reward { packs, .. } => packs.len(),
        _ => {
            return Err(format!(
                "walk: a won fight left {:?} instead of a reward",
                next.phase
            ));
        }
    };
    if packs != RUN_REWARD_PACKS {
        return Err(format!(
            "walk: a won fight dealt {packs} packs instead of {RUN_REWARD_PACKS}"
        ));
    }
    if next.max_hp_bonus != prior.max_hp_bonus + RUN_WIN_MAX_HP {
        return Err(format!(
            "walk: a won fight left max_hp_bonus {} from {}",
            next.max_hp_bonus, prior.max_hp_bonus
        ));
    }
    let max = run_max_hp(next, content);
    if next.hp != max {
        return Err(format!(
            "walk: a won fight left hp {} off the new max {max}",
            next.hp
        ));
    }
    let (was, now) = (&prior.stats, &next.stats);
    if now.fights_won != was.fights_won + 1 {
        return Err(format!(
            "walk: a won fight counted {} wins from {}",
            now.fights_won, was.fights_won
        ));
    }
    for (name, got, had, fight) in [
        ("elites", now.elites_won, was.elites_won, RunNodeKind::Elite),
        ("ghosts", now.ghosts_won, was.ghosts_won, RunNodeKind::Ghost),
        (
            "mini-bosses",
            now.mini_bosses_won,
            was.mini_bosses_won,
            RunNodeKind::MiniBoss,
        ),
        ("bosses", now.bosses_won, was.bosses_won, RunNodeKind::Boss),
    ] {
        let want = had + i32::from(kind == fight);
        if got != want {
            return Err(format!("walk: a won fight counted {got} {name} won from {had}"));
        }
    }
    let damage_taken = (run_max_hp(prior, content) - hp.max(1)).max(0);
    for (name, got, had, delta) in [
        ("damage dealt", now.damage_dealt, was.damage_dealt, damage_dealt),
        ("healing done", now.healing_done, was.healing_done, healing_done),
        ("cards drawn", now.cards_drawn, was.cards_drawn, cards_drawn),
        ("turns", now.turns, was.turns, turns),
        ("damage taken", now.damage_taken, was.damage_taken, damage_taken),
    ] {
        if got != had + delta {
            return Err(format!(
                "walk: a won fight counted {got} {name} from {had} on a report of {delta}"
            ));
        }
    }
    let coins = RUN_COINS.of(kind)
        + passive_total(prior, content, |e| match e {
            RunEffect::CoinsPerFight { n } => Some(n),
            _ => None,
        });
    if next.coins != prior.coins + coins || now.coins_earned != was.coins_earned + coins {
        return Err(format!(
            "walk: a won fight paid {} coins from {} on a {kind:?}",
            next.coins, prior.coins
        ));
    }
    let tickets = RUN_TICKETS.of(kind)
        + passive_total(prior, content, |e| match e {
            RunEffect::TicketsPerFight { n } => Some(n),
            _ => None,
        });
    if next.tickets != prior.tickets + tickets || now.tickets_earned != was.tickets_earned + tickets {
        return Err(format!(
            "walk: a won fight paid {} tickets from {} on a {kind:?}",
            next.tickets, prior.tickets
        ));
    }
    for (name, got, had) in [
        ("healed", now.healed, was.healed),
        ("nodes visited", now.nodes_visited, was.nodes_visited),
        ("coins spent", now.coins_spent, was.coins_spent),
        ("tickets spent", now.tickets_spent, was.tickets_spent),
        ("cards kept", now.cards_kept, was.cards_kept),
        ("cards bought", now.cards_bought, was.cards_bought),
        ("cards removed", now.cards_removed, was.cards_removed),
        (
            "cards made radiant",
            now.cards_made_radiant,
            was.cards_made_radiant,
        ),
        ("cards buffed", now.cards_buffed, was.cards_buffed),
        ("packs skipped", now.packs_skipped, was.packs_skipped),
        ("artifacts taken", now.artifacts_taken, was.artifacts_taken),
        ("artifacts leveled", now.artifacts_leveled, was.artifacts_leveled),
        ("blessings taken", now.blessings_taken, was.blessings_taken),
        ("events seen", now.events_seen, was.events_seen),
        ("chests opened", now.chests_opened, was.chests_opened),
    ] {
        if got != had {
            return Err(format!("walk: a won fight moved {name} to {got} from {had}"));
        }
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
        let (prior, content) = started();
        let next = RunState {
            phase: RunPhase::Dead,
            hp: 0,
            ..prior.clone()
        };
        check_run_step(&prior, &content, &lost_fight(), &next).unwrap();
    }

    #[test]
    fn step_a_lost_fight_that_leaves_hp_fails() {
        let (prior, content) = started();
        let next = RunState {
            phase: RunPhase::Dead,
            hp: 3,
            ..prior.clone()
        };
        let err = check_run_step(&prior, &content, &lost_fight(), &next).unwrap_err();
        assert!(err.contains("lost fight"), "{err}");
    }

    /// A won fight's prior: standing on a fight node of `kind` in `Fight` phase, the way `tests.rs`
    /// builds one (`fighting_on`).
    fn won_fight_setup(kind: RunNodeKind) -> (RunState, RunContent, RunAction) {
        let (mut prior, content) = started();
        prior.map[0][0].kind = kind;
        prior.row = Some(0);
        prior.col = 0;
        prior.phase = RunPhase::Fight;
        let action = RunAction::FightOver {
            won: true,
            hp: 12,
            damage_dealt: 30,
            healing_done: 2,
            cards_drawn: 12,
            turns: 8,
        };
        (prior, content, action)
    }

    #[test]
    fn step_a_won_fight_with_any_rolled_reward_passes() {
        for kind in [
            RunNodeKind::Fight,
            RunNodeKind::Elite,
            RunNodeKind::Ghost,
            RunNodeKind::MiniBoss,
            RunNodeKind::Boss,
        ] {
            let (prior, content, action) = won_fight_setup(kind);
            let next = run_reduce(&prior, &content, &action).unwrap();
            check_run_step(&prior, &content, &action, &next).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
        }
    }

    #[test]
    fn step_a_won_fight_short_of_its_new_max_fails() {
        let (prior, content, action) = won_fight_setup(RunNodeKind::Fight);
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.hp -= 1;
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("won fight"), "{err}");
        assert!(err.contains("new max"), "{err}");
    }

    #[test]
    fn step_a_won_fight_that_double_counts_its_win_fails() {
        let (prior, content, action) = won_fight_setup(RunNodeKind::Fight);
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.stats.fights_won += 1;
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("won fight"), "{err}");
        assert!(err.contains("wins"), "{err}");
    }

    #[test]
    fn step_a_won_fight_that_moves_the_deck_fails() {
        let (prior, content, action) = won_fight_setup(RunNodeKind::Fight);
        let mut next = run_reduce(&prior, &content, &action).unwrap();
        next.deck.pop();
        let err = check_run_step(&prior, &content, &action, &next).unwrap_err();
        assert!(err.contains("won fight"), "{err}");
        assert!(err.contains("deck"), "{err}");
    }

    #[test]
    fn step_an_abandon_that_keeps_everything_but_the_phase_passes() {
        let (prior, content) = started();
        let next = RunState {
            phase: RunPhase::Dead,
            ..prior.clone()
        };
        check_run_step(&prior, &content, &RunAction::Abandon, &next).unwrap();
    }

    #[test]
    fn step_an_abandon_that_moves_coins_fails() {
        let (prior, content) = started();
        let next = RunState {
            phase: RunPhase::Dead,
            coins: prior.coins + 1,
            ..prior.clone()
        };
        let err = check_run_step(&prior, &content, &RunAction::Abandon, &next).unwrap_err();
        assert!(err.contains("abandon"), "{err}");
    }

    #[test]
    fn step_an_abandon_that_leaves_the_run_alive_fails() {
        let (prior, content) = started();
        let err = check_run_step(&prior, &content, &RunAction::Abandon, &prior).unwrap_err();
        assert!(err.contains("abandon"), "{err}");
    }
}
