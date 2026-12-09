//! #6063 part 6 on the real catalog: `sovereigns.json` held to its shape, the encounters dealt, stepped and
//! set up, their fights started and replayed, the tiered campfire and the switch.

use super::*;
use crate::config::{
    RUN_ENCOUNTER_STEP_MAX, RUN_FORAGE_OFFERS, RUN_MEDITATE_REMOVE, RUN_PREPARE, RUN_STARTER_CARDS,
};
use crate::fight_tests::{catalog_content, engine_takes, fight_options};
use crate::sovereigns::{campfire, campfire_tier_rows, deal_encounter, sovereigns_file};
use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::config::{HAND_CAP, HUMAN_HANDICAP, ManaCurve};
use jackioh_engine::reduce::{begin_game, legal_actions, reduce, seat_to_act};
use jackioh_engine::replay::{ReplayInput, fold, hash_state};
use jackioh_engine::rng::Rng;
use jackioh_engine::setup::opening_draw_for;
use jackioh_engine::state::{CreateGameOptions, DeckOrder, GameState, create_recorded_game};
use jackioh_engine::wire::{Action, ActionBody, CardType, PerPlayerOpt, PlayerId, PrintedRarity, SetName};

fn content() -> RunContent {
    jackioh_cards::register_all();
    run_sovereigns_content(registered_catalog())
}

fn data(content: &RunContent) -> &RunSovereigns {
    content.sovereigns.as_ref().expect("a Sovereigns run's content")
}

fn setup(seed: &str, curses: &[&str], sovereigns: bool) -> RunSetup {
    RunSetup {
        seed: run_seed(seed),
        starter: RUN_STARTER_CARDS[..RUN_STARTER_SIZE]
            .iter()
            .map(|id| (*id).to_string())
            .collect(),
        artifacts: Vec::new(),
        curses: curses.iter().map(|id| (*id).to_string()).collect(),
        sovereigns,
    }
}

fn run(content: &RunContent, seed: &str, curses: &[&str]) -> RunState {
    run_create(&setup(seed, curses, true), &RunUnlocks::default(), content).unwrap()
}

/// A Sovereigns run stood on its first fight, `enemy` on the node.
fn facing(content: &RunContent, enemy: RunEnemy) -> RunState {
    let mut state = run_reduce(
        &run(content, "vs-facing", &[]),
        content,
        &RunAction::Go { col: 0 },
    )
    .unwrap();
    assert_eq!(state.phase, RunPhase::Fight);
    let (row, col) = (state.row.unwrap(), state.col);
    state.map[row][col].kind = RunNodeKind::Fight;
    state.map[row][col].enemy = Some(enemy);
    state
}

/// Every written encounter at every tier it stands on and every step to `RUN_ENCOUNTER_STEP_MAX`.
fn every_encounter(content: &RunContent) -> Vec<(RunEncounterDef, RunEncounterTier, u8, RunEnemy)> {
    let mut out = Vec::new();
    for def in data(content).encounters.iter().filter(|e| !e.deck.is_empty()) {
        for row in &def.tiers {
            for step in 1..=RUN_ENCOUNTER_STEP_MAX {
                let enemy = run_encounter_enemy(content, &def.id, row.tier, step)
                    .unwrap_or_else(|| panic!("{} at tier {} step {step}", def.id, row.tier));
                out.push((def.clone(), row.clone(), step, enemy));
            }
        }
    }
    out
}

fn begun(setup: &RunFightSetup) -> GameState {
    begin_game(&create_recorded_game(&fight_options(setup))).state
}

/// VS #67 Pizza, which casts on draw.
const PIZZA: &str = "vainglorioussovereigns-067";

fn count(ids: &[String], id: &str) -> usize {
    ids.iter().filter(|other| *other == id).count()
}

