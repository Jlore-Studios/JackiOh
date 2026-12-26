//! Issue #9252: the Plagiarized and the tribeless Units in real combats, each fielded from the shop as a player's is.

use jackioh_engine::layers::unit_view;
use jackioh_engine::skirmish::fighters_of;
use jackioh_engine::wire::{GameEvent, Keyword, KeywordKind, PlayerId, has_keyword};

use super::combat::CombatEnd;
use super::content::{BgContent, BgEffect, BgRule, BgTribe, BgTrigger, BgUnit};
use super::human_felinor_tests::{
    CAT, Fought, SEEDS, STEVEN, Seen, against, bg_content_ready, ends_its_fights, fielded, fight, fight_of,
    seen,
};
use super::testing::Lobby;

const STEVENS: &str = "traininggrounds-001";
const DUMMY: &str = "bg-plagiarized-crash-test-dummy";

/// `side`'s Units once both sides' start of combat has run.
fn opened(fought: &Fought, side: PlayerId) -> Vec<Seen> {
    let state = &fought.boards[2];
    fighters_of(state, side)
        .into_iter()
        .map(|unit| seen(state, unit))
        .collect()
}

fn sizes(units: &[Seen]) -> Vec<(i32, i32)> {
    units.iter().map(|unit| (unit.2, unit.3)).collect()
}

/// p1's Unit in place `at` as the combat is made.
fn keywords(fought: &Fought, at: usize) -> Vec<Keyword> {
    let state = &fought.boards[2];
    unit_view(state, fighters_of(state, PlayerId::P1)[at]).keywords
}

/// The damage the start of combat did to p2's first Unit.
fn opening_damage(fought: &Fought) -> i32 {
    fighters_of(&fought.boards[2], PlayerId::P2)[0].damage
}

#[test]
fn r9252002_copycat_drone_copies_the_strongest_enemy_at_the_modes_stats() {
    let drone = "bg-plagiarized-copycat-drone";
    let radiant = "*bg-plagiarized-copycat-drone";
    // Steven is 4/2 here and Ravager 4/5: the leftmost of equals.
    for (me, foes, copy) in [
        (drone, [STEVEN, "bg-ravager"], (STEVENS, false, 4, 2)),
        (radiant, [STEVEN, "bg-ravager"], (STEVENS, true, 8, 4)),
        (
            radiant,
            ["*bg-spikey-steven", "bg-ravager"],
            (STEVENS, true, 8, 4),
        ),
        (drone, [CAT, "bg-ravager"], ("battlegrounds-002", false, 4, 5)),
    ] {
        let fought = fight(&[me], &foes);
        let (def, radiant, attack, health) = copy;
        assert_eq!(
            opened(&fought, PlayerId::P1),
            [(def.to_string(), radiant, attack, health)],
            "{me} against {foes:?}"
        );
        assert_eq!(fought.summoned(def), 0, "a copy is no summon");
    }
    let alone = fight(&[drone], &[]);
    assert!(
        alone
            .stood("battlegrounds-016")
            .iter()
            .all(|unit| (unit.2, unit.3) == (4, 4))
    );
    assert_eq!(alone.result.attacks, 0);
}

#[test]
fn r9252002_a_drones_gains_are_its_copys_and_the_lane_that_fell_is_its_own() {
    let mut lobby = Lobby::new("drone", 2);
    let drone = lobby.field(0, "bg-plagiarized-copycat-drone", 2);
    super::rules::card_mut(lobby.seat_mut(0), drone)
        .expect("fielded")
        .attack = 3;
    let warband = lobby.with(|table| table.field(0).warband);
    let fought = fight_of("gains", warband, fielded(&[STEVEN]));
    assert_eq!(
        sizes(&fought.opened()),
        [(7, 2)],
        "Steven's 4/2 and the +3 it had"
    );
    lobby.field_strong(1);
    lobby.end();
    let fight = &lobby.state.fights[0];
    let side = usize::from(fight.pair.b == 0);
    assert_eq!(fight.fell[side], [2], "the copy died on the Drone's lane");
    lobby.end();
    assert!(lobby.card(0, drone).died);
}

