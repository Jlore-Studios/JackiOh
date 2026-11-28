//! DR14 part B on the real catalog: the run's content, a fight's setup and a fight's report.

use super::*;
use crate::config::{
    RUN_ACT_TIERS, RUN_CAMPFIRE_MAX_HP, RUN_DECK_MAX, RUN_ELITE_TIERS, RUN_STARTER_CARDS, RUN_TIERS,
    RUN_WIN_MAX_HP,
};
use jackioh_engine::catalog::{deckable, registered_catalog};
use jackioh_engine::config::{
    AI_DIFFICULTY, DRAW_EVERY_TURN, GLITCH_DEF_ID, HUMAN_HANDICAP, Handicap, LIBRARY_CAP,
};
use jackioh_engine::reduce::{begin_game, legal_actions, reduce, seat_to_act};
use jackioh_engine::replay::{ReplayInput, fold};
use jackioh_engine::state::{CreateGameOptions, SetupKind, create_recorded_game, validate_setup};
use jackioh_engine::wire::{
    Action, ActionBody, DeckMark, GameOverReason, PerPlayerOpt, PlayerId, Rarity, SHIPPED_SETS, SandboxOp,
    Selection, SpawnZone, Winner,
};

use crate::fight::VOIDED_FIGHT;

pub(crate) fn catalog_content() -> RunContent {
    jackioh_cards::register_all();
    run_catalog_content(registered_catalog())
}

/// A run on the catalog's content, its starting deck the first `RUN_STARTER_SIZE` starting cards.
fn catalog_run(content: &RunContent) -> RunState {
    let setup = RunSetup {
        seed: run_daily_seed("2026-11-01", 1),
        starter: RUN_STARTER_CARDS[..RUN_STARTER_SIZE]
            .iter()
            .map(|id| (*id).to_string())
            .collect(),
        artifacts: Vec::new(),
        curses: Vec::new(),
    };
    run_create(&setup, &RunUnlocks::default(), content).unwrap()
}

/// `catalog_run` stepped onto node `col` of the first row, a fight row.
fn fight_at(content: &RunContent, col: usize) -> RunState {
    run_reduce(&catalog_run(content), content, &RunAction::Go { col }).unwrap()
}

#[test]
fn b5_catalog_content_pools_every_shipped_card_and_no_boss_card() {
    // B5: every non-token card of the sets that ship, as `deckable` reads it (so no card only a rule
    // makes, such as Dormant Starship, which `createGame` would refuse), and no boss card while the
    // Boss set has none.
    jackioh_cards::register_all();
    let catalog = registered_catalog();
    let content = run_catalog_content(catalog);

    let expected: Vec<&str> = catalog
        .values()
        .filter(|def| deckable(def))
        .map(|def| def.id.as_str())
        .collect();
    let ids: Vec<&str> = content.pool.iter().map(|card| card.id.as_str()).collect();
    assert_eq!(ids, expected);
    for set in SHIPPED_SETS {
        assert!(
            content.pool.iter().any(|card| card.set == set),
            "{set:?} is pooled"
        );
    }

    for card in &content.pool {
        let def = &catalog[&card.id];
        assert!(SHIPPED_SETS.contains(&card.set), "{} ships", card.id);
        assert!(!def.is_token(), "{} is no token", card.id);
        assert_eq!(card.name, def.name);
        assert_eq!(card.set, def.set);
        assert_eq!(card.card_type, def.type_);
        assert_eq!(card.rarity.as_str(), def.rarity.as_str());
        let tags: Vec<&str> = def.tags.iter().map(|tag| tag.as_str()).collect();
        assert_eq!(card.tags, tags);
    }
    assert!(!content.pool.iter().any(is_boss_card), "no boss card");
    assert!(
        content.enemies.iter().all(|enemy| enemy.deck.is_empty()),
        "the placeholder bosses' own cards are pseudo cards, none in the pool"
    );

    let placeholder = run_placeholder_content();
    let enemy_ids = |c: &RunContent| c.enemies.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
    assert_eq!(enemy_ids(&content), enemy_ids(&placeholder));
    assert_eq!(content.passives, placeholder.passives);
    assert_eq!(content.events, placeholder.events);
    assert_eq!(content.curses, placeholder.curses);
    assert_eq!(
        content.starter_access,
        RUN_STARTER_CARDS.map(String::from).to_vec()
    );

    // The map deals each enemy a full deck from the pool alone.
    let content = catalog_content();
    for node in catalog_run(&content).map.iter().flatten() {
        if let Some(enemy) = &node.enemy {
            assert_eq!(enemy.deck.len(), RUN_ENEMY_DECK_SIZE, "{}", enemy.id);
            assert!(
                enemy
                    .deck
                    .iter()
                    .all(|id| content.pool.iter().any(|c| &c.id == id))
            );
        }
    }
}

#[test]
fn b6_the_starting_cards_are_twenty_training_grounds_commons_and_rares_of_the_catalog() {
    // B6
    jackioh_cards::register_all();
    let catalog = registered_catalog();
    assert_eq!(RUN_STARTER_CARDS.len(), 20);
    for (i, id) in RUN_STARTER_CARDS.iter().enumerate() {
        assert!(!RUN_STARTER_CARDS[..i].contains(id), "{id} twice");
        let def = catalog
            .get(*id)
            .unwrap_or_else(|| panic!("{id} is in the catalog"));
        assert_eq!(def.set, SetName::TrainingGrounds, "{id}");
        assert!(matches!(def.rarity, Rarity::Common | Rarity::Rare), "{id}");
        assert!(deckable(def), "{id} may be in a deck");
    }
}

