//! Issue #9253: the Fleet and the Beasts in real combats, each fielded from the shop as a player's is.

use std::collections::BTreeSet;

use jackioh_engine::afflictions::burn_on;
use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::config::SKIRMISH_KEYWORD_POOL;
use jackioh_engine::layers::unit_view;
use jackioh_engine::skirmish::fighters_of;
use jackioh_engine::state::{CardInstance, StarshipPieceRecord};
use jackioh_engine::wire::{AttackHealth, GameEvent, Keyword, KeywordKind, PlayerId, Tag, has_keyword};

use super::BgAction;
use super::BgStanding;
use super::combat::{CombatEnd, Warband};
use super::content::{BG_TRIBES, BgTribe, BgTrigger, bg_content};
use super::human_felinor_tests::{Fought, against, fielded, fight_of};
use super::rules::fielded_of;
use super::testing::{Lobby, STRONG};

const STEVEN: &str = "bg-spikey-steven";
/// A 2/2 Starship Piece whose only other text is a Cry.
const TUG: &str = "bg-salvage-tug";
const WALL: i32 = 900;
const SEEDS: usize = 12;

/// Units of `health` that never attack.
fn weak(count: usize, health: i32) -> Warband {
    let mut warband = fielded(&vec![STEVEN; count]);
    for unit in &mut warband.units {
        unit.stats = Some(AttackHealth { attack: 0, health });
    }
    warband
}

fn taunting(units: &[&str], at: usize) -> Warband {
    let mut warband = fielded(units);
    warband.units[at].keywords.push(Keyword::Taunt);
    warband
}

fn faces(id: &str) -> [(bool, String); 2] {
    [(false, id.to_string()), (true, format!("*{id}"))]
}

fn theirs(fought: &Fought, board: usize) -> Vec<&CardInstance> {
    fighters_of(&fought.boards[board], PlayerId::P2)
}

fn stats(fought: &Fought, board: usize) -> Vec<(i32, i32)> {
    fought
        .at(board)
        .into_iter()
        .map(|(_, _, attack, health)| (attack, health))
        .collect()
}

fn deaths(fought: &Fought) -> usize {
    fought
        .events
        .iter()
        .filter(|event| matches!(event, GameEvent::Destroyed { .. }))
        .count()
}

/// A Tug that waits in a Starship before the fight, at its whole 2/2.
fn tug() -> StarshipPieceRecord {
    StarshipPieceRecord {
        def_id: "battlegrounds-042".into(),
        ..StarshipPieceRecord::default()
    }
}

#[test]
fn ultra_capacitor_base_and_radiant() {
    // Half of 1/2 and of two 2/2 Tugs, and +2/+2 for each of the two others; Radiant 2/4, and +4/+4.
    for ((_, name), ship) in faces("bg-ultra-capacitor").into_iter().zip([(7, 7), (11, 12)]) {
        let fought = against(&[&name, TUG, TUG], WALL);
        assert_eq!(fought.ship(), Some(ship));
    }
}

#[test]
fn salvage_tug_base_and_radiant() {
    for ((_, name), ship) in faces(TUG).into_iter().zip([(3, 3), (4, 4)]) {
        assert_eq!(against(&[&name, TUG, TUG], WALL).ship(), Some(ship));
    }
}

#[test]
fn rr_5000_base_and_radiant() {
    for ((_, name), own) in faces("bg-rr-5000").into_iter().zip([(1, 2), (2, 4)]) {
        let fought = against(&[&name], WALL);
        assert_eq!(
            stats(&fought, 2),
            [own],
            "its Attack comes as the shop closes and never in combat"
        );
        assert_eq!(fought.stood("battlegrounds-030").len(), 1);
    }
}

