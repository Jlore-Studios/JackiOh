//! `layers::AuraTable` asks each aura source's hook once a sweep, reading a unit as `layers::unit_view` alone
//! does (§10.4 layer 5): sources in order (acting units by lane, carried Units, backrow by lane), Vanilla
//! (§6.1, §6.3), Stack (§3.2, R13), carried Units (R446). Built by `legal_actions` and `view_for`.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::combat::{big_dfender, plain, spikey_pillow, stacker, taunter};
use crate::rules::fixtures::field::{FIELD_DEFS, FIELD_SCRIPTS, tower};
use crate::rules::fixtures::harness::setup_catalog;

// Local Field Spells from 9501, clear of every catalog (BUILD §0).

fn def(id: &str, index: u32) -> CardDef {
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (aura table fixture)"),
        "set": "Core",
        "type": "Field Spell",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 1,
        "base": { "keywords": [], "text": id },
        "radiant": { "keywords": [], "text": id },
    }))
}

const COUNTED: &str = "at-counted";
const SET_TWO: &str = "at-set-two";
const SET_FIVE: &str = "at-set-five";

/// Gives every field card `mod_`, counting hook calls.
fn field_aura(mod_: StatMod, calls: Option<Arc<AtomicUsize>>) -> CardScripts {
    let script = Script {
        aura: Some(aura_hook(move |_args| {
            if let Some(calls) = &calls {
                calls.fetch_add(1, SeqCst);
            }
            vec![AuraEntry {
                applies: Box::new(|unit: &CardInstance| matches!(unit.zone, Zone::Field { .. })),
                mod_: mod_.clone(),
            }]
        })),
        ..Script::default()
    };
    CardScripts {
        base: script.clone(),
        radiant: script,
    }
}

/// Both sides over the fixtures and this file's auras.
fn board(seed: &str, calls: &Arc<AtomicUsize>, p1: Value, p2: Value) -> Scenario {
    setup_catalog();
    let mut catalog = registered_catalog().clone();
    for card in FIELD_DEFS.iter() {
        catalog.insert(card.id.clone(), card.clone());
    }
    for (id, index) in [(COUNTED, 9501), (SET_TWO, 9502), (SET_FIVE, 9503)] {
        catalog.insert(id.to_string(), def(id, index));
    }
    register_catalog(catalog);
    let mut scripts = registered_scripts().clone();
    scripts.extend(FIELD_SCRIPTS.clone());
    scripts.insert(
        COUNTED.to_string(),
        field_aura(
            StatMod {
                attack: Some(1),
                ..StatMod::default()
            },
            Some(Arc::clone(calls)),
        ),
    );
    for (id, value) in [(SET_TWO, 2), (SET_FIVE, 5)] {
        scripts.insert(
            id.to_string(),
            field_aura(
                StatMod {
                    set_attack: Some(value),
                    ..StatMod::default()
                },
                None,
            ),
        );
    }
    register_scripts(scripts);
    let side = |mut setup: Value| {
        setup["library"] = json!([plain.id, plain.id]);
        setup
    };
    scenario(json!({ "seed": seed, "p1": side(p1), "p2": side(p2) }))
}

fn view(attack: i32, max_health: i32, keywords: Vec<Keyword>, armor: i32, position: Position) -> UnitView {
    UnitView {
        attack,
        max_health,
        health: max_health,
        keywords,
        armor,
        position,
    }
}

#[test]
fn a_table_reads_every_unit_as_a_single_read_does_across_sources_dormant_carried_and_vanilla() {
    let calls = Arc::new(AtomicUsize::new(0));
    let mut s = board(
        "aura-table-parity",
        &calls,
        json!({
            "field": [
                plain.id,
                plain.id,
                { "def": stacker.id, "stack": true },
                { "def": taunter.id, "position": "DEF" },
                big_dfender.id,
            ],
            "backrow": [COUNTED, tower.id, COUNTED],
            "hand": [plain.id],
        }),
        json!({ "field": [spikey_pillow.id, plain.id] }),
    );
    // R446: the plain body onto the Tower, a carried Unit: source and target.
    s.play(plain.id.as_str(), json!({ "zone": 2, "row": "backrow" }));
    // §6.1, §6.3: the second counted aura is Vanilla'd: no projection.
    let vanilla = s.backrow(P1, 3).expect("the second counted aura").id;
    s.card_mut(vanilla.as_str()).vanilla = true;

    let state = s.state();
    let dormant = zones::dormant_units_of(state, P1)
        .first()
        .copied()
        .cloned()
        .expect("the plain body under the Stacker");
    let carried = zones::carried_at(
        state,
        ZoneSlot {
            player: P1,
            row: Row::Backrow,
            lane: 2,
        },
    )
    .cloned()
    .expect("the carried plain body");
    let stack = || vec![Keyword::Stack];
    let expected: Vec<(&str, CardInstance, UnitView)> = vec![
        (
            "p1 lane 1 plain",
            s.unit_at(P1, 1),
            view(4, 3, stack(), 0, Position::Atk),
        ),
        (
            "p1 lane 2 stacker",
            s.unit_at(P1, 2),
            view(6, 7, stack(), 0, Position::Atk),
        ),
        ("p1 dormant plain", dormant, view(3, 3, vec![], 0, Position::Atk)),
        (
            "p1 lane 3 taunter",
            s.unit_at(P1, 3),
            view(
                3,
                5,
                vec![
                    Keyword::Taunt,
                    Keyword::Armor { n: 2 },
                    Keyword::Stack,
                    Keyword::Armor { n: 1 },
                ],
                3,
                Position::Def,
            ),
        ),
        (
            "p1 lane 4 big_dfender",
            s.unit_at(P1, 4),
            view(1, 8, stack(), 0, Position::Atk),
        ),
        ("p1 carried plain", carried, view(4, 3, stack(), 0, Position::Atk)),
        (
            "p2 lane 1 spikey_pillow",
            s.unit_at(P2, 1),
            view(0, 2, vec![], 0, Position::Atk),
        ),
        (
            "p2 lane 2 plain",
            s.unit_at(P2, 2),
            view(2, 3, vec![], 0, Position::Atk),
        ),
    ];
    let table = AuraTable::new(state);
    for (what, card, want) in &expected {
        let single = layers::unit_view(state, card);
        assert_eq!(
            table.unit_view(card),
            single,
            "{what} through a table and read alone"
        );
        assert_eq!(&single, want, "{what} read alone");
    }
}

