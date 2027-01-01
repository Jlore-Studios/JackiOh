//! Seeded Assault attempt walks on synthetic content: random multi-level attempts that fight, abandon
//! and finish, each step held to `assault_reduce`'s transition and refusals with each attempt file folded
//! back through `assault_fold`.
//!
//! The walks report synthetic `FightOver` values: the synthetic enemy decks are fake `ia-*` ids, never
//! engine-playable. The tie to `assault_fight_report` — the exact `won` and `turns`, a Glitch-voided fight
//! staying refused — is proved by targeted tests on real replays below.
//!
//! Each walk draws its choices from the engine's `Rng` on a fixed seed per walk (CLAUDE.md rule 4), never
//! touching state the fold reads, so the accepted log still `assault_fold`s to the same end state.

use super::fight_tests::{conceded_log, fight_options, first_fight};
use super::invariants::check_assault_step;
use super::tests::{day_for, record_for, set_content, setup_for, year};
use super::*;
use crate::config::{
    ASSAULT_COMMANDER_LEVELS, ASSAULT_LEVELS, ASSAULT_UPGRADES, ASSAULT_WALK_ABANDON_PERCENT,
    ASSAULT_WALK_COVER_DAYS, ASSAULT_WALK_DAYS, ASSAULT_WALK_LOSS_PERCENT, ASSAULT_WALK_SEEDS,
    ASSAULT_WALK_TURNS_MAX,
};
use crate::fight::VOIDED_FIGHT;
use crate::fight_tests::voided_game;
use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::config::PERCENT;
use jackioh_engine::replay::ReplayInput;
use jackioh_engine::rng::Rng;
use jackioh_engine::wire::PlayerId;
use std::collections::BTreeSet;

/// One action the live phase must refuse: a `FightOver` from a briefing, a second `Fight` from a
/// fight. `turns: 0` is a legal count, so the briefing probe can only fail on the wrong-phase pair.
/// Ended phases need no probe: the walk loop stops there, and
/// `any_step_on_an_ended_attempt_is_refused` pins them.
fn illegal_action(phase: &AssaultPhase) -> AssaultAction {
    match phase {
        AssaultPhase::Briefing => AssaultAction::FightOver { won: true, turns: 0 },
        AssaultPhase::Fight => AssaultAction::Fight,
        AssaultPhase::Lost | AssaultPhase::Repelled | AssaultPhase::Abandoned => {
            unreachable!("walk: the attempt is over")
        }
    }
}

/// One walked attempt from its setup: each briefing fights on (or is abandoned) and each fight reports a
/// synthetic result (or is abandoned), every step held and the attempt file folded back to the walked end
/// state. Returns the end state and the day record the next attempt starts from.
fn walk_attempt(
    day: &AssaultDay,
    setup: &AssaultSetup,
    record: &AssaultRecord,
    rng: &mut Rng,
    tag: &str,
) -> (AssaultState, AssaultRecord) {
    let mut state =
        assault_create(setup, record, day).unwrap_or_else(|error| panic!("walk {tag}: no attempt: {error}"));
    let mut actions = Vec::new();
    let cap = 3 * usize::from(ASSAULT_LEVELS);
    while matches!(state.phase, AssaultPhase::Briefing | AssaultPhase::Fight) {
        assert!(
            actions.len() <= cap,
            "walk {tag}: past {cap} steps at {:?}",
            state.phase
        );
        let action = match state.phase {
            AssaultPhase::Briefing if rng.int(PERCENT) < ASSAULT_WALK_ABANDON_PERCENT => {
                AssaultAction::Abandon
            }
            AssaultPhase::Briefing => AssaultAction::Fight,
            AssaultPhase::Fight if rng.int(PERCENT) < ASSAULT_WALK_ABANDON_PERCENT => AssaultAction::Abandon,
            AssaultPhase::Fight => AssaultAction::FightOver {
                won: rng.int(PERCENT) >= ASSAULT_WALK_LOSS_PERCENT,
                turns: rng.int(ASSAULT_WALK_TURNS_MAX + 1),
            },
            _ => unreachable!("walk {tag}: the attempt is over"),
        };
        let prior = state;
        let probe = illegal_action(&prior.phase);
        assert!(
            assault_reduce(&prior, day, &probe).is_err(),
            "walk {tag}: illegal {probe:?} accepted at {:?}",
            prior.phase
        );
        check_assault_step(&prior, day, &probe, &prior)
            .expect_err(&format!("walk {tag}: the holder takes {probe:?}"));
        if prior.phase == AssaultPhase::Fight {
            // Matched by text: with `prior` as the next state, any step at all would fail the holder.
            let negative = AssaultAction::FightOver { won: true, turns: -1 };
            assert!(
                assault_reduce(&prior, day, &negative).is_err(),
                "walk {tag}: illegal {negative:?} accepted"
            );
            let error = check_assault_step(&prior, day, &negative, &prior)
                .expect_err(&format!("walk {tag}: the holder takes {negative:?}"));
            assert!(error.contains("fewer than 0 turns"), "walk {tag}: {error}");
        }
        state = assault_reduce(&prior, day, &action)
            .unwrap_or_else(|error| panic!("walk {tag}: the picked action fails: {error}"));
        check_assault_step(&prior, day, &action, &state)
            .unwrap_or_else(|error| panic!("walk {tag} step: {error}"));
        actions.push(action);
    }
    let file = AssaultFile {
        version: "test".into(),
        setup: setup.clone(),
        record: record.clone(),
        actions,
    };
    let folded = assault_fold(&file, day).unwrap_or_else(|error| panic!("walk {tag}: no fold: {error}"));
    assert_eq!(folded, state, "walk {tag}: the file folds back");
    let record = assault_record(record, &state);
    (state, record)
}

