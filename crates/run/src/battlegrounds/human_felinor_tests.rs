//! Issue #9251: the Humans and Felinors in real combats, each fielded from the shop as a player's is.

use std::collections::BTreeMap;

use jackioh_engine::layers::unit_view;
use jackioh_engine::rng::Rng;
use jackioh_engine::skirmish::fighters_of;
use jackioh_engine::state::{CardInstance, GameState};
use jackioh_engine::wire::{CardType, GameEvent, KeywordKind, PlayerId, has_keyword};

use super::combat::{CombatEnd, CombatInput, CombatResult, Warband, WarbandCard, watch_combat};
use super::content::{BgContent, BgTribe, UNIT_FILES, bg_content, written};
use super::fights::numbers_of;
use super::testing::Lobby;
use crate::config::{BG_ATTACK_CAP, BG_LANES};

const TOKEN: &str = "core-t-felinor";
/// Felinors vs Humans #84.
pub(super) const CAT: &str = "bg-felinorsvshumans-084";
const REANIMATOR: &str = "bg-felinor-reanimator";
/// A 4/2 Human with no text.
pub(super) const STEVEN: &str = "bg-spikey-steven";
/// "Reveals when an enemy Unit attacks: Cancel the attack and Freeze the attacker."
const FALSE_POSITIVE: &str = "felinorsvshumans-124";
pub(super) const SEEDS: usize = 24;

/// The warband of a seat with `units` on lanes 1 on, a `*` before a Radiant one.
pub(super) fn fielded(units: &[&str]) -> Warband {
    let mut lobby = Lobby::new("fielded", 2);
    for (name, lane) in units.iter().zip(1..) {
        let id = name.trim_start_matches('*');
        let uid = lobby.field(0, id, lane);
        let card = super::rules::card_mut(lobby.seat_mut(0), uid).expect("just fielded");
        card.radiant = name.starts_with('*');
    }
    lobby.with(|table| table.field(0).warband)
}

pub(super) struct Fought {
    pub(super) result: CombatResult,
    pub(super) boards: Vec<GameState>,
    pub(super) events: Vec<GameEvent>,
}

pub(super) fn fight_of(seed: &str, p1: Warband, p2: Warband) -> Fought {
    jackioh_cards::register_all();
    let content = bg_content();
    let input = CombatInput {
        seed: seed.into(),
        numbers: numbers_of(&content, [&p1, &p2]),
        p1,
        p2,
    };
    let (mut boards, mut events) = (Vec::new(), Vec::new());
    let result = watch_combat(&input, &mut |state| {
        boards.push(state.clone());
        events.extend(
            state
                .applied
                .last()
                .into_iter()
                .flat_map(|step| step.events.clone()),
        );
    })
    .expect("the warbands fit the board");
    Fought {
        result,
        boards,
        events,
    }
}

pub(super) fn fight(units: &[&str], foes: &[&str]) -> Fought {
    fight_of("fought", fielded(units), fielded(foes))
}

/// `units` against a wall that hits for `attack` and never falls.
pub(super) fn against(units: &[&str], attack: i32) -> Fought {
    let mut wall = fielded(&[STEVEN]);
    let unit = &mut wall.units[0];
    unit.stats = Some(jackioh_engine::wire::AttackHealth { attack, health: 900 });
    fight_of("walled", fielded(units), wall)
}

pub(super) type Seen = (String, bool, i32, i32);

pub(super) fn seen(state: &GameState, unit: &CardInstance) -> Seen {
    let view = unit_view(state, unit);
    (unit.def_id.clone(), unit.radiant, view.attack, view.max_health)
}

impl Fought {
    pub(super) fn at(&self, board: usize) -> Vec<Seen> {
        let state = &self.boards[board];
        fighters_of(state, PlayerId::P1)
            .into_iter()
            .map(|unit| seen(state, unit))
            .collect()
    }

    /// The board once both sides' start of combat has run.
    pub(super) fn opened(&self) -> Vec<Seen> {
        self.at(2)
    }

    /// Every way one of p1's cards of `def` stood.
    pub(super) fn stood(&self, def: &str) -> Vec<Seen> {
        let mut out: Vec<Seen> = Vec::new();
        for board in 0..self.boards.len() {
            for unit in self.at(board).into_iter().filter(|unit| unit.0 == def) {
                if !out.contains(&unit) {
                    out.push(unit);
                }
            }
        }
        out
    }

