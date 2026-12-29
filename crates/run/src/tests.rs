//! The run's rules on the placeholder content (`placeholder.json`).

use super::*;
use crate::config::{RUN_ELITE_TIERS, RUN_TIERS};
use jackioh_engine::config::{HUMAN_HANDICAP, Handicap};

fn content() -> RunContent {
    run_placeholder_content()
}

fn setup(content: &RunContent) -> RunSetup {
    RunSetup {
        seed: run_daily_seed("2026-11-01", 1),
        starter: content.starter_access[..RUN_STARTER_SIZE].to_vec(),
        artifacts: vec!["temp-greedy".into()],
        curses: Vec::new(),
    }
}

fn start(content: &RunContent) -> RunState {
    run_create(&setup(content), &RunUnlocks::default(), content).unwrap()
}

fn act(state: &RunState, content: &RunContent, action: RunAction) -> RunState {
    run_reduce(state, content, &action).unwrap()
}

fn won(hp: i32) -> RunAction {
    RunAction::FightOver {
        won: true,
        hp,
        damage_dealt: 30,
        healing_done: 2,
        cards_drawn: 12,
        turns: 8,
    }
}

/// A player who takes the first node, wins every fight at 20 HP, takes every artifact, keeps the first
/// pack's first cards, extracts the first mini-boss card and nothing at the final boss, leaves shops, rests
/// at campfires, walks away from events and takes the first blessing.
fn autoplay(state: &RunState) -> RunAction {
    match &state.phase {
        RunPhase::Map => RunAction::Go {
            col: run_next_cols(state)[0],
        },
        RunPhase::Fight => won(20),
        RunPhase::Reward {
            artifact: Some(_), ..
        } => RunAction::TakeArtifact { take: true },
        RunPhase::Reward { artifact: None, .. } => RunAction::OpenPack { index: 0 },
        RunPhase::Pack { cards, keep } => RunAction::Keep {
            cards: cards[..*keep].to_vec(),
        },
        RunPhase::ExtractCard => RunAction::Extract { index: Some(0) },
        RunPhase::ExtractArtifact => RunAction::Extract { index: None },
        RunPhase::Shop { .. } => RunAction::Leave,
        RunPhase::Campfire => RunAction::GainMaxHp,
        RunPhase::Event { .. } => RunAction::Choose { index: 2 },
        RunPhase::Shrine { .. } => RunAction::Bless { index: Some(0) },
        RunPhase::Won | RunPhase::Dead => unreachable!("the run is over"),
    }
}

fn play_out(content: &RunContent, setup: &RunSetup) -> (RunState, Vec<RunAction>) {
    let mut state = run_create(setup, &RunUnlocks::default(), content).unwrap();
    let mut log = Vec::new();
    while !matches!(state.phase, RunPhase::Won | RunPhase::Dead) {
        let action = autoplay(&state);
        state = act(&state, content, action.clone());
        log.push(action);
    }
    (state, log)
}

fn first_of(content: &RunContent, rarity: PrintedRarity) -> String {
    content
        .pool
        .iter()
        .find(|c| c.rarity == rarity && !is_boss_card(c))
        .unwrap()
        .id
        .clone()
}

#[test]
fn a_seed_is_six_capital_letters_and_the_daily_one_is_the_same_for_everyone() {
    let seed = run_daily_seed("2026-11-01", 1);
    assert_eq!(seed.len(), RUN_SEED_LENGTH);
    assert!(seed_is_valid(&seed));
    assert_eq!(seed, run_daily_seed("2026-11-01", 1));
    assert_ne!(seed, run_daily_seed("2026-11-01", 2));
    assert_ne!(seed, run_daily_seed("2026-11-02", 1));
    assert!(!seed_is_valid("abcdef"));
    assert!(!seed_is_valid("ABCDE"));
}

#[test]
fn the_map_holds_three_acts_each_ending_at_a_lone_boss_with_its_drop() {
    let content = content();
    let state = start(&content);
    assert_eq!(state.map.len(), RUN_ACTS * (RUN_ACT_ROWS + 1));
    assert_eq!(state.map.len(), crate::config::RUN_MAP_ROWS);
    let bosses: Vec<usize> = (0..state.map.len())
        .filter(|r| state.map[*r].iter().any(|node| node.kind.is_boss()))
        .collect();
    let expected: Vec<usize> = (0..RUN_ACTS).map(|a| (a + 1) * (RUN_ACT_ROWS + 1) - 1).collect();
    assert_eq!(bosses, expected);
    let last = bosses[RUN_ACTS - 1];
    assert_eq!(state.map[last].len(), 1);
    assert_eq!(state.map[last][0].kind, RunNodeKind::Boss);
    assert_eq!(state.map[last][0].artifact.as_deref(), Some("temp-final-relic"));
    for r in bosses {
        assert_eq!(state.map[r].len(), 1, "row {r} holds its boss alone");
        let drop = state.map[r][0]
            .artifact
            .as_deref()
            .expect("a boss's drop is preseeded");
        assert!(passive_def(&content, drop).unwrap().tier >= Some(RUN_MINI_BOSS_DROP_TIER));
    }
    assert_eq!(state.map, start(&content).map, "one seed, one map");
}

#[test]
fn an_enemy_deck_holds_its_own_cards_and_no_other_boss_card() {
    let content = content();
    let state = start(&content);
    for node in state.map.iter().flatten() {
        let Some(enemy) = &node.enemy else { continue };
        assert_eq!(enemy.deck.len(), RUN_ENEMY_DECK_SIZE);
        let def = content.enemies.iter().find(|e| e.id == enemy.id);
        for id in &enemy.deck {
            let card = card_def(&content, id).unwrap();
            assert!(
                !is_boss_card(card) || def.is_some_and(|d| d.deck.contains(id)),
                "{id} in {}",
                enemy.name
            );
        }
    }
}

#[test]
fn a_starting_deck_fits_its_levels_slots() {
    let content = content();
    let mut setup = setup(&content);
    assert_eq!(run_check_setup(&setup, &RunUnlocks::default(), &content), Ok(()));

    setup.starter.pop();
    assert!(
        run_check_setup(&setup, &RunUnlocks::default(), &content)
            .unwrap_err()
            .contains("holds 10 cards")
    );

    let epic = first_of(&content, PrintedRarity::Epic);
    let mythic = first_of(&content, PrintedRarity::Mythic);
    setup.starter.push(epic.clone());
    let unlocks = RunUnlocks {
        cards: vec![epic.clone(), mythic.clone()],
        ..RunUnlocks::default()
    };
    assert_eq!(
        run_check_setup(&setup, &unlocks, &content),
        Ok(()),
        "the Anything slot takes it"
    );
    setup.starter[0] = mythic;
    let err = run_check_setup(&setup, &unlocks, &content).unwrap_err();
    assert!(err.contains("need a slot of Epic or better"), "{err}");
    let higher = RunUnlocks { level: 5, ..unlocks };
    assert_eq!(run_check_setup(&setup, &higher, &content), Ok(()));
}

#[test]
fn an_extracted_card_starts_a_campaign_run_only_when_owned_a_boss_card_excepted() {
    let content = content();
    let mut setup = setup(&content);
    let epic = first_of(&content, PrintedRarity::Epic);
    setup.starter[9] = epic.clone();
    assert!(
        run_check_setup(&setup, &RunUnlocks::default(), &content)
            .unwrap_err()
            .contains("not unlocked")
    );
    let sandbox = RunUnlocks {
        cards: vec![epic.clone()],
        ..RunUnlocks::default()
    };
    assert_eq!(run_check_setup(&setup, &sandbox, &content), Ok(()));
    let campaign = RunUnlocks {
        owned: Some(Vec::new()),
        ..sandbox.clone()
    };
    assert!(
        run_check_setup(&setup, &campaign, &content)
            .unwrap_err()
            .contains("does not own")
    );
    let owning = RunUnlocks {
        owned: Some(vec![epic]),
        ..sandbox
    };
    assert_eq!(run_check_setup(&setup, &owning, &content), Ok(()));

    setup.starter[9] = "pseudo-boss-1".into();
    let boss_card = RunUnlocks {
        cards: vec!["pseudo-boss-1".into()],
        owned: Some(Vec::new()),
        ..RunUnlocks::default()
    };
    assert_eq!(
        run_check_setup(&setup, &boss_card, &content),
        Ok(()),
        "a boss card needs no owning"
    );
}

#[test]
fn a_run_starts_with_at_most_three_artifacts_worth_at_most_eight_points() {
    let content = content();
    let mut setup = setup(&content);
    let all = RunUnlocks {
        artifacts: vec!["temp-war-chest".into(), "temp-crown".into(), "temp-coupon".into()],
        ..RunUnlocks::default()
    };
    setup.artifacts = vec!["temp-greedy".into(), "temp-wide-net".into(), "temp-picky".into()];
    assert_eq!(run_check_setup(&setup, &all, &content), Ok(()));
    setup.artifacts.push("temp-big-heart".into());
    assert!(
        run_check_setup(&setup, &all, &content)
            .unwrap_err()
            .contains("at most 3")
    );
    setup.artifacts = vec!["temp-crown".into(), "temp-greedy".into(), "temp-wide-net".into()];
    assert!(
        run_check_setup(&setup, &all, &content)
            .unwrap_err()
            .contains("10 points")
    );
    setup.artifacts = vec!["temp-crown".into(), "temp-greedy".into()];
    assert_eq!(run_check_setup(&setup, &all, &content), Ok(()));
    setup.artifacts = vec!["temp-crown".into()];
    assert!(
        run_check_setup(&setup, &RunUnlocks::default(), &content)
            .unwrap_err()
            .contains("not unlocked")
    );
    setup.artifacts = vec!["temp-final-relic".into()];
    let relic = RunUnlocks {
        artifacts: vec!["temp-final-relic".into()],
        ..RunUnlocks::default()
    };
    assert!(
        run_check_setup(&setup, &relic, &content)
            .unwrap_err()
            .contains("cannot start")
    );
}

#[test]
fn a_run_played_to_the_end_wins_and_its_file_folds_back_to_the_same_state() {
    let content = content();
    let setup = setup(&content);
    let (end, log) = play_out(&content, &setup);
    assert_eq!(end.phase, RunPhase::Won);
    assert!(
        (RUN_ROUTE_FIGHTS_MIN..=RUN_ROUTE_FIGHTS_MAX).contains(&end.stats.fights_won),
        "R3583001: {} fights on the route",
        end.stats.fights_won
    );
    let rests = log.iter().filter(|a| **a == RunAction::GainMaxHp).count() as i32;
    assert_eq!(
        end.max_hp_bonus,
        end.stats.fights_won * RUN_WIN_MAX_HP + rests * RUN_CAMPFIRE_MAX_HP
    );
    assert_eq!(end.hp, run_max_hp(&end, &content));
    assert_eq!(end.stats.mini_bosses_won, 2);
    assert_eq!(end.stats.bosses_won, 1);
    assert_eq!(end.extracted_cards.len(), 2, "one card at each mini-boss");
    assert!(
        end.artifacts.iter().any(|a| a.id == "temp-final-relic"),
        "the final boss's drop"
    );
    assert!(end.deck.len() >= 30, "the deck grows: {}", end.deck.len());

    let file = RunFile {
        setup,
        unlocks: RunUnlocks::default(),
        log,
    };
    let json = serde_json::to_string(&file).unwrap();
    let back: RunFile = serde_json::from_str(&json).unwrap();
    assert_eq!(run_fold(&back, &content), Ok(end));
}

#[test]
fn an_old_heal_rest_reads_as_gain_max_hp_and_folds() {
    let content = content();
    let setup = setup(&content);
    let (end, log) = play_out(&content, &setup);
    assert!(log.contains(&RunAction::GainMaxHp));
    assert_eq!(
        serde_json::to_value(RunAction::GainMaxHp).unwrap(),
        serde_json::json!({ "type": "gainMaxHp" })
    );
    let file = RunFile {
        setup,
        unlocks: RunUnlocks::default(),
        log,
    };
    let json = serde_json::to_string(&file)
        .unwrap()
        .replace("\"gainMaxHp\"", "\"heal\"");
    let back: RunFile = serde_json::from_str(&json).unwrap();
    assert!(back.log.contains(&RunAction::GainMaxHp));
    assert_eq!(run_fold(&back, &content), Ok(end));
}

#[test]
fn the_final_boss_drop_cannot_be_extracted() {
    let content = content();
    let mut state = start(&content);
    state.artifacts.push(RunArtifact {
        id: "temp-final-relic".into(),
        level: 1,
    });
    state.phase = RunPhase::ExtractArtifact;
    let relic = state.artifacts.len() - 1;
    let err = run_reduce(&state, &content, &RunAction::Extract { index: Some(relic) }).unwrap_err();
    assert!(err.contains("cannot be extracted"));
    let done = act(&state, &content, RunAction::Extract { index: Some(0) });
    assert_eq!(done.extracted_artifacts, vec!["temp-greedy".to_string()]);
    assert_eq!(done.phase, RunPhase::Won);
}

#[test]
fn a_lost_fight_ends_the_run() {
    let content = content();
    let mut state = act(&start(&content), &content, RunAction::Go { col: 0 });
    state.max_hp_bonus = RUN_WIN_MAX_HP;
    state.hp = run_max_hp(&state, &content);
    let lost = RunAction::FightOver {
        won: false,
        hp: 0,
        damage_dealt: 0,
        healing_done: 0,
        cards_drawn: 0,
        turns: 0,
    };
    state = act(&state, &content, lost);
    assert_eq!(state.phase, RunPhase::Dead);
    assert_eq!(state.hp, 0);
    assert!(run_reduce(&state, &content, &RunAction::Go { col: 0 }).is_err());
}

