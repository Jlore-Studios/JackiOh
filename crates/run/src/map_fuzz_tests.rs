//! Random-policy map walks with illegal-action probes (§15.5, §15.7, §15.8): whole runs from fixed seeds
//! that fire one illegal action per step, a misclick or a future screen's bad call. Fights are stubbed as
//! synthetic `FightOver` reports, so no AI search runs and the test is deterministic from the run seed and
//! cursor. Every probe must return `Err`; every accepted step must keep the run invariants and the saved
//! file must `run_fold` back to the live run.

use super::*;
use crate::config::{
    MAP_FUZZ_ABANDON_SEEDS, MAP_FUZZ_ABANDON_STEP_MAX, MAP_FUZZ_DAILY_SEEDS, MAP_FUZZ_SEEDS, WALK_MAX_STEPS,
    WALK_TRIES, WALK_WAY_ON_PERCENT,
};
use crate::fight_tests::catalog_content;
use crate::invariants::{check_run_invariants, check_run_step};
use crate::walk_tests::{free_action, phase_name, random_action, walk_setup};
use jackioh_engine::rng::Rng;

/// One action the phase must refuse: a step no path reaches, a leave for no shop, an out-of-turn pack or
/// take, a kept card outside the pack, an extraction past the end (or of the last card), a buy, removal,
/// radiant-making, buff or leveling past the end, a wrong-count campfire removal, an event option or
/// blessing past the end.
fn illegal_action(state: &RunState, content: &RunContent, rng: &mut Rng) -> RunAction {
    match &state.phase {
        RunPhase::Map => {
            let row = state.row.map_or(0, |r| r + 1);
            let width = state.map.get(row).map_or(0, Vec::len);
            let next = run_next_cols(state);
            let col = (0..width).find(|col| !next.contains(col)).unwrap_or(width);
            RunAction::Go { col }
        }
        // A fork's draw: the walk's own stream stays put, so `MAP_FUZZ_CATALOG_SEEDS` keep what they were
        // scanned for.
        RunPhase::Fight => match rng.clone().int(5) {
            0 => RunAction::Leave,
            1 => RunAction::FightOver {
                won: true,
                hp: state.hp,
                damage_dealt: -1,
                healing_done: 3,
                cards_drawn: 9,
                turns: 6,
            },
            2 => RunAction::FightOver {
                won: true,
                hp: state.hp,
                damage_dealt: 21,
                healing_done: -1,
                cards_drawn: 9,
                turns: 6,
            },
            3 => RunAction::FightOver {
                won: true,
                hp: state.hp,
                damage_dealt: 21,
                healing_done: 3,
                cards_drawn: -1,
                turns: 6,
            },
            _ => RunAction::FightOver {
                won: true,
                hp: state.hp,
                damage_dealt: 21,
                healing_done: 3,
                cards_drawn: 9,
                turns: -1,
            },
        },
        RunPhase::Reward {
            artifact: Some(_), ..
        } => RunAction::OpenPack { index: 0 },
        RunPhase::Reward { .. } => RunAction::TakeArtifact { take: true },
        RunPhase::Pack { cards, .. } => {
            let outsider = content
                .pool
                .iter()
                .map(|card| card.id.clone())
                .find(|id| !cards.contains(id))
                .expect("mapfuzz: the pool holds a card outside the pack");
            RunAction::Keep {
                cards: vec![outsider],
            }
        }
        RunPhase::ExtractCard => RunAction::Extract {
            index: Some(if state.deck.len() == 1 {
                0
            } else {
                state.deck.len()
            }),
        },
        RunPhase::ExtractArtifact => RunAction::Extract {
            index: Some(state.artifacts.len()),
        },
        RunPhase::Shop { stock } => match rng.int(5) {
            0 => RunAction::Buy { index: stock.len() },
            1 => RunAction::RemoveCard {
                index: state.deck.len(),
            },
            2 => RunAction::LevelArtifact {
                index: state.artifacts.len(),
            },
            3 => RunAction::MakeRadiant {
                index: state.deck.len(),
            },
            _ => RunAction::Buff {
                index: state.deck.len(),
            },
        },
        RunPhase::Campfire => RunAction::RemoveCards { indices: vec![0] },
        RunPhase::Event { id } => {
            let len = content
                .events
                .iter()
                .find(|event| &event.id == id)
                .map_or(0, |event| event.options.len());
            RunAction::Choose { index: len }
        }
        RunPhase::Shrine { offers } => RunAction::Bless {
            index: Some(offers.len()),
        },
        RunPhase::Won | RunPhase::Dead => unreachable!("mapfuzz: the run is over"),
    }
}