#[test]
fn starport_base_and_radiant() {
    for ((_, name), ship) in faces("bg-starport").into_iter().zip([(3, 5), (3, 7)]) {
        let fought = against(&[&name, TUG, TUG], WALL);
        assert_eq!(fought.ship(), Some(ship));
        assert_eq!(
            fought.summoned("stinkyscapeplus-060"),
            0,
            "no Radi: nobody Activates it"
        );
    }
}

#[test]
fn starfleet_commander_base_and_radiant() {
    for ((radiant, name), needed) in faces("bg-starfleet-commander").into_iter().zip([3, 2]) {
        for pieces in 1..=needed {
            let mut warband = fielded(&[&name, TUG]);
            warband.starship = vec![tug(); pieces];
            let fought = fight_of("fleet", warband, weak(1, WALL));
            let launched = fought.ship();
            let size = pieces as i32;
            assert_eq!(
                launched,
                (pieces == needed).then_some((2 * size, 2 * size)),
                "radiant {radiant}, {pieces} pieces"
            );
            if launched.is_some() {
                assert_eq!(fought.at(3).len(), 3, "beside the Units that still stand");
            }
        }
    }
}

#[test]
fn keel_layer_base_and_radiant() {
    let gained = AttackHealth { attack: 5, health: 4 };
    for ((_, name), times) in faces("bg-keel-layer").into_iter().zip([1, 2]) {
        for (first, times) in [(name.as_str(), times), (STEVEN, 0)] {
            // The Tug falls first and its Unit beside it after; the Starship held a Tug already, a whole 2/2.
            let mut warband = taunting(&[TUG, first], 0);
            warband.starship = vec![tug()];
            warband.units[0].buffs = Some(gained);
            let mut wall = fielded(&[STEVEN]);
            wall.units[0].stats = Some(AttackHealth {
                attack: WALL,
                health: WALL,
            });
            wall.units[0].keywords.push(Keyword::FirstStrike);
            let fought =
                (0..SEEDS).map(|seed| fight_of(&format!("keel-{seed}"), warband.clone(), wall.clone()));
            let ships: Vec<_> = fought
                .filter(|fought| fought.stood("battlegrounds-042").len() == 1)
                .filter(|fought| {
                    let died = fought.events.iter().find_map(|event| match event {
                        GameEvent::Destroyed { def_id, .. } => Some(def_id.as_str()),
                        _ => None,
                    });
                    died == Some("battlegrounds-042")
                })
                .map(|fought| fought.ship())
                .collect();
            assert!(!ships.is_empty());
            let ship = (3 + times * gained.attack, 3 + times * gained.health);
            assert!(ships.iter().all(|seen| *seen == Some(ship)), "{first}: {ships:?}");
        }
    }
}

#[test]
fn keel_layer_keeps_nothing_a_piece_lost() {
    for (_, name) in faces("bg-keel-layer") {
        let mut warband = taunting(&[TUG, &name], 0);
        warband.starship = vec![tug()];
        let mut wall = fielded(&["bg-plagiarized-model-collapse"]);
        wall.units[0].stats = Some(AttackHealth {
            attack: WALL,
            health: WALL,
        });
        let ships: Vec<_> = (0..SEEDS)
            .map(|seed| fight_of(&format!("lost-{seed}"), warband.clone(), wall.clone()))
            .filter_map(|fought| fought.ship())
            .collect();
        assert!(!ships.is_empty());
        assert!(ships.iter().all(|ship| *ship == (3, 3)), "{name}: {ships:?}");
    }
}

#[test]
fn paragon_x_base_and_radiant() {
    for ((radiant, name), own) in faces("bg-paragon-x").into_iter().zip([(6, 2), (12, 4)]) {
        let fought = fight_of("paragon", fielded(&[&name]), weak(1, 40));
        assert_eq!(stats(&fought, 2), [own]);
        assert_eq!(fought.result.attacks, if radiant { 4 } else { 7 });
        let state = &fought.boards[2];
        let view = unit_view(state, fighters_of(state, PlayerId::P1)[0]);
        for kind in [
            KeywordKind::ImmuneToSpells,
            KeywordKind::Flying,
            KeywordKind::Ranged,
            KeywordKind::DivineShield,
        ] {
            assert!(has_keyword(&view.keywords, kind), "{kind:?}");
        }
    }
}