fn back_on_the_map(state: &RunState, content: &RunContent) -> RunState {
    let mut state = state.clone();
    while state.phase != RunPhase::Map {
        let action = autoplay(&state);
        state = act(&state, content, action);
    }
    state
}

#[test]
fn r3583000_go_steps_only_onto_a_node_the_one_stood_on_leads_to() {
    let content = content();
    let state = start(&content);
    assert_eq!(
        run_next_cols(&state),
        (0..state.map[0].len()).collect::<Vec<_>>(),
        "any start before the first step"
    );
    let (mut accepted, mut refused) = (false, false);
    for col in 0..state.map[0].len() {
        let at = back_on_the_map(&act(&state, &content, RunAction::Go { col }), &content);
        assert_eq!((at.row, at.col), (Some(0), col));
        let next = &at.map[0][col].next;
        assert_eq!(&run_next_cols(&at), next);
        for to in 0..at.map[1].len() {
            match run_reduce(&at, &content, &RunAction::Go { col: to }) {
                Ok(after) => {
                    assert!(next.contains(&to), "({col}) -> {to} is no edge");
                    assert_eq!((after.row, after.col), (Some(1), to));
                    accepted = true;
                }
                Err(error) => {
                    assert!(!next.contains(&to), "({col}) -> {to} is an edge");
                    assert_eq!(error, "no path leads there from here");
                    refused = true;
                }
            }
        }
    }
    assert!(accepted && refused);
}

#[test]
fn r3583000_a_mini_boss_leads_to_every_node_of_the_next_acts_first_row() {
    let content = content();
    let state = start(&content);
    let row = mini_boss_rows(&state)[0];
    let at = back_on_the_map(&act(&fighting_on(&state, row), &content, won(20)), &content);
    let first: Vec<usize> = (0..at.map[row + 1].len()).collect();
    assert_eq!(first.len(), RUN_MAP_PATHS);
    assert_eq!(run_next_cols(&at), first);
    for col in first {
        let after = act(&at, &content, RunAction::Go { col });
        assert_eq!((after.row, after.col), (Some(row + 1), col));
    }
}

#[test]
fn r3583000_a_log_stepping_off_the_paths_does_not_fold() {
    let content = content();
    let mut state = start(&content);
    let mut log = Vec::new();
    while log.is_empty() || state.phase != RunPhase::Map {
        let action = autoplay(&state);
        state = act(&state, &content, action.clone());
        log.push(action);
    }
    let off = (0..state.map[1].len())
        .find(|col| !run_next_cols(&state).contains(col))
        .expect("a node of the second row the first step does not lead to");
    log.push(RunAction::Go { col: off });
    let step = log.len() - 1;
    let file = RunFile {
        setup: setup(&content),
        unlocks: RunUnlocks::default(),
        log,
    };
    assert_eq!(
        run_fold(&file, &content),
        Err(format!("step {step}: no path leads there from here"))
    );
}

fn mini_boss_rows(state: &RunState) -> Vec<usize> {
    (0..state.map.len())
        .filter(|r| state.map[*r][0].kind == RunNodeKind::MiniBoss)
        .collect()
}

fn fighting_on(state: &RunState, row: usize) -> RunState {
    let mut state = state.clone();
    state.row = Some(row);
    state.col = 0;
    state.phase = RunPhase::Fight;
    state
}

fn hold(state: &mut RunState, id: &str) {
    state.artifacts.push(RunArtifact {
        id: id.into(),
        level: 1,
    });
}

fn offered(state: &RunState) -> Option<String> {
    match &state.phase {
        RunPhase::Reward { artifact, .. } => artifact.clone(),
        other => panic!("not a reward: {other:?}"),
    }
}

fn gold_or_better_player_relic(content: &RunContent, id: &str) -> bool {
    let def = passive_def(content, id).expect("an offered relic is in the content");
    matches!(def.kind, RunPassiveKind::Combat | RunPassiveKind::Economic)
        && !def.unobtainable
        && def.tier >= Some(RUN_MINI_BOSS_DROP_TIER)
}

#[test]
fn r3286000_a_won_mini_boss_whose_drop_is_held_offers_another_relic_of_gold_or_better() {
    let content = content();
    for n in 0..20 {
        let run_setup = RunSetup {
            seed: run_seed(&format!("r3286000-{n}")),
            ..setup(&content)
        };
        let mut state = run_create(&run_setup, &RunUnlocks::default(), &content).unwrap();
        let row = mini_boss_rows(&state)[0];
        let drop_id = state.map[row][0]
            .artifact
            .clone()
            .expect("a mini-boss is dealt a drop");
        hold(&mut state, &drop_id);
        let fight = fighting_on(&state, row);
        let reward = act(&fight, &content, won(20));
        let other = offered(&reward).expect("a relic is offered");
        assert_ne!(other, drop_id, "seed {n}");
        assert!(!held_ids(&state).contains(&other.as_str()), "seed {n}");
        assert!(gold_or_better_player_relic(&content, &other), "seed {n}");
        assert_eq!(
            offered(&act(&fight, &content, won(20))),
            Some(other),
            "one state, one offer"
        );
    }
}

#[test]
fn r3286000_two_mini_bosses_dealt_one_drop_offer_it_at_the_first_and_another_relic_at_the_second() {
    let content = content();
    let state = (0..200)
        .map(|n| RunSetup {
            seed: run_seed(&format!("r3286000-both-{n}")),
            ..setup(&content)
        })
        .map(|run_setup| run_create(&run_setup, &RunUnlocks::default(), &content).unwrap())
        .find(|s| {
            let rows = mini_boss_rows(s);
            s.map[rows[0]][0].artifact == s.map[rows[1]][0].artifact
        })
        .expect("a seed deals both mini-bosses one drop");
    let rows = mini_boss_rows(&state);
    let drop_id = state.map[rows[0]][0]
        .artifact
        .clone()
        .expect("a mini-boss is dealt a drop");

    let first = act(&fighting_on(&state, rows[0]), &content, won(20));
    assert_eq!(offered(&first), Some(drop_id.clone()));
    let taken = act(&first, &content, RunAction::TakeArtifact { take: true });
    assert!(held_ids(&taken).contains(&drop_id.as_str()));

    let second = act(&fighting_on(&taken, rows[1]), &content, won(20));
    let other = offered(&second).expect("a relic is offered at the second mini-boss");
    assert_ne!(other, drop_id);
    assert!(!held_ids(&taken).contains(&other.as_str()));
    assert!(gold_or_better_player_relic(&content, &other));
}

#[test]
fn r3286000_with_no_relic_left_to_offer_the_reward_has_none() {
    let content = content();
    let mut state = start(&content);
    let gold_or_better: Vec<String> = content
        .passives
        .iter()
        .filter(|p| gold_or_better_player_relic(&content, &p.id))
        .map(|p| p.id.clone())
        .collect();
    assert!(gold_or_better.len() >= 2, "{gold_or_better:?}");
    for id in &gold_or_better {
        if !held_ids(&state).contains(&id.as_str()) {
            hold(&mut state, id);
        }
    }
    let below_gold_is_open = content.passives.iter().any(|p| {
        matches!(p.kind, RunPassiveKind::Combat | RunPassiveKind::Economic)
            && !p.unobtainable
            && !held_ids(&state).contains(&p.id.as_str())
            && p.tier < Some(RUN_MINI_BOSS_DROP_TIER)
    });
    assert!(below_gold_is_open, "the floor, not an empty pool, leaves nothing");

    let rows = mini_boss_rows(&state);
    assert!(!rows.is_empty());
    for row in rows {
        let reward = act(&fighting_on(&state, row), &content, won(20));
        assert!(
            matches!(reward.phase, RunPhase::Reward { artifact: None, ref packs } if !packs.is_empty()),
            "{:?}",
            reward.phase
        );
    }
}

/// R3286000: a won mini-boss dealt no drop rolls Gold-or-better-or-nothing, never a lower relic, even with
/// Bronze and Silver open (trimming the Gold-or-better relics, which the deal never runs out of).
#[test]
fn r3286000_a_won_mini_boss_dealt_no_drop_rolls_gold_or_better_or_none() {
    let full = content();
    let mut content = full.clone();
    content.passives.retain(|p| {
        !(matches!(p.kind, RunPassiveKind::Combat | RunPassiveKind::Economic)
            && !p.unobtainable
            && p.tier >= Some(RUN_MINI_BOSS_DROP_TIER))
    });
    assert!(
        content.passives.iter().any(|p| {
            matches!(p.kind, RunPassiveKind::Combat | RunPassiveKind::Economic) && !p.unobtainable
        }),
        "a lower relic is still open"
    );
    let run_setup = RunSetup {
        artifacts: vec!["temp-picky".into()],
        ..setup(&full)
    };
    let state = run_create(&run_setup, &RunUnlocks::default(), &content).unwrap();
    let rows = mini_boss_rows(&state);
    assert!(!rows.is_empty());
    for row in rows {
        assert_eq!(
            state.map[row][0].artifact, None,
            "row {row}: no Gold-or-better relic was left to deal"
        );
        let reward = act(&fighting_on(&state, row), &content, won(20));
        assert_eq!(offered(&reward), None, "row {row}");
        assert!(
            matches!(reward.phase, RunPhase::Reward { ref packs, .. } if !packs.is_empty()),
            "{:?}",
            reward.phase
        );
    }
}

#[test]
fn the_artifact_comes_before_the_pack_and_greedy_keeps_one_more() {
    let content = content();
    let mut state = start(&content);
    state.phase = RunPhase::Reward {
        artifact: Some("temp-coupon".into()),
        packs: vec![RunPackKind::Random],
    };
    assert!(run_reduce(&state, &content, &RunAction::OpenPack { index: 0 }).is_err());
    state = act(&state, &content, RunAction::TakeArtifact { take: false });
    state = act(&state, &content, RunAction::OpenPack { index: 0 });
    let RunPhase::Pack { cards, keep } = state.phase.clone() else {
        panic!("a pack is open")
    };
    assert_eq!(keep, RUN_KEEP + 1, "the starting Greedy");
    assert_eq!(cards.len(), RUN_PACK_SIZE);
    assert!(
        cards
            .iter()
            .all(|id| !is_boss_card(card_def(&content, id).unwrap()))
    );
    assert!(
        run_reduce(
            &state,
            &content,
            &RunAction::Keep {
                cards: cards[..RUN_KEEP].to_vec()
            }
        )
        .is_err()
    );
    assert!(
        run_reduce(&state, &content, &RunAction::Keep { cards: Vec::new() }).is_err(),
        "no Skip passive"
    );
    let kept = act(
        &state,
        &content,
        RunAction::Keep {
            cards: cards[..keep].to_vec(),
        },
    );
    assert_eq!(kept.deck.len(), RUN_STARTER_SIZE + keep);
}

#[test]
fn a_campfire_gains_max_hp_makes_radiant_buffs_or_removes_two() {
    let content = content();
    let mut state = start(&content);
    state.phase = RunPhase::Campfire;
    let rested = act(&state, &content, RunAction::GainMaxHp);
    assert_eq!(rested.max_hp_bonus, RUN_CAMPFIRE_MAX_HP);
    assert_eq!(rested.hp, RUN_MAX_HP + RUN_CAMPFIRE_MAX_HP);
    assert_eq!(rested.hp, run_max_hp(&rested, &content));
    assert_eq!(rested.stats.healed, 0);
    assert_eq!(rested.phase, RunPhase::Map);
    assert!(act(&state, &content, RunAction::MakeRadiant { index: 0 }).deck[0].radiant);
    assert_eq!(
        act(&state, &content, RunAction::Buff { index: 0 }).deck[0].buffs,
        1
    );
    let removed = act(&state, &content, RunAction::RemoveCards { indices: vec![0, 3] });
    assert_eq!(removed.deck.len(), RUN_STARTER_SIZE - RUN_CAMPFIRE_REMOVE);
    assert!(!in_deck(&removed, &state.deck[0].id) && !in_deck(&removed, &state.deck[3].id));
    assert!(run_reduce(&state, &content, &RunAction::RemoveCards { indices: vec![1, 1] }).is_err());
}

#[test]
// R3584000: a win of any kind adds `RUN_WIN_MAX_HP`, then refills HP; the refill is not healing.
fn r3584000_a_won_fight_of_each_kind_raises_max_hp_and_refills() {
    let content = content();
    for kind in [
        RunNodeKind::Fight,
        RunNodeKind::Elite,
        RunNodeKind::Ghost,
        RunNodeKind::MiniBoss,
        RunNodeKind::Boss,
    ] {
        let mut state = start(&content);
        state.map[0][0].kind = kind;
        let max_before = run_max_hp(&state, &content);
        let reward = act(&fighting_on(&state, 0), &content, won(1));
        assert_eq!(reward.max_hp_bonus, RUN_WIN_MAX_HP, "{kind:?}");
        assert_eq!(reward.hp, max_before + RUN_WIN_MAX_HP, "{kind:?}");
        assert_eq!(reward.hp, run_max_hp(&reward, &content), "{kind:?}");
        assert_eq!(reward.stats.damage_taken, max_before - 1, "{kind:?}");
        assert_eq!(reward.stats.healed, 0, "{kind:?}");
    }
}