#[test]
fn b7_a_fights_setup_answers_only_in_a_fight_with_the_runs_hp_deck_and_marks() {
    // B7
    let content = catalog_content();
    assert_eq!(run_fight_setup(&catalog_run(&content), &content), None);

    let mut state = fight_at(&content, 0);
    assert_eq!(state.phase, RunPhase::Fight);
    state.hp = 17;
    state.deck[1].radiant = true;
    state.deck[3].buffs = 2;
    state.deck[4].radiant = true;
    state.deck[4].buffs = 1;
    let setup = run_fight_setup(&state, &content).unwrap();
    let ids: Vec<String> = state.deck.iter().map(|card| card.id.clone()).collect();
    assert_eq!(setup.human_deck, ids);
    assert_eq!(
        setup.human_handicap,
        Handicap {
            deck_size: 10,
            hero_health: Some(17),
            ..HUMAN_HANDICAP
        }
    );
    let mark = |index, radiant, upgrades| DeckMark {
        index,
        radiant,
        upgrades,
    };
    assert_eq!(
        setup.human_marks,
        vec![mark(1, true, 0), mark(3, false, 2), mark(4, true, 1)]
    );

    let after = run_reduce(
        &state,
        &content,
        &RunAction::FightOver {
            won: true,
            hp: 17,
            damage_dealt: 0,
            healing_done: 0,
            cards_drawn: 0,
            turns: 0,
        },
    )
    .unwrap();
    assert_eq!(run_fight_setup(&after, &content), None);
}

#[test]
fn b8_r3586001_the_enemys_handicap_and_health_are_its_tiers_row_an_elites_its_own() {
    // B8, R3586001: the enemy plays its tier's row, hero health included, with its deck's length: an
    // elite its row of `RUN_ELITE_TIERS`, every other fight (ghosts and bosses too) its row of
    // `RUN_TIERS`. A boss's own artifact changes nothing.
    let content = catalog_content();
    let state = fight_at(&content, 0);
    let kind = run_node(&state).unwrap().kind;
    let dealt = run_enemy(&state).unwrap().clone();
    assert_eq!(dealt.tier, 1, "row 0 is tier 1");
    let row = if kind == RunNodeKind::Elite {
        RUN_ELITE_TIERS[0].1
    } else {
        RUN_TIERS[0]
    };
    let setup = run_fight_setup(&state, &content).unwrap();
    assert_eq!(setup.enemy_deck.len(), RUN_ENEMY_DECK_SIZE);
    assert_eq!(setup.enemy_deck, dealt.deck);
    assert_eq!(
        setup.enemy_handicap,
        Handicap {
            deck_size: RUN_ENEMY_DECK_SIZE as i32,
            ..row
        },
        "{kind:?}"
    );
    assert_eq!(setup.enemy, dealt);

    let known = known_fight(&content, &["temp-final-relic"]);
    let deck = run_enemy(&known).unwrap().deck.clone();
    for kind in [
        RunNodeKind::Fight,
        RunNodeKind::Ghost,
        RunNodeKind::MiniBoss,
        RunNodeKind::Boss,
    ] {
        for (index, row) in RUN_TIERS.iter().enumerate() {
            let tier = index + 1;
            let setup = run_fight_setup(&at_tier(&known, kind, tier), &content).unwrap();
            assert_eq!(
                setup.enemy_handicap,
                Handicap { deck_size: 7, ..*row },
                "{kind:?} at tier {tier}"
            );
            assert_eq!(setup.enemy_deck, deck);
            assert_eq!(setup.enemy.tier, tier);
            assert_eq!(engine_takes(&setup), Ok(()), "{kind:?} at tier {tier}");
        }
    }
    for (tier, row) in RUN_ELITE_TIERS {
        let setup = run_fight_setup(&at_tier(&known, RunNodeKind::Elite, tier), &content).unwrap();
        assert_eq!(
            setup.enemy_handicap,
            Handicap { deck_size: 7, ..row },
            "an elite at tier {tier}"
        );
        assert_eq!(engine_takes(&setup), Ok(()), "an elite at tier {tier}");
    }

    // A tier its table lacks sets up no fight: an elite never stands on a boss's tier, and a fight kept
    // before tiers (R3476000) reads 0.
    let boss_tier = RUN_ACT_TIERS + 1;
    for (kind, tier) in [
        (RunNodeKind::Elite, boss_tier),
        (RunNodeKind::Elite, 0),
        (RunNodeKind::Fight, 0),
        (RunNodeKind::Fight, RUN_TIERS.len() + 1),
    ] {
        assert_eq!(
            run_fight_setup(&at_tier(&known, kind, tier), &content),
            None,
            "{kind:?} at tier {tier}"
        );
    }
}

#[test]
fn r3586001_tiers_5_10_and_15_are_easys_mediums_and_hards_resources() {
    // R3586001: each act's boss tier is a practice tier's resources (R180), read from the engine's own
    // constants, with its own hero health.
    assert_eq!(RUN_TIERS.len(), 15);
    assert_eq!(RUN_TIERS.len(), RUN_ACTS * (RUN_ACT_TIERS + 1));
    let bosses = [
        (RUN_ACT_TIERS + 1, AI_DIFFICULTY.easy),
        (2 * (RUN_ACT_TIERS + 1), AI_DIFFICULTY.medium),
        (3 * (RUN_ACT_TIERS + 1), AI_DIFFICULTY.hard),
    ];
    assert_eq!(bosses.map(|(tier, _)| tier), [5, 10, 15]);
    for (tier, difficulty) in bosses {
        let row = RUN_TIERS[tier - 1];
        assert!(row.hero_health.is_some(), "tier {tier} sets its health");
        assert_eq!(
            Handicap {
                hero_health: difficulty.hero_health,
                ..row
            },
            difficulty,
            "tier {tier}"
        );
    }
    for (index, row) in RUN_TIERS.iter().enumerate() {
        assert!(
            row.hero_health.is_some_and(|health| health > 0),
            "tier {} sets a health",
            index + 1
        );
    }
}