#[test]
fn a_wee_whelp_base_and_radiant() {
    for ((_, name), stands) in faces("bg-a-wee-whelp")
        .into_iter()
        .zip([[(3, 2), (7, 6)], [(6, 4), (14, 12)]])
    {
        let fought = fight_of("whelp", fielded(&[&name]), weak(3, 1));
        assert_eq!(deaths(&fought), 3);
        let stood: Vec<_> = fought.stood("battlegrounds-032");
        let stood: Vec<_> = stood.into_iter().map(|unit| (unit.2, unit.3)).collect();
        assert_eq!(stood, stands, "the first of three kills");
    }
}

#[test]
fn space_invader_base_and_radiant() {
    for ((radiant, name), stat) in faces("bg-space-invader").into_iter().zip([(2, 3), (4, 6)]) {
        let fought = against(&[&name], 1);
        let invader = ("stinkyscapeplus-161".to_string(), radiant, stat.0, stat.1);
        assert_eq!(fought.opened(), [invader.clone(), invader]);
        assert_eq!(fought.summoned("stinkyscapeplus-161"), 1, "a copy makes no copy");
        // Only the Radiant ones are Starship Pieces.
        let ship = against(&[&name, TUG], WALL).ship();
        assert_eq!(ship, radiant.then_some((5, 7)));
    }
}

#[test]
fn lone_drifter_base_and_radiant() {
    for ((_, name), (alone, full)) in faces("bg-lone-drifter").into_iter().zip([(3, 7), (6, 14)]) {
        assert_eq!(stats(&against(&[&name], 1), 0), [(alone, alone)]);
        let board = [name.as_str(), STEVEN, STEVEN, STEVEN, STEVEN];
        assert_eq!(stats(&against(&board, 1), 0)[0], (full, full));
    }
}

#[test]
fn litter_runt_base_and_radiant() {
    for ((radiant, name), stat) in faces("bg-litter-runt").into_iter().zip([1, 2]) {
        let fought = against(&[&name], WALL);
        let runt = "battlegrounds-039-1";
        assert_eq!(fought.summoned(runt), 2);
        assert_eq!(fought.stood(runt), [(runt.to_string(), radiant, stat, stat)]);
    }
}

#[test]
fn corpse_eater_base_and_radiant() {
    for ((_, name), stands) in faces("bg-corpse-eater")
        .into_iter()
        .zip([[(3, 4), (5, 6)], [(6, 8), (10, 12)]])
    {
        // A Beast behind a Taunt falls first, then a Human; the foe's own Beasts are not its.
        let mut warband = taunting(&["bg-direwolf", STEVEN, &name], 0);
        warband.units[1].keywords.push(Keyword::Taunt);
        warband.units[2].keywords.push(Keyword::CantAttack);
        let mut foes = fielded(&["bg-siva-2", "bg-a-wee-whelp"]);
        foes.units[0].stats = Some(AttackHealth {
            attack: WALL,
            health: WALL,
        });
        let fought = fight_of("corpses", warband, foes);
        let stood: Vec<_> = fought
            .stood("battlegrounds-033")
            .into_iter()
            .map(|unit| (unit.2, unit.3))
            .collect();
        assert_eq!(stood, stands);
    }
}

#[test]
fn vicious_fledgeling_base_and_radiant() {
    for ((_, name), each) in faces("bg-vicious-fledgeling").into_iter().zip([1, 2]) {
        let fought = fight_of("fledgeling", fielded(&[&name]), weak(2, 1));
        assert_eq!(deaths(&fought), 2);
        let state = fought.boards.last().expect("a board");
        let unit = fighters_of(state, PlayerId::P1)[0];
        assert_eq!(unit_view(state, unit).keywords.len(), 2 * each, "two kills");
    }
}

