//! The cards that beat a bigger warband by a trick (#9966), in whole combats: with Units in the backrow, and with what
//! they leave a player after the fight.

use jackioh_engine::state::GameState;
use jackioh_engine::wire::{AttackHealth, GameEvent, Keyword, PLAYER_IDS, PlayerId, Row, Winner};
use jackioh_engine::zones::{active_units_of, slot_of};

use super::combat::{
    CombatInput, CombatResult, Warband, WarbandCard, WarbandCast, WarbandUnit, watch_combat,
};
use super::glue::BgGainTo;
use super::human_felinor_tests::STEVEN;
use super::testing::Lobby;
use crate::config::BG_LANES;

/// Core #8, Mr. Vanilla, whose stats a test sets.
const VANILLA: &str = "core-008";
const SACKED: &str = "battlegrounds-091";
const SACK: &str = "battlegrounds-091-1";
const GHOST: &str = "battlegrounds-094";
const ENGINEER: &str = "battlegrounds-097";

fn wears(card: &str, lane: i32) -> WarbandUnit {
    WarbandUnit {
        card: card.into(),
        lane,
        ..WarbandUnit::default()
    }
}

fn unit(lane: i32, attack: i32, health: i32) -> WarbandUnit {
    WarbandUnit {
        stats: Some(AttackHealth { attack, health }),
        ..wears(VANILLA, lane)
    }
}

/// The same behind lane `lane`, with Flexible.
fn rear(lane: i32, attack: i32, health: i32) -> WarbandUnit {
    WarbandUnit {
        backrow: true,
        keywords: vec![Keyword::Flexible],
        ..unit(lane, attack, health)
    }
}

fn side(units: Vec<WarbandUnit>) -> Warband {
    Warband {
        units,
        ..Warband::default()
    }
}

/// `units` behind this Trap.
fn trapped(trap: &str, units: Vec<WarbandUnit>) -> Warband {
    let set = WarbandCard {
        card: trap.into(),
        lane: 1,
        ..WarbandCard::default()
    };
    Warband {
        backrow: vec![set],
        ..side(units)
    }
}

/// The combat, and the board after each of its steps.
fn fought(p1: Warband, p2: Warband) -> (CombatResult, Vec<GameState>) {
    jackioh_cards::register_all();
    let input = CombatInput {
        seed: "scam".into(),
        p1,
        p2,
        ..CombatInput::default()
    };
    let mut boards = Vec::new();
    let result = watch_combat(&input, &mut |state| boards.push(state.clone()));
    (result.expect("the board takes them"), boards)
}

/// Each side's Units as card, Attack and row, by lane.
fn standing(state: &GameState) -> [Vec<(String, i32, Row)>; 2] {
    PLAYER_IDS.map(|player| {
        let units = active_units_of(state, player).into_iter();
        let seen = units.map(|unit| {
            let row = slot_of(state, unit).expect("on the field").row;
            let attack = jackioh_engine::layers::unit_view(state, unit).attack;
            (unit.def_id.clone(), attack, row)
        });
        seen.collect()
    })
}

fn holds(state: &GameState, player: PlayerId, card: &str) -> bool {
    active_units_of(state, player)
        .iter()
        .any(|unit| unit.def_id == card)
}

fn springs(boards: &[GameState]) -> usize {
    let steps = boards.iter().filter_map(|state| state.applied.last());
    let events = steps.flat_map(|step| &step.events);
    events
        .filter(|event| matches!(event, GameEvent::TrapFired { .. }))
        .count()
}

/// R9966002: the Unit out of a Sack is the one that went in, for its gains and for its place in the warband.
#[test]
fn r9966002_a_unit_out_of_its_sack_is_the_one_that_went_in() {
    let giant = WarbandUnit {
        buffs: Some(AttackHealth {
            attack: 30,
            health: 30,
        }),
        ..unit(1, 3, 3)
    };
    let ours = trapped(SACKED, vec![unit(1, 4, 9), unit(2, 4, 9)]);
    let (result, boards) = fought(ours, side(vec![giant, unit(2, 4, 40)]));
    assert_eq!(springs(&boards), 1);
    assert!(boards.iter().any(|state| holds(state, PlayerId::P1, SACK)));
    assert_eq!(result.winner, Winner::P2);
    let out = result.survivors.p2.iter().find(|unit| unit.from == Some(0));
    let out = out.expect("it came back");
    assert_eq!((out.attack, out.max_health), (33, 33));
}

/// R9966002: a warband of one Unit has nobody to open the Sack.
#[test]
fn r9966002_a_lone_unit_does_not_come_out_of_a_sack() {
    let ours = trapped(SACKED, vec![unit(1, 0, 9)]);
    let (result, _) = fought(ours, side(vec![unit(1, 90, 90)]));
    assert_eq!(result.winner, Winner::P1);
}

/// R9966002: the Sack stands in front, so a Unit of its side in the backrow leaves room for it.
#[test]
fn r9966002_a_sack_needs_a_free_zone_in_front() {
    for (front, sprung) in [(BG_LANES as i32, 0), (BG_LANES as i32 - 1, 1)] {
        let wall = |lane| unit(lane, 0, 900);
        let ours = trapped(SACKED, (1..=front).map(wall).chain([rear(2, 0, 90)]).collect());
        let (_, boards) = fought(ours, side(vec![rear(1, 7, 90), unit(2, 0, 90)]));
        assert_eq!(springs(&boards), sprung, "{front} in front");
    }
}

/// R9966005: at 5 damage a life, 10 Health takes both of them.
#[test]
fn r9966005_a_ghost_is_back_for_a_last_stand() {
    let (result, _) = fought(side(vec![wears(GHOST, 1)]), side(vec![unit(1, 9, 10)]));
    assert_eq!(result.winner, Winner::Draw);
}