#[test]
fn r6063502_sovereigns_json_holds_to_its_shape_and_the_catalog() {
    // R6063502: every id resolves, every written deck sums to its size, every artifact is an Artifact,
    // each written encounter has one aura, health on each tier and steps; an unwritten one and a loot
    // room have no deck. The Unobtainable list is the census's.
    jackioh_cards::register_all();
    let catalog = registered_catalog();
    let file = sovereigns_file();
    let is_artifact = |id: &str| catalog.get(id).is_some_and(|def| def.type_ == CardType::Artifact);
    let auras: Vec<&str> = file.auras.iter().map(|a| a.id.as_str()).collect();
    for aura in &file.auras {
        assert!(is_artifact(&aura.card), "{}'s card", aura.id);
        assert!(
            file.unobtainable.contains(&aura.card),
            "{}'s card is Unobtainable",
            aura.id
        );
        assert!(ManaCurve::new(&aura.curve).is_some(), "{}'s curve", aura.id);
        assert!(
            aura.opening_hand >= opening_draw_for(PlayerId::P2),
            "{}'s hand",
            aura.id
        );
        assert!(aura.draws >= 1 && aura.hand_cap >= HAND_CAP, "{}", aura.id);
    }
    assert!(is_artifact(&file.regenerating_deck));
    let mut numbers: Vec<u32> = file.encounters.iter().map(|e| e.number).collect();
    numbers.dedup();
    assert_eq!(
        numbers.len(),
        file.encounters.len(),
        "numbers are unique and in order"
    );
    let fights = [
        RunNodeKind::Fight,
        RunNodeKind::Elite,
        RunNodeKind::MiniBoss,
        RunNodeKind::Boss,
    ];
    for e in &file.encounters {
        assert!(fights.contains(&e.kind), "#{} stands on a fight node", e.number);
        assert!(!e.tiers.is_empty(), "#{} stands on a tier", e.number);
        if e.loot || e.deck.is_empty() {
            assert!(
                e.deck.is_empty() && e.steps.is_empty() && e.aura.is_none(),
                "#{} is unwritten",
                e.number
            );
            continue;
        }
        let size: usize = e.deck.iter().map(|row| row.count).sum();
        assert_eq!(size, e.size, "#{}'s deck sums to its size", e.number);
        for row in &e.deck {
            let def = catalog
                .get(&row.card)
                .unwrap_or_else(|| panic!("#{}: {}", e.number, row.card));
            assert_ne!(
                def.type_,
                CardType::Artifact,
                "#{}: no deck holds an Artifact",
                e.number
            );
        }
        assert!(
            e.aura.as_deref().is_some_and(|a| auras.contains(&a)),
            "#{}'s one aura",
            e.number
        );
        assert!(
            e.tiers.iter().all(|t| t.health > 0 && t.step >= 1),
            "#{}'s tiers",
            e.number
        );
        assert!(
            (1..=usize::from(RUN_ENCOUNTER_STEP_MAX)).contains(&e.steps.len()),
            "#{}'s steps",
            e.number
        );
        let deck: Vec<String> = e.deck.iter().map(|row| row.card.clone()).collect();
        for step in &e.steps {
            for artifact in &step.artifacts {
                assert!(is_artifact(&artifact.id), "#{}: {}", e.number, artifact.id);
                assert!(!file.unobtainable.contains(&artifact.id) || artifact.id.ends_with("a18-2"));
            }
            assert!(
                step.radiant.iter().all(|id| deck.contains(id)),
                "#{}'s Radiant cards",
                e.number
            );
        }
        let full: Vec<String> = e
            .deck
            .iter()
            .flat_map(|row| std::iter::repeat_n(row.card.clone(), row.count))
            .collect();
        for id in e.opening.top.iter().chain(&e.opening.bottom) {
            let named = count(&e.opening.top, id) + count(&e.opening.bottom, id);
            assert!(named <= count(&full, id), "#{}'s opening names {id}", e.number);
        }
    }
    let unobtainable: Vec<&String> = catalog
        .values()
        .filter(|def| def.set == SetName::VaingloriousSovereigns && def.type_ == CardType::Artifact)
        .filter(|def| jackioh_cards::census::is_unobtainable(def.set.as_str(), &def.index))
        .map(|def| &def.id)
        .collect();
    assert_eq!(unobtainable, file.unobtainable.iter().collect::<Vec<_>>());
}