#[test]
fn r3584000_a_second_win_stacks_on_the_first() {
    let content = content();
    let state = start(&content);
    let row: usize = (0..state.map.len())
        .filter(|r| state.map[*r][0].kind == RunNodeKind::Fight)
        .nth(1)
        .expect("a second fight row");
    let once = act(&fighting_on(&state, 0), &content, won(1));
    let twice = act(&fighting_on(&once, row), &content, won(1));
    assert_eq!(twice.max_hp_bonus, 2 * RUN_WIN_MAX_HP);
    assert_eq!(twice.hp, run_max_hp(&twice, &content));
    assert_eq!(twice.hp, RUN_MAX_HP + 2 * RUN_WIN_MAX_HP);
}

#[test]
fn r3584000_a_relic_or_blessing_max_hp_effect_stacks_on_the_bonus_once_per_level() {
    let content = content();
    let mut state = start(&content);
    state.max_hp_bonus = RUN_WIN_MAX_HP;
    assert_eq!(run_max_hp(&state, &content), RUN_MAX_HP + RUN_WIN_MAX_HP);
    hold(&mut state, "temp-big-heart");
    assert_eq!(run_max_hp(&state, &content), RUN_MAX_HP + RUN_WIN_MAX_HP + 5);
    state.artifacts[1].level = 2;
    assert_eq!(run_max_hp(&state, &content), RUN_MAX_HP + RUN_WIN_MAX_HP + 10);
    state.blessings.push("temp-blessing-vitality".into());
    assert_eq!(run_max_hp(&state, &content), RUN_MAX_HP + RUN_WIN_MAX_HP + 20);
}

#[test]
fn r3584001_an_event_option_trades_max_hp_and_hp_follows_it() {
    let content = content();
    let mut state = start(&content);
    state.phase = RunPhase::Event {
        id: "temp-event-stranger".into(),
    };
    let max_before = run_max_hp(&state, &content);
    let after = act(&state, &content, RunAction::Choose { index: 1 });
    assert_eq!(after.max_hp_bonus, -5);
    assert_eq!(after.hp, max_before - 5);
    assert_eq!(after.hp, run_max_hp(&after, &content));
    assert_eq!(after.coins, 50);
    assert_eq!(after.stats.damage_taken, 5);
    assert_eq!(after.stats.healed, 0);
    assert_eq!(after.phase, RunPhase::Map);
}

#[test]
fn r3584001_an_event_refused_below_one_max_hp_leaves_the_state_unchanged() {
    let content = content();
    let mut state = start(&content);
    for _ in 0..5 {
        state.phase = RunPhase::Event {
            id: "temp-event-stranger".into(),
        };
        state = act(&state, &content, RunAction::Choose { index: 1 });
    }
    assert_eq!(run_max_hp(&state, &content), RUN_MAX_HP - 25);
    assert_eq!(state.hp, RUN_MAX_HP - 25);
    state.phase = RunPhase::Event {
        id: "temp-event-stranger".into(),
    };
    let before = state.clone();
    let err = run_reduce(&state, &content, &RunAction::Choose { index: 1 }).unwrap_err();
    assert!(err.contains("not enough max Health"), "{err}");
    assert_eq!(state, before, "a refused option leaves the state unchanged");
}

/// R3584001: the floor is max HP 1: an option leaving exactly 1 is taken, one leaving 0 refused.
#[test]
fn an_event_option_may_leave_exactly_one_max_hp() {
    let content = content();
    let mut state = start(&content);
    state.max_hp_bonus = 6 - RUN_MAX_HP;
    state.hp = 6;
    assert_eq!(run_max_hp(&state, &content), 6);
    state.phase = RunPhase::Event {
        id: "temp-event-stranger".into(),
    };
    let state = act(&state, &content, RunAction::Choose { index: 1 });
    assert_eq!(run_max_hp(&state, &content), 1);
    assert_eq!(state.hp, 1);
    assert_eq!(state.phase, RunPhase::Map);
}

#[test]
fn a_shop_refuses_what_the_run_cannot_pay() {
    let content = content();
    let mut state = start(&content);
    let mut rng = Rng::new("shop", 0);
    state.phase = RunPhase::Shop {
        stock: roll_shop(&state, &content, &mut rng),
    };
    assert!(
        run_reduce(&state, &content, &RunAction::Buy { index: 0 })
            .unwrap_err()
            .contains("Coins needed")
    );
    state.coins = 500;
    state.tickets = RUN_RADIANT_TICKETS;
    state = act(&state, &content, RunAction::Buy { index: 0 });
    assert_eq!(state.deck.len(), RUN_STARTER_SIZE + 1);
    assert!(
        run_reduce(&state, &content, &RunAction::Buy { index: 0 })
            .unwrap_err()
            .contains("sold")
    );
    state = act(&state, &content, RunAction::MakeRadiant { index: 0 });
    assert!(state.deck[0].radiant);
    assert!(
        run_reduce(&state, &content, &RunAction::Buff { index: 0 })
            .unwrap_err()
            .contains("Tickets needed")
    );
}

#[test]
fn the_shop_prices_are_what_each_service_spends_with_a_discount_held_and_none_for_a_top_level_relic() {
    let content = content();
    let mut state = start(&content);
    state.artifacts = vec![
        RunArtifact {
            id: "temp-coupon".into(),
            level: 2,
        },
        RunArtifact {
            id: "temp-greedy".into(),
            level: 1,
        },
        RunArtifact {
            id: "temp-big-heart".into(),
            level: RUN_ARTIFACT_LEVEL_MAX,
        },
    ];
    state.coins = 1_000;
    state.tickets = 1_000;
    state.phase = RunPhase::Shop {
        stock: roll_shop(&state, &content, &mut Rng::new("shop", 0)),
    };
    let prices = run_shop_prices(&state, &content);
    assert!(
        prices.remove_coins < RUN_REMOVE_PRICE,
        "the held coupon discounts"
    );

    let spent = |action: RunAction| {
        let after = act(&state, &content, action);
        (state.coins - after.coins, state.tickets - after.tickets)
    };
    assert_eq!(
        spent(RunAction::RemoveCard { index: 0 }),
        (prices.remove_coins, 0)
    );
    assert_eq!(
        spent(RunAction::MakeRadiant { index: 0 }),
        (0, prices.radiant_tickets)
    );
    assert_eq!(spent(RunAction::Buff { index: 0 }), (0, prices.buff_tickets));

    assert_eq!(
        prices.level_tickets,
        vec![Some(RUN_LEVEL_TICKETS * 2), Some(RUN_LEVEL_TICKETS), None]
    );
    for (index, price) in prices.level_tickets.iter().enumerate() {
        match price {
            Some(price) => assert_eq!(spent(RunAction::LevelArtifact { index }), (0, *price)),
            None => assert!(run_reduce(&state, &content, &RunAction::LevelArtifact { index }).is_err()),
        }
    }

    let RunPhase::Shop { stock } = &state.phase else {
        panic!("a shop is open")
    };
    assert_eq!(prices.stock_coins.len(), stock.len());
    for (index, coins) in prices.stock_coins.iter().enumerate() {
        let after = act(&state, &content, RunAction::Buy { index });
        assert_eq!(state.coins - after.coins, *coins, "stock item {index}");
    }
    assert!(
        prices
            .stock_coins
            .iter()
            .zip(stock)
            .any(|(coins, item)| *coins < item.price),
        "the discount reaches the stock"
    );

    let plain = start(&content);
    let outside = run_shop_prices(&plain, &content);
    assert!(outside.stock_coins.is_empty(), "no stock outside a shop");
    assert_eq!(outside.remove_coins, RUN_REMOVE_PRICE, "no discount relic held");
}

#[test]
fn bosses_and_curses_multiply_the_score() {
    let content = content();
    let mut state = start(&content);
    state.row = Some(0);
    state.stats.fights_won = 1;
    let base = run_score(&state, &content);
    assert_eq!(base, RUN_SCORE_ROW + i64::from(RUN_SCORE_FIGHT.fight));
    state.stats.fights_won = 2;
    state.stats.mini_bosses_won = 1;
    let one_mini = (RUN_SCORE_ROW + i64::from(RUN_SCORE_FIGHT.fight + RUN_SCORE_FIGHT.mini_boss))
        * RUN_SCORE_MINI_BOSS_PERCENT
        / i64::from(PERCENT);
    assert_eq!(run_score(&state, &content), one_mini);
    state.curses = vec!["temp-curse-3".into()];
    let cursed = one_mini * (i64::from(PERCENT) + 3 * RUN_SCORE_CURSE_POINT_PERCENT) / i64::from(PERCENT);
    assert_eq!(run_score(&state, &content), cursed);

    let plain = play_out(&content, &setup(&content)).0;
    let mut cursed_setup = setup(&content);
    cursed_setup.curses = vec!["temp-curse-2".into()];
    let cursed = play_out(&content, &cursed_setup).0;
    assert!(run_score(&cursed, &content) > run_score(&plain, &content));
    assert!(run_embers(run_score(&plain, &content)) > 0);
}

#[test]
fn r2922001_every_placeholder_curse_and_combat_artifact_has_a_fight_effect_its_text_states() {
    // R2922001: each placeholder curse and Combat artifact changes a fight, its text saying how; no other
    // does.
    let content = content();
    let amount = |effect: RunFightEffect| match effect {
        RunFightEffect::EnemyHealth { n }
        | RunFightEffect::EnemyOpeningCards { n }
        | RunFightEffect::EnemyMana { n }
        | RunFightEffect::OwnOpeningCards { n }
        | RunFightEffect::OwnArmor { n } => n,
    };
    let combat = content
        .passives
        .iter()
        .filter(|p| p.kind == RunPassiveKind::Combat)
        .map(|p| (&p.id, &p.text, p.fight_effect));
    let curses = content.curses.iter().map(|c| (&c.id, &c.text, c.fight_effect));
    for (id, text, effect) in combat.chain(curses) {
        let effect = effect.unwrap_or_else(|| panic!("{id} has a fight effect"));
        let n = amount(effect);
        assert!(n > 0, "{id}");
        assert!(text.contains(&n.to_string()), "{id}: {text:?} states {n}");
        for nothing in ["no fight", "nothing in a fight", "do nothing"] {
            assert!(!text.contains(nothing), "{id}: {text:?}");
        }
    }
    for passive in content
        .passives
        .iter()
        .filter(|p| p.kind != RunPassiveKind::Combat)
    {
        assert_eq!(passive.fight_effect, None, "{}", passive.id);
    }

    let json =
        |id: &str| serde_json::to_value(content.passives.iter().find(|p| p.id == id).unwrap()).unwrap();
    assert!(json("temp-picky").get("fightEffect").is_none());
    assert_eq!(
        json("temp-thick-skin")["fightEffect"],
        serde_json::json!({"type": "ownArmor", "n": 3})
    );
}

#[test]
fn r5243000_the_two_armor_artifacts_state_3_and_6_armor_for_each_level() {
    // R5243000: Thick Skin gives 3 Armor a level and the Crown 6, sized for Armor that wears (R5183000).
    let content = content();
    let passive = |id: &str| content.passives.iter().find(|p| p.id == id).unwrap();
    let thick_skin = passive("temp-thick-skin");
    let crown = passive("temp-crown");
    assert_eq!(thick_skin.fight_effect, Some(RunFightEffect::OwnArmor { n: 3 }));
    assert_eq!(crown.fight_effect, Some(RunFightEffect::OwnArmor { n: 6 }));
    assert!(
        thick_skin.text.contains("3 Armor for each level"),
        "{}",
        thick_skin.text
    );
    assert!(crown.text.contains("6 Armor for each level"), "{}", crown.text);
}

#[test]
fn placeholder_artifacts_with_a_map_effect_say_it_counts_for_each_level() {
    // §15: an artifact's map effect counts per level, a blessing's once, so artifact texts say "for each
    // level" (as R2922001's Combat texts do) and no blessing's does.
    let content = content();
    let amount = |effect: RunEffect| match effect {
        RunEffect::KeepMore { n }
        | RunEffect::PackSize { n }
        | RunEffect::CoinsPerFight { n }
        | RunEffect::TicketsPerFight { n }
        | RunEffect::MaxHp { n } => n,
        RunEffect::Skip { coins } => coins,
        RunEffect::ShopDiscount { percent } => percent,
    };
    for passive in content
        .passives
        .iter()
        .filter(|p| p.kind == RunPassiveKind::Economic)
    {
        assert!(passive.effect.is_some(), "{} has a map effect", passive.id);
    }
    let (blessings, artifacts): (Vec<_>, Vec<_>) = content
        .passives
        .iter()
        .filter_map(|p| p.effect.map(|effect| (p, effect)))
        .partition(|(p, _)| p.kind == RunPassiveKind::Blessing);
    assert!(!artifacts.is_empty() && !blessings.is_empty());
    for (passive, effect) in artifacts {
        let (id, text) = (&passive.id, &passive.text);
        let n = amount(effect);
        assert!(text.contains(&n.to_string()), "{id}: {text:?} states {n}");
        assert!(
            text.contains("for each level"),
            "{id}: {text:?} says for each level"
        );
        if matches!(effect, RunEffect::KeepMore { .. }) {
            assert!(
                text.contains(&RUN_KEEP_MAX.to_string()),
                "{id}: {text:?} names its cap"
            );
        }
    }
    for (passive, _) in blessings {
        assert!(
            !passive.text.contains("for each level"),
            "{}: {:?} counts once",
            passive.id,
            passive.text
        );
    }
}

// The mutation audit (#3513): each test below kills a mutant `sh scripts/mutants.sh run` left alive.

/// A fresh run at row `rows` (1-based) with `wins` (normal, elites, ghosts) and `report` (damage, healing,
/// cards drawn) in its stats.
fn scored_run(content: &RunContent, rows: usize, wins: (i32, i32, i32), report: (i32, i32, i32)) -> RunState {
    let (normal, elites, ghosts) = wins;
    let (dealt, healed, drawn) = report;
    let mut state = start(content);
    state.row = Some(rows - 1);
    state.stats = RunStats {
        fights_won: normal + elites + ghosts,
        elites_won: elites,
        ghosts_won: ghosts,
        damage_dealt: dealt,
        healing_done: healed,
        cards_drawn: drawn,
        ..RunStats::default()
    };
    state
}