/// One whole run on `content`: each step fires one illegal probe (refused), then takes the walk's way on
/// (the invariants hold and the log so far folds to the live state). No dead end; the walk is bounded.
fn drive(content: &RunContent, tag: &str, n: usize) {
    let mut rng = Rng::new(&format!("mapfuzz-4247-{tag}-{n}"), 0);
    let (setup, unlocks) = walk_setup("mapfuzz-4247", tag, n, content, &mut rng);
    let mut state =
        run_create(&setup, &unlocks, content).unwrap_or_else(|e| panic!("mapfuzz {tag} {n}: no run: {e}"));
    let mut log = Vec::new();
    while !matches!(state.phase, RunPhase::Won | RunPhase::Dead) {
        if log.len() >= WALK_MAX_STEPS {
            panic!(
                "mapfuzz {tag} {n}: past {WALK_MAX_STEPS} steps at {:?}",
                state.phase
            );
        }
        let probe = illegal_action(&state, content, &mut rng);
        run_reduce(&state, content, &probe).expect_err(&format!(
            "mapfuzz {tag} {n}: illegal {probe:?} accepted at {:?}",
            state.phase
        ));
        let free = free_action(&state, content);
        run_reduce(&state, content, &free)
            .unwrap_or_else(|e| panic!("mapfuzz {tag} {n}: dead end at {:?}: {e}", state.phase));
        let mut action = free;
        if rng.int(PERCENT) >= WALK_WAY_ON_PERCENT {
            for _ in 0..WALK_TRIES {
                let tried = random_action(&state, content, &mut rng);
                if run_reduce(&state, content, &tried).is_ok() {
                    action = tried;
                    break;
                }
            }
        }
        let prior = state;
        state = run_reduce(&prior, content, &action).unwrap_or_else(|e| {
            panic!(
                "mapfuzz {tag} {n}: the picked action fails at {:?}: {e}",
                prior.phase
            )
        });
        check_run_invariants(&state, content)
            .unwrap_or_else(|e| panic!("mapfuzz {tag} {n} after {:?}: {e}", prior.phase));
        check_run_step(&prior, content, &action, &state)
            .unwrap_or_else(|e| panic!("mapfuzz {tag} {n} step at {:?}: {e}", prior.phase));
        log.push(action);
        let folded = run_fold(
            &RunFile {
                setup: setup.clone(),
                unlocks: unlocks.clone(),
                log: log.clone(),
            },
            content,
        )
        .unwrap_or_else(|e| panic!("mapfuzz {tag} {n}: no fold: {e}"));
        assert_eq!(folded, state, "mapfuzz {tag} {n}: the log folds back");
    }
}