#[test]
fn r6063502_a_sovereigns_runs_content_pools_the_set_as_boss_cards_and_its_artifacts_as_relics() {
    // R6063502: the catalog content, plus the held set's cards as boss cards, its Obtainable Artifacts as
    // Combat relics that are cards, of their rarity's tier, the Vainglory curse, and every encounter.
    let plain = catalog_content();
    let content = content();
    let catalog = registered_catalog();
    assert!(plain.sovereigns.is_none());
    assert_eq!(
        data(&content).encounters.len(),
        sovereigns_file().encounters.len()
    );
    let added: Vec<&RunPoolCard> = content.pool[plain.pool.len()..].iter().collect();
    assert!(!added.is_empty());
    for card in &added {
        assert_eq!(card.set, SetName::VaingloriousSovereigns);
        assert!(is_boss_card(card), "{} is a boss card", card.id);
        assert_eq!(
            card.cost,
            crate::sovereigns::printed_cost(&catalog[&card.id].cost)
        );
    }
    let relics: Vec<&RunPassiveDef> = content.passives.iter().filter(|p| p.card).collect();
    let file = sovereigns_file();
    let obtainable = catalog
        .values()
        .filter(|def| def.set == SetName::VaingloriousSovereigns && def.type_ == CardType::Artifact)
        .filter(|def| !file.unobtainable.contains(&def.id))
        .count();
    assert_eq!(relics.len(), obtainable);
    for relic in relics {
        assert_eq!(relic.kind, RunPassiveKind::Combat);
        let rarity: PrintedRarity = catalog[&relic.id].rarity.as_str().parse().unwrap();
        let tier = crate::config::RUN_ARTIFACT_RARITY_TIERS
            .iter()
            .find(|(at, _)| *at == rarity)
            .map(|(_, tier)| *tier);
        assert_eq!(relic.tier, tier, "{}", relic.id);
        assert!(relic.fight_effect.is_none() && !relic.unobtainable);
    }
    assert!(content.curses.iter().any(|c| c.id == "vainglory"));
}

#[test]
fn r6063500_a_written_deck_takes_tokens_and_held_cards_and_still_no_artifact() {
    // R6063500: an encounter's deck holds a Token (Astral Projection's Alnilam) and held cards; its
    // seat takes them only marked written, and never an Artifact.
    let content = content();
    let enemy = run_encounter_enemy(&content, "astral-projection", 6, 1).unwrap();
    let state = facing(&content, enemy);
    let setup = run_fight_setup(&state, &content).unwrap();
    assert_eq!(setup.enemy_handicap.written_deck, Some(true));
    engine_takes(&setup).unwrap();
    let mut unmarked = setup.clone();
    unmarked.enemy_handicap.written_deck = None;
    assert!(
        engine_takes(&unmarked).is_err(),
        "a Token or a held card needs the mark"
    );
    let mut artifact = setup.clone();
    artifact.enemy_deck[0] = "vainglorioussovereigns-a1-1".into();
    assert!(engine_takes(&artifact).is_err(), "no deck holds an Artifact");
    // The human's run deck may hold a held card its Boss pack dealt, in a Sovereigns run only.
    let held = content
        .pool
        .iter()
        .find(|c| c.set == SetName::VaingloriousSovereigns)
        .unwrap();
    let mut boss = setup.clone();
    boss.human_deck[0] = held.id.clone();
    assert_eq!(boss.human_handicap.written_deck, Some(true));
    engine_takes(&boss).unwrap();
    boss.human_handicap.written_deck = None;
    assert!(engine_takes(&boss).is_err());
}

#[test]
fn r6063501_a_deck_order_puts_its_cards_on_top_and_at_the_bottom_after_the_shuffle() {
    // R6063501: the True Well's 4 Wishing Wells, Juldan's and Goat Truther's tops are in the opening
    // hand; a Giant Rat's Super-Virus Injection and Astral Projection's Alnilam (Radiant) are its library's
    // bottom card. An order naming more copies than the deck holds is refused.
    let content = content();
    for (id, tier) in [
        ("the-true-well", 2),
        ("fading-one", 8),
        ("juldan", 3),
        ("goat-truther", 11),
        ("a-giant-rat", 1),
        ("astral-projection", 6),
    ] {
        let enemy = run_encounter_enemy(&content, id, tier, 1).unwrap();
        let order = enemy.encounter.as_ref().unwrap().order.clone();
        assert!(!order.is_empty(), "{id} has opening rules");
        let setup = run_fight_setup(&facing(&content, enemy), &content).unwrap();
        assert_eq!(setup.enemy_order, order);
        let game = begun(&setup);
        let p2 = &game.players[PlayerId::P2];
        let hand: Vec<String> = p2.hand.iter().map(|c| c.def_id.clone()).collect();
        for card in &order.top {
            assert!(
                count(&hand, card) >= count(&order.top, card),
                "{id}: {card} in hand {hand:?}"
            );
        }
        // A Giant Rat's Pizzas cast on draw: the opening deal sets them aside below the library (R748)
        // until the setup's end shuffles them in (R635), as any library card.
        let drawable: Vec<_> = p2.library.iter().filter(|c| c.def_id != PIZZA).collect();
        let bottom = &drawable[drawable.len() - order.bottom.len()..];
        let ids: Vec<&str> = bottom.iter().map(|c| c.def_id.as_str()).collect();
        assert_eq!(
            ids,
            order.bottom.iter().map(String::as_str).collect::<Vec<_>>(),
            "{id}"
        );
        if id == "astral-projection" {
            assert!(bottom[0].radiant, "Alnilam is Radiant");
        }
    }
    let enemy = run_encounter_enemy(&content, "a-giant-rat", 1, 1).unwrap();
    let mut setup = run_fight_setup(&facing(&content, enemy), &content).unwrap();
    setup.enemy_order.bottom = vec!["core-090".into(); 2];
    let refused = engine_takes(&setup).unwrap_err();
    assert!(refused.contains("R6063501"), "{refused}");
    // An empty order is no order: the game hashes as one with none.
    let plain = CreateGameOptions {
        deck_order: None,
        ..fight_options(&setup)
    };
    let empty = CreateGameOptions {
        deck_order: Some(PerPlayerOpt {
            p1: None,
            p2: Some(DeckOrder::default()),
        }),
        ..plain.clone()
    };
    let hash = |options: &CreateGameOptions| hash_state(&begin_game(&create_recorded_game(options)).state);
    assert_eq!(hash(&plain), hash(&empty));
}