#[test]
fn the_last_set_attack_in_aura_order_holds_through_a_table() {
    let calls = Arc::new(AtomicUsize::new(0));
    let s = board(
        "aura-table-set-attack",
        &calls,
        json!({ "field": [plain.id], "backrow": [SET_TWO] }),
        json!({ "field": [plain.id], "backrow": [SET_TWO, SET_FIVE] }),
    );
    let state = s.state();
    let table = AuraTable::new(state);
    // p2's backrow lane 2 is last in aura order: a reordered side or lane leaves set two holding.
    for player in [P1, P2] {
        let card = s.unit_at(player, 1);
        assert_eq!(
            table.unit_view(&card).attack,
            5,
            "{player:?}'s plain through a table"
        );
        assert_eq!(
            layers::unit_view(state, &card).attack,
            5,
            "{player:?}'s plain read alone"
        );
        assert_eq!(
            layers::unclamped_attack(state, &card),
            5,
            "{player:?}'s plain unclamped"
        );
    }
}

#[test]
fn each_aura_hook_runs_once_per_table_legal_actions_and_view_for() {
    let calls = Arc::new(AtomicUsize::new(0));
    let mut s = board(
        "aura-table-counts",
        &calls,
        json!({ "field": [plain.id, plain.id, plain.id], "backrow": [COUNTED, COUNTED] }),
        json!({ "field": [plain.id, taunter.id] }),
    );
    let vanilla = s.backrow(P1, 2).expect("the second counted aura").id;
    s.card_mut(vanilla.as_str()).vanilla = true;
    let state = s.state();
    let wall = s.unit_at(P2, 2).id;

    // One counted source acts (the other Vanilla'd): one hook a sweep.
    calls.store(0, SeqCst);
    let table = AuraTable::new(state);
    assert_eq!(calls.load(SeqCst), 1, "building a table");
    for lane in 1..=3 {
        let unit = s.unit_at(P1, lane);
        assert_eq!(
            table.unit_view(&unit),
            layers::unit_view(state, &unit),
            "lane {lane}"
        );
        assert_eq!(
            attack_targets_in(&table, &unit),
            attack_targets(state, &unit),
            "lane {lane}'s targets"
        );
    }

    calls.store(0, SeqCst);
    let attacks: Vec<String> = legal_actions(state, P1)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Attack { target_id, .. } => Some(target_id),
            _ => None,
        })
        .collect();
    assert_eq!(calls.load(SeqCst), 1, "legal_actions");
    assert_eq!(attacks, vec![wall.clone(), wall.clone(), wall.clone()]);

    calls.store(0, SeqCst);
    view_for(state, P1);
    assert_eq!(calls.load(SeqCst), 1, "view_for");

    calls.store(0, SeqCst);
    layers::unit_view(state, &s.unit_at(P1, 1));
    assert_eq!(calls.load(SeqCst), 1, "one single read");

    calls.store(0, SeqCst);
    let per_read = AuraTable::per_read(state);
    assert_eq!(calls.load(SeqCst), 0, "building a per-read table");
    per_read.unit_view(&s.unit_at(P1, 1));
    per_read.unit_view(&s.unit_at(P1, 2));
    assert_eq!(calls.load(SeqCst), 2, "two reads through a per-read table");
}

/// Lends the Units of its own side `keywords`.
fn lends(keywords: Vec<Keyword>) -> CardScripts {
    let script = Script {
        aura: Some(aura_hook(move |args| {
            let side = args.self_.controller;
            vec![AuraEntry {
                applies: Box::new(move |unit: &CardInstance| {
                    unit.controller == side && matches!(unit.zone, Zone::Field { .. })
                }),
                mod_: StatMod {
                    keywords: Some(keywords.clone()),
                    ..StatMod::default()
                },
            }]
        })),
        ..Script::default()
    };
    CardScripts {
        base: script.clone(),
        radiant: script,
    }
}