/// §15.10: the score is `RUN_SCORE_ROW` per row, `RUN_SCORE_FIGHT` per win by kind, each report point at its
/// weight.
#[test]
fn the_score_counts_every_row_win_and_report_point_at_its_own_weight() {
    let content = content();
    let rows = 5;
    let (normal, elites, ghosts) = (4, 2, 3);
    let (dealt, healed, drawn) = (7, 11, 13);
    let state = scored_run(&content, rows, (normal, elites, ghosts), (dealt, healed, drawn));
    let win = |kind: RunNodeKind, n: i32| i64::from(RUN_SCORE_FIGHT.of(kind)) * i64::from(n);
    let expected = RUN_SCORE_ROW * i64::try_from(rows).unwrap()
        + win(RunNodeKind::Fight, normal)
        + win(RunNodeKind::Elite, elites)
        + win(RunNodeKind::Ghost, ghosts)
        + RUN_SCORE_DAMAGE * i64::from(dealt)
        + RUN_SCORE_HEALING * i64::from(healed)
        + RUN_SCORE_CARD_DRAWN * i64::from(drawn);
    assert_eq!(run_score(&state, &content), expected);
}

/// DR9: the score's terms are its five weighted sums before the percents; with no boss and no curse they sum
/// to the score.
#[test]
fn the_score_terms_are_its_weighted_sums_before_the_percents() {
    let content = content();
    let rows = 5;
    let (normal, elites, ghosts) = (4, 2, 3);
    let (dealt, healed, drawn) = (7, 11, 13);
    let state = scored_run(&content, rows, (normal, elites, ghosts), (dealt, healed, drawn));
    let win = |kind: RunNodeKind, n: i32| i64::from(RUN_SCORE_FIGHT.of(kind)) * i64::from(n);
    let terms = run_score_terms(&state);
    assert_eq!(
        terms,
        RunScoreTerms {
            rows: RUN_SCORE_ROW * i64::try_from(rows).unwrap(),
            wins: win(RunNodeKind::Fight, normal)
                + win(RunNodeKind::Elite, elites)
                + win(RunNodeKind::Ghost, ghosts),
            damage: RUN_SCORE_DAMAGE * i64::from(dealt),
            healing: RUN_SCORE_HEALING * i64::from(healed),
            drawn: RUN_SCORE_CARD_DRAWN * i64::from(drawn),
        }
    );
    assert_eq!(
        terms.sum(),
        terms.rows + terms.wins + terms.damage + terms.healing + terms.drawn
    );
    assert_eq!(terms.sum(), run_score(&state, &content));
}

/// §15.10: the final boss counts its win, then multiplies the score by `RUN_SCORE_FINAL_BOSS_PERCENT`.
#[test]
fn the_final_boss_counts_its_win_then_multiplies_the_score() {
    let content = content();
    let mut state = start(&content);
    state.row = Some(0);
    state.stats.fights_won = 2;
    state.stats.bosses_won = 1;
    let before = RUN_SCORE_ROW
        + i64::from(RUN_SCORE_FIGHT.of(RunNodeKind::Fight))
        + i64::from(RUN_SCORE_FIGHT.of(RunNodeKind::Boss));
    assert_eq!(
        run_score(&state, &content),
        before * RUN_SCORE_FINAL_BOSS_PERCENT / i64::from(PERCENT)
    );
}

#[test]
fn embers_are_the_score_over_its_rate_rounded_down() {
    assert_eq!(run_embers(0), 0);
    assert_eq!(run_embers(RUN_SCORE_PER_EMBER - 1), 0);
    assert_eq!(run_embers(RUN_SCORE_PER_EMBER), 1);
    assert_eq!(run_embers(4 * RUN_SCORE_PER_EMBER - 1), 3);
}

#[test]
fn a_max_hp_relic_adds_its_hp_once_per_level() {
    let content = content();
    let mut state = start(&content);
    state.artifacts.clear();
    assert_eq!(run_max_hp(&state, &content), RUN_MAX_HP);
    let (id, n) = relic_with(&content, |e| match e {
        RunEffect::MaxHp { n } => Some(n),
        _ => None,
    });
    let level = 2;
    state.artifacts = vec![RunArtifact { id, level }];
    assert_eq!(run_max_hp(&state, &content), RUN_MAX_HP + n * level);
}

/// §15.3: a curse the content lacks is refused, as is content lacking a normal, elite, mini-boss or
/// final-boss enemy or an event.
#[test]
fn an_unknown_curse_and_content_missing_an_enemy_tier_or_an_event_are_refused() {
    let content = content();
    let unlocks = RunUnlocks::default();
    let mut cursed = setup(&content);
    cursed.curses = vec![content.curses[0].id.clone()];
    assert!(run_check_setup(&cursed, &unlocks, &content).is_ok());
    cursed.curses = vec!["no-such-curse".into()];
    let refused = run_check_setup(&cursed, &unlocks, &content).unwrap_err();
    assert!(refused.contains("is no curse"), "{refused}");

    for tier in [
        RunNodeKind::Fight,
        RunNodeKind::Elite,
        RunNodeKind::MiniBoss,
        RunNodeKind::Boss,
    ] {
        let mut thin = content.clone();
        thin.enemies.retain(|e| e.tier != tier);
        let refused = run_create(&setup(&content), &unlocks, &thin).unwrap_err();
        assert!(refused.contains(&format!("no {tier:?} enemy")), "{refused}");
    }
    let mut eventless = content.clone();
    eventless.events.clear();
    let refused = run_create(&setup(&content), &unlocks, &eventless).unwrap_err();
    assert!(refused.contains("no event"), "{refused}");
}

/// R4067000: a setup listing a curse twice is refused by check, create and fold, naming it.
#[test]
fn r4067000_a_curse_listed_twice_is_refused() {
    let content = content();
    let id = content.curses[0].id.clone();
    let mut cursed = setup(&content);
    cursed.curses = vec![id.clone(), id.clone()];
    let refused = run_check_setup(&cursed, &RunUnlocks::default(), &content).unwrap_err();
    assert!(refused.contains(&id), "{refused}");
    assert!(refused.contains("is taken twice"), "{refused}");
    let refused = run_create(&cursed, &RunUnlocks::default(), &content).unwrap_err();
    assert!(refused.contains(&id), "{refused}");
    assert!(refused.contains("is taken twice"), "{refused}");
    let file = RunFile {
        setup: cursed,
        unlocks: RunUnlocks::default(),
        log: Vec::new(),
    };
    let refused = run_fold(&file, &content).unwrap_err();
    assert!(refused.contains(&id), "{refused}");
    assert!(refused.contains("is taken twice"), "{refused}");
}

#[test]
fn r4067000_distinct_curses_are_accepted_unchanged() {
    let content = content();
    let mut distinct = setup(&content);
    distinct.curses = vec![content.curses[0].id.clone(), content.curses[1].id.clone()];
    assert_eq!(
        run_check_setup(&distinct, &RunUnlocks::default(), &content),
        Ok(())
    );
    let state = run_create(&distinct, &RunUnlocks::default(), &content).unwrap();
    let points: i32 = content.curses[..2].iter().map(|c| c.points).sum();
    assert_eq!(run_curse_points(&state, &content), points);
    let mut scored = state;
    scored.row = Some(0);
    scored.stats.fights_won = 1;
    let base = RUN_SCORE_ROW + i64::from(RUN_SCORE_FIGHT.fight);
    assert_eq!(
        run_score(&scored, &content),
        base * (i64::from(PERCENT) + i64::from(points) * RUN_SCORE_CURSE_POINT_PERCENT) / i64::from(PERCENT)
    );
}

/// §15.5: tiles are dealt by `RUN_TILE_WEIGHTS`: a roll under the first weight is the first item, and so on.
#[test]
fn a_weighted_draw_gives_each_item_its_own_span_of_rolls() {
    let rows = [('a', 2), ('b', 3), ('c', 4)];
    let total: i32 = rows.iter().map(|(_, w)| w).sum();
    let mut rolled = Vec::new();
    for cursor in 0..1024 {
        let roll = Rng::new("weighted", cursor).int(total);
        let mut floor = 0;
        let expected = rows
            .iter()
            .find(|(_, w)| {
                floor += w;
                roll < floor
            })
            .unwrap()
            .0;
        assert_eq!(
            weighted(&rows, &mut Rng::new("weighted", cursor)),
            expected,
            "roll {roll}"
        );
        rolled.push(roll);
    }
    for roll in 0..total {
        assert!(rolled.contains(&roll), "roll {roll} came up");
    }
}

/// §15.5: a fight node is an Elite on a first roll under `RUN_ELITE_PERCENT`, else a Ghost on a second under
/// `RUN_GHOST_PERCENT`, else a Fight; a roll at a percent is not under it.
#[test]
fn a_fight_node_is_an_elite_or_a_ghost_on_a_roll_under_its_percent() {
    let (mut at_elite, mut at_ghost) = (false, false);
    for cursor in 0..4096 {
        let mut probe = Rng::new("kind", cursor);
        let (first, second) = (probe.int(PERCENT), probe.int(PERCENT));
        let expected = if first < RUN_ELITE_PERCENT {
            RunNodeKind::Elite
        } else if second < RUN_GHOST_PERCENT {
            RunNodeKind::Ghost
        } else {
            RunNodeKind::Fight
        };
        assert_eq!(
            fight_kind(&mut Rng::new("kind", cursor)),
            expected,
            "rolls {first}, {second}"
        );
        at_elite |= first == RUN_ELITE_PERCENT;
        at_ghost |= first > RUN_ELITE_PERCENT && second == RUN_GHOST_PERCENT;
    }
    assert!(at_elite && at_ghost, "a roll at each percent came up");
}

/// §15.7: a won fight offers a relic on a roll under `RUN_ARTIFACT_PERCENT`, never at it.
#[test]
fn a_fights_relic_comes_on_a_roll_under_its_percent_not_at_it() {
    let content = content();
    let state = start(&content);
    let percent = RUN_ARTIFACT_PERCENT.of(RunNodeKind::Fight);
    let cursor_at = |roll: i32| {
        (0..u32::MAX)
            .find(|&cursor| Rng::new("relic", cursor).int(PERCENT) == roll)
            .unwrap()
    };
    let offer = |cursor: u32| {
        roll_reward_artifact(
            &state,
            &content,
            RunNodeKind::Fight,
            None,
            &mut Rng::new("relic", cursor),
        )
    };
    assert_eq!(offer(cursor_at(percent)), None);
    assert!(offer(cursor_at(percent - 1)).is_some());
}

/// §15.8: a chest holds `RUN_CHEST_COINS` and `RUN_CHEST_TICKETS`; §15.10 counts what it paid.
#[test]
fn a_chest_pays_its_coins_and_tickets_and_the_stats_count_them() {
    let content = content();
    let mut state = start(&content);
    assert_eq!((state.coins, state.tickets), (0, 0));
    state.map[0] = vec![RunNode {
        kind: RunNodeKind::Chest,
        enemy: None,
        event: None,
        artifact: None,
        column: 0,
        next: Vec::new(),
    }];
    let opened = act(&state, &content, RunAction::Go { col: 0 });
    assert_eq!(
        (opened.coins, opened.tickets),
        (RUN_CHEST_COINS, RUN_CHEST_TICKETS)
    );
    assert_eq!(
        (opened.stats.coins_earned, opened.stats.tickets_earned),
        (RUN_CHEST_COINS, RUN_CHEST_TICKETS)
    );
    assert_eq!(opened.stats.chests_opened, 1);
}

/// §15.8: a shop's price is exactly enough; §15.10 counts the Coins and Tickets spent.
#[test]
fn exactly_the_price_pays_and_the_stats_count_what_was_spent() {
    let content = content();
    let mut state = start(&content);
    state.phase = RunPhase::Shop {
        stock: roll_shop(&state, &content, &mut Rng::new("shop", 0)),
    };
    let price = run_shop_prices(&state, &content).stock_coins[0];
    assert!(price > 0);
    state.coins = price;
    let bought = act(&state, &content, RunAction::Buy { index: 0 });
    assert_eq!((bought.coins, bought.stats.coins_spent), (0, price));
    state.tickets = RUN_RADIANT_TICKETS;
    let radiant = act(&state, &content, RunAction::MakeRadiant { index: 0 });
    assert_eq!(
        (radiant.tickets, radiant.stats.tickets_spent),
        (0, RUN_RADIANT_TICKETS)
    );
}

fn relic_with(content: &RunContent, read: impl Fn(RunEffect) -> Option<i32>) -> (String, i32) {
    content
        .passives
        .iter()
        .filter(|p| p.kind != RunPassiveKind::Blessing)
        .find_map(|p| p.effect.and_then(&read).map(|n| (p.id.clone(), n)))
        .expect("a relic with the effect")
}

/// §15.4: a rise of max HP heals by the rise; §15.10 counts the relic taken.
#[test]
fn gaining_a_max_hp_relic_heals_by_its_rise_and_counts_it() {
    let content = content();
    let mut state = start(&content);
    let (id, n) = relic_with(&content, |e| match e {
        RunEffect::MaxHp { n } => Some(n),
        _ => None,
    });
    let hurt = run_max_hp(&state, &content) - 2 * n;
    state.hp = hurt;
    gain_artifact(&mut state, &content, id);
    assert_eq!(state.hp, hurt + n);
    assert_eq!(state.stats.artifacts_taken, 1);
}