#[test]
fn r6063503_encounters_are_dealt_by_rarity_without_a_repeat_while_another_is_left() {
    // R6063503: at tier 6 Astral Projection (Common) is dealt four times as often as Verity (Epic); at
    // tier 1 a second deal is the other encounter, and a third, none being left, either.
    let content = content();
    let data = data(&content);
    let mut rng = Rng::new("r6063503", 0);
    let mut astral = 0;
    for _ in 0..1000 {
        let enemy = deal_encounter(data, RunNodeKind::Fight, 6, 0, &mut Vec::new(), &mut rng).unwrap();
        astral += usize::from(enemy.id == "astral-projection");
    }
    assert!(
        (720..=880).contains(&astral),
        "Common 8 to Epic 2: {astral} of 1000"
    );
    let mut met = Vec::new();
    let first = deal_encounter(data, RunNodeKind::Fight, 1, 0, &mut met, &mut rng).unwrap();
    let second = deal_encounter(data, RunNodeKind::Fight, 1, 0, &mut met, &mut rng).unwrap();
    assert_ne!(first.id, second.id);
    assert!(deal_encounter(data, RunNodeKind::Fight, 1, 0, &mut met, &mut rng).is_some());
    assert!(deal_encounter(data, RunNodeKind::Boss, 15, 0, &mut met, &mut rng).is_none());
    assert!(deal_encounter(data, RunNodeKind::Fight, 5, 0, &mut met, &mut rng).is_none());
}

#[test]
fn r6063503_a_sovereigns_map_deals_written_encounters_where_they_stand_and_placeholders_elsewhere() {
    // R6063503: every fight node whose kind and tier a written encounter stands on holds one; any other
    // a placeholder; no loot room or unwritten encounter is ever dealt, and one map meets no encounter
    // twice while another of its kind and tier is left.
    let content = content();
    let data = data(&content);
    let mut dealt = 0;
    for n in 0..20 {
        let state = run(&content, &format!("r6063503-{n}"), &[]);
        let mut met: Vec<&str> = Vec::new();
        for node in state.map.iter().flatten() {
            let Some(enemy) = &node.enemy else { continue };
            let open: Vec<&RunEncounterDef> = data
                .encounters
                .iter()
                .filter(|e| e.kind == node.kind && !e.loot && !e.deck.is_empty())
                .filter(|e| e.tiers.iter().any(|t| t.tier == enemy.tier))
                .collect();
            if node.kind == RunNodeKind::Ghost || open.is_empty() {
                assert!(enemy.encounter.is_none(), "seed {n}: a placeholder");
                continue;
            }
            let at = enemy
                .encounter
                .as_ref()
                .expect("an encounter where one is written");
            assert!(open.iter().any(|e| e.id == enemy.id && e.number == at.number));
            if met.contains(&enemy.id.as_str()) {
                assert!(
                    open.iter().all(|e| met.contains(&e.id.as_str())),
                    "seed {n}: {} twice",
                    enemy.id
                );
            }
            met.push(&enemy.id);
            dealt += 1;
        }
    }
    assert!(dealt > 0);
    // A run on the plain content deals none, and its state serializes as it did.
    let plain = catalog_content();
    let state = run_create(&setup("r6063503", &[], false), &RunUnlocks::default(), &plain).unwrap();
    assert!(
        state
            .map
            .iter()
            .flatten()
            .all(|n| n.enemy.as_ref().is_none_or(|e| e.encounter.is_none()))
    );
    let json = serde_json::to_string(&state).unwrap();
    for key in [
        "\"encounter\"",
        "\"prepare\"",
        "\"radiant\":true",
        "\"sovereigns\"",
    ] {
        assert!(!json.contains(key), "{key}");
    }
}