#[test]
fn r9968000_a_kill_in_combat_teaches_a_keyword_of_the_list_it_has_not() {
    let every: BTreeSet<&str> = SKIRMISH_KEYWORD_POOL.iter().copied().collect();
    for (_, name) in faces("bg-vicious-fledgeling") {
        let mut learned = BTreeSet::new();
        for seed in 0..SEEDS {
            let fought = fight_of(&format!("learns-{seed}"), fielded(&[&name]), weak(5, 1));
            let state = fought.boards.last().expect("a board");
            let unit = fighters_of(state, PlayerId::P1)[0];
            let kinds: Vec<&str> = unit
                .granted_keywords
                .iter()
                .map(|gained| gained.kind().as_str())
                .collect();
            let different: BTreeSet<&str> = kinds.iter().copied().collect();
            assert_eq!(different.len(), kinds.len(), "none twice: {kinds:?}");
            learned.extend(different);
        }
        assert_eq!(learned, every, "{name}");
    }
}

#[test]
fn moths_to_the_flame_base_and_radiant() {
    for ((_, name), damage) in faces("bg-moths-to-the-flame").into_iter().zip([6, 4]) {
        let mut foes = weak(2, 50);
        for foe in &mut foes.units {
            foe.stats = Some(AttackHealth {
                attack: 3,
                health: 50,
            });
        }
        // The one beside it is never aimed at.
        let fought = fight_of("moths", fielded(&[&name, STEVEN]), foes);
        let units = fighters_of(&fought.boards[2], PlayerId::P1);
        assert_eq!(
            units.iter().map(|unit| unit.damage).collect::<Vec<_>>(),
            [damage, 0]
        );
    }
}

#[test]
fn twin_tyrant_base_and_radiant() {
    for ((_, name), damage) in faces("bg-twin-tyrant").into_iter().zip([4, 8]) {
        let fought = fight_of("tyrant", fielded(&[&name]), weak(4, 50));
        let mut hurt: Vec<i32> = theirs(&fought, 2).iter().map(|unit| unit.damage).collect();
        hurt.sort();
        assert_eq!(hurt, [0, 0, damage, damage]);
    }
}

#[test]
fn mulch_muncher_base_and_radiant() {
    for ((_, name), damage) in faces("bg-mulch-muncher").into_iter().zip([1, 2]) {
        let mut foes = weak(3, 50);
        foes.units[1].keywords.push(Keyword::Taunt);
        let fought = fight_of("muncher", fielded(&[&name]), foes);
        let hurt: Vec<i32> = theirs(&fought, 3).iter().map(|unit| unit.damage).collect();
        assert_eq!(hurt, [damage; 3], "Cleave");
    }
}

#[test]
fn apex_committee_base_and_radiant() {
    for ((_, name), (attack, health)) in faces("bg-apex-committee").into_iter().zip([(2, 1), (4, 2)]) {
        let units = [name.as_str(), "bg-boulder-fist-ogre", STEVEN];
        let fought = fight_of("apex", fielded(&units), weak(1, 1));
        let (before, after) = (stats(&fought, 2), stats(&fought, fought.boards.len() - 1));
        let killer = fought.events.iter().find_map(|event| match event {
            GameEvent::Destroyed { killer_id, .. } => killer_id.clone(),
            _ => None,
        });
        assert!(killer.is_some());
        let gains: Vec<_> = before
            .iter()
            .zip(&after)
            .map(|(was, is)| (is.0 - was.0, is.1 - was.1))
            .collect();
        assert_eq!(gains, [(attack, health), (attack, health), (0, 0)]);
    }
}