/// R9966008: against two Units in its lane it takes the one in front, and the one behind where nobody is.
#[test]
fn r9966008_an_engineer_swaps_with_the_front_unit_first() {
    let after = |theirs: Vec<WarbandUnit>| {
        let (_, boards) = fought(side(vec![wears(ENGINEER, 1)]), side(theirs));
        let swapped = boards.iter().map(standing).find(|now| now[0][0].0 != ENGINEER);
        swapped.expect("they swap")
    };
    let [ours, theirs] = after(vec![rear(1, 7, 90), unit(1, 3, 90)]);
    assert_eq!(ours, [(VANILLA.to_string(), 3, Row::Units)]);
    assert!(theirs.contains(&(ENGINEER.to_string(), 4, Row::Units)));
    assert!(theirs.contains(&(VANILLA.to_string(), 7, Row::Backrow)));

    let [ours, theirs] = after(vec![rear(1, 7, 90), unit(2, 3, 90)]);
    assert_eq!(ours[0].1, 7);
    assert!(theirs.iter().any(|unit| unit.0 == ENGINEER));
}

/// R9966008: one on each side, across from each other, swap once.
#[test]
fn r9966008_two_engineers_do_not_swap_back() {
    let (_, boards) = fought(side(vec![wears(ENGINEER, 1)]), side(vec![wears(ENGINEER, 1)]));
    let moves = boards.iter().filter_map(|state| state.applied.last());
    let moves = moves
        .flat_map(|step| &step.events)
        .filter(|event| matches!(event, GameEvent::ControlChanged { .. }));
    assert_eq!(moves.count(), 2, "each of them once");
}

/// R9966002, R9966007, R9966008: what a trick does to a Unit ends with the combat.
#[test]
fn r9966007_a_giant_has_all_it_gained_in_the_next_shop_whatever_a_trick_did_to_it() {
    for trick in [
        "bg-plagiarized-social-engineer",
        "bg-bad-luck-felinor",
        "bg-normalization-module",
        "bg-hired-shrimp",
        "bg-sacked",
        "bg-wormhole",
    ] {
        let mut lobby = Lobby::new(trick, 2);
        lobby.reach(6);
        let giant = lobby.field(0, "bg-gargantuar", 1);
        lobby.with(|table| table.change(0, giant, 20, 20, &[Keyword::Taunt]));
        let before = lobby.card(0, giant).clone();
        for lane in 1..=2 {
            if lobby.content.backrow.contains_key(trick) {
                lobby.field(1, "bg-paragon-mk2", lane);
                lobby.with(|table| {
                    let card = table.take(1, trick);
                    table.seat_mut(1).backrow[lane as usize - 1] = Some(card);
                });
            } else {
                lobby.field(1, trick, lane);
            }
        }
        lobby.next_shop();
        let after = lobby.card(0, giant);
        assert_eq!(
            (after.attack, after.health),
            (before.attack, before.health),
            "{trick}"
        );
        assert_eq!(after.keywords, before.keywords, "{trick}");
        assert!(
            !lobby
                .seat(1)
                .board
                .iter()
                .flatten()
                .any(|card| card.id == "bg-gargantuar")
        );
    }
}

/// R9965000, R9966008: the Kraken, swapped away, takes in one of its own side's Units and has that at home.
#[test]
fn r9966008_a_unit_an_engineer_took_brings_home_what_it_gained_for_good() {
    let mut lobby = Lobby::new("kraken", 2);
    lobby.field(0, STEVEN, 1);
    lobby.field(0, STEVEN, 2);
    let kraken = lobby.field(0, "bg-the-kraken", 3);
    let engineer = lobby.field(1, "bg-plagiarized-social-engineer", 3);
    let own = [lobby.stats(0, kraken), lobby.stats(1, engineer)];
    lobby.end();
    let fight = lobby.state.fights.first().expect("a fight");
    let home = usize::from(fight.pair.a != 0);
    let [meal] = fight.gains[home].as_slice() else {
        panic!("{:?}", fight.gains)
    };
    let (attack, health) = (meal.gained.attack, meal.gained.health);
    assert_eq!(meal.to, BgGainTo::Unit { place: 3 });
    assert!(attack > 0 && health > 0);
    assert_eq!(fight.gains[1 - home], []);
    lobby.end();
    let now = [lobby.stats(0, kraken), lobby.stats(1, engineer)];
    assert_eq!(now, [(own[0].0 + attack, own[0].1 + health), own[1]]);
}

/// R9965000: no trick gives anything for good, whichever side it is on.
#[test]
fn r9966000_a_trick_leaves_nothing_for_good() {
    let units = [
        "battlegrounds-090",
        "battlegrounds-092",
        "battlegrounds-093",
        "battlegrounds-098",
        "classicplus-006",
        GHOST,
        ENGINEER,
    ];
    let tricks: Vec<WarbandUnit> = units
        .iter()
        .zip(1..)
        .map(|(card, lane)| wears(card, lane))
        .collect();
    for trap in [SACKED, "battlegrounds-095"] {
        let (few, many) = tricks.split_at(4);
        let again = |some: &[WarbandUnit]| {
            let at = some.iter().zip(1..);
            at.map(|(unit, lane)| WarbandUnit { lane, ..unit.clone() })
                .collect()
        };
        let mut ours = trapped(trap, again(few));
        ours.opening = vec![WarbandCast {
            card: "battlegrounds-096".into(),
            ..WarbandCast::default()
        }];
        let (_, boards) = fought(ours, trapped(trap, again(many)));
        let last = boards.last().and_then(|state| state.skirmish.as_ref());
        assert_eq!(last.expect("a skirmish").lasting, []);
    }
}