#[test]
fn walks_fold_random_assault_attempts_and_hold_each_step() {
    jackioh_cards::register_all();
    let content = set_content();
    let mut seen_win = false;
    let mut seen_loss = false;
    let mut seen_abandon = false;
    for date in ASSAULT_WALK_DAYS {
        let day = day_for(&content, date);
        for n in 0..ASSAULT_WALK_SEEDS {
            let mut rng = Rng::new(&format!("assault-walk-{date}-{n}"), 0);
            let mut record = record_for(date, 0);
            let mut start = 1;
            for _ in 0..2 {
                let setup = setup_for(date, record.attempts + 1, start);
                let tag = format!("{date}-{n}-{}", setup.attempt);
                let (end, folded) = walk_attempt(&day, &setup, &record, &mut rng, &tag);
                seen_win |= !end.beaten.is_empty();
                seen_loss |= end.phase == AssaultPhase::Lost;
                seen_abandon |= end.phase == AssaultPhase::Abandoned;
                start = folded.checkpoints.iter().max().copied().unwrap_or(1);
                record = folded;
            }
        }
    }
    assert!(seen_win, "no walked attempt won a fight");
    assert!(seen_loss, "no walked attempt lost a fight");
    assert!(seen_abandon, "no walked attempt abandoned");
}

/// A walk that wins every fight repels the Assault at the top: each step held, the file folded back, and
/// any step past the repel refused.
#[test]
fn a_walk_that_wins_every_fight_repels_the_assault() {
    jackioh_cards::register_all();
    let content = set_content();
    let date = ASSAULT_WALK_DAYS[0];
    let day = day_for(&content, date);
    let setup = setup_for(date, 1, 1);
    let record = record_for(date, 0);
    let mut state = assault_create(&setup, &record, &day).expect("create attempt");
    let mut actions = Vec::new();
    for level in 1..=ASSAULT_LEVELS {
        assert_eq!(state.level, level, "the walk fights every level in order");
        for action in [
            AssaultAction::Fight,
            AssaultAction::FightOver { won: true, turns: 2 },
        ] {
            let prior = state;
            state = assault_reduce(&prior, &day, &action).expect("a winning walk steps on");
            check_assault_step(&prior, &day, &action, &state)
                .unwrap_or_else(|error| panic!("repel walk step: {error}"));
            actions.push(action);
        }
    }
    assert_eq!(state.phase, AssaultPhase::Repelled);
    assert_eq!(
        state.beaten,
        (1..=ASSAULT_LEVELS).collect::<Vec<u8>>(),
        "every level is beaten"
    );
    assert_eq!(state.turns, 2 * i32::from(ASSAULT_LEVELS));
    let file = AssaultFile {
        version: "test".into(),
        setup,
        record,
        actions,
    };
    assert_eq!(assault_fold(&file, &day), Ok(state.clone()));
    for action in [
        AssaultAction::Fight,
        AssaultAction::FightOver { won: true, turns: 1 },
        AssaultAction::Abandon,
    ] {
        assert_eq!(
            assault_reduce(&state, &day, &action),
            Err("the attempt is over".to_string()),
            "{action:?} past a repel"
        );
        check_assault_step(&state, &day, &action, &state).expect_err("no step past a repel");
    }
}