#[test]
fn r8974001_apex_committee_counts_a_token_that_dies_killing() {
    for ((_, name), gain) in faces("bg-apex-committee").into_iter().zip([(2, 1), (4, 2)]) {
        for token in ["bg-runt", "bg-sheep-token"] {
            let mut ours = taunting(&[&name, token], 1);
            ours.units[0].keywords.push(Keyword::CantAttack);
            let mut foe = weak(1, 1);
            foe.units[0].stats = Some(AttackHealth { attack: 1, health: 1 });
            let fought = fight_of("apex-token", ours, foe);
            let (before, after) = (stats(&fought, 2), stats(&fought, fought.boards.len() - 1));
            assert_eq!((before.len(), after.len(), deaths(&fought)), (2, 1, 2), "{token}");
            assert_eq!(
                (after[0].0 - before[0].0, after[0].1 - before[0].1),
                gain,
                "{token}"
            );
        }
    }
}

#[test]
fn high_evolutionary_base_and_radiant() {
    for ((_, name), times) in faces("bg-high-evolutionary").into_iter().zip([2, 3]) {
        let mut warband = fielded(&[&name, "bg-boulder-fist-ogre", STEVEN]);
        for unit in &mut warband.units[1..] {
            unit.buffs = Some(AttackHealth { attack: 3, health: 1 });
        }
        let fought = fight_of("evolution", warband, weak(1, WALL));
        let opened = stats(&fought, 2);
        assert_eq!(opened[1..], [(4 + 3 * times, 5 + times), (4 + 3, 2 + 1)]);
        assert_eq!(opened[0], stats(&fought, 0)[0], "it gained nothing itself");
    }
}

#[test]
fn blackclaw_base_and_radiant() {
    for ((_, name), attack) in faces("bg-blackclaw").into_iter().zip([6, 12]) {
        let fought = fight_of("claw", fielded(&[&name]), weak(1, 100));
        assert_eq!(burn_on(theirs(&fought, 3)[0]), attack);
    }
}

#[test]
fn r9253004_carnivorous_cube_base_and_radiant() {
    // Direwolf is another size here than its card prints.
    let wolf = "felinorsvshumans-014";
    for ((radiant, name), copies) in faces("bg-carnivorous-cube").into_iter().zip([2, 5]) {
        for full in [false, true] {
            let mut warband = fielded(&[&name]);
            let meal = serde_json::json!({ "defId": wolf, "radiant": full });
            warband.units[0].memory = [("eaten".to_string(), meal)].into();
            let fought = against_wall(warband);
            assert_eq!(fought.summoned(wolf), copies, "radiant {radiant}");
            let stats = if full { (8, 6) } else { (4, 3) };
            assert!(
                fought
                    .stood(wolf)
                    .contains(&(wolf.to_string(), full, stats.0, stats.1))
            );
        }
    }
}

fn against_wall(warband: Warband) -> Fought {
    let mut wall = fielded(&[STEVEN]);
    wall.units[0].stats = Some(AttackHealth {
        attack: WALL,
        health: WALL,
    });
    fight_of("walled", warband, wall)
}

#[test]
fn no_fleet_or_beast_unit_reaches_the_attack_cap() {
    let content = bg_content();
    let ours = content.units.values().filter(|unit| {
        unit.tribes.contains(&BgTribe::Fleet)
            || unit.tribes.contains(&BgTribe::Beast)
            || unit.tribes.contains(&BgTribe::All)
    });
    let mut read = 0;
    for unit in ours {
        read += 1;
        for (_, name) in faces(&unit.id) {
            let row = [name.as_str(); 5];
            let mixed = [name.as_str(), "bg-carnivorous-cube", "bg-stratos", "bg-krul", TUG];
            for (units, foes) in [(&row, &row), (&row, &STRONG), (&mixed, &mixed), (&row, &mixed)] {
                let fought = fight_of(&name, fielded(units), fielded(foes));
                let end = fought.result.end;
                assert_ne!(end, CombatEnd::AttackCap, "{units:?} {foes:?}");
                assert_ne!(end, CombatEnd::Stuck, "{name}");
            }
        }
    }
    assert!(read >= 45, "{read}");
}