#[test]
fn r3586001_every_elite_row_stands_on_a_normal_tier_and_is_stronger() {
    // R3586001: one elite row for each tier an elite can stand on (every tier but a boss's), none weaker
    // than the one before, each at least as strong as that tier's normal row in every field and with more
    // health.
    let tiers: Vec<usize> = RUN_ELITE_TIERS.iter().map(|(tier, _)| *tier).collect();
    let expected: Vec<usize> = (1..=RUN_TIERS.len())
        .filter(|tier| !tier.is_multiple_of(RUN_ACT_TIERS + 1))
        .collect();
    assert_eq!(tiers, expected);
    let opening = |h: &Handicap| h.extra_opening_cards - h.fewer_opening_cards.unwrap_or(0);
    let every = |h: &Handicap| h.draw_every.unwrap_or(DRAW_EVERY_TURN);
    for (tier, elite) in &RUN_ELITE_TIERS {
        let normal = &RUN_TIERS[tier - 1];
        assert!(
            elite.hero_health.unwrap() > normal.hero_health.unwrap(),
            "tier {tier}: health"
        );
        assert!(elite.mana_cap >= normal.mana_cap, "tier {tier}: mana cap");
        assert!(elite.mana_bonus >= normal.mana_bonus, "tier {tier}: mana bonus");
        assert!(opening(elite) >= opening(normal), "tier {tier}: opening");
        assert!(
            elite.extra_draws_per_turn >= normal.extra_draws_per_turn,
            "tier {tier}: extra draws"
        );
        assert!(every(elite) <= every(normal), "tier {tier}: draws every");
    }
}

#[test]
fn r3586001_a_curse_strengthens_an_elite_on_top_of_its_tier() {
    // R3586001, R2922001: an elite's row first, then each curse taken once.
    let content = catalog_content();
    let tier = 7;
    let row = RUN_ELITE_TIERS
        .iter()
        .find(|(at, _)| *at == tier)
        .map(|(_, row)| *row)
        .unwrap();
    let state = cursed(
        &at_tier(&known_fight(&content, &[]), RunNodeKind::Elite, tier),
        &["temp-curse-1", "temp-curse-2", "temp-curse-3"],
    );
    assert_eq!(
        run_fight_setup(&state, &content).unwrap().enemy_handicap,
        Handicap {
            deck_size: 7,
            hero_health: row.hero_health.map(|health| health + 5),
            extra_opening_cards: row.extra_opening_cards + 1,
            mana_bonus: row.mana_bonus + 1,
            mana_cap: row.mana_cap + 1,
            ..row
        }
    );
}

#[test]
fn r3586001_tier_ones_thin_opening_and_skipped_draws_reach_the_enemys_game() {
    // R3586001, R3582000: tier 1's fewer opening cards and its turn draws every other turn are on the
    // enemy's seat of the game its setup starts.
    let content = catalog_content();
    let setup = run_fight_setup(&known_fight(&content, &[]), &content).unwrap();
    let row = RUN_TIERS[0];
    assert!(row.fewer_opening_cards.is_some_and(|fewer| fewer > 0));
    assert!(row.draw_every.is_some_and(|every| every > DRAW_EVERY_TURN));
    let game = create_recorded_game(&fight_options(&setup));
    let enemy = game.players[PlayerId::P2].handicap.expect("the enemy's handicap");
    assert_eq!(enemy.fewer_opening_cards, row.fewer_opening_cards);
    assert_eq!(enemy.draw_every, row.draw_every);
    assert_eq!(Some(game.players[PlayerId::P2].hero.health), row.hero_health);
}

#[test]
fn b9_a_fights_seed_is_the_runs_seed_row_and_column() {
    // B9: one run meets one deal at each node.
    let content = catalog_content();
    let seed = run_daily_seed("2026-11-01", 1);
    let setup = run_fight_setup(&fight_at(&content, 0), &content).unwrap();
    assert_eq!(setup.seed, format!("{seed}-0-0"));
    assert_eq!(run_fight_setup(&fight_at(&content, 0), &content), Some(setup));
    let other = run_fight_setup(&fight_at(&content, 1), &content).unwrap();
    assert_eq!(other.seed, format!("{seed}-0-1"));
}

fn tg(n: &str) -> String {
    format!("traininggrounds-{n}")
}

/// A short game of known totals. P1 (20 health) holds True Strike, Stockpile, Mr. Vanilla, Spikey
/// Steven and Clobberer; P2 (10 health) five units. Both keep their opening hands. P1 casts Stockpile
/// when it can, else True Strike at P2's hero, else ends its turn; P2 only ends its turn, and concedes
/// on turn 4.
fn scripted_game() -> ReplayInput {
    jackioh_cards::register_all();
    let seed = "ABCDEF-0-1".to_string();
    let decks = (
        ["058", "042", "043", "001", "008"].map(tg).to_vec(),
        ["006", "007", "047", "054", "048"].map(tg).to_vec(),
    );
    let handicap = |hero_health| Handicap {
        deck_size: 5,
        hero_health: Some(hero_health),
        ..HUMAN_HANDICAP
    };
    let handicaps = PerPlayerOpt {
        p1: Some(handicap(20)),
        p2: Some(handicap(10)),
    };
    let options = CreateGameOptions {
        seed: seed.clone(),
        decks: decks.clone(),
        handicaps: Some(handicaps.clone()),
        ..Default::default()
    };
    let mut state = begin_game(&create_recorded_game(&options)).state;
    let mut log: Vec<Action> = Vec::new();
    while state.result.is_none() {
        assert!(log.len() < 20, "the scripted game ends");
        let seat = seat_to_act(&state).expect("a seat acts");
        let legal = legal_actions(&state, seat);
        let hand = &state.players[seat].hand;
        let play_of = |def_id: &str, targets: Option<Vec<Selection>>| {
            legal.iter().find(|body| match body {
                ActionBody::Play {
                    instance_id,
                    targets: given,
                    ..
                } => {
                    hand.iter().any(|c| &c.id == instance_id && c.def_id == def_id)
                        && (targets.is_none() || *given == targets)
                }
                _ => false,
            })
        };
        let body = if legal.iter().any(|b| matches!(b, ActionBody::Mulligan { .. })) {
            ActionBody::Mulligan {
                keep: hand.iter().map(|c| c.id.clone()).collect(),
            }
        } else if seat == PlayerId::P2 {
            if state.turn >= 4 {
                ActionBody::Concede
            } else {
                ActionBody::EndTurn
            }
        } else {
            play_of(&tg("042"), None)
                .or_else(|| play_of(&tg("058"), Some(vec![Selection::Hero { player: PlayerId::P2 }])))
                .cloned()
                .unwrap_or(ActionBody::EndTurn)
        };
        let action = Action::new(body, seat, format!("n{}", log.len()));
        let result = reduce(&state, &action);
        assert_eq!(result.error, None, "{action:?}");
        log.push(action);
        state = result.state;
    }
    ReplayInput {
        seed,
        decks,
        log,
        handicaps: Some(handicaps),
        ..Default::default()
    }
}