/// A walk restarts from the checkpoint its first attempt reached: the record carries the checkpoint, the
/// restart starts there, and each step is held with the file folded back.
#[test]
fn a_walk_restarts_from_the_checkpoint_it_reached() {
    jackioh_cards::register_all();
    let content = set_content();
    let date = ASSAULT_WALK_DAYS[1];
    let day = day_for(&content, date);
    let record = record_for(date, 0);
    let checkpoint = ASSAULT_COMMANDER_LEVELS[0] + 1;
    let mut actions = Vec::new();
    for _ in 1..=ASSAULT_COMMANDER_LEVELS[0] {
        actions.push(AssaultAction::Fight);
        actions.push(AssaultAction::FightOver { won: true, turns: 3 });
    }
    actions.push(AssaultAction::Abandon);
    let setup = setup_for(date, 1, 1);
    let mut state = assault_create(&setup, &record, &day).expect("create attempt");
    for action in &actions {
        let prior = state;
        state = assault_reduce(&prior, &day, action).expect("the checkpoint walk steps on");
        check_assault_step(&prior, &day, action, &state)
            .unwrap_or_else(|error| panic!("checkpoint walk step: {error}"));
    }
    assert_eq!(state.phase, AssaultPhase::Abandoned);
    let folded = assault_record(&record, &state);
    assert_eq!(folded.checkpoints, vec![checkpoint]);
    let restart = setup_for(date, 2, checkpoint);
    let mut state = assault_create(&restart, &folded, &day).expect("restart at the checkpoint");
    assert_eq!((state.level, state.phase), (checkpoint, AssaultPhase::Briefing));
    let walked = vec![
        AssaultAction::Fight,
        AssaultAction::FightOver { won: true, turns: 4 },
    ];
    for action in &walked {
        let prior = state;
        state = assault_reduce(&prior, &day, action).expect("the restart steps on");
        check_assault_step(&prior, &day, action, &state)
            .unwrap_or_else(|error| panic!("restart walk step: {error}"));
    }
    assert_eq!(state.level, checkpoint + 1);
    assert!(state.beaten.contains(&checkpoint));
    let file = AssaultFile {
        version: "test".into(),
        setup: restart,
        record: folded,
        actions: walked,
    };
    assert_eq!(assault_fold(&file, &day), Ok(state));
}

/// A briefing's fight under way, on the walk's first day.
fn fighting_state() -> (AssaultDay, AssaultState) {
    jackioh_cards::register_all();
    let content = set_content();
    let date = ASSAULT_WALK_DAYS[0];
    let day = day_for(&content, date);
    let briefing =
        assault_create(&setup_for(date, 1, 1), &record_for(date, 0), &day).expect("create attempt");
    let fighting = assault_reduce(&briefing, &day, &AssaultAction::Fight).expect("start fight");
    (day, fighting)
}

#[test]
fn a_fightover_with_negative_turns_fails_the_holder() {
    let (day, fighting) = fighting_state();
    let action = AssaultAction::FightOver { won: true, turns: -1 };
    assert!(
        assault_reduce(&fighting, &day, &action).is_err(),
        "the fold refuses a negative count"
    );
    let error = check_assault_step(&fighting, &day, &action, &fighting).unwrap_err();
    assert!(error.contains("fewer than 0 turns"), "{error}");
}

#[test]
fn a_second_fight_while_fighting_fails_the_holder() {
    let (day, fighting) = fighting_state();
    assert!(
        assault_reduce(&fighting, &day, &AssaultAction::Fight).is_err(),
        "the fold refuses a second fight"
    );
    let error = check_assault_step(&fighting, &day, &AssaultAction::Fight, &fighting).unwrap_err();
    assert!(error.contains("while"), "{error}");
}