    /// p1's Starship as it launched.
    pub(super) fn ship(&self) -> Option<(i32, i32)> {
        self.boards.iter().find_map(|state| {
            let fighters = fighters_of(state, PlayerId::P1);
            let ship = fighters
                .into_iter()
                .find(|unit| jackioh_engine::starship::is_launched_starship(unit))?;
            let view = unit_view(state, ship);
            Some((view.attack, view.max_health))
        })
    }

    pub(super) fn summoned(&self, def: &str) -> usize {
        self.events
            .iter()
            .filter(|event| {
                matches!(event, GameEvent::Summoned { def_id, player: PlayerId::P1, .. } if def_id == def)
            })
            .count()
    }
}

fn def(content: &BgContent, id: &str) -> String {
    content.units[id].def.clone()
}

/// Every Human and Felinor a shop may hold.
fn ours(content: &BgContent) -> Vec<String> {
    content
        .units
        .values()
        .filter(|unit| {
            if unit.token {
                return false;
            }
            let tribes = BgTribe::expand(&unit.tribes);
            tribes.contains(&BgTribe::Human) || tribes.contains(&BgTribe::Felinor)
        })
        .map(|unit| unit.id.clone())
        .collect()
}

#[test]
fn r9251000_reborn_saintess_and_reanimator_use_the_entrys_numbers() {
    // Printed 3/1 (Radiant 6/2), here 2/1.
    let cat = |radiant: bool, stats: i32| ("felinorsvshumans-084".to_string(), radiant, stats, stats / 2);
    for (name, card) in [(CAT, cat(false, 2)), ("*bg-felinorsvshumans-084", cat(true, 4))] {
        let fought = against(&[name], 9);
        assert_eq!(
            fought.stood("felinorsvshumans-084"),
            [card],
            "before and after its Reborn"
        );
        assert!(fought.result.attacks > 1, "it came back and fought");
    }

    // Duplicating Felinors prints 3/4 and is a 1/2 here.
    let doubled = "core-012";
    let fought = against(&["bg-duplicating-felinors", REANIMATOR], 900);
    assert_eq!(fought.summoned(doubled), 1);
    assert_eq!(fought.stood(doubled), [(doubled.to_string(), false, 1, 2)]);

    // Her Death makes Steven, 4/2, Radiant: 8/4.
    let steven = "traininggrounds-001";
    let mut radiant = false;
    for seed in 0..SEEDS {
        let foes = fielded(&["bg-siva-2"]);
        let fought = fight_of(
            &format!("saintess-{seed}"),
            fielded(&["bg-radiant-saintess", STEVEN]),
            foes,
        );
        for unit in fought.stood(steven) {
            assert!(
                [(false, 4, 2), (true, 8, 4)].contains(&(unit.1, unit.2, unit.3)),
                "{unit:?}"
            );
            radiant |= unit.1;
        }
    }
    assert!(radiant, "she fell first in none of {SEEDS} fights");
}

/// Suppressive Aura kills a Spacemine as the board is made, and its Death may hit a hero.
#[test]
fn r9251000_a_death_as_the_board_is_made_ends_no_combat() {
    for seed in 0..SEEDS {
        let mut mined = fielded(&["bg-spacemine", STEVEN, "bg-duplicating-felinors"]);
        mined.backrow.push(WarbandCard {
            card: "core-046".into(),
            lane: 1,
            radiant: false,
            ..WarbandCard::default()
        });
        let mut foes = fielded(&["bg-tubbs"]);
        for side in [&mut mined, &mut foes] {
            side.health = Some(1);
        }
        let fought = fight_of(&format!("mined-{seed}"), mined, foes);
        assert!(fought.boards.iter().all(|state| state.result.is_none()));
        assert_eq!(fought.result.end, CombatEnd::Wiped);
        let steven = &fought.at(0)[0];
        assert_eq!((steven.2, steven.3), (3, 1), "its 4/2 less the aura's 1");
    }
}