/// The one Unit of every tribe.
const TATCHES: &str = "bg-tatches-the-totem";

#[test]
fn tatches_the_totem_counts_once_for_each_tribe_in_the_shop() {
    let mut lobby = Lobby::new("totem", 2);
    let totem = lobby.field(0, TATCHES, 1);
    for tribe in BG_TRIBES {
        assert_eq!(
            lobby.with(|table| fielded_of(table.content, table.seat(0), tribe)),
            1
        );
    }
    let (mut attack, mut health) = lobby.stats(0, totem);
    assert_eq!((attack, health), (3, 3));
    // What a shop's words give the Units of one tribe reaches it for each of the five.
    for (tribe, gain) in BG_TRIBES.into_iter().zip(1..) {
        lobby.seat_mut(0).standing.push(BgStanding {
            tribe,
            attack: gain,
            health: gain,
        });
        (attack, health) = (attack + gain, health + gain);
        assert_eq!(lobby.stats(0, totem), (attack, health), "{tribe:?}");
    }
}

#[test]
fn tatches_the_totem_counts_once_for_each_tribe_in_a_fight() {
    for ((radiant, name), own) in faces(TATCHES).into_iter().zip([3, 6]) {
        // The Felinors' Flagbearer reaches it once, and each tag the scripts read is on it once.
        let fought = against(&["bg-felinor-flagbearer", &name], 1);
        assert_eq!(stats(&fought, 0)[1], (own + 1, own + 1), "{radiant}");
        let warband = fielded(&[&name]);
        let printed = &registered_catalog()["meditative-087"].tags;
        for tag in [Tag::Human, Tag::Felinor, Tag::Plagiarized] {
            let tags = printed.iter().chain(&warband.units[0].tags);
            assert_eq!(tags.filter(|has| **has == tag).count(), 1, "{tag:?}");
        }
        // A Beast: a Corpse Eater grows once as it falls.
        let mut warband = taunting(&[&name, "bg-corpse-eater"], 0);
        warband.units[1].keywords.push(Keyword::CantAttack);
        let mut foes = weak(1, WALL);
        foes.units[0].stats = Some(AttackHealth {
            attack: WALL,
            health: WALL,
        });
        let fought = fight_of("totem", warband, foes);
        let stood: Vec<_> = fought
            .stood("battlegrounds-033")
            .iter()
            .map(|unit| (unit.2, unit.3))
            .collect();
        assert_eq!(stood, [(3, 4), (5, 6)]);
    }
}

/// R9946000: a Unit granted its fifth tribe counts in `fielded_of` for all five.
#[test]
fn r9946000_fifth_tribe_makes_all() {
    let mut lobby = Lobby::new("fifth", 2);
    let host = lobby.field(0, STEVEN, 1);
    // A real Equip first: Cat Ears join Spikey Steven.
    let ears = lobby.give(0, "bg-sentient-cat-ears");
    lobby.play(0, ears, 1, None);
    let tribes = lobby.with(|table| {
        let own = table.seat(0);
        let card = super::rules::card_of(own, host).expect("fielded");
        super::rules::tribes_of(table.content, own, card)
    });
    assert_eq!(tribes, [BgTribe::Human, BgTribe::Felinor]);
    // Three more tribes the Equip way: what a host wears, out of the pool.
    const WORN: [&str; 3] = [
        "bg-plagiarized-scrap-prototype",
        "bg-more-padding",
        "bg-jewelosco-scarab",
    ];
    for id in WORN {
        *lobby.state.pool.get_mut(id).expect("a Unit") -= 1;
    }
    let own = lobby.seat_mut(0);
    let card = super::rules::card_mut(own, host).expect("fielded");
    for id in WORN {
        card.worn.push(super::BgWorn {
            id: id.into(),
            radiant: false,
            copies: 1,
        });
    }
    let counts = lobby.with(|table| {
        let own = table.seat(0);
        BG_TRIBES.map(|tribe| super::rules::fielded_of(table.content, own, tribe))
    });
    assert_eq!(counts, [1, 1, 1, 1, 1]);
    // Derived All counts as All where it shows: the lone five-tribe Unit concedes as All.
    lobby.act(0, BgAction::Concede);
    assert_eq!(lobby.seat(0).tribe, Some(BgTribe::All));
}