#[test]
fn any_step_on_an_ended_attempt_fails_the_holder() {
    let (day, fighting) = fighting_state();
    let lost = assault_reduce(
        &fighting,
        &day,
        &AssaultAction::FightOver { won: false, turns: 4 },
    )
    .expect("a lost fight ends the attempt");
    assert_eq!(lost.phase, AssaultPhase::Lost);
    let left = assault_reduce(&fighting, &day, &AssaultAction::Abandon).expect("abandon");
    assert_eq!(left.phase, AssaultPhase::Abandoned);
    for (tag, end) in [("lost", lost), ("abandoned", left)] {
        for action in [
            AssaultAction::Fight,
            AssaultAction::FightOver { won: true, turns: 1 },
            AssaultAction::Abandon,
        ] {
            assert_eq!(
                assault_reduce(&end, &day, &action),
                Err("the attempt is over".to_string()),
                "{tag}: {action:?}"
            );
            let error = check_assault_step(&end, &day, &action, &end).unwrap_err();
            assert!(error.contains("over"), "{tag}: {error}");
        }
    }
}

#[test]
fn a_step_from_another_day_fails_the_holder() {
    jackioh_cards::register_all();
    let content = set_content();
    let day = day_for(&content, ASSAULT_WALK_DAYS[0]);
    let other = day_for(&content, ASSAULT_WALK_DAYS[1]);
    let date = ASSAULT_WALK_DAYS[0];
    let briefing =
        assault_create(&setup_for(date, 1, 1), &record_for(date, 0), &day).expect("create attempt");
    let fighting = assault_reduce(&briefing, &day, &AssaultAction::Fight).expect("start fight");
    let action = AssaultAction::FightOver { won: true, turns: 1 };
    assert!(
        assault_reduce(&fighting, &other, &action).is_err(),
        "the fold refuses another day"
    );
    let error = check_assault_step(&fighting, &other, &action, &fighting).unwrap_err();
    assert!(error.contains("not for"), "{error}");
}

#[test]
fn a_miscounted_transition_fails_the_holder() {
    let (day, fighting) = fighting_state();
    let report = AssaultAction::FightOver { won: true, turns: 3 };
    let next = assault_reduce(&fighting, &day, &report).expect("a won fight moves on");
    check_assault_step(&fighting, &day, &report, &next).expect("the exact step passes");
    let mut off_turns = next.clone();
    off_turns.turns += 1;
    check_assault_step(&fighting, &day, &report, &off_turns).expect_err("a miscounted turn count fails");
    let mut dropped = next.clone();
    dropped.beaten.pop();
    check_assault_step(&fighting, &day, &report, &dropped).expect_err("a dropped beaten level fails");
    let mut skipped = next.clone();
    skipped.level += 1;
    check_assault_step(&fighting, &day, &report, &skipped).expect_err("a skipped level fails");
}

/// The holder takes the exact reported `FightOver`: each conceded fight's `won` and `turns` pass, while a
/// copy with either changed is no step to the walked state. The fold takes either result, so only the
/// holder ties the walked step to the fight it came from.
#[test]
fn the_holder_takes_the_reported_fightover_and_refuses_a_mutated_one() {
    let (day, fighting) = first_fight();
    let setup = assault_fight_setup(&fighting, &day).expect("a setup while fighting");
    for conceder in [PlayerId::P2, PlayerId::P1] {
        let (options, handicaps) = fight_options(&setup.human_deck, &setup.level, &setup.seed);
        let game = ReplayInput {
            seed: options.seed.clone(),
            decks: options.decks.clone(),
            log: conceded_log(&options, conceder),
            handicaps: Some(handicaps),
            deck_marks: options.deck_marks.clone(),
            ..Default::default()
        };
        let report = assault_fight_report(&game, PlayerId::P1)
            .unwrap_or_else(|error| panic!("{conceder:?} concedes: {error}"));
        let AssaultAction::FightOver { won, turns } = report else {
            panic!("a report is a FightOver");
        };
        assert_eq!(won, conceder == PlayerId::P2, "{conceder:?} concedes");
        let next = assault_reduce(&fighting, &day, &report).expect("the reported fight folds");
        check_assault_step(&fighting, &day, &report, &next)
            .unwrap_or_else(|error| panic!("{conceder:?} concedes: {error}"));
        let flipped = AssaultAction::FightOver { won: !won, turns };
        assert!(
            assault_reduce(&fighting, &day, &flipped).is_ok(),
            "the fold takes either result"
        );
        check_assault_step(&fighting, &day, &flipped, &next)
            .expect_err("a flipped result is no step to the walked state");
        let slowed = AssaultAction::FightOver {
            won,
            turns: turns + 1,
        };
        check_assault_step(&fighting, &day, &slowed, &next)
            .expect_err("a changed turn count is no step to the walked state");
    }
}