#[test]
fn b10_a_finished_game_reports_the_winner_health_damage_healing_draws_and_turns() {
    // B10. P1 ends at 19: 20, less 1 and 2 of fatigue, plus Stockpile's 2. It dealt 5: True Strike's 4
    // and P2's own 1 of fatigue, a damage event on the enemy's hero, while P1's fatigue is no damage it
    // dealt. It drew 2: turn 1's and Stockpile's first, its second a fatigue draw that draws no card.
    let game = scripted_game();
    assert_eq!(
        run_fight_report(&game, PlayerId::P1),
        Ok(RunAction::FightOver {
            won: true,
            hp: 19,
            damage_dealt: 5,
            healing_done: 2,
            cards_drawn: 2,
            turns: 4,
        })
    );
    // P2 conceded at 5 (10, less True Strike's 4 and 1 of fatigue), and P1's 3 of fatigue are on its
    // enemy's hero.
    assert_eq!(
        run_fight_report(&game, PlayerId::P2),
        Ok(RunAction::FightOver {
            won: false,
            hp: 5,
            damage_dealt: 3,
            healing_done: 0,
            cards_drawn: 1,
            turns: 4,
        })
    );
}

#[test]
fn b10_an_unfinished_game_and_a_setup_the_engine_refuses_are_refused() {
    // B10: only a finished game reports, and a setup `createGame` refuses is an error, not a panic.
    let mut unfinished = scripted_game();
    unfinished.log.pop();
    assert!(run_fight_report(&unfinished, PlayerId::P1).is_err());

    let mut refused = scripted_game();
    refused.decks.0.pop();
    let error = run_fight_report(&refused, PlayerId::P1).unwrap_err();
    assert!(error.contains("deck"), "{error}");
}

/// `scripted_game`'s decks and handicaps; both hands kept, P1 ends its turns, P2 puts a Glitch in its
/// hand and plays it, on the first seed whose Glitch voids. A sandbox only to put the Glitch in hand; a
/// run's fight is never one; the Assault's fight tests read it too.
pub(crate) fn voided_game() -> ReplayInput {
    jackioh_cards::register_all();
    let decks = (
        ["058", "042", "043", "001", "008"].map(tg).to_vec(),
        ["006", "007", "047", "054", "048"].map(tg).to_vec(),
    );
    let handicap = |hero_health| Handicap {
        deck_size: 5,
        hero_health: Some(hero_health),
        ..HUMAN_HANDICAP
    };
    let handicaps = PerPlayerOpt {
        p1: Some(handicap(20)),
        p2: Some(handicap(10)),
    };
    for n in 0..200 {
        let seed = format!("glitch-void-{n}");
        let options = CreateGameOptions {
            seed: seed.clone(),
            decks: decks.clone(),
            handicaps: Some(handicaps.clone()),
            sandbox: Some(true),
            ..Default::default()
        };
        let mut state = begin_game(&create_recorded_game(&options)).state;
        let mut log: Vec<Action> = Vec::new();
        let mut spawned = false;
        loop {
            assert!(log.len() < 12, "the Glitch is played");
            let seat = seat_to_act(&state).expect("a seat acts");
            let legal = legal_actions(&state, seat);
            let hand = &state.players[seat].hand;
            let body = if legal.iter().any(|b| matches!(b, ActionBody::Mulligan { .. })) {
                ActionBody::Mulligan {
                    keep: hand.iter().map(|c| c.id.clone()).collect(),
                }
            } else if seat == PlayerId::P1 {
                ActionBody::EndTurn
            } else if !spawned {
                spawned = true;
                ActionBody::Sandbox {
                    op: SandboxOp::Spawn {
                        player: PlayerId::P2,
                        def_id: GLITCH_DEF_ID.into(),
                        radiant: None,
                        to: SpawnZone::Hand,
                    },
                }
            } else {
                legal
                    .iter()
                    .find(|b| {
                        matches!(b, ActionBody::Play { instance_id, .. }
                            if hand.iter().any(|c| &c.id == instance_id && c.def_id == GLITCH_DEF_ID))
                    })
                    .cloned()
                    .expect("the Glitch is playable")
            };
            let played = matches!(body, ActionBody::Play { .. });
            let action = Action::new(body, seat, format!("n{}", log.len()));
            let result = reduce(&state, &action);
            assert_eq!(result.error, None, "{action:?}");
            log.push(action);
            state = result.state;
            if played {
                break;
            }
        }
        if state.result.map(|r| (r.winner, r.reason)) == Some((Winner::Draw, GameOverReason::Voided)) {
            return ReplayInput {
                seed,
                decks,
                log,
                handicaps: Some(handicaps),
                sandbox: Some(true),
                ..Default::default()
            };
        }
    }
    panic!("no seed's Glitch draws the void");
}