/// p1's and p2's plain Units, each side's counted aura now lending it these keywords.
fn lent(seed: &str, p1: Option<Vec<Keyword>>, p2: Option<Vec<Keyword>>) -> Scenario {
    let calls = Arc::new(AtomicUsize::new(0));
    let side = |lends: bool, id: &str| {
        let backrow = if lends { json!([id]) } else { json!([]) };
        json!({ "field": [plain.id], "backrow": backrow })
    };
    let s = board(
        seed,
        &calls,
        side(p1.is_some(), SET_TWO),
        side(p2.is_some(), SET_FIVE),
    );
    let mut scripts = registered_scripts().clone();
    scripts.insert(SET_TWO.to_string(), lends(p1.unwrap_or_default()));
    scripts.insert(SET_FIVE.to_string(), lends(p2.unwrap_or_default()));
    register_scripts(scripts);
    s
}

#[test]
fn forms_with_keywords_or_a_table_agree_with_single_reads() {
    // Crit 25 through an aura, with none and two misses spent (R5865001), then a sure Crit.
    for (crit, spent, chance) in [
        (25, None, 0.25),
        (25, Some(50), 0.5),
        (25, Some(75), 1.0),
        (100, None, 1.0),
    ] {
        let mut s = lent("forms-crit", Some(vec![Keyword::Crit { n: crit }]), None);
        let id = s.unit_at(P1, 1).id;
        s.card_mut(id.as_str()).crit_spent = spent;
        let (state, unit) = (s.state(), s.unit_at(P1, 1));
        let keywords = AuraTable::with_units(state).unit_view(&unit).keywords;
        assert_eq!(crit::crit_on_in(&keywords), crit);
        assert_eq!(crit::crit_on(state, &unit), crit);
        let read = crit::crit_chance_in(state, &unit, &keywords);
        assert!(
            (read - chance).abs() < f64::EPSILON,
            "Crit {crit}, {spent:?} spent"
        );
        assert_eq!(read.to_bits(), crit::crit_chance(state, &unit).to_bits());
    }

    let s = lent("forms-pierce", Some(vec![Keyword::Pierce]), None);
    let (state, table) = (s.state(), AuraTable::with_units(s.state()));
    let skips_armor = DamageFlags {
        ignore_armor: Some(true),
        ..DamageFlags::default()
    };
    for (player, has) in [(P1, true), (P2, false)] {
        let unit = s.unit_at(player, 1);
        assert_eq!(pierces_in(&table.read(&unit).keywords), has, "{player:?}");
        assert_eq!(pierces(state, Some(&unit), None), has, "{player:?}");
        assert!(pierces(state, Some(&unit), Some(&skips_armor)), "{player:?}");
    }
    assert!(!pierces(state, None, None));

    // R783000: only a Ranged attacker on a Unit without it takes no strike back.
    let ranged = || Some(vec![Keyword::Ranged]);
    for (attacker, defender, struck) in [
        (None, None, true),
        (ranged(), None, false),
        (None, ranged(), true),
        (ranged(), ranged(), true),
    ] {
        let s = lent("forms-ranged", attacker, defender);
        let (state, table) = (s.state(), AuraTable::with_units(s.state()));
        let (a, d) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
        let read = takes_strike_back_in(&table.read(&a).keywords, &table.read(&d).keywords);
        assert_eq!(read, struck);
        assert_eq!(takes_strike_back(state, &a, &d), struck);
    }
}

#[test]
fn a_kept_view_is_lent_for_the_state_s_own_unit_and_never_for_an_altered_copy() {
    let calls = Arc::new(AtomicUsize::new(0));
    let s = board(
        "aura-table-kept",
        &calls,
        json!({ "field": [plain.id, plain.id], "backrow": [COUNTED] }),
        json!({ "field": [taunter.id] }),
    );
    let state = s.state();
    calls.store(0, SeqCst);
    let table = AuraTable::with_units(state);
    for unit in PLAYER_IDS
        .into_iter()
        .flat_map(|player| units_on_field_of(state, player))
    {
        assert!(matches!(table.read(unit), std::borrow::Cow::Borrowed(_)));
        assert_eq!(calls.load(SeqCst), 1, "one hook call for the whole board");
        assert_eq!(*table.read(unit), layers::unit_view(state, unit));
        calls.store(1, SeqCst);

        // The same id with other stats: an id lookup would answer the original's view.
        let mut altered = unit.clone();
        altered.buffs.attack += 3;
        altered.damage += 1;
        assert_eq!(table.unit_view(&altered).attack, table.unit_view(unit).attack + 3);
        assert_eq!(table.unit_view(&altered).health, table.unit_view(unit).health - 1);
        assert_eq!(calls.load(SeqCst), 1, "an altered copy asks no hook again");
    }
}