#[test]
fn r9252001_gatling_peas_damage_grows_from_round_to_round() {
    for (radiant, dealt) in [(false, [1, 2, 3, 4]), (true, [2, 4, 6, 8])] {
        let mut lobby = Lobby::new("pea", 2);
        let pea = lobby.field(0, "bg-gatling-pea", 1);
        super::rules::card_mut(lobby.seat_mut(0), pea)
            .expect("fielded")
            .radiant = radiant;
        for damage in dealt {
            let mut wall = fielded(&[STEVEN]);
            wall.units[0].stats = Some(jackioh_engine::wire::AttackHealth {
                attack: 0,
                health: 900,
            });
            let warband = lobby.with(|table| table.field(0).warband);
            let fought = fight_of("pea", warband, wall);
            assert_eq!(opening_damage(&fought), damage);
            assert!(has_keyword(&keywords(&fought, 0), KeywordKind::Armor));
            lobby.next_shop();
        }
    }
}

#[test]
fn model_collapse_leaves_every_enemy_at_least_1_health() {
    for (name, left) in [
        ("bg-plagiarized-model-collapse", [(1, 1), (0, 1), (1, 2)]),
        ("*bg-plagiarized-model-collapse", [(0, 1), (0, 1), (0, 1)]),
    ] {
        let fought = fight(&[name], &[STEVEN, CAT, "bg-ravager"]);
        assert_eq!(sizes(&opened(&fought, PlayerId::P2)), left);
        assert_eq!(fought.opened().len(), 1);
    }
}

#[test]
fn doom_summons_as_combat_starts() {
    let ready = "meditative-070-1";
    for (name, ours) in [
        ("bg-im-will-be-your-doom", vec![]),
        ("*bg-im-will-be-your-doom", vec![true]),
    ] {
        let fought = fight(&[name], &[STEVEN]);
        let of = |side| {
            opened(&fought, side)
                .into_iter()
                .filter(|unit| unit.0 == ready)
                .map(|unit| unit.1)
                .collect::<Vec<bool>>()
        };
        assert_eq!((of(PlayerId::P1), of(PlayerId::P2)), (ours, vec![false]));
    }
}

#[test]
fn zzoth_triggers_your_units_deaths() {
    for (name, times) in [("bg-zzoth", 1), ("*bg-zzoth", 2)] {
        let fought = against(&[name, "bg-felinor-forager", STEVEN], 1);
        assert_eq!(fought.boards[2].players.p1.hand.len(), times);
        assert_eq!(fought.opened().len(), 3, "nobody died of it");
    }
}

#[test]
fn midrange_menace_heals_when_it_first_falls_below_half() {
    for (name, hit, times) in [("bg-midrange-menace", 3, 1), ("*bg-midrange-menace", 6, 2)] {
        let fought = against(&[name], hit);
        let healed = fought
            .events
            .iter()
            .filter(|event| matches!(event, GameEvent::Healed { .. }))
            .count();
        assert_eq!(healed, times);
        // Two hits kill it, and each heal is worth one more.
        assert_eq!(fought.result.attacks as usize, 2 + times);
    }
}

#[test]
fn armory_gives_your_other_units_armor() {
    for (name, armor) in [("bg-armory", 2), ("*bg-armory", 4)] {
        let fought = against(&[name, STEVEN], 1);
        assert!(has_keyword(&keywords(&fought, 0), KeywordKind::CantAttack));
        assert!(!has_keyword(&keywords(&fought, 0), KeywordKind::Armor));
        assert!(keywords(&fought, 1).contains(&Keyword::Armor { n: armor }));
    }
}

#[test]
fn four_mana_7_7_fights_without_armor() {
    for (name, stats, reborn) in [
        ("bg-4-mana-7-7", (7, 7), false),
        ("*bg-4-mana-7-7", (14, 14), true),
    ] {
        let fought = against(&[name], 900);
        let kinds = keywords(&fought, 0);
        assert!(!has_keyword(&kinds, KeywordKind::Armor));
        assert_eq!(has_keyword(&kinds, KeywordKind::Reborn), reborn);
        assert_eq!(sizes(&fought.opened()), [stats]);
        assert_eq!(fought.summoned("battlegrounds-021"), usize::from(reborn));
    }
}

#[test]
fn exponent_doubles_as_combat_starts() {
    for (name, stats) in [
        ("bg-plagiarized-exponent", (8, 4)),
        ("*bg-plagiarized-exponent", (16, 16)),
    ] {
        let fought = against(&[name], 1);
        assert_eq!(sizes(&fought.opened()), [stats]);
        assert!(has_keyword(&keywords(&fought, 0), KeywordKind::DivineShield));
        let last = fought.stood("felinorsvshumans-172");
        assert_eq!(sizes(&last).last(), Some(&stats), "once a combat");
    }
}