/// One run on `content` that walks as `drive` does, to a step its own rng picks, and abandons there (#6497).
/// Returns whether it did: a run that ends first abandons nothing. The abandon must change nothing but the
/// phase, keep the bounds, fold back from the saved log, and leave a run that refuses the phase's free action,
/// a probe and a second abandon, each with "the run is over" (§15.8).
fn abandon_walk(content: &RunContent, tag: &str, n: usize, seen: &mut Vec<&'static str>) -> bool {
    let mut rng = Rng::new(&format!("mapfuzz-6497-{tag}-{n}"), 0);
    let (setup, unlocks) = walk_setup("mapfuzz-6497", tag, n, content, &mut rng);
    let mut state =
        run_create(&setup, &unlocks, content).unwrap_or_else(|e| panic!("abandon {tag} {n}: no run: {e}"));
    let stop = usize::try_from(rng.int(MAP_FUZZ_ABANDON_STEP_MAX)).expect("a draw is not negative");
    let mut log = Vec::new();
    while !matches!(state.phase, RunPhase::Won | RunPhase::Dead) {
        if log.len() >= WALK_MAX_STEPS {
            panic!(
                "abandon {tag} {n}: past {WALK_MAX_STEPS} steps at {:?}",
                state.phase
            );
        }
        let free = free_action(&state, content);
        if log.len() == stop {
            let name = phase_name(&state.phase);
            if !seen.contains(&name) {
                seen.push(name);
            }
            let probe = illegal_action(&state, content, &mut rng);
            let gone = run_reduce(&state, content, &RunAction::Abandon)
                .unwrap_or_else(|e| panic!("abandon {tag} {n}: refused at {name}: {e}"));
            check_run_step(&state, content, &RunAction::Abandon, &gone)
                .unwrap_or_else(|e| panic!("abandon {tag} {n} at {name}: {e}"));
            check_run_invariants(&gone, content)
                .unwrap_or_else(|e| panic!("abandon {tag} {n} after {name}: {e}"));
            log.push(RunAction::Abandon);
            let folded = run_fold(&RunFile { setup, unlocks, log }, content)
                .unwrap_or_else(|e| panic!("abandon {tag} {n}: no fold: {e}"));
            assert_eq!(folded, gone, "abandon {tag} {n}: the log folds back at {name}");
            for refused in [free, probe, RunAction::Abandon] {
                assert_eq!(
                    run_reduce(&gone, content, &refused),
                    Err("the run is over".to_string()),
                    "abandon {tag} {n}: {refused:?} after the abandon at {name}"
                );
            }
            return true;
        }
        let mut action = free;
        if rng.int(PERCENT) >= WALK_WAY_ON_PERCENT {
            for _ in 0..WALK_TRIES {
                let tried = random_action(&state, content, &mut rng);
                if run_reduce(&state, content, &tried).is_ok() {
                    action = tried;
                    break;
                }
            }
        }
        let prior = state;
        state = run_reduce(&prior, content, &action).unwrap_or_else(|e| {
            panic!(
                "abandon {tag} {n}: the picked action fails at {:?}: {e}",
                prior.phase
            )
        });
        check_run_invariants(&state, content)
            .unwrap_or_else(|e| panic!("abandon {tag} {n} after {:?}: {e}", prior.phase));
        check_run_step(&prior, content, &action, &state)
            .unwrap_or_else(|e| panic!("abandon {tag} {n} step at {:?}: {e}", prior.phase));
        log.push(action);
    }
    false
}

/// The catalog seeds the fast test walks: fixed seeds whose keeps fill the deck to the cap, so an uncapped
/// keep overfills it and fails the test (scanned over 0..171 with the cap off: about one seed in eleven).
/// A change to the pool or to what a run refuses shifts the walks, so scan again after a large one.
const MAP_FUZZ_CATALOG_SEEDS: [usize; MAP_FUZZ_SEEDS] = [3, 16, 22, 23, 59, 74, 75, 82, 86, 89];

#[test]
fn map_fuzz_random_policy_with_illegal_probes_stays_in_bounds_and_replays() {
    let placeholder = run_placeholder_content();
    for n in 0..MAP_FUZZ_SEEDS {
        drive(&placeholder, "placeholder", n);
    }
    let catalog = catalog_content();
    for n in MAP_FUZZ_CATALOG_SEEDS {
        drive(&catalog, "catalog", n);
    }
}

#[test]
fn map_fuzz_abandons_from_every_phase_and_replays() {
    for (tag, content) in [
        ("placeholder", run_placeholder_content()),
        ("catalog", catalog_content()),
    ] {
        let mut seen: Vec<&'static str> = Vec::new();
        let abandoned = (0..MAP_FUZZ_ABANDON_SEEDS)
            .filter(|&n| abandon_walk(&content, tag, n, &mut seen))
            .count();
        assert!(
            seen.len() >= 3,
            "abandon {tag}: only {seen:?} abandoned from, {abandoned} of {MAP_FUZZ_ABANDON_SEEDS} seeds"
        );
    }
}