/// §15.8: each shop service makes its one change, counted by §15.10; no card is removed past the end or the
/// last.
#[test]
fn each_shop_service_makes_its_change_and_the_stats_count_it() {
    let content = content();
    let mut state = start(&content);
    state.phase = RunPhase::Shop {
        stock: roll_shop(&state, &content, &mut Rng::new("shop", 0)),
    };
    state.coins = 1_000;
    state.tickets = 1_000;
    let bought = act(&state, &content, RunAction::Buy { index: 0 });
    assert_eq!(bought.stats.cards_bought, 1);
    let removed = act(&state, &content, RunAction::RemoveCard { index: 0 });
    assert_eq!(
        (removed.deck.len(), removed.stats.cards_removed),
        (state.deck.len() - 1, 1)
    );
    let radiant = act(&state, &content, RunAction::MakeRadiant { index: 0 });
    assert_eq!(radiant.stats.cards_made_radiant, 1);
    let buffed = act(&state, &content, RunAction::Buff { index: 0 });
    assert_eq!(
        (buffed.deck[0].buffs, buffed.stats.cards_buffed),
        (state.deck[0].buffs + 1, 1)
    );
    let leveled = act(&state, &content, RunAction::LevelArtifact { index: 0 });
    assert_eq!(
        (leveled.artifacts[0].level, leveled.stats.artifacts_leveled),
        (state.artifacts[0].level + 1, 1)
    );
    let past_the_end = RunAction::RemoveCard {
        index: state.deck.len(),
    };
    assert!(run_reduce(&state, &content, &past_the_end).is_err());
    let mut last = state.clone();
    last.deck.truncate(1);
    assert!(run_reduce(&last, &content, &RunAction::RemoveCard { index: 0 }).is_err());
}

/// §15.8: a campfire gains `RUN_CAMPFIRE_MAX_HP` max HP or removes `RUN_CAMPFIRE_REMOVE` cards, leaving one;
/// §15.10 counts both.
#[test]
fn a_campfire_gains_its_max_hp_up_to_the_new_max_or_removes_its_cards_and_the_stats_count_them() {
    let content = content();
    let mut state = start(&content);
    state.phase = RunPhase::Campfire;
    let max = run_max_hp(&state, &content);
    state.hp = 1;
    let rested = act(&state, &content, RunAction::GainMaxHp);
    assert_eq!(rested.max_hp_bonus, RUN_CAMPFIRE_MAX_HP);
    assert_eq!((rested.hp, rested.stats.healed), (1 + RUN_CAMPFIRE_MAX_HP, 0));
    state.hp = max - 1;
    let topped = act(&state, &content, RunAction::GainMaxHp);
    assert_eq!(
        (topped.hp, topped.stats.healed),
        (max - 1 + RUN_CAMPFIRE_MAX_HP, 0)
    );

    let first: Vec<usize> = (0..RUN_CAMPFIRE_REMOVE).collect();
    let removed = act(
        &state,
        &content,
        RunAction::RemoveCards {
            indices: first.clone(),
        },
    );
    assert_eq!(removed.deck.len(), state.deck.len() - RUN_CAMPFIRE_REMOVE);
    assert_eq!(
        removed.stats.cards_removed,
        i32::try_from(RUN_CAMPFIRE_REMOVE).unwrap()
    );
    let mut past_the_end = first.clone();
    *past_the_end.last_mut().unwrap() = state.deck.len();
    let refused = RunAction::RemoveCards {
        indices: past_the_end,
    };
    assert!(run_reduce(&state, &content, &refused).is_err());
    let mut small = state.clone();
    small.deck.truncate(RUN_CAMPFIRE_REMOVE);
    assert!(run_reduce(&small, &content, &RunAction::RemoveCards { indices: first }).is_err());
}

/// §15.8: an event option moves max HP (and HP), Coins and Tickets as it says, refused when it costs more
/// than the run holds; §15.10 counts HP lost and healed and Coins and Tickets spent and earned.
#[test]
fn an_event_option_moves_max_hp_and_pays_or_earns_exactly_what_it_says() {
    let mut content = content();
    let option = |max_hp: i32, coins: i32, tickets: i32| RunEventOption {
        text: String::new(),
        max_hp,
        coins,
        tickets,
        card: false,
        artifact: false,
    };
    let (lost, cost, fee) = (5, 30, 3);
    let (raised, earned, gained) = (7, 50, 2);
    content.events.push(RunEventDef {
        id: "audit-event".into(),
        text: String::new(),
        options: vec![option(-lost, -cost, -fee), option(raised, earned, gained)],
    });
    let mut state = start(&content);
    state.phase = RunPhase::Event {
        id: "audit-event".into(),
    };
    state.hp = run_max_hp(&state, &content);
    state.coins = cost;
    state.tickets = fee;

    let paid = act(&state, &content, RunAction::Choose { index: 0 });
    assert_eq!((paid.hp, paid.coins, paid.tickets), (state.hp - lost, 0, 0));
    assert_eq!(
        (
            paid.stats.damage_taken,
            paid.stats.coins_spent,
            paid.stats.tickets_spent
        ),
        (lost, cost, fee)
    );
    for short in [(cost - 1, fee), (cost, fee - 1)] {
        let mut poor = state.clone();
        (poor.coins, poor.tickets) = short;
        let refused = run_reduce(&poor, &content, &RunAction::Choose { index: 0 }).unwrap_err();
        assert!(refused.contains("not enough to pay"), "{short:?}: {refused}");
    }

    let rich = act(&state, &content, RunAction::Choose { index: 1 });
    assert_eq!(
        (rich.hp, rich.coins, rich.tickets),
        (state.hp + raised, cost + earned, fee + gained)
    );
    assert_eq!(
        (
            rich.stats.healed,
            rich.stats.coins_earned,
            rich.stats.tickets_earned
        ),
        (raised, earned, gained)
    );
}

/// §15.7: a pack keeps exactly its count, of its own cards, each once; a Skip relic may keep none, for Coins;
/// §15.10 counts cards kept and packs skipped.
#[test]
fn a_pack_keeps_exactly_its_count_of_its_own_cards_or_none_for_a_skip_relics_coins() {
    let content = content();
    let mut state = act(&start(&content), &content, RunAction::Go { col: 0 });
    state = act(&state, &content, won(20));
    if matches!(
        state.phase,
        RunPhase::Reward {
            artifact: Some(_),
            ..
        }
    ) {
        state = act(&state, &content, RunAction::TakeArtifact { take: false });
    }
    state = act(&state, &content, RunAction::OpenPack { index: 0 });
    let RunPhase::Pack { cards, keep } = state.phase.clone() else {
        panic!("a pack is open")
    };
    assert!(keep >= 2, "keep {keep}");
    let kept = act(
        &state,
        &content,
        RunAction::Keep {
            cards: cards[..keep].to_vec(),
        },
    );
    assert_eq!(kept.deck.len(), state.deck.len() + keep);
    assert_eq!(kept.stats.cards_kept, i32::try_from(keep).unwrap());

    let mut stranger = cards[..keep].to_vec();
    stranger[0] = state.deck[0].id.clone();
    assert!(run_reduce(&state, &content, &RunAction::Keep { cards: stranger }).is_err());
    let mut twice = cards[..keep].to_vec();
    twice[1] = twice[0].clone();
    assert!(run_reduce(&state, &content, &RunAction::Keep { cards: twice }).is_err());

    let none = RunAction::Keep { cards: Vec::new() };
    assert!(run_reduce(&state, &content, &none).is_err());
    let (picky, coins) = relic_with(&content, |e| match e {
        RunEffect::Skip { coins } => Some(coins),
        _ => None,
    });
    state.artifacts.push(RunArtifact { id: picky, level: 1 });
    let skipped = act(&state, &content, none);
    assert_eq!(
        (skipped.coins, skipped.stats.packs_skipped),
        (state.coins + coins, 1)
    );
}

/// §15.7: after a mini-boss one card or none is extracted: never past the end, never the last.
#[test]
fn extraction_takes_a_card_of_the_deck_but_never_past_its_end_or_the_last() {
    let content = content();
    let mut state = start(&content);
    state.phase = RunPhase::ExtractCard;
    let past_the_end = RunAction::Extract {
        index: Some(state.deck.len()),
    };
    assert!(run_reduce(&state, &content, &past_the_end).is_err());
    let extracted = act(&state, &content, RunAction::Extract { index: Some(0) });
    assert_eq!(extracted.extracted_cards, vec![state.deck[0].id.clone()]);
    state.deck.truncate(1);
    assert!(run_reduce(&state, &content, &RunAction::Extract { index: Some(0) }).is_err());
}

/// §15.7: a won fight pays `RUN_COINS` and `RUN_TICKETS` by kind plus per-fight relics'; §15.6 raises the max
/// by `RUN_WIN_MAX_HP` and refills HP; §15.10 counts the HP lost, the report and the win by kind.
#[test]
fn a_won_fight_pays_by_its_kind_and_relics_and_counts_its_report() {
    let content = content();
    let (coin_relic, coins) = relic_with(&content, |e| match e {
        RunEffect::CoinsPerFight { n } => Some(n),
        _ => None,
    });
    let (ticket_relic, tickets) = relic_with(&content, |e| match e {
        RunEffect::TicketsPerFight { n } => Some(n),
        _ => None,
    });
    let (lost, dealt, healed, drawn, turns) = (4, 7, 3, 9, 6);
    for kind in [RunNodeKind::Elite, RunNodeKind::Ghost] {
        let mut state = start(&content);
        state.artifacts = vec![
            RunArtifact {
                id: coin_relic.clone(),
                level: 1,
            },
            RunArtifact {
                id: ticket_relic.clone(),
                level: 1,
            },
        ];
        let mut node = state.map[0][0].clone();
        node.kind = kind;
        node.artifact = None;
        state.map[0] = vec![node];
        let fighting = act(&state, &content, RunAction::Go { col: 0 });
        let report = RunAction::FightOver {
            won: true,
            hp: fighting.hp - lost,
            damage_dealt: dealt,
            healing_done: healed,
            cards_drawn: drawn,
            turns,
        };
        let after = act(&fighting, &content, report);
        assert_eq!(after.max_hp_bonus, RUN_WIN_MAX_HP, "{kind:?}");
        assert_eq!(after.hp, run_max_hp(&after, &content), "{kind:?}");
        assert_eq!(
            (after.coins, after.tickets),
            (RUN_COINS.of(kind) + coins, RUN_TICKETS.of(kind) + tickets),
            "{kind:?}"
        );
        let s = &after.stats;
        assert_eq!(
            (
                s.damage_taken,
                s.damage_dealt,
                s.healing_done,
                s.cards_drawn,
                s.turns
            ),
            (lost, dealt, healed, drawn, turns),
            "{kind:?}"
        );
        let elite = i32::from(kind == RunNodeKind::Elite);
        assert_eq!((s.elites_won, s.ghosts_won), (elite, 1 - elite), "{kind:?}");
    }
}

#[test]
fn a_lost_fight_counts_its_report_and_every_hp_left_as_lost() {
    let content = content();
    let fighting = act(&start(&content), &content, RunAction::Go { col: 0 });
    let (dealt, healed, drawn, turns) = (7, 3, 9, 6);
    let report = RunAction::FightOver {
        won: false,
        hp: 0,
        damage_dealt: dealt,
        healing_done: healed,
        cards_drawn: drawn,
        turns,
    };
    let lost = act(&fighting, &content, report);
    let s = &lost.stats;
    assert_eq!(
        (
            s.damage_taken,
            s.damage_dealt,
            s.healing_done,
            s.cards_drawn,
            s.turns
        ),
        (fighting.hp, dealt, healed, drawn, turns)
    );
    assert_eq!(lost.hp, 0);
    assert!(matches!(lost.phase, RunPhase::Dead));
}

/// §15.8: a shrine offers up to `RUN_SHRINE_OFFERS` blessings not held; §15.10 counts nodes, events,
/// blessings.
#[test]
fn a_shrine_offers_only_blessings_not_held_and_the_stats_count_nodes_events_and_blessings() {
    let content = content();
    let mut state = start(&content);
    let blessings: Vec<String> = content
        .passives
        .iter()
        .filter(|p| p.kind == RunPassiveKind::Blessing)
        .map(|p| p.id.clone())
        .collect();
    state.blessings = vec![blessings[0].clone()];
    let tile = |kind: RunNodeKind, event: Option<String>| RunNode {
        kind,
        enemy: None,
        event,
        artifact: None,
        column: 0,
        next: Vec::new(),
    };
    state.map[0] = vec![tile(RunNodeKind::Shrine, None)];
    let shrine = act(&state, &content, RunAction::Go { col: 0 });
    let RunPhase::Shrine { offers } = &shrine.phase else {
        panic!("a shrine offers blessings")
    };
    assert_eq!(offers.len(), (blessings.len() - 1).min(RUN_SHRINE_OFFERS));
    assert!(
        offers
            .iter()
            .all(|id| blessings.contains(id) && *id != blessings[0]),
        "{offers:?}"
    );
    assert_eq!(shrine.stats.nodes_visited, 1);
    let blessed = act(&shrine, &content, RunAction::Bless { index: Some(0) });
    assert_eq!(blessed.stats.blessings_taken, 1);

    state.map[0] = vec![tile(RunNodeKind::Event, Some(content.events[0].id.clone()))];
    let event = act(&state, &content, RunAction::Go { col: 0 });
    assert_eq!(event.stats.events_seen, 1);
}