#[test]
fn loopback_returns_three_times_a_combat() {
    for (name, stood) in [
        ("bg-plagiarized-loopback", [5, 8, 11, 14]),
        ("*bg-plagiarized-loopback", [10, 16, 22, 28]),
    ] {
        let fought = against(&[name], 900);
        let me = "felinorsvshumans-192";
        let mut attack: Vec<i32> = fought.stood(me).iter().map(|unit| unit.2).collect();
        attack.dedup();
        assert_eq!(attack, stood);
        assert_eq!(fought.result.end, CombatEnd::Wiped);
    }
}

#[test]
fn phoenix_protocol_gives_your_other_units_reborn() {
    for (name, shield) in [
        ("bg-plagiarized-phoenix-protocol", false),
        ("*bg-plagiarized-phoenix-protocol", true),
    ] {
        let fought = against(&[name, STEVEN, STEVEN], 900);
        for (at, given) in [(0, false), (1, shield), (2, shield)] {
            let kinds = keywords(&fought, at);
            assert!(has_keyword(&kinds, KeywordKind::Reborn));
            assert_eq!(has_keyword(&kinds, KeywordKind::DivineShield), given);
        }
        assert_eq!(fought.summoned(STEVENS), 2);
    }
}

#[test]
fn version_history_pays_for_each_return() {
    let me = "battlegrounds-026";
    for (name, stats, gain) in [
        ("bg-plagiarized-version-history", (3, 4), 2),
        ("*bg-plagiarized-version-history", (6, 8), 4),
    ] {
        let mut paid = 0;
        for seed in 0..SEEDS {
            let mut wall = fielded(&[STEVEN]);
            wall.units[0].stats = Some(jackioh_engine::wire::AttackHealth {
                attack: 900,
                health: 900,
            });
            let fought = fight_of(&format!("version-{seed}"), fielded(&[name, DUMMY, CAT]), wall);
            let raised = (0..fought.boards.len())
                .map(|board| fought.at(board))
                .find(|units| {
                    units
                        .iter()
                        .any(|unit| unit.0 == me && (unit.2, unit.3) == (stats.0 + gain, stats.1 + gain))
                });
            let Some(units) = raised else { continue };
            paid += 1;
            for unit in units {
                match unit.0.as_str() {
                    "battlegrounds-001" => assert_eq!((unit.2, unit.3), (1 + gain, 3 + gain)),
                    "felinorsvshumans-084" => assert_eq!((unit.2, unit.3), (2, 1), "no Plagiarized Unit"),
                    _ => assert_eq!(unit.0, me),
                }
            }
        }
        assert!(paid > 0, "{name} outlived the Cat in none of {SEEDS} fights");
    }
}

#[test]
fn assault_mainframe_raises_a_unit_created_in_the_shop() {
    for (created, stats) in [(false, (4, 2)), (true, (6, 4))] {
        let mut lobby = Lobby::new("mainframe", 2);
        lobby.field(0, "bg-plagiarized-assault-mainframe", 1);
        let steven = lobby.field(0, STEVEN, 2);
        super::rules::card_mut(lobby.seat_mut(0), steven)
            .expect("fielded")
            .created = created;
        let warband = lobby.with(|table| table.field(0).warband);
        let fought = fight_of("mainframe", warband, fielded(&[STEVEN]));
        assert_eq!(sizes(&fought.at(0))[1], stats);
    }
}

#[test]
fn r9252000_a_host_of_cat_ears_is_a_felinor_in_combat() {
    let mut lobby = Lobby::new("ears", 2);
    let host = lobby.field(0, STEVEN, 1);
    lobby.field(0, "bg-felinor-flagbearer", 2);
    let fielded_as = |lobby: &mut Lobby| lobby.with(|table| table.field(0).warband);
    let before = fight_of("ears", fielded_as(&mut lobby), fielded(&[CAT]));
    assert_eq!(sizes(&before.at(0))[0], (4, 2));
    let ears = lobby.give(0, "bg-sentient-cat-ears");
    lobby.play(0, ears, 1, None);
    assert_eq!(lobby.stats(0, host), (6, 4));
    let after = fight_of("ears", fielded_as(&mut lobby), fielded(&[CAT]));
    assert_eq!(
        sizes(&after.at(0))[0],
        (7, 5),
        "2/2 joined it, and the aura is a Felinor's"
    );
}