/// The Shop probe rotates over all five indexed actions: across a seed sweep each of Buy, RemoveCard,
/// LevelArtifact, MakeRadiant and Buff past the end appears, and each is refused (the radiant and buff
/// probes with "no such card", before any ticket spend).
#[test]
fn map_fuzz_shop_probe_rotates_over_all_five_indexed_actions() {
    let content = run_placeholder_content();
    let mut setup_rng = Rng::new("mapfuzz-shop-probe-setup", 0);
    let (setup, unlocks) = walk_setup("mapfuzz-shop-probe", "placeholder", 0, &content, &mut setup_rng);
    let mut state = run_create(&setup, &unlocks, &content).expect("mapfuzz shop probe: no run");
    state.phase = RunPhase::Shop {
        stock: roll_shop(&state, &content, &mut setup_rng),
    };
    let mut seen = [false; 5];
    for n in 0..500 {
        let mut rng = Rng::new(&format!("mapfuzz-shop-probe-{n}"), 0);
        let probe = illegal_action(&state, &content, &mut rng);
        let err = run_reduce(&state, &content, &probe)
            .expect_err(&format!("mapfuzz shop probe {n}: illegal {probe:?} accepted"));
        let slot = match &probe {
            RunAction::Buy { .. } => 0,
            RunAction::RemoveCard { .. } => 1,
            RunAction::LevelArtifact { .. } => 2,
            RunAction::MakeRadiant { .. } => {
                assert!(
                    err.contains("no such card"),
                    "mapfuzz shop probe {n}: radiant past the end says {err:?}"
                );
                3
            }
            RunAction::Buff { .. } => {
                assert!(
                    err.contains("no such card"),
                    "mapfuzz shop probe {n}: buff past the end says {err:?}"
                );
                4
            }
            other => panic!("mapfuzz shop probe {n}: the Shop probe is not indexed: {other:?}"),
        };
        seen[slot] = true;
    }
    assert!(
        seen.iter().all(|seen| *seen),
        "mapfuzz shop probe: a branch never appears: {seen:?}"
    );
}

/// The Fight probe rotates between leaving and forged negative reports: across a seed sweep `Leave`
/// and each of the four negative counters appears, and each forged report is refused with
/// "no fewer than 0" naming its counter.
#[test]
fn map_fuzz_fight_probe_rotates_between_leave_and_negative_reports() {
    let content = run_placeholder_content();
    let mut setup_rng = Rng::new("mapfuzz-fight-probe-setup", 0);
    let (setup, unlocks) = walk_setup("mapfuzz-fight-probe", "placeholder", 0, &content, &mut setup_rng);
    let mut state = run_create(&setup, &unlocks, &content).expect("mapfuzz fight probe: no run");
    state.phase = RunPhase::Fight;
    let mut seen = [false; 5];
    for n in 0..500 {
        let mut rng = Rng::new(&format!("mapfuzz-fight-probe-{n}"), 0);
        let probe = illegal_action(&state, &content, &mut rng);
        let err = run_reduce(&state, &content, &probe)
            .expect_err(&format!("mapfuzz fight probe {n}: illegal {probe:?} accepted"));
        let slot = match &probe {
            RunAction::Leave => 0,
            RunAction::FightOver {
                damage_dealt,
                healing_done,
                cards_drawn,
                turns,
                ..
            } => {
                for (name, value) in [
                    ("damage", *damage_dealt),
                    ("heals", *healing_done),
                    ("cards", *cards_drawn),
                    ("turns", *turns),
                ] {
                    if value == -1 {
                        assert!(
                            err.contains("no fewer than 0") && err.contains(name),
                            "mapfuzz fight probe {n}: a negative {name} says {err:?}"
                        );
                    }
                }
                if *damage_dealt == -1 {
                    1
                } else if *healing_done == -1 {
                    2
                } else if *cards_drawn == -1 {
                    3
                } else if *turns == -1 {
                    4
                } else {
                    panic!("mapfuzz fight probe {n}: the forged report has no negative counter: {probe:?}");
                }
            }
            other => panic!("mapfuzz fight probe {n}: the Fight probe is not a leave or a report: {other:?}"),
        };
        seen[slot] = true;
    }
    assert!(
        seen.iter().all(|seen| *seen),
        "mapfuzz fight probe: a branch never appears: {seen:?}"
    );
}

#[test]
#[ignore = "daily: three hundred seeds per content; the fast test holds the bounds per pull request"]
fn map_fuzz_daily_wide_sweep() {
    for (tag, content) in [
        ("placeholder", run_placeholder_content()),
        ("catalog", catalog_content()),
    ] {
        let mut seen: Vec<&'static str> = Vec::new();
        for n in 0..MAP_FUZZ_DAILY_SEEDS {
            drive(&content, tag, n);
            abandon_walk(&content, tag, n, &mut seen);
        }
    }
}