#[test]
fn r9251001_a_fiender_and_a_chamber_are_felinors_in_combat() {
    let fought = against(
        &[
            "bg-felinor-fiender",
            "bg-felinor-containment-chamber",
            "bg-felinor-flagbearer",
        ],
        1,
    );
    let stats: Vec<(i32, i32)> = fought.at(0).into_iter().map(|unit| (unit.2, unit.3)).collect();
    // The Fiender is a 5/7 with the Chamber's 2/2, the Flagbearer's 3/4 and its aura's +1/+1.
    assert_eq!(stats, [(11, 14), (3, 3), (3, 4)]);
    // The Chamber dies as a Starship Piece, and brings half the entry's 2/2 (R9251000, R9264002).
    let tug = "bg-salvage-tug";
    let fought = against(&["bg-felinor-containment-chamber", tug, tug], 900);
    assert_eq!(fought.ship(), Some((3, 3)));
    // The tag lies in the graveyard with the card, for the Reanimator to find.
    let fought = against(&["bg-felinor-fiender", REANIMATOR], 900);
    assert_eq!(fought.summoned("core-092"), 1);
}

#[test]
fn r9251003_two_reanimators_end() {
    for (units, back) in [
        ([REANIMATOR, REANIMATOR, CAT], 2),
        (["*bg-felinor-reanimator", "*bg-felinor-reanimator", CAT], 2),
    ] {
        for seed in 0..SEEDS {
            let fought = fight_of(
                &format!("twins-{seed}"),
                fielded(&units),
                fielded(&["bg-siva-2", "bg-tubbs"]),
            );
            assert_ne!(fought.result.end, CombatEnd::AttackCap);
            assert_eq!(fought.summoned("battlegrounds-012"), 0);
            assert!(fought.summoned("felinorsvshumans-084") <= back);
        }
    }
}

#[test]
fn bg_ravager_in_combat() {
    for (name, kill) in [("bg-ravager", (7, 7)), ("*bg-ravager", (14, 14))] {
        let fought = fight(&[name], &[CAT]);
        let stood = fought.stood("battlegrounds-002");
        assert_eq!((stood[1].2, stood[1].3), kill, "one kill later");
    }
}

#[test]
fn bg_human_harbinger_in_combat() {
    let prime = "felinorsvshumans-078-1";
    for (name, radiant, lifted, stats) in [
        ("bg-human-harbinger", false, (6, 4), (6, 6)),
        ("*bg-human-harbinger", true, (8, 6), (12, 12)),
    ] {
        let fought = against(&[name, STEVEN], 900);
        let steven = &fought.at(0)[1];
        assert_eq!((steven.2, steven.3), lifted);
        assert_eq!(fought.summoned(prime), 1, "its Cry fills nothing");
        assert_eq!(
            fought.stood(prime),
            [(prime.to_string(), radiant, stats.0, stats.1)]
        );
    }
}

#[test]
fn bg_rush_token_boss_in_combat() {
    for (name, tokens) in [("bg-rush-token-boss", 1), ("*bg-rush-token-boss", 2)] {
        let fought = against(&[name], 1);
        let rush = ("core-t-rush".to_string(), false, 3, 3);
        let opened = fought.opened();
        assert_eq!(opened[1..], vec![rush; tokens]);
        let hurt = fighters_of(&fought.boards[2], PlayerId::P2)[0].damage;
        assert_eq!(
            hurt,
            3 * tokens as i32,
            "each has attacked before the fight's first attack"
        );
    }
}

#[test]
fn bg_neighborhood_watch_in_combat() {
    for (name, gain) in [("bg-neighborhood-watch", 2), ("*bg-neighborhood-watch", 4)] {
        // The Defender's shield is the first thing hit.
        let fought = against(&[name, "bg-right-house-defender", "bg-tubbs"], 1);
        let broken = fought
            .boards
            .iter()
            .position(|state| {
                state.applied.last().is_some_and(|step| {
                    step.events
                        .iter()
                        .any(|event| matches!(event, GameEvent::DivineShieldLost { .. }))
                })
            })
            .expect("the shield breaks");
        let (before, after) = (fought.at(broken - 1), fought.at(broken));
        let gains: Vec<i32> = before.iter().zip(&after).map(|(was, is)| is.2 - was.2).collect();
        assert_eq!(gains, [gain, gain, 0], "both Humans and not the Felinor");
    }
}

#[test]
fn bg_felinor_forager_in_combat() {
    for (name, grapes) in [("bg-felinor-forager", 1), ("*bg-felinor-forager", 2)] {
        let fought = against(&[name], 9);
        let hand = &fought.boards.last().expect("a board").players.p1.hand;
        assert_eq!(hand.len(), grapes);
        assert!(hand.iter().all(|card| card.def_id == "classicplus-065-2"));
    }
}