#[test]
fn r4852000_a_fight_a_glitch_voided_is_refused_not_reported_as_a_lost_fight() {
    // R4852000: a void has no result (§2.5, R679), so it is none of §15.6's "other ends": the human at
    // full health is not reported as having lost, and neither seat reports at all.
    let game = voided_game();
    let folded = fold(&game).state;
    assert_eq!(
        folded.result.map(|r| (r.winner, r.reason)),
        Some((Winner::Draw, GameOverReason::Voided))
    );
    assert_eq!(folded.players[PlayerId::P1].hero.health, 20);
    assert_eq!(
        run_fight_report(&game, PlayerId::P1),
        Err(VOIDED_FIGHT.to_string())
    );
    assert_eq!(
        run_fight_report(&game, PlayerId::P2),
        Err(VOIDED_FIGHT.to_string())
    );
}

#[test]
fn b11_a_level_costs_its_embers_until_the_ladders_top_and_the_constants_are_the_configs() {
    // B11
    for level in 1..RUN_SLOT_LADDER.len() {
        assert_eq!(
            run_level_cost(level),
            Some(RUN_LEVEL_EMBERS[level - 1]),
            "level {level}"
        );
    }
    assert_eq!(run_level_cost(0), None);
    assert_eq!(run_level_cost(RUN_SLOT_LADDER.len()), None);
    assert_eq!(run_level_cost(RUN_SLOT_LADDER.len() + 1), None);

    let constants = run_constants();
    assert_eq!(
        constants,
        RunConstants {
            slot_ladder: RUN_SLOT_LADDER.to_vec(),
            starter_size: RUN_STARTER_SIZE,
            starter_artifacts_max: RUN_STARTER_ARTIFACTS_MAX,
            starter_artifact_points: RUN_STARTER_ARTIFACT_POINTS,
            tier_points: RUN_TIER_POINTS.to_vec(),
            campfire_max_hp: RUN_CAMPFIRE_MAX_HP,
            campfire_remove: RUN_CAMPFIRE_REMOVE,
            presets: run_preset_decks(),
        }
    );
    let json = serde_json::to_value(&constants).unwrap();
    for key in [
        "slotLadder",
        "starterSize",
        "starterArtifactsMax",
        "starterArtifactPoints",
        "tierPoints",
        "campfireMaxHp",
        "campfireRemove",
        "presets",
    ] {
        assert!(json.get(key).is_some(), "{key}");
    }
}

#[test]
fn r3584000_a_fights_setup_carries_the_runs_max_hp_past_hero_health() {
    // R3584000: every fight's setup gives the human's hero health equal to the run's max HP, even
    // past `HERO_HEALTH`, and the engine takes it (in-fight healing is uncapped for heroes).
    use jackioh_engine::config::HERO_HEALTH;
    let content = catalog_content();
    let mut state = fight_at(&content, 0);
    state.max_hp_bonus = RUN_WIN_MAX_HP;
    state.hp = run_max_hp(&state, &content);
    assert!(state.hp > HERO_HEALTH);
    let setup = run_fight_setup(&state, &content).unwrap();
    assert_eq!(setup.human_handicap.hero_health, Some(state.hp));
    assert_eq!(engine_takes(&setup), Ok(()));
}

#[test]
fn b12_preset_decks_are_ten_unlocked_starters_that_fit_level_one() {
    // B12: each of `RUN_PRESET_DECKS` holds 10 distinct cards of `RUN_STARTER_CARDS`, passes
    // `run_check_setup` at level 1 with no extractions, and `run_constants()` returns them all.
    use crate::config::RUN_PRESET_DECKS;
    let content = catalog_content();
    let expected: Vec<RunPresetDeck> = run_preset_decks();
    assert_eq!(RUN_PRESET_DECKS.len(), expected.len());
    for (entry, preset) in RUN_PRESET_DECKS.iter().zip(expected.iter()) {
        let (id, name, theme, cards) = entry;
        assert_eq!(&preset.id, id, "preset id");
        assert_eq!(&preset.name, name, "preset name");
        assert_eq!(&preset.theme, theme, "preset theme");
        assert_eq!(preset.cards.len(), RUN_STARTER_SIZE, "preset {id}");
        let held: Vec<String> = cards.iter().map(|card| (*card).to_string()).collect();
        assert_eq!(preset.cards, held, "preset {id}");
        let mut distinct = preset.cards.clone();
        distinct.sort();
        distinct.dedup();
        assert_eq!(
            distinct.len(),
            RUN_STARTER_SIZE,
            "preset {id} holds distinct cards"
        );
        for card in &preset.cards {
            assert!(
                RUN_STARTER_CARDS.contains(&card.as_str()),
                "preset {id}: {card} is no starting card"
            );
        }
        let setup = RunSetup {
            seed: run_daily_seed("2026-11-01", 1),
            starter: preset.cards.clone(),
            artifacts: Vec::new(),
            curses: Vec::new(),
        };
        assert_eq!(
            run_check_setup(&setup, &RunUnlocks::default(), &content),
            Ok(()),
            "preset {id}"
        );
    }
    assert_eq!(run_constants().presets, expected);
}

/// A fight's setup as the `createGame` options the caller builds from it.
pub(crate) fn fight_options(setup: &RunFightSetup) -> CreateGameOptions {
    CreateGameOptions {
        seed: setup.seed.clone(),
        decks: (setup.human_deck.clone(), setup.enemy_deck.clone()),
        handicaps: Some(PerPlayerOpt {
            p1: Some(setup.human_handicap),
            p2: Some(setup.enemy_handicap),
        }),
        deck_marks: Some(PerPlayerOpt {
            p1: Some(setup.human_marks.clone()),
            p2: None,
        }),
        ..Default::default()
    }
}

/// The engine's verdict on a fight's setup, as `createGame` would take it.
pub(crate) fn engine_takes(setup: &RunFightSetup) -> Result<(), String> {
    let options = fight_options(setup);
    validate_setup(&options, registered_catalog(), SetupKind::New).map_err(|e| e.to_string())
}