#[test]
fn r6063504_an_encounter_plays_its_tiers_step_and_vainglory_raises_it_one_up_to_its_last() {
    // R6063504: the True Well is step 1 at tier 2 and step 2 at tier 3; under Vainglory 2 and 3. A step is
    // held to the encounter's last written one, and to `RUN_ENCOUNTER_STEP_MAX`.
    let content = content();
    let well = |tier, step| run_encounter_enemy(&content, "the-true-well", tier, step).unwrap();
    let step_of = |enemy: &RunEnemy| enemy.encounter.as_ref().unwrap().step;
    assert_eq!(step_of(&well(2, 1)), 1);
    assert_eq!(step_of(&well(3, 9)), RUN_ENCOUNTER_STEP_MAX);
    assert_eq!(
        step_of(&run_encounter_enemy(&content, "big-happy-dino", 1, 3).unwrap()),
        1
    );
    // Step 3 makes the True Well's Wishing artifact Radiant; its aura's card comes first.
    let third = well(3, 3).encounter.unwrap();
    let lucky = |at: &RunEncounterAt| {
        at.artifacts
            .iter()
            .find(|a| a.id == "vainglorioussovereigns-a6-1")
            .unwrap()
            .radiant
    };
    assert_eq!(third.artifacts[0].id, "vainglorioussovereigns-o2");
    assert!(lucky(&third));
    assert!(!lucky(&well(2, 1).encounter.unwrap()) && !lucky(&well(3, 2).encounter.unwrap()));
    // Fading One's Prison and Verity's Traps are not built: their step 3 is their step 2's artifacts.
    for id in ["fading-one", "verity"] {
        let def = data(&content).encounters.iter().find(|e| e.id == id).unwrap();
        assert_eq!(def.steps[2].artifacts, def.steps[1].artifacts, "{id}");
        assert!(def.steps[2].note.is_some(), "{id} says what step 3 leaves out");
    }
    // Vainglory raises every encounter of the map one step, up to its last.
    let data = data(&content);
    for curses in [&[][..], &["vainglory"][..]] {
        for n in 0..10 {
            let state = run(&content, &format!("r6063504-{n}"), curses);
            for enemy in state.map.iter().flatten().filter_map(|node| node.enemy.as_ref()) {
                let Some(at) = &enemy.encounter else { continue };
                let def = data.encounters.iter().find(|e| e.id == enemy.id).unwrap();
                let base = def.tiers.iter().find(|t| t.tier == enemy.tier).unwrap().step;
                let last = u8::try_from(def.steps.len()).unwrap().min(RUN_ENCOUNTER_STEP_MAX);
                let raised = (base + u8::try_from(curses.len()).unwrap()).min(last);
                assert_eq!(
                    at.step, raised,
                    "{} at tier {} under {curses:?}",
                    enemy.id, enemy.tier
                );
            }
        }
    }
}