#[test]
fn bg_recurring_felinor_in_combat() {
    let me = "battlegrounds-007";
    for (name, stats) in [
        ("bg-recurring-felinor", (3, 3)),
        ("*bg-recurring-felinor", (6, 6)),
    ] {
        let mut back = 0;
        for seed in 0..SEEDS {
            let trapped = |traps: i32| {
                let mut warband = fielded(&[name, "bg-tubbs"]);
                warband.backrow = (1..=traps)
                    .map(|lane| WarbandCard {
                        card: FALSE_POSITIVE.into(),
                        lane,
                        radiant: false,
                        ..WarbandCard::default()
                    })
                    .collect();
                fight_of(
                    &format!("trap-{seed}"),
                    warband,
                    fielded(&["*bg-siva-2", "bg-tubbs"]),
                )
            };
            assert_eq!(trapped(0).summoned(me), 0);
            let fought = trapped(2);
            back += fought.summoned(me);
            assert!(fought.stood(me).iter().all(|unit| (unit.2, unit.3) == stats));
        }
        assert!(back > 0, "{name} never came back");
    }
}

#[test]
fn bg_felinor_flagbearer_in_combat() {
    let prime = "classicplus-046-1";
    for (name, radiant, lifted, stats) in [
        ("bg-felinor-flagbearer", false, (8, 9), (5, 5)),
        ("*bg-felinor-flagbearer", true, (9, 10), (10, 10)),
    ] {
        let fought = against(&[name, "bg-tubbs"], 900);
        let tubbs = &fought.at(0)[1];
        assert_eq!((tubbs.2, tubbs.3), lifted);
        assert_eq!(fought.summoned(prime), 1);
        assert_eq!(
            fought.stood(prime),
            [(prime.to_string(), radiant, stats.0, stats.1)]
        );
    }
}

#[test]
fn bg_guerilla_felinor_in_combat() {
    for (name, damage) in [("bg-guerilla-felinor", 6), ("*bg-guerilla-felinor", 12)] {
        let fought = against(&[name], 1);
        assert_eq!(fighters_of(&fought.boards[2], PlayerId::P2)[0].damage, damage);
        let view = unit_view(&fought.boards[2], fighters_of(&fought.boards[2], PlayerId::P1)[0]);
        assert!(!has_keyword(&view.keywords, KeywordKind::Pierce));
    }
}

#[test]
fn bg_giga_felinor_in_combat() {
    for (name, hit) in [("bg-giga-felinor", 5), ("*bg-giga-felinor", 10)] {
        let mut foes = fielded(&[STEVEN, STEVEN]);
        for foe in &mut foes.units {
            foe.stats = Some(jackioh_engine::wire::AttackHealth {
                attack: 0,
                health: 900,
            });
        }
        let fought = fight_of("cleave", fielded(&[name]), foes);
        let hurt: Vec<i32> = fighters_of(&fought.boards[3], PlayerId::P2)
            .iter()
            .map(|unit| unit.damage)
            .collect();
        assert_eq!(hurt, [hit, hit]);
    }
}

#[test]
fn bg_paltry_felinor_in_combat() {
    let content = bg_content_ready();
    let me = def(&content, "bg-paltry-felinor");
    for (name, cost) in [("bg-paltry-felinor", 2), ("*bg-paltry-felinor", 4)] {
        for seed in 0..SEEDS {
            let foes = fielded(&["bg-siva-2"]);
            let fought = fight_of(&format!("paltry-{seed}"), fielded(&[name]), foes);
            let first = fought.events.iter().find_map(|event| match event {
                GameEvent::Summoned {
                    def_id,
                    player: PlayerId::P1,
                    ..
                } if *def_id != me => Some(def_id.clone()),
                _ => None,
            });
            let card = &jackioh_engine::catalog::registered_catalog()[&first.expect("a Unit")];
            assert_eq!(
                (card.type_, jackioh_engine::catalog::query_cost(card)),
                (CardType::Unit, cost)
            );
        }
    }
}

#[test]
fn bg_felinor_commander_in_combat() {
    for (name, own, token) in [("bg-felinor-commander", 10, 3), ("*bg-felinor-commander", 20, 5)] {
        let fought = against(&[name], 1);
        let opened = fought.opened();
        assert_eq!(opened.len(), BG_LANES);
        assert_eq!((opened[0].2, opened[0].3), (own, own));
        assert_eq!(
            opened[1..],
            vec![(TOKEN.to_string(), false, token, token); BG_LANES - 1]
        );
    }
}