#[test]
fn r2701000_a_run_deck_stops_at_the_engines_library_cap_so_every_fight_starts() {
    // R2701000: a run deck holds at most `RUN_DECK_MAX`, the engine's `LIBRARY_CAP`, the most a
    // handicapped deck may hold; a card a full deck would gain is not gained.
    let content = catalog_content();
    assert_eq!(RUN_DECK_MAX, usize::try_from(LIBRARY_CAP).unwrap());
    let mut state = fight_at(&content, 0);
    let more: Vec<RunCard> = content
        .pool
        .iter()
        .filter(|c| !is_boss_card(c) && !in_deck(&state, &c.id))
        .take(RUN_DECK_MAX + 1 - state.deck.len())
        .map(|c| RunCard {
            id: c.id.clone(),
            radiant: false,
            buffs: 0,
        })
        .collect();
    state.deck.extend(more);
    assert_eq!(state.deck.len(), RUN_DECK_MAX + 1);
    // Without the cap a fight could not start: the engine refuses a deck past its library cap.
    let error = engine_takes(&run_fight_setup(&state, &content).unwrap()).unwrap_err();
    assert!(error.contains("deckSize"), "{error}");
    let extra = state.deck.pop().unwrap().id;
    assert_eq!(engine_takes(&run_fight_setup(&state, &content).unwrap()), Ok(()));

    // A pack keeps only what the deck has room for: none when full, fewer when nearly full.
    let reward = |state: &RunState| {
        let mut at = state.clone();
        at.phase = RunPhase::Reward {
            artifact: None,
            packs: vec![RunPackKind::Random],
        };
        run_reduce(&at, &content, &RunAction::OpenPack { index: 0 }).unwrap()
    };
    let full = reward(&state);
    assert!(matches!(&full.phase, RunPhase::Pack { cards, keep: 0 } if !cards.is_empty()));
    let kept = run_reduce(&full, &content, &RunAction::Keep { cards: Vec::new() }).unwrap();
    assert_eq!(kept.deck.len(), RUN_DECK_MAX);
    let mut nearly = state.clone();
    nearly.deck.truncate(RUN_DECK_MAX - 2);
    assert!(matches!(reward(&nearly).phase, RunPhase::Pack { keep: 2, .. }));

    // A shop refuses a card to a full deck, and takes it once there is room.
    let mut shop = state.clone();
    shop.coins = 500;
    shop.phase = RunPhase::Shop {
        stock: vec![RunShopItem {
            good: RunShopGood::Card { id: extra },
            price: 1,
            sold: false,
        }],
    };
    let refusal = run_reduce(&shop, &content, &RunAction::Buy { index: 0 }).unwrap_err();
    assert!(refusal.contains("full"), "{refusal}");
    assert_eq!(
        run_reduce(
            &with_deck_of(&shop, &nearly),
            &content,
            &RunAction::Buy { index: 0 }
        )
        .unwrap()
        .deck
        .len(),
        RUN_DECK_MAX - 1
    );

    // An event's card is not gained by a full deck, while the rest of the option is paid.
    let event = content
        .events
        .iter()
        .find_map(|e| e.options.iter().position(|o| o.card).map(|i| (e.id.clone(), i)))
        .expect("an event gives a card");
    let mut at_event = state.clone();
    at_event.coins = 500;
    at_event.phase = RunPhase::Event { id: event.0 };
    let chose = run_reduce(&at_event, &content, &RunAction::Choose { index: event.1 }).unwrap();
    assert_eq!(chose.deck, state.deck);
    let gained = run_reduce(
        &with_deck_of(&at_event, &nearly),
        &content,
        &RunAction::Choose { index: event.1 },
    )
    .unwrap();
    assert_eq!(gained.deck.len(), RUN_DECK_MAX - 1);
}

/// `at` holding `deck`'s cards.
fn with_deck_of(at: &RunState, deck: &RunState) -> RunState {
    RunState {
        deck: deck.deck.clone(),
        ..at.clone()
    }
}

/// `fight_at`'s first fight, a plain fight whose enemy is one at tier 1 with a known deck carrying
/// `artifacts`.
fn known_fight(content: &RunContent, artifacts: &[&str]) -> RunState {
    let mut state = fight_at(content, 0);
    let (row, col) = (state.row.unwrap(), state.col);
    state.map[row][col].kind = RunNodeKind::Fight;
    state.map[row][col].enemy = Some(RunEnemy {
        id: "test-enemy".into(),
        name: "Test Enemy".into(),
        tier: 1,
        deck: content.pool[..7].iter().map(|c| c.id.clone()).collect(),
        artifacts: artifacts.iter().map(|id| (*id).to_string()).collect(),
    });
    state
}

/// `state` with the node stood on a `kind` of fight and its enemy at `tier`.
fn at_tier(state: &RunState, kind: RunNodeKind, tier: usize) -> RunState {
    let mut state = state.clone();
    let (row, col) = (state.row.unwrap(), state.col);
    let node = &mut state.map[row][col];
    node.kind = kind;
    node.enemy.as_mut().expect("a fight node has an enemy").tier = tier;
    state
}

/// `state` holding exactly `artifacts`, each at its level.
fn holding(state: &RunState, artifacts: &[(&str, i32)]) -> RunState {
    RunState {
        artifacts: artifacts
            .iter()
            .map(|(id, level)| RunArtifact {
                id: (*id).to_string(),
                level: *level,
            })
            .collect(),
        ..state.clone()
    }
}

/// `state` under exactly `curses`.
fn cursed(state: &RunState, curses: &[&str]) -> RunState {
    RunState {
        curses: curses.iter().map(|id| (*id).to_string()).collect(),
        ..state.clone()
    }
}

/// The plain enemy handicap of `known_fight`: tier 1's row with its deck's length (R3586001).
fn known_enemy() -> Handicap {
    Handicap {
        deck_size: 7,
        ..RUN_TIERS[0]
    }
}