/// §15.8: a chest also holds a relic on a roll under `RUN_CHEST_ARTIFACT_PERCENT`, never at it.
#[test]
fn a_chest_holds_a_relic_on_a_roll_under_its_percent_not_at_it() {
    let content = content();
    let mut state = start(&content);
    state.map[0] = vec![RunNode {
        kind: RunNodeKind::Chest,
        enemy: None,
        event: None,
        artifact: None,
        column: 0,
        next: Vec::new(),
    }];
    let relics_at = |roll: i32| {
        let mut at = state.clone();
        at.rng_cursor = (0..u32::MAX)
            .find(|&cursor| Rng::new(&state.seed, cursor).int(PERCENT) == roll)
            .unwrap();
        act(&at, &content, RunAction::Go { col: 0 }).artifacts.len()
    };
    let held = state.artifacts.len();
    assert_eq!(relics_at(RUN_CHEST_ARTIFACT_PERCENT), held);
    assert_eq!(relics_at(RUN_CHEST_ARTIFACT_PERCENT - 1), held + 1);
}

/// §15.7: a pack shows `RUN_PACK_SIZE` cards plus the relics' more; the beaten enemy's pack holds only its
/// deck's cards the run lacks, a set's, type's or rarity's only theirs.
#[test]
fn a_pack_shows_its_size_plus_the_relics_and_only_cards_of_its_kind() {
    let content = content();
    let mut state = start(&content);
    state.artifacts.clear();
    let mut rng = Rng::new("pack", 0);
    assert_eq!(
        open_pack(&state, &content, &RunPackKind::Random, &mut rng).len(),
        RUN_PACK_SIZE
    );
    let (wide, more) = relic_with(&content, |e| match e {
        RunEffect::PackSize { n } => Some(n),
        _ => None,
    });
    state.artifacts = vec![RunArtifact { id: wide, level: 1 }];
    assert_eq!(
        open_pack(&state, &content, &RunPackKind::Random, &mut rng).len(),
        RUN_PACK_SIZE + usize::try_from(more).unwrap()
    );
    state.artifacts.clear();

    let def = |id: &String| content.pool.iter().find(|c| &c.id == id).unwrap();
    let sample = def(&open_pack(&state, &content, &RunPackKind::Random, &mut rng)[0]);
    for kind in [
        RunPackKind::Set { set: sample.set },
        RunPackKind::CardType {
            card_type: sample.card_type,
        },
        RunPackKind::Rarity {
            rarity: sample.rarity,
        },
    ] {
        let pack = open_pack(&state, &content, &kind, &mut rng);
        assert!(!pack.is_empty(), "{kind:?}");
        let fits = |card: &RunPoolCard| match &kind {
            RunPackKind::Set { set } => card.set == *set,
            RunPackKind::CardType { card_type } => card.card_type == *card_type,
            RunPackKind::Rarity { rarity } => card.rarity == *rarity,
            _ => unreachable!("a filtered pack"),
        };
        assert!(pack.iter().all(|id| fits(def(id))), "{kind:?}: {pack:?}");
    }

    state.row = Some(0);
    state.col = 0;
    let enemy = state.map[0][0].enemy.clone().expect("the first row is fights");
    let boss = open_pack(&state, &content, &RunPackKind::Boss, &mut rng);
    assert!(!boss.is_empty());
    assert!(
        boss.iter()
            .all(|id| enemy.deck.contains(id) && !in_deck(&state, id)),
        "{boss:?}"
    );
}

/// A saved run may still offer a pack of a tag no card carries any more: it opens as a random pack.
#[test]
fn r8851003_a_pack_of_a_tag_no_card_carries_opens_as_a_random_one() {
    let content = content();
    let mut state = start(&content);
    state.artifacts.clear();
    let gone = RunPackKind::Tag {
        tag: "Faction".into(),
    };
    let pack = open_pack(&state, &content, &gone, &mut Rng::new("gone", 0));
    assert_eq!(pack.len(), RUN_PACK_SIZE);
    assert_eq!(
        pack,
        open_pack(&state, &content, &RunPackKind::Random, &mut Rng::new("gone", 0))
    );

    let tag = open_pool(&content)
        .find_map(|c| c.tags.first().cloned())
        .expect("the pool has a tag");
    let kept = RunPackKind::Tag { tag: tag.clone() };
    let pack = open_pack(&state, &content, &kept, &mut Rng::new("kept", 0));
    assert!(!pack.is_empty());
    for id in &pack {
        let card = content.pool.iter().find(|c| &c.id == id).unwrap();
        assert!(card.tags.contains(&tag), "{id}");
    }
}

/// A tag's pack holds only that tag's cards the deck lacks: with every one held it is empty, not random.
#[test]
fn a_pack_of_a_tag_whose_every_card_is_held_opens_empty() {
    let content = content();
    let mut state = start(&content);
    state.artifacts.clear();
    let tag = open_pool(&content)
        .find_map(|c| c.tags.first().cloned())
        .expect("the pool has a tag");
    let template = state.deck[0].clone();
    for card in open_pool(&content).filter(|c| c.tags.contains(&tag)) {
        let mut held = template.clone();
        held.id = card.id.clone();
        state.deck.push(held);
    }
    let pack = open_pack(
        &state,
        &content,
        &RunPackKind::Tag { tag },
        &mut Rng::new("held", 0),
    );
    assert_eq!(pack, Vec::<String>::new());
}

/// DR3: an artifact's points are its tier's in `RUN_TIER_POINTS`; a non-artifact id is worth nothing.
#[test]
fn an_artifacts_points_follow_its_tier() {
    let content = content();
    for (id, tier) in [
        ("temp-picky", RunTier::Bronze),
        ("temp-wide-net", RunTier::Silver),
        ("temp-greedy", RunTier::Gold),
        ("temp-war-chest", RunTier::Platinum),
        ("temp-crown", RunTier::Diamond),
    ] {
        let expected = RUN_TIER_POINTS
            .iter()
            .find(|(t, _)| *t == tier)
            .map(|(_, points)| *points)
            .unwrap();
        assert_eq!(run_artifact_points(&content, id), expected, "{id}");
    }
    assert_eq!(run_artifact_points(&content, "temp-picky"), 1);
    assert_eq!(run_artifact_points(&content, "temp-crown"), 5);
    assert_eq!(run_artifact_points(&content, "looming-presence"), 0);
    assert_eq!(run_artifact_points(&content, "no-such-artifact"), 0);
}

#[test]
fn the_node_stood_on_is_none_before_the_first_step_and_the_map_node_after() {
    let content = content();
    let state = start(&content);
    assert!(run_node(&state).is_none());
    let state = act(&state, &content, RunAction::Go { col: 1 });
    let node = run_node(&state).expect("a step stands on a node");
    assert_eq!(state.row, Some(0));
    assert_eq!(state.col, 1);
    assert_eq!(node, &state.map[0][1]);
}

#[test]
fn the_curse_points_are_the_sum_of_the_curses_held() {
    let content = content();
    let mut state = start(&content);
    assert_eq!(run_curse_points(&state, &content), 0);
    state.curses = vec!["temp-curse-1".into()];
    assert_eq!(run_curse_points(&state, &content), 1);
    state.curses = vec![
        "temp-curse-3".into(),
        "temp-curse-2".into(),
        "no-such-curse".into(),
    ];
    assert_eq!(run_curse_points(&state, &content), 5);
}

/// DR2: a seed is exactly `RUN_SEED_LENGTH` capital letters; one short and one past are refused alike by the
/// seed check and the setup check.
#[test]
fn a_seed_one_letter_short_or_past_the_length_is_refused() {
    let content = content();
    for (length, ok) in [
        (RUN_SEED_LENGTH - 1, false),
        (RUN_SEED_LENGTH, true),
        (RUN_SEED_LENGTH + 1, false),
    ] {
        let seed = "A".repeat(length);
        assert_eq!(seed_is_valid(&seed), ok, "{length} letters");
        let setup = RunSetup {
            seed,
            ..setup(&content)
        };
        assert_eq!(
            run_check_setup(&setup, &RunUnlocks::default(), &content).is_ok(),
            ok,
            "{length} letters"
        );
    }
}

/// DR6: a pack keeps `RUN_KEEP` cards, more with a keep-more artifact by level, never above `RUN_KEEP_MAX`,
/// the pack's size or the deck's room (R2701000).
#[test]
fn a_pack_keeps_no_more_than_the_keep_max_the_cards_shown_or_the_room_in_the_deck() {
    let content = content();
    let mut state = start(&content);
    let greedy = state
        .artifacts
        .iter_mut()
        .find(|a| a.id == "temp-greedy")
        .expect("the starting Greedy");
    greedy.level = 1;
    assert_eq!(keep_count(&state, &content, RUN_PACK_SIZE), RUN_KEEP + 1);
    state.artifacts[0].level = RUN_ARTIFACT_LEVEL_MAX;
    assert!(RUN_KEEP + RUN_ARTIFACT_LEVEL_MAX as usize > RUN_KEEP_MAX);
    assert_eq!(keep_count(&state, &content, RUN_PACK_SIZE), RUN_KEEP_MAX);
    assert_eq!(keep_count(&state, &content, 2), 2);
    state.deck.truncate(RUN_DECK_MAX - 1);
    while state.deck.len() < RUN_DECK_MAX - 1 {
        state.deck.push(state.deck[0].clone());
    }
    assert_eq!(keep_count(&state, &content, RUN_PACK_SIZE), 1);
}

/// DR7: a shop stocks `RUN_SHOP_CARDS` cards the deck lacks, then `RUN_SHOP_ARTIFACTS` artifacts not held.
#[test]
fn a_shop_stocks_its_cards_and_its_artifacts() {
    let content = content();
    let state = start(&content);
    let stock = roll_shop(&state, &content, &mut Rng::new("SHOPPY", 0));
    let cards: Vec<&RunShopItem> = stock
        .iter()
        .filter(|item| matches!(item.good, RunShopGood::Card { .. }))
        .collect();
    let artifacts: Vec<&RunShopItem> = stock
        .iter()
        .filter(|item| matches!(item.good, RunShopGood::Artifact { .. }))
        .collect();
    assert_eq!(cards.len(), RUN_SHOP_CARDS);
    assert_eq!(artifacts.len(), RUN_SHOP_ARTIFACTS);
    assert_eq!(stock.len(), RUN_SHOP_CARDS + RUN_SHOP_ARTIFACTS);
    assert!(stock.iter().all(|item| !item.sold));
    for item in &cards {
        let RunShopGood::Card { id } = &item.good else {
            unreachable!()
        };
        assert!(!in_deck(&state, id), "{id} is in the deck already");
        assert_eq!(
            item.price,
            by(&RUN_CARD_PRICE, card_def(&content, id).unwrap().rarity)
        );
    }
    let mut seen: Vec<&str> = state.artifacts.iter().map(|a| a.id.as_str()).collect();
    for item in &artifacts {
        let RunShopGood::Artifact { id } = &item.good else {
            unreachable!()
        };
        assert!(!seen.contains(&id.as_str()), "{id} is held or twice in the stock");
        seen.push(id);
        let tier = passive_def(&content, id).and_then(|p| p.tier).unwrap();
        assert_eq!(item.price, by(&RUN_ARTIFACT_PRICE, tier));
    }
}

/// DR3: a starting deck holds exactly `RUN_STARTER_SIZE` cards: one fewer
/// (`a_starting_deck_fits_its_levels_slots`) and one more are refused, naming the count.
#[test]
fn a_starting_deck_one_card_past_the_size_is_refused() {
    let content = content();
    let mut setup = setup(&content);
    setup.starter = content.starter_access[..RUN_STARTER_SIZE + 1].to_vec();
    let refused = run_check_setup(&setup, &RunUnlocks::default(), &content).unwrap_err();
    assert!(
        refused.contains(&format!(
            "holds {RUN_STARTER_SIZE} cards, not {}",
            RUN_STARTER_SIZE + 1
        )),
        "{refused}"
    );
}

/// #3678 (`docs/implicit-states.md`, state 3, row D2): §15.8's "abandoning at any time ends a run, lost"
/// before the first step leaves it off the map, HP at the max, scored, refusing every action; its
/// one-action log folds back.
#[test]
fn abandoning_before_the_first_step_ends_the_run_off_the_map() {
    let content = content();
    let gone = act(&start(&content), &content, RunAction::Abandon);
    assert_eq!(gone.row, None);
    assert_eq!(gone.phase, RunPhase::Dead);
    assert_eq!(gone.hp, run_max_hp(&gone, &content));
    assert!(run_node(&gone).is_none());
    assert!(run_enemy(&gone).is_none());
    assert_eq!(
        run_reduce(&gone, &content, &RunAction::Go { col: 0 }),
        Err("the run is over".to_string())
    );
    assert_eq!(
        run_reduce(&gone, &content, &RunAction::Abandon),
        Err("the run is over".to_string())
    );
    assert!(run_score(&gone, &content) >= 0);
    let file = RunFile {
        setup: setup(&content),
        unlocks: RunUnlocks::default(),
        log: vec![RunAction::Abandon],
    };
    assert_eq!(run_fold(&file, &content), Ok(gone));
}

/// #3678 (`docs/implicit-states.md`, state 3, row D7): abandoning in a fight ends the run on its node
/// keeping its HP, where a lost fight drops it to zero (§15.6); the spec is silent, so this pins it.
#[test]
fn abandoning_in_a_fight_ends_the_run_where_it_stands_with_its_hp_left() {
    let content = content();
    let fighting = act(&start(&content), &content, RunAction::Go { col: 0 });
    assert_eq!(fighting.phase, RunPhase::Fight);
    assert!(run_enemy(&fighting).is_some());
    let gone = act(&fighting, &content, RunAction::Abandon);
    assert_eq!((gone.row, gone.col), (Some(0), 0));
    assert_eq!(gone.phase, RunPhase::Dead);
    assert_eq!(gone.hp, fighting.hp);
    assert!(gone.hp > 0);
    assert!(run_enemy(&gone).is_none());
    assert_eq!(
        run_reduce(&gone, &content, &RunAction::Go { col: 0 }),
        Err("the run is over".to_string())
    );
}