#[test]
fn r6063505_every_encounter_at_every_tier_and_step_starts_its_fight_with_its_aura_artifacts_and_marks() {
    // R6063505: the enemy plays its aura's curve, hand, draws, hand size and Coin, its tier's health, its
    // aura's card, the Regenerating Deck and its step's artifacts in its zone, and its step's Radiant cards.
    let content = content();
    let data = data(&content);
    for (def, row, step, enemy) in every_encounter(&content) {
        let tag = format!("{} tier {} step {step}", def.id, row.tier);
        let at = enemy.encounter.clone().unwrap();
        let aura = data
            .auras
            .iter()
            .find(|a| Some(&a.id) == def.aura.as_ref())
            .unwrap();
        let setup = run_fight_setup(&facing(&content, enemy), &content).unwrap();
        let handicap = setup.enemy_handicap;
        assert_eq!(handicap.hero_health, Some(row.health), "{tag}");
        assert_eq!(handicap.mana_curve, ManaCurve::new(&aura.curve), "{tag}");
        assert_eq!(
            handicap.extra_opening_cards,
            aura.opening_hand - opening_draw_for(PlayerId::P2),
            "{tag}"
        );
        assert_eq!(handicap.extra_draws_per_turn, aura.draws - 1, "{tag}");
        assert_eq!(handicap.hand_cap.unwrap_or(HAND_CAP), aura.hand_cap, "{tag}");
        assert_eq!(handicap.opening_coins, (!aura.coin).then_some(0), "{tag}");
        assert_eq!(
            handicap.regenerating_deck,
            def.regenerating.then_some(true),
            "{tag}"
        );
        assert_eq!(setup.enemy_deck.len(), def.size, "{tag}: the whole deck");
        engine_takes(&setup).unwrap_or_else(|e| panic!("{tag}: {e}"));
        let game = begun(&setup);
        let p2 = &game.players[PlayerId::P2];
        let laid: Vec<(&str, bool)> = p2
            .artifacts
            .iter()
            .flatten()
            .map(|c| (c.def_id.as_str(), c.radiant))
            .collect();
        let seeded: Vec<(&str, bool)> = at.artifacts.iter().map(|a| (a.id.as_str(), a.radiant)).collect();
        assert_eq!(laid, seeded, "{tag}");
        assert_eq!(seeded[0].0, aura.card, "{tag}: the aura's card first");
        for card in p2.library.iter().chain(&p2.hand) {
            if setup.enemy_deck.contains(&card.def_id) {
                assert_eq!(
                    card.radiant,
                    at.radiant.contains(&card.def_id),
                    "{tag}: {}",
                    card.def_id
                );
            }
        }
    }
}

#[test]
fn r6063505_a_mana_curse_raises_the_curve_and_held_relics_and_prepare_reach_the_human() {
    // R6063505: Temp Curse 3's crystal lifts every turn of an encounter's curve; a held relic that is a
    // card is laid in the human's zone, Radiant once Smithed; Prepare is the human's turn-one mana and
    // cards, spent by the fight's end.
    let content = content();
    let enemy = run_encounter_enemy(&content, "big-happy-dino", 1, 1).unwrap();
    let mut state = facing(&content, enemy);
    let curve = run_fight_setup(&state, &content)
        .unwrap()
        .enemy_handicap
        .mana_curve
        .unwrap();
    state.curses = vec!["temp-curse-3".into()];
    let raised = run_fight_setup(&state, &content)
        .unwrap()
        .enemy_handicap
        .mana_curve
        .unwrap();
    let lifted: Vec<i32> = curve.turns().iter().map(|mana| mana + 1).collect();
    assert_eq!(raised.turns(), &lifted[..]);
    state.curses.clear();
    let relic = content.passives.iter().find(|p| p.card).unwrap();
    state.artifacts = vec![RunArtifact {
        id: relic.id.clone(),
        level: 1,
        radiant: true,
    }];
    state.prepare = 2;
    let setup = run_fight_setup(&state, &content).unwrap();
    assert_eq!(setup.human_artifacts.len(), 1);
    assert!(setup.human_artifacts[0].radiant && setup.human_artifacts[0].id == relic.id);
    assert_eq!(setup.human_handicap.turn_one_mana, Some(2));
    assert_eq!(
        setup.human_handicap.extra_opening_cards,
        HUMAN_HANDICAP.extra_opening_cards + 2
    );
    let game = begun(&setup);
    let p1 = &game.players[PlayerId::P1];
    assert_eq!(
        p1.artifacts
            .iter()
            .flatten()
            .map(|c| c.radiant)
            .collect::<Vec<_>>(),
        [true]
    );
    assert_eq!(
        i32::try_from(p1.hand.len()).unwrap(),
        opening_draw_for(PlayerId::P1) + 2
    );
    let over = run_reduce(
        &state,
        &content,
        &RunAction::FightOver {
            won: true,
            hp: state.hp,
            damage_dealt: 0,
            healing_done: 0,
            cards_drawn: 0,
            turns: 1,
        },
    )
    .unwrap();
    assert_eq!(over.prepare, 0, "spent by the fight");
}