#[test]
fn r2922001_a_run_with_no_curse_and_no_combat_artifact_gets_the_setup_it_got_before() {
    // R2922001: with nothing that changes a fight, the setup is the one before curses and Combat
    // artifacts acted, field for field. An Economic artifact, a blessing and an enemy's own artifact
    // change no fight.
    let content = catalog_content();
    let state = known_fight(&content, &[]);
    assert!(state.curses.is_empty() && state.artifacts.is_empty());
    let enemy = run_enemy(&state).unwrap().clone();
    let human_deck: Vec<String> = state.deck.iter().map(|card| card.id.clone()).collect();
    let before = RunFightSetup {
        seed: format!("{}-0-0", state.seed),
        human_handicap: Handicap {
            deck_size: 10,
            hero_health: Some(state.hp),
            ..HUMAN_HANDICAP
        },
        human_deck,
        human_marks: Vec::new(),
        enemy_deck: enemy.deck.clone(),
        enemy_handicap: known_enemy(),
        enemy,
    };
    assert_eq!(run_fight_setup(&state, &content), Some(before.clone()));

    let greedy = holding(&state, &[("temp-greedy", 2)]);
    assert_eq!(run_fight_setup(&greedy, &content), Some(before.clone()));
    let mut blessed = state.clone();
    blessed.blessings = vec!["temp-blessing-vitality".into()];
    assert_eq!(run_fight_setup(&blessed, &content), Some(before.clone()));
    let crowned = known_fight(&content, &["temp-crown"]);
    let setup = run_fight_setup(&crowned, &content).unwrap();
    assert_eq!(setup.human_handicap, before.human_handicap);
    assert_eq!(setup.enemy_handicap, before.enemy_handicap);

    let json = serde_json::to_value(&setup).unwrap();
    assert!(json["humanHandicap"].get("heroArmor").is_none(), "{json}");
    assert!(json["enemyHandicap"].get("heroArmor").is_none(), "{json}");
}

#[test]
fn r2922001_each_curse_strengthens_the_enemy_by_its_effect_and_all_three_stack() {
    // R2922001: each curse taken changes only its own fields of the enemy's handicap, once; the
    // human's is untouched.
    let content = catalog_content();
    let state = known_fight(&content, &[]);
    let plain = run_fight_setup(&state, &content).unwrap();
    let base = known_enemy();
    let health = Handicap {
        hero_health: base.hero_health.map(|health| health + 5),
        ..base
    };
    let cards = Handicap {
        extra_opening_cards: base.extra_opening_cards + 1,
        ..base
    };
    let mana = Handicap {
        mana_bonus: base.mana_bonus + 1,
        mana_cap: base.mana_cap + 1,
        ..base
    };
    let all = Handicap {
        hero_health: base.hero_health.map(|health| health + 5),
        extra_opening_cards: base.extra_opening_cards + 1,
        mana_bonus: base.mana_bonus + 1,
        mana_cap: base.mana_cap + 1,
        ..base
    };
    let cases = [
        (vec!["temp-curse-1"], health),
        (vec!["temp-curse-2"], cards),
        (vec!["temp-curse-3"], mana),
        (vec!["temp-curse-1", "temp-curse-2", "temp-curse-3"], all),
    ];
    for (curses, expected) in cases {
        let setup = run_fight_setup(&cursed(&state, &curses), &content).unwrap();
        assert_eq!(setup.enemy_handicap, expected, "{curses:?}");
        assert_eq!(setup.human_handicap, plain.human_handicap, "{curses:?}");
    }

    // After a boss's tier's row (R3586001): the crystal joins the row's bonus and raises its cap.
    for (tier, kind) in [(10, RunNodeKind::MiniBoss), (15, RunNodeKind::Boss)] {
        let row = RUN_TIERS[tier - 1];
        let state = cursed(&at_tier(&state, kind, tier), &["temp-curse-3"]);
        let setup = run_fight_setup(&state, &content).unwrap();
        assert_eq!(
            (setup.enemy_handicap.mana_bonus, setup.enemy_handicap.mana_cap),
            (row.mana_bonus + 1, row.mana_cap + 1),
            "tier {tier}"
        );
    }
}

#[test]
fn r2922001_each_combat_artifact_helps_the_human_by_its_effect_times_its_level() {
    // R2922001: a Combat artifact held changes the human's handicap once per level; the enemy's is
    // untouched.
    let content = catalog_content();
    let state = known_fight(&content, &[]);
    let plain = run_fight_setup(&state, &content).unwrap();
    for level in 1..=RUN_ARTIFACT_LEVEL_MAX {
        let human = |id: &str| {
            let setup = run_fight_setup(&holding(&state, &[(id, level)]), &content).unwrap();
            assert_eq!(setup.enemy_handicap, plain.enemy_handicap, "{id} at {level}");
            setup.human_handicap
        };
        assert_eq!(
            human("temp-thick-skin"),
            Handicap {
                hero_armor: Some(3 * level),
                ..plain.human_handicap
            }
        );
        assert_eq!(
            human("temp-quick-start"),
            Handicap {
                extra_opening_cards: level,
                ..plain.human_handicap
            }
        );
        assert_eq!(
            human("temp-crown"),
            Handicap {
                hero_armor: Some(6 * level),
                ..plain.human_handicap
            }
        );
        assert_eq!(
            human("temp-final-relic"),
            Handicap {
                extra_opening_cards: 2 * level,
                ..plain.human_handicap
            }
        );
    }
    let both = holding(&state, &[("temp-thick-skin", 2), ("temp-crown", 1)]);
    assert_eq!(
        run_fight_setup(&both, &content)
            .unwrap()
            .human_handicap
            .hero_armor,
        Some(12)
    );
}