#[test]
fn bg_nine_lives_accountant_in_combat() {
    for (name, stats) in [
        ("bg-nine-lives-accountant", (5, 6)),
        ("*bg-nine-lives-accountant", (10, 12)),
    ] {
        let fought = against(&[name, CAT], 9);
        let stood = fought.stood("battlegrounds-014");
        assert!(stood.iter().all(|unit| (unit.2, unit.3) == stats), "{stood:?}");
    }
}

pub(super) fn bg_content_ready() -> BgContent {
    jackioh_cards::register_all();
    bg_content()
}

/// Every Human and Felinor of the brief.
#[test]
fn the_briefs_humans_and_felinors_are_in_their_files() {
    let content = bg_content_ready();
    let files: BTreeMap<&str, usize> = [("Human", 0), ("Felinor", 1)].into();
    let mut names = 0;
    for name in [
        "Spikey Steven",
        "Personal Trainer",
        "Intrepid Initiate",
        "The Trickster",
        "Right-house defender",
        "Arg Arg Defender",
        "Knife Juggler",
        "Cosplayer",
        "Group leader",
        "Arm of the Jempire",
        "Joon Juicer",
        "Ravager",
        "Selfless Protector",
        "Human Harbinger",
        "Bloodforged Crusader",
        "Rush Token Boss",
        "Siva 2",
        "Radiant Saintess",
        "Felinor Fiender",
        "Neighborhood Watch",
        "Starfleet Commander",
        "Tatches the Totem",
        "Genn",
        "Duplicating Felinors",
        "𓃠",
        "Felinor Forager",
        "Right-Hand Felinor",
        "Tubbs",
        "Felinor Containment Chamber",
        "Growing Felinor",
        "Recurring Felinor",
        "Sentient Cat Ears",
        "Felinor Flagbearer",
        "Guerilla Felinor",
        "GIGA Felinor",
        "Paltry Felinor",
        "Shrinking Felinor",
        "\"Miss\" Mrow",
        "Felinor Reanimator",
        "Felinor Commander",
        "Nine-Lives Accountant",
    ] {
        assert!(
            content
                .units
                .values()
                .any(|unit| unit.name == name && !unit.token),
            "{name}"
        );
        names += 1;
    }
    assert_eq!(ours(&content).len(), names);
    for (tribe, file) in files {
        for entry in written(&UNIT_FILES[file..=file]) {
            // An All entry counts as its file's tribe (R9946000).
            let tribes = entry["tribes"].as_array().expect("tribes");
            let has = tribes
                .iter()
                .any(|entry| entry.as_str() == Some(tribe) || entry.as_str() == Some("All"));
            assert!(has, "{}", entry["id"]);
        }
    }
}

#[test]
fn every_human_and_felinor_ends_its_fights() {
    ends_its_fights(&ours(&bg_content_ready()));
}

/// Each of `ours` on both faces, among random Units of the mode, over many seeds.
pub(super) fn ends_its_fights(ours: &[String]) {
    let content = bg_content_ready();
    let all: Vec<&String> = content
        .units
        .values()
        .filter(|unit| !unit.token)
        .map(|unit| &unit.id)
        .collect();
    let mut rng = Rng::new("mixed", 0);
    for id in ours {
        for seed in 0..SEEDS {
            let me = if seed % 2 == 0 {
                id.clone()
            } else {
                format!("*{id}")
            };
            let mut drawn = |pool: &[&String]| rng.pick(pool).expect("a pool").to_string();
            let kin: Vec<&String> = ours.iter().collect();
            let mine = [me, drawn(&kin), drawn(&kin), drawn(&all), drawn(&all)];
            let foes: Vec<String> = (0..BG_LANES).map(|_| drawn(&all)).collect();
            let names = |units: &[String]| fielded(&units.iter().map(String::as_str).collect::<Vec<_>>());
            let fought = fight_of(&format!("{id}-{seed}"), names(&mine), names(&foes));
            assert!(
                matches!(fought.result.end, CombatEnd::Wiped | CombatEnd::Standoff),
                "{mine:?} against {foes:?}: {:?}",
                fought.result.end
            );
            assert!(fought.result.attacks < BG_ATTACK_CAP);
        }
    }
}