#[test]
fn r6063505_an_encounters_fight_replays_to_its_hash_and_reports() {
    // R6063505: Astral Projection at its last step (artifacts, marks, a deck order): its record folds to
    // the live game's hash and reports the human's win.
    let content = content();
    let enemy = run_encounter_enemy(&content, "astral-projection", 7, 3).unwrap();
    let setup = run_fight_setup(&facing(&content, enemy), &content).unwrap();
    let options = fight_options(&setup);
    assert!(options.artifacts.is_some() && options.deck_marks.is_some() && options.deck_order.is_some());
    let mut state = begin_game(&create_recorded_game(&options)).state;
    let mut log: Vec<Action> = Vec::new();
    while state.result.is_none() {
        assert!(log.len() < 200, "the game ends");
        let seat = seat_to_act(&state).expect("a seat acts");
        let legal = legal_actions(&state, seat);
        let body = if let Some(ActionBody::Mulligan { .. }) = legal.first() {
            ActionBody::Mulligan {
                keep: state.players[seat].hand.iter().map(|c| c.id.clone()).collect(),
            }
        } else if seat == PlayerId::P2 && state.turn >= 4 {
            ActionBody::Concede
        } else if legal.contains(&ActionBody::EndTurn) {
            ActionBody::EndTurn
        } else {
            legal[0].clone()
        };
        let action = Action::new(body, seat, format!("n{}", log.len()));
        let result = reduce(&state, &action);
        assert_eq!(result.error, None, "{action:?}");
        log.push(action);
        state = result.state;
    }
    let input = ReplayInput {
        seed: options.seed.clone(),
        decks: options.decks.clone(),
        log,
        handicaps: options.handicaps.clone(),
        deck_marks: options.deck_marks.clone(),
        artifacts: options.artifacts.clone(),
        deck_order: options.deck_order.clone(),
        ..Default::default()
    };
    let folded = fold(&input);
    assert!(folded.errors.is_empty());
    assert_eq!(hash_state(&folded.state), hash_state(&state));
    let report = run_fight_report(&input, PlayerId::P1).unwrap();
    assert!(matches!(report, RunAction::FightOver { won: true, .. }));
}

/// A Sovereigns run at a campfire of `tier` with `deck`, holding `artifacts`.
fn at_campfire(content: &RunContent, tier: RunCampfireTier, deck: &[&str], artifacts: &[&str]) -> RunState {
    let mut state = run(content, "r6063506", &[]);
    state.deck = deck
        .iter()
        .map(|id| RunCard {
            id: (*id).to_string(),
            radiant: false,
            buffs: 0,
        })
        .collect();
    state.artifacts = artifacts
        .iter()
        .map(|id| RunArtifact {
            id: (*id).to_string(),
            level: 1,
            radiant: false,
        })
        .collect();
    state.phase = RunPhase::TieredCampfire {
        tier,
        forage: Vec::new(),
    };
    state
}

/// A card of the pool costing `cost`, not a boss card.
fn costing(content: &RunContent, cost: i32) -> String {
    content
        .pool
        .iter()
        .find(|c| c.cost == cost && !is_boss_card(c))
        .unwrap()
        .id
        .clone()
}