#[test]
fn r5243000_thick_skin_gives_3_armor_a_level_and_the_crown_6_and_it_reaches_the_hero() {
    // R5243000: the two Armor artifacts are sized for Armor that wears (R5183000), so the held
    // artifact's level times 3 (Thick Skin) or 6 (the Crown) is the human's `heroArmor`, and that
    // Armor is on its hero when the game is created. The amounts are spelled out, not computed.
    let content = catalog_content();
    let state = known_fight(&content, &[]);
    let thick_skin = [3, 6, 9];
    let crown = [6, 12, 18];
    for (id, expected) in [("temp-thick-skin", thick_skin), ("temp-crown", crown)] {
        for level in 1..=RUN_ARTIFACT_LEVEL_MAX {
            let armor = expected[(level - 1) as usize];
            let setup = run_fight_setup(&holding(&state, &[(id, level)]), &content).unwrap();
            assert_eq!(setup.human_handicap.hero_armor, Some(armor), "{id} at {level}");
            let game = create_recorded_game(&fight_options(&setup));
            assert_eq!(game.players[PlayerId::P1].hero.armor, armor, "{id} at {level}");
            assert_eq!(game.players[PlayerId::P2].hero.armor, 0, "{id} at {level}");
        }
    }
    for (thick_skin, crown) in thick_skin.into_iter().zip(crown) {
        assert!(
            crown > thick_skin,
            "the Diamond artifact outweighs the Silver one"
        );
    }
}

#[test]
fn r2922001_only_known_curses_and_held_combat_artifacts_count_and_never_below_none() {
    // R2922001: no other kind's fight effect is read, an unknown curse is none, and a negative amount
    // counts as none.
    let mut content = catalog_content();
    let set = |content: &mut RunContent, id: &str, effect: RunFightEffect| {
        if let Some(def) = content.passives.iter_mut().find(|p| p.id == id) {
            def.fight_effect = Some(effect);
        }
        if let Some(def) = content.curses.iter_mut().find(|c| c.id == id) {
            def.fight_effect = Some(effect);
        }
    };
    set(&mut content, "temp-greedy", RunFightEffect::OwnArmor { n: 4 });
    set(
        &mut content,
        "temp-thick-skin",
        RunFightEffect::OwnArmor { n: -2 },
    );
    set(
        &mut content,
        "temp-curse-1",
        RunFightEffect::EnemyHealth { n: -5 },
    );
    let state = known_fight(&content, &[]);
    let plain = run_fight_setup(&state, &content).unwrap();

    let greedy = holding(&state, &[("temp-greedy", 1)]);
    assert_eq!(run_fight_setup(&greedy, &content), Some(plain.clone()));
    let unknown = cursed(&state, &["no-such-curse"]);
    assert_eq!(run_fight_setup(&unknown, &content), Some(plain.clone()));

    let thin = holding(&state, &[("temp-thick-skin", 2)]);
    assert_eq!(
        run_fight_setup(&thin, &content)
            .unwrap()
            .human_handicap
            .hero_armor,
        None
    );
    let weak = cursed(&state, &["temp-curse-1"]);
    assert_eq!(
        run_fight_setup(&weak, &content)
            .unwrap()
            .enemy_handicap
            .hero_health,
        known_enemy().hero_health
    );
}

#[test]
fn r2922001_thick_skins_armor_reaches_the_fights_hero_and_every_cursed_setup_starts() {
    // R2922001, R2922000: the human's starting Armor is on its hero when the game is created, and a
    // setup with every curse and every Combat artifact at its highest level is one the engine takes.
    let content = catalog_content();
    let state = holding(&fight_at(&content, 0), &[("temp-thick-skin", 2)]);
    let setup = run_fight_setup(&state, &content).unwrap();
    let game = create_recorded_game(&fight_options(&setup));
    assert_eq!(game.players[PlayerId::P1].hero.armor, 6);
    assert_eq!(game.players[PlayerId::P2].hero.armor, 0);
    assert_eq!(
        game.players[PlayerId::P1].handicap.and_then(|h| h.hero_armor),
        Some(6)
    );

    let every: Vec<&str> = content.curses.iter().map(|c| c.id.as_str()).collect();
    let combat: Vec<(&str, i32)> = content
        .passives
        .iter()
        .filter(|p| p.kind == RunPassiveKind::Combat)
        .map(|p| (p.id.as_str(), RUN_ARTIFACT_LEVEL_MAX))
        .collect();
    let all = cursed(&holding(&fight_at(&content, 0), &combat), &every);
    assert_eq!(engine_takes(&run_fight_setup(&all, &content).unwrap()), Ok(()));
}

#[test]
fn r3496000_removed_cards_leave_the_fight_deck_but_stay_in_the_run() {
    // R3496000: a card the run holds that the current catalog no longer knows is left out of the
    // fight's deck, human and enemy alike, and stays in the run.
    let content = catalog_content();
    let mut state = fight_at(&content, 0);
    state.deck.insert(
        0,
        RunCard {
            id: "removed-card-xyz".to_string(),
            radiant: false,
            buffs: 0,
        },
    );
    state.deck[2].radiant = true;
    let (row, col) = (state.row.unwrap(), state.col);
    state.map[row][col]
        .enemy
        .as_mut()
        .expect("a fight node has an enemy")
        .deck
        .push("removed-enemy-card-xyz".to_string());

    let setup = run_fight_setup(&state, &content).unwrap();
    assert!(!setup.human_deck.contains(&"removed-card-xyz".to_string()));
    assert_eq!(setup.human_deck.len(), state.deck.len() - 1);
    assert!(!setup.enemy_deck.contains(&"removed-enemy-card-xyz".to_string()));
    assert_eq!(setup.enemy_deck.len(), RUN_ENEMY_DECK_SIZE);
    // The marks index the fight's deck, not the run's.
    assert_eq!(
        setup.human_marks,
        vec![DeckMark {
            index: 1,
            radiant: true,
            upgrades: 0
        }]
    );
    assert!(state.deck.iter().any(|card| card.id == "removed-card-xyz"));
    assert_eq!(engine_takes(&setup), Ok(()));
}