#[test]
fn a_voided_fight_reports_nothing() {
    let game = voided_game();
    assert_eq!(
        assault_fight_report(&game, PlayerId::P1),
        Err(VOIDED_FIGHT.to_string())
    );
    assert_eq!(
        assault_fight_report(&game, PlayerId::P2),
        Err(VOIDED_FIGHT.to_string())
    );
}

/// What no walked day has dealt yet: doctrine and Commander ids, and escalation-kind names (`Cards`
/// plus each upgrade kind in `ASSAULT_UPGRADES`).
#[derive(Debug, Default)]
struct AssaultUnused {
    doctrines: BTreeSet<String>,
    commanders: BTreeSet<String>,
    escalations: BTreeSet<String>,
}

fn escalation_name(escalation: &AssaultEscalation) -> String {
    match escalation {
        AssaultEscalation::Cards => "Cards".to_string(),
        AssaultEscalation::Upgrade { upgrade } => format!("{upgrade:?}"),
    }
}

impl AssaultUnused {
    fn new(content: &AssaultContent) -> Self {
        Self {
            doctrines: content
                .doctrines
                .iter()
                .map(|doctrine| doctrine.id.clone())
                .collect(),
            commanders: content
                .commanders
                .iter()
                .map(|commander| commander.id.clone())
                .collect(),
            escalations: ["Cards".to_string()]
                .into_iter()
                .chain(
                    ASSAULT_UPGRADES
                        .iter()
                        .map(|(kind, _, _, _, _)| format!("{kind:?}")),
                )
                .collect(),
        }
    }

    fn is_empty(&self) -> bool {
        self.doctrines.is_empty() && self.commanders.is_empty() && self.escalations.is_empty()
    }
}

/// One walked day's dealings: the doctrines, Commanders and escalation kinds its levels hold.
fn mark_dealt(day: &AssaultDay, unused: &mut AssaultUnused) {
    for level in &day.levels {
        if let Some(doctrine) = &level.doctrine {
            unused.doctrines.remove(doctrine);
        }
        if let Some(commander) = &level.commander {
            unused.commanders.remove(commander);
        }
        for escalation in &level.escalations {
            unused.escalations.remove(&escalation_name(escalation));
        }
    }
}

/// One attempt that wins every fight to the top, proving every dealt level is fightable: each step
/// held, the file folded back, the Assault repelled. Late levels (12 and up) are where `extraDraw`
/// can first escalate, so the walk must reach them, not only deal them.
fn walk_winning_attempt(day: &AssaultDay, date: &str) {
    let setup = setup_for(date, 1, 1);
    let record = record_for(date, 0);
    let mut state =
        assault_create(&setup, &record, day).unwrap_or_else(|_| panic!("walk {date}: no attempt"));
    let mut actions = Vec::new();
    let cap = 3 * usize::from(ASSAULT_LEVELS);
    while matches!(state.phase, AssaultPhase::Briefing | AssaultPhase::Fight) {
        assert!(
            actions.len() <= cap,
            "walk {date}: past {cap} steps at {:?}",
            state.phase
        );
        let action = match state.phase {
            AssaultPhase::Briefing => AssaultAction::Fight,
            AssaultPhase::Fight => AssaultAction::FightOver { won: true, turns: 2 },
            _ => unreachable!("walk {date}: the attempt is over"),
        };
        let prior = state;
        state = assault_reduce(&prior, day, &action)
            .unwrap_or_else(|error| panic!("walk {date}: the picked action fails: {error}"));
        check_assault_step(&prior, day, &action, &state)
            .unwrap_or_else(|error| panic!("walk {date} step: {error}"));
        actions.push(action);
    }
    assert_eq!(
        state.phase,
        AssaultPhase::Repelled,
        "walk {date}: a winning walk repels"
    );
    let file = AssaultFile {
        version: "test".into(),
        setup,
        record,
        actions,
    };
    assert_eq!(
        assault_fold(&file, day),
        Ok(state),
        "walk {date}: the file folds back"
    );
}