/// #3678 (`docs/implicit-states.md`, Not states): versions, not states. A `FightOver` from before its
/// report's fields reads as an empty report and folds; a `RunState` from before `max_hp_bonus` has no bonus.
#[test]
fn a_fight_over_kept_before_its_report_and_a_state_before_its_max_hp_bonus_still_read() {
    let content = content();
    let setup = setup(&content);
    let (end, log) = play_out(&content, &setup);
    let file = RunFile {
        setup,
        unlocks: RunUnlocks::default(),
        log,
    };
    let mut old = serde_json::to_value(&file).unwrap();
    let mut stripped = 0;
    for action in old["log"].as_array_mut().unwrap() {
        if action["type"] == "fightOver" {
            let fields = action.as_object_mut().unwrap();
            for field in ["damageDealt", "healingDone", "cardsDrawn", "turns"] {
                assert!(fields.remove(field).is_some());
            }
            stripped += 1;
        }
    }
    assert_eq!(stripped, end.stats.fights_won);
    let back: RunFile = serde_json::from_value(old).unwrap();
    let folded = run_fold(&back, &content).unwrap();
    assert_eq!(folded.phase, RunPhase::Won);
    assert_eq!((folded.stats.damage_dealt, folded.stats.cards_drawn), (0, 0));
    assert_eq!(folded.hp, end.hp);

    let fresh = start(&content);
    let mut before = serde_json::to_value(&fresh).unwrap();
    assert!(before.as_object_mut().unwrap().remove("maxHpBonus").is_some());
    let read: RunState = serde_json::from_value(before).unwrap();
    assert_eq!(read.max_hp_bonus, 0);
    assert_eq!(read, fresh);
}

#[test]
fn r3586001_no_placeholder_enemy_carries_a_presence_and_a_boss_only_its_own() {
    // R3586001: the Presence artifacts retired with the tiers; a boss carries only the artifact it drops.
    assert!(
        !include_str!("placeholder.json")
            .to_lowercase()
            .contains("presence"),
        "placeholder.json names a Presence"
    );
    let content = content();
    for enemy in &content.enemies {
        assert!(
            enemy.artifacts.iter().all(|id| enemy.drop.as_ref() == Some(id)),
            "{} carries {:?}",
            enemy.id,
            enemy.artifacts
        );
    }
    assert!(
        content
            .enemies
            .iter()
            .any(|enemy| enemy.tier == RunNodeKind::Boss && !enemy.artifacts.is_empty()),
        "the final boss still carries its own"
    );
}

#[test]
fn dr6_a_number_by_fight_is_each_fights_own_and_none_for_a_room_without_one() {
    let by_fight = RunByFight {
        fight: 1,
        elite: 2,
        ghost: 3,
        mini_boss: 4,
        boss: 5,
    };
    let kinds = [
        RunNodeKind::Fight,
        RunNodeKind::Elite,
        RunNodeKind::Ghost,
        RunNodeKind::MiniBoss,
        RunNodeKind::Boss,
        RunNodeKind::Shop,
        RunNodeKind::Campfire,
        RunNodeKind::Event,
        RunNodeKind::Chest,
        RunNodeKind::Shrine,
    ];
    assert_eq!(
        kinds.map(|kind| by_fight.of(kind)),
        [1, 2, 3, 4, 5, 0, 0, 0, 0, 0]
    );
}

#[test]
fn r3586001_a_tier_row_is_its_mana_cap_and_bonus_its_openings_its_draws_and_its_hero() {
    let row = |cap, bonus, extra, fewer, draw_every, hero| Handicap {
        mana_cap: cap,
        mana_bonus: bonus,
        extra_opening_cards: extra,
        fewer_opening_cards: fewer,
        draw_every,
        hero_health: Some(hero),
        ..HUMAN_HANDICAP
    };
    // Tier 1: two cards short, a turn draw every other turn (R3582000); tier 4 draws every turn.
    assert_eq!(RUN_TIERS[0], row(3, 0, 0, Some(2), Some(2), 10));
    assert_eq!(RUN_TIERS[3], row(4, 0, 0, Some(1), None, 16));
    assert_eq!(RUN_TIERS[5], row(4, 0, 0, None, None, 18));
    // The last elite: a mana bonus and an opening card more (R181, R182).
    let (tier, last) = RUN_ELITE_TIERS[RUN_ELITE_TIERS.len() - 1];
    assert_eq!(tier, 14);
    assert_eq!(last, row(8, 1, 1, None, None, 38));
}

/// Non-boss pool cards of a rarity, the first `n`.
fn some_of(content: &RunContent, rarity: PrintedRarity, n: usize) -> Vec<String> {
    let ids: Vec<String> = content
        .pool
        .iter()
        .filter(|c| c.rarity == rarity && !is_boss_card(c))
        .map(|c| c.id.clone())
        .take(n)
        .collect();
    assert_eq!(ids.len(), n, "the placeholder pool holds {n} of {rarity:?}");
    ids
}

#[test]
fn r5737000_seven_commons_and_three_rares_fill_level_ones_slots_to_their_counts() {
    let content = content();
    let mut deck = some_of(&content, PrintedRarity::Common, 7);
    deck.extend(some_of(&content, PrintedRarity::Rare, 3));
    assert_eq!(run_slot_fill(&deck, 1, &content), [5, 4, 0, 0, 0, 1]);
    assert_eq!(run_slot_fill(&deck, 1, &content), RUN_SLOT_LADDER[0]);
}

#[test]
fn r5737000_a_boss_card_fills_anything_and_commons_fill_rare_slots_at_level_six() {
    let content = content();
    let boss = content
        .pool
        .iter()
        .find(|c| is_boss_card(c) && c.rarity == PrintedRarity::Epic)
        .unwrap()
        .id
        .clone();
    let mut deck = some_of(&content, PrintedRarity::Common, 9);
    deck.push(boss);
    assert_eq!(run_slot_fill(&deck, 1, &content), [5, 4, 0, 0, 0, 1]);

    // Level 6 has no Common slot: Commons take Rare slots, then Epic and up.
    let commons = some_of(&content, PrintedRarity::Common, 3);
    assert_eq!(run_slot_fill(&commons, 6, &content), [0, 2, 1, 0, 0, 0]);

    // One Rare too many at level 1 overflows on the Rare row; nothing past the ladder has a slot.
    let rares = some_of(&content, PrintedRarity::Rare, 6);
    assert_eq!(run_slot_fill(&rares, 1, &content), [0, 5, 0, 0, 0, 1]);
    assert_eq!(
        run_slot_fill(&rares, RUN_SLOT_LADDER.len() + 1, &content),
        [0, 6, 0, 0, 0, 0]
    );
    assert_eq!(
        run_slot_fill(&["nothing".into()], 1, &content),
        [0; RUN_SLOT_COUNT]
    );
}

#[test]
fn r5737000_a_row_reads_over_its_count_exactly_when_the_run_refuses_the_deck_for_slots() {
    let content = content();
    let commons = some_of(&content, PrintedRarity::Common, RUN_STARTER_SIZE);
    let rares = some_of(&content, PrintedRarity::Rare, RUN_STARTER_SIZE);
    for level in 1..=RUN_SLOT_LADDER.len() {
        let slots = RUN_SLOT_LADDER[level - 1];
        for c in 0..=RUN_STARTER_SIZE {
            let mut starter = commons[..c].to_vec();
            starter.extend_from_slice(&rares[..RUN_STARTER_SIZE - c]);
            let unlocks = RunUnlocks {
                level,
                cards: starter.clone(),
                ..RunUnlocks::default()
            };
            let setup = RunSetup {
                starter: starter.clone(),
                ..setup(&content)
            };
            let refused = run_check_setup(&setup, &unlocks, &content).is_err();
            let fill = run_slot_fill(&starter, level, &content);
            let over = fill.iter().zip(slots).any(|(f, n)| *f > n);
            assert_eq!(over, refused, "level {level}, {c} Commons: {fill:?} of {slots:?}");
            assert_eq!(fill.iter().sum::<usize>(), RUN_STARTER_SIZE);
        }
    }
}

/// R9069000: `content` with the pool's marks set for `id`, each face its own.
fn marked(content: &RunContent, id: &str, immutable: bool, immutable_radiant: bool) -> RunContent {
    let mut content = content.clone();
    let card = content.pool.iter_mut().find(|c| c.id == id).unwrap();
    card.immutable = immutable;
    card.immutable_radiant = immutable_radiant;
    content
}

const NO_BUFF: &str = "a Buff can't change this card";

fn shop_with_tickets(content: &RunContent, tickets: i32) -> RunState {
    let mut state = start(content);
    state.phase = RunPhase::Shop { stock: Vec::new() };
    state.tickets = tickets;
    state
}

#[test]
fn r9069000_a_shop_refuses_to_buff_an_immutable_card_and_keeps_the_tickets() {
    let content = content();
    let state = shop_with_tickets(&content, RUN_BUFF_TICKETS);
    let content = marked(&content, &state.deck[0].id, true, true);
    let before = state.clone();
    let buff = RunAction::Buff { index: 0 };
    assert_eq!(run_reduce(&state, &content, &buff), Err(NO_BUFF.to_string()));
    assert_eq!(state, before);
    let other = act(&state, &content, RunAction::Buff { index: 1 });
    assert_eq!(
        (other.tickets, other.deck[1].buffs),
        (0, 1),
        "the Tickets still pay"
    );
}

#[test]
fn r9069000_a_campfire_refuses_to_buff_an_immutable_card_and_stays_open() {
    let content = content();
    let mut state = start(&content);
    state.phase = RunPhase::Campfire;
    let content = marked(&content, &state.deck[0].id, true, true);
    let before = state.clone();
    let buff = RunAction::Buff { index: 0 };
    assert_eq!(run_reduce(&state, &content, &buff), Err(NO_BUFF.to_string()));
    assert_eq!(state, before);
    let rested = act(&state, &content, RunAction::GainMaxHp);
    assert_eq!(rested.max_hp_bonus, RUN_CAMPFIRE_MAX_HP);
}

#[test]
fn r9069000_a_card_is_judged_by_the_face_the_run_holds() {
    let plain = content();
    for phase in [RunPhase::Shop { stock: Vec::new() }, RunPhase::Campfire] {
        for (base, radiant_face) in [(true, false), (false, true)] {
            for radiant in [false, true] {
                let mut state = shop_with_tickets(&plain, RUN_BUFF_TICKETS);
                state.phase = phase.clone();
                state.deck[0].radiant = radiant;
                let content = marked(&plain, &state.deck[0].id, base, radiant_face);
                let refused = if radiant { radiant_face } else { base };
                let got = run_reduce(&state, &content, &RunAction::Buff { index: 0 });
                assert_eq!(
                    got.map(|next| next.deck[0].buffs),
                    if refused { Err(NO_BUFF.to_string()) } else { Ok(1) },
                    "{phase:?}: marks {base}/{radiant_face}, Radiant {radiant}"
                );
            }
        }
    }
    // Any other phase keeps its own refusal.
    let state = start(&plain);
    let content = marked(&plain, &state.deck[0].id, true, true);
    let buff = RunAction::Buff { index: 0 };
    assert_eq!(
        run_reduce(&state, &content, &buff),
        run_reduce(&state, &plain, &buff)
    );
    assert_ne!(run_reduce(&state, &content, &buff), Err(NO_BUFF.to_string()));
}

#[test]
fn r9069000_any_other_card_is_buffed_more_than_once() {
    let content = content();
    let state = shop_with_tickets(&content, 2 * RUN_BUFF_TICKETS);
    let content = marked(&content, &state.deck[0].id, true, true);
    let once = act(&state, &content, RunAction::Buff { index: 1 });
    assert_eq!((once.deck[1].buffs, once.tickets), (1, RUN_BUFF_TICKETS));
    let twice = act(&once, &content, RunAction::Buff { index: 1 });
    assert_eq!((twice.deck[1].buffs, twice.tickets), (2, 0));
    assert_eq!(twice.stats.cards_buffed, 2);
}

/// R9069000: a run kept from before the refusal is folded on every load, so it must still fold.
#[test]
fn r9069000_a_recorded_buff_of_an_immutable_card_still_folds() {
    let plain = content();
    let mut found = None;
    for n in 1..=200 {
        let mut setup = setup(&plain);
        setup.seed = run_daily_seed("2026-11-01", n);
        let mut state = run_create(&setup, &RunUnlocks::default(), &plain).unwrap();
        let mut log = Vec::new();
        while !matches!(state.phase, RunPhase::Won | RunPhase::Dead | RunPhase::Campfire) {
            let action = autoplay(&state);
            state = act(&state, &plain, action.clone());
            log.push(action);
        }
        if state.phase == RunPhase::Campfire {
            found = Some((setup, state, log));
            break;
        }
    }
    let (setup, campfire, mut log) = found.expect("a seed's first path meets a campfire");
    let content = marked(&plain, &campfire.deck[0].id, true, true);
    let buff = RunAction::Buff { index: 0 };
    assert_eq!(run_reduce(&campfire, &content, &buff), Err(NO_BUFF.to_string()));
    // The run as it was played before the marks: the Buff taken, then the next step.
    let buffed = act(&campfire, &plain, buff.clone());
    let later = autoplay(&buffed);
    let end = act(&buffed, &plain, later.clone());
    log.extend([buff, later]);
    let file = RunFile {
        setup,
        unlocks: RunUnlocks::default(),
        log,
    };
    let folded = run_fold(&file, &content).unwrap();
    assert_eq!(folded, end);
    assert_eq!(folded.deck[0].buffs, 1);

    // Pool JSON from before the marks reads as unmarked.
    let mut old = serde_json::to_value(&content.pool[0]).unwrap();
    let fields = old.as_object_mut().unwrap();
    assert!(fields.remove("immutable").is_some() && fields.remove("immutableRadiant").is_some());
    let card: RunPoolCard = serde_json::from_value(old).unwrap();
    assert!(!card.immutable && !card.immutable_radiant);
}