/// The Units this issue added.
fn added(content: &BgContent) -> Vec<&BgUnit> {
    let numbers = 15..=28;
    let new: Vec<String> = numbers.map(|n| format!("battlegrounds-{n:03}")).collect();
    let units = content.units.values();
    let out: Vec<&BgUnit> = units.filter(|unit| new.contains(&unit.def)).collect();
    assert_eq!(out.len(), new.len());
    out
}

/// Their cards print the shop's numbers as words, which no script reads, so nothing else ties the two.
#[test]
fn a_shop_rules_numbers_are_its_cards_texts() {
    let content = bg_content_ready();
    let mut read = 0;
    for unit in added(&content) {
        for (radiant, text) in [(false, &unit.text), (true, &unit.radiant_text)] {
            let rules: &[BgRule] = unit.rules_of(radiant);
            for rule in rules {
                let drawn = rule.effects.iter();
                let random = drawn
                    .filter(|effect| matches!(effect, BgEffect::RandomKeyword { .. }))
                    .count();
                for effect in &rule.effects {
                    let said = match effect {
                        BgEffect::Buff { attack, health, .. } => format!("+{attack}/+{health}"),
                        BgEffect::Gold { n } => format!("gain {n} gold"),
                        BgEffect::Remember { n, .. } => format!("goes up by {n}"),
                        BgEffect::RandomKeyword { .. } => format!("Gain {random} random combat keywords"),
                        other => panic!("{}: {other:?}", unit.id),
                    };
                    assert!(text.contains(&said), "{}: {said:?} is not in {text:?}", unit.id);
                    read += 1;
                }
            }
        }
    }
    assert!(read > 20, "{read}");
}

/// R9252000: a joined card's rules run once, as its Cry, so any other would be lost on its host.
#[test]
fn r9252000_an_equip_units_rules_are_plain_cries() {
    let content = bg_content_ready();
    let mut equips = 0;
    for unit in content.units.values() {
        if !has_keyword(&unit.keywords, KeywordKind::Equip) {
            continue;
        }
        equips += 1;
        for rule in unit.rules_of(false).iter().chain(unit.rules_of(true)) {
            assert_eq!(rule.on, BgTrigger::Cry, "{}", unit.id);
            assert!(
                rule.target.is_none() && rule.every.is_none() && rule.once.is_none(),
                "{}",
                unit.id
            );
        }
    }
    assert_eq!(equips, 2);
}

#[test]
fn the_briefs_plagiarized_and_tribeless_units_are_in_the_pool() {
    let content = bg_content_ready();
    let named = |name: &str| {
        let mut units = content.units.values();
        let unit = units.find(|unit| unit.name == name && !unit.token);
        unit.unwrap_or_else(|| panic!("no {name}"))
    };
    for name in [
        "Scrap Prototype",
        "Crash Test Dummy",
        "Patient Machine",
        "Seedling Mind",
        "Evolutionary Loop",
        "Glitch Specter",
        "Spark Plug",
        "Cluster Drone",
        "Revenant Process",
        "Mirror Firewall",
        "Overparameterized",
        "Exponent",
        "Gestalt",
        "Emergent Mind",
        "Group Project",
        "Version History",
        "Loopback, Who Returns",
        "Copycat Drone",
        "Assault Mainframe",
        "Phoenix Protocol",
        "Model Collapse",
    ] {
        assert_eq!(
            named(&format!("Plagiarized: {name}")).tribes,
            [BgTribe::Plagiarized]
        );
    }
    for name in [
        "Chosen by the Sun",
        "I'M WILL BE YOUR DOOM",
        "Nuestro hogar, nuestras tumbas",
        "Flame Tongue Totem",
        "The Banisher",
        "Midrange Menace",
        "Gatling Pea",
        "Coupon Clipper",
        "4-mana 7/7",
        "Jilliax",
        "Keymaster Keenus",
        "Nurse Cleaver",
        "Unan",
        "Armory",
        "Exchange Student",
        "Z'Zoth",
        "A'Zoth",
    ] {
        assert!(named(name).tribes.is_empty(), "{name}");
    }
}

#[test]
fn every_unit_this_issue_added_ends_its_fights() {
    let content = bg_content_ready();
    let mut ids: Vec<String> = added(&content).iter().map(|unit| unit.id.clone()).collect();
    for id in [
        "bg-plagiarized-exponent",
        "bg-plagiarized-loopback",
        "bg-plagiarized-phoenix-protocol",
        "bg-flame-tongue-totem",
        "bg-sentient-cat-ears",
    ] {
        assert!(content.units.contains_key(id), "{id}");
        ids.push(id.into());
    }
    ends_its_fights(&ids);
}