/// R9946000: an All Unit meets a tribe card of each of the five.
#[test]
fn r9946000_all_unit_meets_each_tribe_card() {
    let mut lobby = Lobby::new("exchange", 2);
    let totem = lobby.field(0, TATCHES, 1);
    lobby.field(0, "bg-exchange-student", 2);
    lobby.with(|table| table.fire(0, BgTrigger::ShopEnd, None));
    // The one random pick of each of the five tribes lands on the All Unit.
    assert_eq!(lobby.stats(0, totem), (3 + 5 * 2, 3 + 5 * 2));
    // And it fights as each: the tag its card does not print, and both kin.
    let warband = fielded(&[TATCHES]);
    let unit = &warband.units[0];
    assert_eq!(unit.tags, [Tag::Plagiarized]);
    assert_eq!(unit.kin, [BgTribe::Fleet, BgTribe::Beast]);
}

/// R9946000: the tribe a player fields most is never All unless every Unit is.
#[test]
fn r9946000_most_fielded_is_all_only_when_all() {
    // Two Humans and a Totem: the most fielded is Human, never All.
    let mut lobby = Lobby::new("mixed", 2);
    lobby.field(0, STEVEN, 1);
    lobby.field(0, STEVEN, 2);
    lobby.field(0, TATCHES, 3);
    let most = lobby.with(|table| super::rules::most_fielded(table.content, table.seat(0)));
    assert_eq!(most[0], BgTribe::Human);
    assert!(!most.contains(&BgTribe::All));
    lobby.act(0, BgAction::Concede);
    assert_eq!(lobby.seat(0).tribe, Some(BgTribe::Human));
    // Two All Units and nothing else: All.
    let mut lobby = Lobby::new("all", 2);
    lobby.field(0, TATCHES, 1);
    lobby.field(0, "bg-genn", 2);
    lobby.act(0, BgAction::Concede);
    assert_eq!(lobby.seat(0).tribe, Some(BgTribe::All));
    // Nothing All by entry, but everything one under Unification Mandate: All too.
    let mut lobby = Lobby::new("mandate", 2);
    lobby.field(0, STEVEN, 1);
    lobby.field(0, "bg-jewelosco-scarab", 2);
    lobby.seat_mut(0).augments.push(super::BgHeld {
        id: "bg-aug-unification-mandate".into(),
        ..super::BgHeld::default()
    });
    lobby.act(0, BgAction::Concede);
    assert_eq!(lobby.seat(0).tribe, Some(BgTribe::All));
}

/// R9946000: Dual Citizenship goes by the tribes the Units bring, not by those Honorary Member gives.
#[test]
fn r9946000_a_given_tribe_is_not_shared() {
    let mut lobby = Lobby::new("honorary", 2);
    lobby.field(0, STEVEN, 1);
    let second = lobby.field(0, STEVEN, 2);
    for id in ["bg-aug-honorary-member", "bg-aug-dual-citizenship"] {
        lobby.seat_mut(0).augments.push(super::BgHeld {
            id: id.into(),
            ..super::BgHeld::default()
        });
    }
    let tribes = lobby.with(|table| {
        let own = table.seat(0);
        let card = super::rules::card_of(own, second).expect("fielded");
        super::rules::tribes_of(table.content, own, card)
    });
    assert_eq!(tribes, [BgTribe::Human]);
}