const TOP_LEVEL: &str = "that relic is at its highest level";

/// A shop with `tickets`, holding Temp Greedy at `level`.
fn greedy_shop(content: &RunContent, level: i32, tickets: i32) -> RunState {
    let mut state = shop_with_tickets(content, tickets);
    assert_eq!(state.artifacts[0].id, "temp-greedy");
    state.artifacts[0].level = level;
    state
}

#[test]
fn r9179000_a_level_1_greedy_is_sold_its_second_level_and_keeps_one_more() {
    let content = content();
    let state = greedy_shop(&content, 1, RUN_LEVEL_TICKETS);
    assert_eq!(
        run_shop_prices(&state, &content).level_tickets,
        [Some(RUN_LEVEL_TICKETS)]
    );
    assert_eq!(keep_count(&state, &content, RUN_PACK_SIZE), 4);
    let leveled = act(&state, &content, RunAction::LevelArtifact { index: 0 });
    assert_eq!((leveled.artifacts[0].level, leveled.tickets), (2, 0));
    assert_eq!(keep_count(&leveled, &content, RUN_PACK_SIZE), 5);
}

#[test]
fn r9179000_a_relic_at_the_keep_limit_is_not_sold_and_keeps_the_tickets() {
    let content = content();
    let state = greedy_shop(&content, 2, 100);
    assert_eq!(run_shop_prices(&state, &content).level_tickets, [None]);
    let before = state.clone();
    let level = RunAction::LevelArtifact { index: 0 };
    assert_eq!(run_reduce(&state, &content, &level), Err(TOP_LEVEL.to_string()));
    assert_eq!(state, before);

    // Any other phase, and an index that holds nothing, keep their own refusals.
    let mut on_map = state.clone();
    on_map.phase = RunPhase::Map;
    for (state, index) in [(&on_map, 0), (&state, 1)] {
        let got = run_reduce(state, &content, &RunAction::LevelArtifact { index });
        assert!(got.as_ref().is_err_and(|e| e != TOP_LEVEL), "{got:?}");
    }
}

#[test]
fn r9179000_a_nearly_full_deck_does_not_refuse_the_raise() {
    let content = content();
    let mut state = greedy_shop(&content, 1, RUN_LEVEL_TICKETS);
    state.deck.resize(RUN_DECK_MAX - 1, state.deck[0].clone());
    assert_eq!(keep_count(&state, &content, RUN_PACK_SIZE), 1);
    assert_eq!(
        run_shop_prices(&state, &content).level_tickets,
        [Some(RUN_LEVEL_TICKETS)]
    );
    let leveled = act(&state, &content, RunAction::LevelArtifact { index: 0 });
    assert_eq!(leveled.artifacts[0].level, 2);
}

#[test]
fn r9179000_the_check_reads_the_effect_and_everything_held() {
    let plain = content();
    let greedy = plain
        .passives
        .iter()
        .find(|p| p.id == "temp-greedy")
        .unwrap()
        .clone();
    let price = |content: &RunContent, state: &RunState| run_shop_prices(state, content).level_tickets[0];

    // The same effect under another id.
    let mut renamed = plain.clone();
    renamed.passives.push(RunPassiveDef {
        id: "test-hoarder".into(),
        ..greedy.clone()
    });
    let mut state = greedy_shop(&plain, 2, 100);
    state.artifacts[0].id = "test-hoarder".into();
    assert_eq!(price(&renamed, &state), None);

    // The limit reached through a second keep-more passive, a blessing.
    let mut blessed = plain.clone();
    blessed.passives.push(RunPassiveDef {
        id: "test-blessing".into(),
        kind: RunPassiveKind::Blessing,
        ..greedy.clone()
    });
    let mut state = greedy_shop(&plain, 1, 100);
    assert_eq!(price(&blessed, &state), Some(RUN_LEVEL_TICKETS));
    state.blessings.push("test-blessing".into());
    assert_eq!(price(&blessed, &state), None);
    assert_eq!(
        run_reduce(&state, &blessed, &RunAction::LevelArtifact { index: 0 }),
        Err(TOP_LEVEL.to_string())
    );

    // A fight effect still grows with the level.
    let mut fighting = plain.clone();
    let def = fighting
        .passives
        .iter_mut()
        .find(|p| p.id == "temp-greedy")
        .unwrap();
    def.fight_effect = plain.passives.iter().find_map(|p| p.fight_effect);
    assert!(def.fight_effect.is_some());
    assert_eq!(
        price(&fighting, &greedy_shop(&plain, 2, 100)),
        Some(2 * RUN_LEVEL_TICKETS)
    );
}

#[test]
fn r9179000_every_other_relic_is_sold_to_the_top_level_at_the_same_prices() {
    let content = content();
    let others: Vec<&RunPassiveDef> = content
        .passives
        .iter()
        .filter(|p| p.kind != RunPassiveKind::Blessing)
        .filter(|p| !matches!(p.effect, Some(RunEffect::KeepMore { .. })))
        .collect();
    assert!(!others.is_empty());
    for def in others {
        for level in 1..=RUN_ARTIFACT_LEVEL_MAX {
            let mut state = shop_with_tickets(&content, 100);
            state.artifacts = vec![RunArtifact {
                id: def.id.clone(),
                level,
            }];
            let expected = (level < RUN_ARTIFACT_LEVEL_MAX).then_some(RUN_LEVEL_TICKETS * level);
            assert_eq!(
                run_shop_prices(&state, &content).level_tickets,
                [expected],
                "{} at {level}",
                def.id
            );
            let got = run_reduce(&state, &content, &RunAction::LevelArtifact { index: 0 });
            assert_eq!(
                got.map(|next| next.tickets).ok(),
                expected.map(|price| 100 - price),
                "{} at {level}",
                def.id
            );
        }
    }
}

/// R9179000: a run kept from before the refusal is folded on every load, so it must still fold.
#[test]
fn r9179000_a_recorded_third_level_still_folds() {
    let content = content();
    let price = RUN_LEVEL_TICKETS + 2 * RUN_LEVEL_TICKETS;
    let mut found = None;
    for n in 1..=500 {
        let mut setup = setup(&content);
        setup.seed = run_daily_seed("2026-11-01", n);
        let mut state = run_create(&setup, &RunUnlocks::default(), &content).unwrap();
        let mut log = Vec::new();
        while !matches!(state.phase, RunPhase::Won | RunPhase::Dead) {
            if matches!(state.phase, RunPhase::Shop { .. }) && state.tickets >= price {
                break;
            }
            let action = autoplay(&state);
            state = act(&state, &content, action.clone());
            log.push(action);
        }
        if matches!(state.phase, RunPhase::Shop { .. }) {
            found = Some((setup, state, log));
            break;
        }
    }
    let (setup, shop, mut log) = found.expect("a seed's first path meets a shop with the Tickets");

    let level = RunAction::LevelArtifact { index: 0 };
    let second = act(&shop, &content, level.clone());
    assert_eq!(run_reduce(&second, &content, &level), Err(TOP_LEVEL.to_string()));
    // The run as it was played before the refusal: the third level bought, then the next step.
    let third = step(&second, &content, &level).unwrap();
    let later = autoplay(&third);
    let end = act(&third, &content, later.clone());
    log.extend([level.clone(), level, later]);
    let file = RunFile {
        setup,
        unlocks: RunUnlocks::default(),
        log,
    };
    let folded = run_fold(&file, &content).unwrap();
    assert_eq!(folded, end);
    assert_eq!(folded.artifacts[0].level, 3);
    assert_eq!(folded.tickets, shop.tickets - price);
}

/// Every card roll scans the pool once: `pool_outside_deck` matches an open-pool-minus-deck scan
/// element for element, boss cards excluded, for a partial deck, an empty one, a full one and
/// unknown ids.
#[test]
fn single_pass_card_candidates_match_the_naive_filter() {
    let content = content();
    let naive = |deck: &[String]| -> Vec<String> {
        content
            .pool
            .iter()
            .filter(|c| !is_boss_card(c))
            .map(|c| &c.id)
            .filter(|id| !deck.contains(id))
            .map(|id| (*id).clone())
            .collect()
    };
    let single = |deck: &[String]| -> Vec<String> {
        let set: BTreeSet<&str> = deck.iter().map(String::as_str).collect();
        pool_outside_deck(&content, &set)
            .into_iter()
            .map(|c| c.id.clone())
            .collect()
    };
    let deck: Vec<String> = content.pool.iter().take(7).map(|c| c.id.clone()).collect();
    assert_eq!(single(&deck), naive(&deck));
    assert_eq!(single(&[]), naive(&[]));
    assert!(!single(&[]).is_empty());
    assert!(
        single(&[]).iter().all(|id| content
            .pool
            .iter()
            .find(|c| &c.id == id)
            .is_some_and(|c| !is_boss_card(c))),
        "no boss card is dealt outside its boss's deck"
    );
    let full: Vec<String> = content.pool.iter().map(|c| c.id.clone()).collect();
    assert_eq!(single(&full), Vec::<String>::new());
    assert_eq!(single(&full), naive(&full));
    let mut unknown = deck.clone();
    unknown.push("no-such-card".into());
    assert_eq!(single(&unknown), naive(&unknown));
}

/// Every artifact roll scans the passives once: `matching_passives` matches the old per-slot filter
/// element for element, across tiers, held sets and `least` bounds, with Unobtainable, blessings and
/// tierless passives kept out when a bound is set.
#[test]
fn single_pass_artifact_candidates_match_the_naive_filter() {
    let mut content = content();
    content.passives.push(RunPassiveDef {
        id: "temp-tierless".into(),
        name: "Temp Tierless".into(),
        kind: RunPassiveKind::Combat,
        text: "Tierless.".into(),
        tier: None,
        effect: None,
        fight_effect: None,
        starter: false,
        unobtainable: false,
        god: None,
    });
    let naive = |held: &[&str], least: Option<RunTier>| -> Vec<String> {
        content
            .passives
            .iter()
            .filter(|p| matches!(p.kind, RunPassiveKind::Combat | RunPassiveKind::Economic))
            .filter(|p| !p.unobtainable && !held.contains(&p.id.as_str()))
            .filter(|p| least.is_none_or(|least| p.tier.is_some_and(|t| t >= least)))
            .map(|p| p.id.clone())
            .collect()
    };
    let single = |held: &[&str], least: Option<RunTier>| -> Vec<String> {
        let set: BTreeSet<&str> = held.iter().copied().collect();
        matching_passives(&content, &set, least)
            .into_iter()
            .map(|p| p.id.clone())
            .collect()
    };
    assert_eq!(single(&[], None), naive(&[], None));
    assert!(single(&[], None).contains(&"temp-tierless".to_string()));
    assert_eq!(
        single(&[], Some(RunTier::Bronze)),
        naive(&[], Some(RunTier::Bronze))
    );
    assert!(
        !single(&[], Some(RunTier::Bronze)).contains(&"temp-tierless".to_string()),
        "a tierless relic meets no bound"
    );
    for least in [None, Some(RunTier::Silver), Some(RunTier::Diamond)] {
        assert_eq!(single(&[], least), naive(&[], least), "{least:?}");
    }
    let held = ["temp-greedy", "temp-picky", "temp-final-relic", "no-such-relic"];
    for least in [None, Some(RunTier::Gold)] {
        assert_eq!(single(&held, least), naive(&held, least), "{least:?}");
    }
    assert!(
        single(&[], None).iter().all(|id| id != "temp-final-relic"),
        "an Unobtainable relic is never dealt"
    );
    assert!(
        single(&[], None)
            .iter()
            .all(|id| !id.starts_with("temp-blessing-")),
        "a blessing is never dealt as a relic"
    );
    let all: Vec<&str> = content.passives.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(single(&all, None), Vec::<String>::new());
}

/// `deal_deck` shuffles the whole outside-deck list even when the enemy deck needs no fill, so the
/// rng cursor moves exactly as a partial deal's would and later rolls replay identically.
#[test]
fn deal_deck_with_a_full_enemy_deck_still_advances_the_rng() {
    let content = content();
    let open: Vec<String> = open_pool(&content).map(|c| c.id.clone()).collect();
    let own: Vec<String> = open[..RUN_ENEMY_DECK_SIZE].to_vec();
    let rest_len = open.len() - own.len();
    assert!(rest_len > 0, "the test needs cards left over to shuffle");
    let mut rng = Rng::new("full-deck", 0);
    let deck = deal_deck(&content, &own, &mut rng);
    assert_eq!(deck, own, "a full enemy deck takes no fill");
    assert_eq!(
        rng.cursor(),
        u32::try_from(rest_len - 1).expect("a shuffled list fits a cursor"),
        "shuffling the leftover list moves the cursor"
    );
    let mut again = Rng::new("full-deck", 0);
    assert_eq!(deal_deck(&content, &own, &mut again), deck);
    assert_eq!(again.cursor(), rng.cursor());
}