#[test]
fn r6063506_a_sovereigns_campfire_offers_its_acts_five_choices() {
    // R6063506: Meditate removes up to the tier's count and never the last card; Rest makes a card of the
    // tier's costs Radiant; Smith a held relic that is a card of the tier's rarities; Forage takes one of
    // its offers or none; Prepare readies the next fight. §15.8's choices are refused.
    use RunCampfireTier::{Comfy, Cozy, CozyComfy};
    let content = content();
    let cards = [
        costing(&content, 1),
        costing(&content, 3),
        costing(&content, 5),
        costing(&content, 2),
    ];
    let deck: Vec<&str> = cards.iter().map(String::as_str).collect();
    let common = content
        .passives
        .iter()
        .find(|p| p.card && p.tier == Some(RunTier::Bronze))
        .unwrap();
    let rare = content
        .passives
        .iter()
        .find(|p| p.card && p.tier == Some(RunTier::Silver))
        .unwrap();
    let act = |state: &RunState, action: RunAction| run_reduce(state, &content, &action);
    for (tier, most) in [(Comfy, 1), (Cozy, 2), (CozyComfy, 3)] {
        assert_eq!(RUN_MEDITATE_REMOVE[tier.index()], most);
        let state = at_campfire(&content, tier, &deck, &[]);
        let removed = act(
            &state,
            RunAction::RemoveCards {
                indices: (0..most).collect(),
            },
        )
        .unwrap();
        assert_eq!(removed.deck.len(), deck.len() - most);
        assert_eq!(removed.phase, RunPhase::Map);
        assert!(
            act(
                &state,
                RunAction::RemoveCards {
                    indices: (0..=most).collect(),
                }
            )
            .is_err()
        );
        let one = at_campfire(&content, tier, &deck[..1], &[]);
        assert!(
            act(&one, RunAction::RemoveCards { indices: vec![0] }).is_err(),
            "the last card stays"
        );
        let prepared = act(&state, RunAction::Prepare).unwrap();
        assert_eq!(prepared.prepare, RUN_PREPARE[tier.index()]);
        assert!(act(&state, RunAction::GainMaxHp).is_err());
        assert!(act(&state, RunAction::Buff { index: 0 }).is_err());
    }
    // Rest: Comfy's (1) or (2), Cozy's (3) or less, Cozy-comfy's any.
    let rest = |tier, index| {
        act(
            &at_campfire(&content, tier, &deck, &[]),
            RunAction::MakeRadiant { index },
        )
    };
    assert!(rest(Comfy, 0).is_ok() && rest(Comfy, 3).is_ok());
    assert!(rest(Comfy, 1).is_err() && rest(Cozy, 2).is_err());
    assert!(rest(Cozy, 1).is_ok() && rest(CozyComfy, 2).is_ok());
    // Smith: Comfy's Common, Cozy's up to Epic, never one already Radiant or a relic that is no card.
    let smith = |tier, held: &[&str]| {
        act(
            &at_campfire(&content, tier, &deck, held),
            RunAction::Smith { index: 0 },
        )
    };
    let smithed = smith(Comfy, &[&common.id]).unwrap();
    assert!(smithed.artifacts[0].radiant);
    assert!(
        act(
            &RunState {
                phase: RunPhase::TieredCampfire {
                    tier: Comfy,
                    forage: Vec::new(),
                },
                ..smithed
            },
            RunAction::Smith { index: 0 }
        )
        .is_err()
    );
    assert!(smith(Comfy, &[&rare.id]).is_err() && smith(Cozy, &[&rare.id]).is_ok());
    assert!(smith(CozyComfy, &["temp-greedy"]).is_err());
    // Forage: three offers of the tier's rarities the run does not hold, one taken or none.
    for (tier, act_row) in [
        (Comfy, 0),
        (Cozy, RUN_ACT_ROWS + 1),
        (CozyComfy, 2 * (RUN_ACT_ROWS + 1)),
    ] {
        let mut state = at_campfire(&content, tier, &deck, &[&common.id]);
        state.row = Some(act_row);
        let RunPhase::TieredCampfire { tier: dealt, forage } =
            campfire(&state, &content, &mut Rng::new("f", 0))
        else {
            panic!("a tiered campfire");
        };
        assert_eq!(dealt, tier);
        assert_eq!(forage.len(), RUN_FORAGE_OFFERS);
        let row = &campfire_tier_rows()[tier.index()];
        for id in &forage {
            assert_ne!(id, &common.id, "never one held");
            let def = passive_def(&content, id).unwrap();
            assert!(
                row.forage
                    .as_ref()
                    .is_none_or(|tiers| def.tier.is_some_and(|t| tiers.contains(&t)))
            );
        }
        state.phase = RunPhase::TieredCampfire {
            tier,
            forage: forage.clone(),
        };
        let took = act(&state, RunAction::Forage { index: Some(1) }).unwrap();
        assert!(took.artifacts.iter().any(|a| a.id == forage[1]));
        let none = act(&state, RunAction::Forage { index: None }).unwrap();
        assert_eq!(none.artifacts, state.artifacts);
        assert!(
            act(
                &state,
                RunAction::Forage {
                    index: Some(RUN_FORAGE_OFFERS)
                }
            )
            .is_err()
        );
    }
    // A run on the plain content keeps §15.8's campfire.
    let plain = catalog_content();
    let state = run_create(&setup("r6063506", &[], false), &RunUnlocks::default(), &plain).unwrap();
    assert_eq!(
        campfire(&state, &plain, &mut Rng::new("f", 0)),
        RunPhase::Campfire
    );
    assert_eq!(run_constants().campfire_tiers, campfire_tier_rows());
}

#[test]
fn r6063507_a_run_is_bound_to_the_sovereigns_by_its_setups_switch() {
    // R6063507: a setup asking for the Sovereigns needs their content, and their content a setup asking
    // for them; a setup without the switch writes no key.
    let content = content();
    let plain = catalog_content();
    let unlocks = RunUnlocks::default();
    assert!(run_create(&setup("r6063507", &[], true), &unlocks, &content).is_ok());
    assert!(run_create(&setup("r6063507", &[], true), &unlocks, &plain).is_err());
    assert!(run_create(&setup("r6063507", &[], false), &unlocks, &content).is_err());
    assert!(run_create(&setup("r6063507", &[], false), &unlocks, &plain).is_ok());
    let json = serde_json::to_value(setup("r6063507", &[], false)).unwrap();
    assert!(json.get("sovereigns").is_none());
}