/// Every doctrine, Commander and escalation kind shows up across the walked days: the walk days plus
/// further dates in year order until everything is dealt or the cover cap runs out. Each walked day
/// is both dealt and fought to the top, and the report names whatever no walked day dealt.
#[test]
fn assault_walks_deal_every_doctrine_commander_and_escalation() {
    jackioh_cards::register_all();
    let content = set_content();
    let mut unused = AssaultUnused::new(&content);
    let mut dates = Vec::new();
    for date in ASSAULT_WALK_DAYS
        .iter()
        .map(|date| date.to_string())
        .chain(year())
    {
        if dates.contains(&date) {
            continue;
        }
        dates.push(date);
        if dates.len() >= ASSAULT_WALK_DAYS.len() + ASSAULT_WALK_COVER_DAYS {
            break;
        }
    }
    for date in dates {
        let day = day_for(&content, &date);
        mark_dealt(&day, &mut unused);
        walk_winning_attempt(&day, &date);
        if unused.is_empty() {
            break;
        }
    }
    assert!(unused.is_empty(), "never dealt: {unused:?}");
}

/// One day cannot deal everything (the first walk day deals every doctrine and four of twelve
/// Commanders, leaving eight Commanders and three escalation kinds undealt), and the report names
/// each id and kind it never dealt.
#[test]
fn an_assault_walk_names_what_no_day_dealt() {
    jackioh_cards::register_all();
    let content = set_content();
    let date = ASSAULT_WALK_DAYS[0];
    let day = day_for(&content, date);
    let mut unused = AssaultUnused::new(&content);
    mark_dealt(&day, &mut unused);
    assert!(
        unused.commanders.len() >= 6 && unused.escalations.len() >= 2,
        "one day leaves Commanders and escalation kinds undealt: {unused:?}"
    );
    let report = format!("{unused:?}");
    for id in unused
        .doctrines
        .iter()
        .chain(unused.commanders.iter())
        .chain(unused.escalations.iter())
    {
        assert!(report.contains(id), "{id} is named in {report}");
    }
}

/// A year of days deals every doctrine, Commander and escalation kind, and the report names
/// whatever no day dealt.
#[test]
#[ignore = "daily: a year of days dealt; assault_walks_deal_every_doctrine_commander_and_escalation keeps the rule per pull request"]
fn many_assault_days_deal_everything() {
    jackioh_cards::register_all();
    let content = set_content();
    let mut unused = AssaultUnused::new(&content);
    for date in year() {
        mark_dealt(&day_for(&content, &date), &mut unused);
    }
    assert!(unused.is_empty(), "never dealt: {unused:?}");
}

/// Every shipped doctrine, Commander and escalation kind shows up across a year dealt from the
/// catalog content: the deal-only counterpart to the synthetic walk coverage, so a file Commander
/// no rank draws (a rank skew like `infiniteassault-239` retagged past rank 4) stays reported by
/// shipped id. Deal-only: `assault_day` plus `mark_dealt`, no walk, no `assault_create`, since
/// `r4597001` already proves every catalog-dealt level is engine-playable per pull request.
#[test]
fn assault_days_deal_every_shipped_doctrine_commander_and_escalation() {
    jackioh_cards::register_all();
    let content = assault_catalog_content(registered_catalog());
    let mut unused = AssaultUnused::new(&content);
    for date in year() {
        let day = assault_day(&date, &content)
            .unwrap_or_else(|error| panic!("the catalog content deals {date}: {error}"));
        mark_dealt(&day, &mut unused);
    }
    assert!(unused.is_empty(), "never dealt: {unused:?}");
}
