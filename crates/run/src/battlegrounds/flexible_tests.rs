//! Units in the backrow (#9948): who may stand there, how they fight there and what reads them.

use jackioh_engine::layers::grants_flexible;
use jackioh_engine::state::{GameState, find_instance};
use jackioh_engine::wire::{AttackHealth, GameEvent, Keyword, KeywordKind, PlayerId, Row, Winner};
use jackioh_engine::zones::slot_of;

use super::combat::{CombatInput, CombatResult, Warband, WarbandPerk, WarbandUnit, watch_combat};
use super::content::{BG_TRIBES, BgContent, BgUnit};
use super::rules::shows;
use super::testing::Lobby;
use super::{BgAction, BgPhase, BgTribe};
use crate::config::{BG_BACKROW_SLOTS, BG_BACKROW_UNITS, BG_LANES, BG_TIER_MAX};

/// A Beast with no text and no shop rule.
const BODY: &str = "bg-boulder-fist-ogre";
/// Flexible, Flexible with a line of keywords of its card's own, and Flying.
const WHELP: &str = "bg-a-wee-whelp";
const ARMORY: &str = "bg-armory";
const STRATOS: &str = "bg-stratos";
const TRAP: &str = "bg-plagiarized-false-positive";
const NOT_FLEXIBLE: &str = "Only a Unit with Flexible or Flying can stand in the backrow.";
/// Core #8, Mr. Vanilla, whose stats a test sets.
const VANILLA: &str = "core-008";
const SEEDS: usize = 40;

/// A backrow slot as a Unit's action numbers it.
fn slot(at: i32) -> i32 {
    BG_LANES as i32 + at
}

fn lobby(seed: &str) -> Lobby {
    let mut lobby = Lobby::new(seed, 2);
    lobby.seat_mut(0).tier = BG_TIER_MAX;
    lobby
}

fn put(uid: u32, lane: i32) -> BgAction {
    BgAction::Play {
        uid,
        lane: Some(lane),
        target: None,
    }
}

/// The uid behind lane `at`.
fn behind(lobby: &Lobby, at: usize) -> Option<u32> {
    lobby.seat(0).backrow[at - 1].as_ref().map(|card| card.uid)
}

/// Entry `id` straight onto a slot.
fn back(lobby: &mut Lobby, id: &str, at: usize) -> u32 {
    lobby.with(|table| {
        let card = table.take(0, id);
        let uid = card.uid;
        table.seat_mut(0).backrow[at - 1] = Some(card);
        uid
    })
}

#[test]
fn r9948000_the_backrow_takes_a_flexible_or_a_flying_unit_on_an_open_slot() {
    let mut lobby = lobby("slots");
    for (at, id) in (1..).zip([WHELP, ARMORY, STRATOS]) {
        let uid = lobby.give(0, id);
        lobby.act(0, put(uid, slot(at)));
        assert_eq!(behind(&lobby, at as usize), Some(uid), "{id}");
        lobby.act(0, BgAction::Sell { uid });
    }
    let body = lobby.give(0, BODY);
    assert_eq!(lobby.refused(0, put(body, slot(4))), NOT_FLEXIBLE);
    assert_eq!(lobby.refused(0, put(body, slot(6))), "There is no such lane.");

    lobby.seat_mut(0).tier = 1;
    let late = lobby.give(0, WHELP);
    assert_eq!(BG_BACKROW_SLOTS[0], 1);
    assert_eq!(
        lobby.refused(0, put(late, slot(4))),
        "That backrow slot opens at a higher tavern tier."
    );
}

/// The Units the backrow takes as their entries print them, by the tribe of their own.
fn takes_a_slot(content: &BgContent) -> Vec<&BgUnit> {
    let takes = |keywords: &[Keyword]| keywords.iter().any(|keyword| grants_flexible(keyword.kind()));
    let units = content.units.values();
    units.filter(|unit| takes(&unit.keywords)).collect()
}

/// #9948: three Units of each tribe and three of none, Tokens apart, one of them of Tier 2 or lower and one of Tier 4
/// or higher: two of the Fleet's by Flying, since three with Flexible beside those put it past the balance target for a tribe,
/// the rest by Flexible.
#[test]
fn r9948000_every_tribe_has_units_for_the_backrow_from_low_to_high() {
    let content = lobby("who").content;
    for tribe in BG_TRIBES.into_iter().map(Some).chain([None]) {
        let units = takes_a_slot(&content);
        let own: Vec<&BgUnit> = units
            .into_iter()
            .filter(|unit| unit.tribes.first() == tribe.as_ref() && !unit.token)
            .collect();
        assert_eq!(own.len(), 3, "{tribe:?}");
        assert!(own.iter().any(|unit| unit.tier <= 2), "{tribe:?} has a low one");
        assert!(own.iter().any(|unit| unit.tier >= 4), "{tribe:?} has a high one");
        let flexible = own
            .iter()
            .filter(|unit| unit.extra_keywords.contains(&Keyword::Flexible));
        let wanted = if tribe == Some(BgTribe::Fleet) { 1 } else { 3 };
        assert_eq!(flexible.count(), wanted, "{tribe:?}");
    }
}

/// Each of them, plain and Radiant, is played onto a slot, says so on its face, and the fight's board takes it there.
#[test]
fn r9948000_every_unit_that_prints_flexible_or_flying_fights_from_the_backrow_on_both_faces() {
    let content = lobby("each").content;
    let units = takes_a_slot(&content);
    for unit in units {
        for radiant in [false, true] {
            let name = format!("{} (Radiant: {radiant})", unit.id);
            let text = if radiant { &unit.radiant_text } else { &unit.text };
            assert!(
                text.contains("Flexible") || text.contains("Flying"),
                "{name}: {text}"
            );
            let mut lobby = lobby(&unit.id);
            let uid = lobby.give(0, &unit.id);
            let card = super::rules::card_mut(lobby.seat_mut(0), uid).expect("in hand");
            card.radiant = radiant;
            // Its Cry may ask for a Unit: there is none, so none is named.
            lobby.act(0, put(uid, slot(1)));
            assert_eq!(behind(&lobby, 1), Some(uid), "{name}");
            lobby.end();
            assert_eq!(lobby.state.fights[0].refused, None, "{name}");
            let warband = &lobby.seat(0).fielded.as_ref().expect("a warband").warband;
            let stood: Vec<(i32, bool, bool)> = warband
                .units
                .iter()
                .map(|unit| (unit.lane, unit.backrow, unit.radiant))
                .collect();
            assert_eq!(stood, [(1, true, radiant)], "{name}");
        }
    }
}

#[test]
fn r9948000_the_backrow_takes_so_many_units_at_a_time() {
    let mut lobby = lobby("room");
    let full = format!("Only {BG_BACKROW_UNITS} Units fit in your backrow.");
    for at in 1..=BG_BACKROW_UNITS {
        back(&mut lobby, WHELP, at);
    }
    let late = lobby.give(0, ARMORY);
    let last = BG_LANES as i32;
    const { assert!(BG_BACKROW_UNITS < BG_LANES) };
    assert_eq!(lobby.refused(0, put(late, slot(last))), full);
    // A Trap has the slots they leave, and a Unit over it is one too many as well.
    let trap = lobby.give(0, TRAP);
    lobby.act(0, put(trap, last));
    assert_eq!(lobby.refused(0, put(late, slot(last))), full);

    lobby.act(0, put(late, 1));
    let mover = |uid, lane| BgAction::Move { uid, lane };
    assert_eq!(lobby.refused(0, mover(late, slot(last - 1))), full);
    // One for one, and from slot to slot, there are no more than before.
    let first = behind(&lobby, 1).expect("a Unit");
    lobby.act(0, mover(late, slot(1)));
    assert_eq!(behind(&lobby, 1), Some(late));
    lobby.act(0, mover(late, slot(last - 1)));
    assert_eq!(behind(&lobby, BG_LANES - 1), Some(late));
    // The slot it left is empty, and still nobody else fits.
    assert_eq!(lobby.refused(0, mover(first, slot(1))), full);
}

#[test]
fn r9948000_a_unit_takes_the_slot_a_backrow_card_would_have() {
    let mut lobby = lobby("over");
    let (trap, twin) = (lobby.give(0, TRAP), lobby.give(0, "bg-mana-well"));
    lobby.act(0, put(trap, 1));
    let whelp = lobby.give(0, WHELP);
    lobby.act(0, put(whelp, slot(1)));
    assert_eq!(behind(&lobby, 1), Some(whelp), "over the Trap, which is lost");
    assert!(lobby.seat(0).cards().all(|card| card.uid != trap));
    assert_eq!(
        lobby.refused(0, put(twin, 1)),
        "A Unit stands there: move it first."
    );
    let other = lobby.give(0, WHELP);
    assert_eq!(lobby.refused(0, put(other, slot(1))), "That lane is taken.");
}

#[test]
fn r9948000_a_unit_moves_between_the_rows_and_changes_places_with_a_unit() {
    let mut lobby = lobby("moves");
    let (body, whelp) = (lobby.field(0, BODY, 1), lobby.field(0, WHELP, 2));
    let mover = |uid, lane| BgAction::Move { uid, lane };
    assert_eq!(lobby.refused(0, mover(body, slot(1))), NOT_FLEXIBLE);
    lobby.act(0, mover(whelp, slot(1)));
    assert_eq!(behind(&lobby, 1), Some(whelp));
    assert_eq!(
        lobby.refused(0, mover(whelp, 1)),
        NOT_FLEXIBLE,
        "the Unit on lane 1 would go behind"
    );
    lobby.act(0, mover(whelp, slot(1)));
    assert_eq!(behind(&lobby, 1), Some(whelp), "onto its own place, it stays");

    let trap = lobby.give(0, TRAP);
    lobby.act(0, put(trap, 2));
    assert_eq!(
        lobby.refused(0, mover(trap, slot(1))),
        "There is no such lane.",
        "a card's lanes are the slots"
    );
    let other = lobby.field(0, WHELP, 3);
    assert_eq!(
        lobby.refused(0, mover(other, slot(2))),
        "Only a Unit can move to a lane."
    );
    lobby.act(0, mover(trap, 1));
    assert_eq!((behind(&lobby, 1), behind(&lobby, 2)), (Some(trap), Some(whelp)));
    lobby.act(0, mover(other, slot(2)));
    assert_eq!(behind(&lobby, 2), Some(other));
    assert_eq!(lobby.seat(0).board[2].as_ref().map(|card| card.uid), Some(whelp));
}

#[test]
fn r9948000_one_that_stands_there_stays_and_fights_whatever_its_text() {
    let mut lobby = lobby("vanilla");
    let whelp = back(&mut lobby, WHELP, 2);
    super::rules::card_mut(lobby.seat_mut(0), whelp)
        .expect("the Whelp")
        .vanilla = true;
    assert!(!shows(
        &lobby.content,
        lobby.card(0, whelp),
        KeywordKind::Flexible
    ));
    lobby.field(1, BODY, 1);
    lobby.end();
    assert_eq!(lobby.state.phase, BgPhase::Combat);
    let fight = &lobby.state.fights[0];
    assert_eq!(fight.refused, None);
    let units = &lobby.seat(0).fielded.as_ref().expect("a warband").warband.units;
    assert_eq!((units.len(), units[0].lane, units[0].backrow), (1, 2, true));
    lobby.end();
    let whelp = lobby.card(0, whelp);
    assert!(
        whelp.died,
        "3/2 against 4/5: the shop is told of a Unit behind too"
    );
    assert_eq!(lobby.seat(0).fallen, [whelp.uid]);
}

#[test]
fn r9948000_what_reads_your_units_reads_those_behind() {
    let mut lobby = lobby("readers");
    let whelp = back(&mut lobby, WHELP, 1);
    let was = lobby.stats(0, whelp);
    lobby.cast(0, "bg-adaptive-growth", None);
    assert_eq!(lobby.stats(0, whelp), (was.0 + 2, was.1 + 2), "all your Units");
    lobby.cast(0, "bg-fortify", Some(whelp));
    assert_eq!(lobby.stats(0, whelp).1, was.1 + 5, "a Unit you choose");

    // A set of copies, one of them behind.
    lobby.field(0, WHELP, 1);
    lobby.give(0, WHELP);
    lobby.act(0, BgAction::Freeze { on: true });
    assert_eq!(behind(&lobby, 1), None);
    assert!(
        lobby
            .seat(0)
            .hand
            .iter()
            .any(|card| card.id == WHELP && card.radiant)
    );

    let sold = back(&mut lobby, WHELP, 1);
    let gold = lobby.seat(0).gold;
    lobby.act(0, BgAction::Sell { uid: sold });
    assert_eq!((behind(&lobby, 1), lobby.seat(0).gold), (None, gold + 1));
}

/// What a player is said to have fielded reads both rows, as every other count of tribes does.
#[test]
fn r9948000_the_tribe_fielded_most_counts_those_behind() {
    let fielded = |behind: Option<&str>| {
        let mut lobby = lobby("tribe");
        lobby.field(0, "bg-tatches-the-totem", 1);
        if let Some(id) = behind {
            back(&mut lobby, id, 1);
        }
        lobby.act(0, BgAction::Concede);
        lobby.seat(0).tribe
    };
    assert_eq!(fielded(None), Some(BgTribe::All));
    assert_eq!(fielded(Some(WHELP)), Some(BgTribe::Beast), "one behind is no All");
}

#[test]
fn r9948000_a_copy_summoned_in_the_shop_goes_behind_once_the_lanes_are_full() {
    let mut lobby = lobby("copies");
    let whelp = lobby.field(0, WHELP, 1);
    for (lane, id) in (2..).zip(["bg-more-padding", "bg-tubbs", "bg-krul", "bg-siva-2"]) {
        lobby.field(0, id, lane);
    }
    let effect = |uid| {
        move |table: &mut super::rules::Table<'_>| {
            let to = super::content::BgSelect {
                who: super::content::BgWho::Leftmost,
                filter: Default::default(),
                random: None,
            };
            table.run_kept(0, &[super::content::BgEffect::SummonCopy { to }]);
            super::rules::card_of(table.seat(0), uid).is_some()
        }
    };
    assert!(lobby.with(effect(whelp)));
    let copy = lobby.seat(0).backrow[0].as_ref().expect("a copy behind");
    assert!(copy.id == WHELP && copy.created);
}

#[test]
fn r9948000_the_spells_that_give_flexible_give_it_for_good() {
    let mut lobby = lobby("spells");
    let (body, other) = (lobby.field(0, BODY, 1), lobby.field(0, "bg-tubbs", 2));
    let whelp = back(&mut lobby, WHELP, 5);
    let (first, small) = (lobby.stats(0, body), lobby.stats(0, whelp));
    let flexible = |lobby: &Lobby, uid| shows(&lobby.content, lobby.card(0, uid), KeywordKind::Flexible);

    lobby.cast(0, "bg-teleport-beans", Some(body));
    assert_eq!(lobby.stats(0, body), (first.0 + 1, first.1 + 1));
    assert!(flexible(&lobby, body) && !flexible(&lobby, other));
    lobby.act(
        0,
        BgAction::Move {
            uid: body,
            lane: slot(1),
        },
    );

    // Base Camp helps those that stand behind already: the one it is cast on is still in front.
    lobby.cast(0, "bg-base-camp", Some(other));
    assert!(flexible(&lobby, other));
    assert_eq!(lobby.stats(0, body), (first.0 + 3, first.1 + 3));
    assert_eq!(lobby.stats(0, whelp), (small.0 + 2, small.1 + 2));

    let late = lobby.field(0, "bg-krul", 3);
    let was = lobby.stats(0, late);
    lobby.cast(0, "bg-adaptive-ui", Some(late));
    assert!(flexible(&lobby, late));
    assert_eq!(lobby.stats(0, late), (was.0 + 3, was.1 + 3));
    lobby.next_shop();
    assert!(flexible(&lobby, late) && flexible(&lobby, other) && behind(&lobby, 1) == Some(body));
}

// ---- In a combat ----

fn unit(lane: i32, attack: i32, health: i32) -> WarbandUnit {
    WarbandUnit {
        card: VANILLA.into(),
        lane,
        stats: Some(AttackHealth { attack, health }),
        ..WarbandUnit::default()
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

type Spot = (PlayerId, i32, Row);

struct Fought {
    result: CombatResult,
    /// Each attack, by where its attacker and its target stood.
    attacks: Vec<(Spot, Spot)>,
    last: GameState,
}

fn fight(seed: &str, p1: Vec<WarbandUnit>, p2: Vec<WarbandUnit>) -> Fought {
    let side = |units| Warband {
        units,
        ..Warband::default()
    };
    fight_of(seed, side(p1), side(p2))
}

fn fight_of(seed: &str, p1: Warband, p2: Warband) -> Fought {
    jackioh_cards::register_all();
    let input = CombatInput {
        seed: seed.into(),
        p1,
        p2,
        ..CombatInput::default()
    };
    let mut attacks = Vec::new();
    let mut before: Option<GameState> = None;
    let result = watch_combat(&input, &mut |state| {
        if let Some(before) = &before {
            let spot = |id: &str| {
                let slot = slot_of(before, find_instance(before, id)?)?;
                Some((slot.player, slot.lane, slot.row))
            };
            let events = state.applied.last().into_iter().flat_map(|step| &step.events);
            attacks.extend(events.filter_map(|event| match event {
                GameEvent::AttackDeclared {
                    attacker_id,
                    target_id,
                    ..
                } => Some((spot(attacker_id)?, spot(target_id)?)),
                _ => None,
            }));
        }
        before = Some(state.clone());
    })
    .expect("the board takes them");
    Fought {
        result,
        attacks,
        last: before.expect("a board"),
    }
}

#[test]
fn r9948001_a_side_attacks_by_lane_the_unit_in_front_before_the_one_behind() {
    let ours = vec![unit(1, 1, 90), rear(1, 1, 90), rear(2, 1, 90), unit(4, 1, 90)];
    let fought = fight("order", ours, vec![unit(3, 0, 90)]);
    let places = fought.attacks.iter().filter(|(by, _)| by.0 == PlayerId::P1);
    let places: Vec<(i32, Row)> = places.map(|(by, _)| (by.1, by.2)).take(5).collect();
    let round = [
        (1, Row::Units),
        (1, Row::Backrow),
        (2, Row::Backrow),
        (4, Row::Units),
        (1, Row::Units),
    ];
    assert_eq!(places, round);
}

#[test]
fn r9948001_a_unit_behind_another_can_be_attacked() {
    let hit = (0..SEEDS)
        .filter(|seed| {
            let ours = vec![unit(1, 0, 9), rear(1, 0, 9)];
            let fought = fight(&format!("open{seed}"), ours, vec![unit(1, 1, 90)]);
            fought.attacks[0].1.2 == Row::Backrow
        })
        .count();
    assert!((SEEDS / 4..SEEDS * 3 / 4).contains(&hit), "{hit} of {SEEDS}");
    // A Taunt binds from either row.
    let taunt = WarbandUnit {
        keywords: vec![Keyword::Flexible, Keyword::Taunt],
        ..rear(3, 0, 90)
    };
    for seed in 0..SEEDS {
        let ours = vec![unit(1, 0, 9), taunt.clone()];
        let fought = fight(&format!("taunt{seed}"), ours, vec![unit(1, 1, 90)]);
        assert_eq!(fought.attacks[0].1, (PlayerId::P1, 3, Row::Backrow));
    }
}

#[test]
fn r9948001_a_unit_behind_counts_for_the_first_attack_and_as_the_last_unit() {
    for seed in 0..SEEDS {
        let fought = fight(
            &format!("first{seed}"),
            vec![unit(1, 1, 5), rear(1, 1, 5)],
            vec![unit(1, 1, 5)],
        );
        assert_eq!(fought.result.first, PlayerId::P1, "two Units against one");
    }
    // The one in front falls, and the one behind goes on and wins.
    let fought = fight("last", vec![unit(1, 0, 1), rear(4, 9, 90)], vec![unit(2, 9, 30)]);
    assert_eq!(fought.result.winner, Winner::P1);
    let left = &fought.result.survivors.p1;
    assert_eq!((left.len(), left[0].lane, left[0].from), (1, 4, Some(1)));
    assert_eq!(
        slot_of(&fought.last, survivor(&fought.last)).map(|slot| slot.row),
        Some(Row::Backrow)
    );
}

fn survivor(state: &GameState) -> &jackioh_engine::state::CardInstance {
    jackioh_engine::skirmish::fighters_of(state, PlayerId::P1)[0]
}

#[test]
fn r9948001_a_unit_behind_that_survives_adds_its_tier_to_the_damage() {
    let mut lobby = lobby("damage");
    lobby.field(0, "bg-krul", 1);
    let saint = back(&mut lobby, "bg-radiant-saintess", 3);
    super::rules::card_mut(lobby.seat_mut(0), saint)
        .expect("she is there")
        .health = 90;
    lobby.end();
    let fight = &lobby.state.fights[0];
    let parts = fight.parts.as_ref().expect("someone won");
    assert_eq!((parts.tier, &parts.survivors[..]), (BG_TIER_MAX, &[5, 6][..]));
}

#[test]
fn r9948001_reborn_brings_a_unit_back_behind_and_bunk_bed_lies_in_front() {
    let back_again = WarbandUnit {
        keywords: vec![Keyword::Flexible, Keyword::Reborn],
        ..rear(2, 0, 1)
    };
    let fought = fight("reborn", vec![back_again], vec![unit(1, 1, 90)]);
    let (rear, enemy) = ((PlayerId::P1, 2, Row::Backrow), (PlayerId::P2, 1, Row::Units));
    // Hit there, it dies, and then attacks from there with the Attack its card prints.
    assert_eq!(fought.attacks, [(enemy, rear), (rear, enemy)]);

    // A Unit behind lane 1 is not the one of lane 1.
    let mut lobby = lobby("bunk");
    super::augment_tests::hold(&mut lobby, "bg-aug-bunk-bed");
    back(&mut lobby, WHELP, 1);
    lobby.give(0, BODY);
    lobby.end();
    let units = &lobby.seat(0).fielded.as_ref().expect("a warband").warband.units;
    assert_eq!(units.len(), 1, "nobody lies on lane 1");
}

#[test]
fn r9948001_a_wall_for_one_that_falls_behind_stands_in_front() {
    let perks = vec![WarbandPerk::FallSummon {
        card: "battlegrounds-023".into(),
        health: 50,
    }];
    let ours = Warband {
        units: vec![rear(1, 0, 1), unit(1, 0, 90)],
        perks,
        ..Warband::default()
    };
    let theirs = Warband {
        units: vec![unit(1, 1, 90)],
        ..Warband::default()
    };
    let fought = fight_of("wall", ours, theirs);
    let walls = jackioh_engine::skirmish::fighters_of(&fought.last, PlayerId::P1);
    let wall = walls.iter().find(|card| card.def_id == "battlegrounds-023");
    let at = wall.and_then(|wall| slot_of(&fought.last, wall));
    assert_eq!(at.map(|slot| (slot.row, slot.lane)), Some((Row::Units, 2)));
}

#[test]
fn r9948002_cleave_and_neighbors_keep_to_a_row() {
    let cleaver = |lane| WarbandUnit {
        keywords: vec![Keyword::Cleave],
        ..unit(lane, 3, 90)
    };
    let mut seen = [false; 2];
    for seed in 0..SEEDS {
        // One in the middle of each row, with a neighbor there; the other row's never feels it.
        let ours = vec![unit(2, 0, 9), rear(2, 0, 9), unit(3, 0, 9), rear(3, 0, 9)];
        let fought = fight(&format!("cleave{seed}"), ours, vec![cleaver(1)]);
        let row = fought.attacks[0].1.2;
        seen[usize::from(row == Row::Backrow)] = true;
        // Three more attacks of 3 on that row's two fell both of them, before or after the others.
        let in_row = fought
            .attacks
            .iter()
            .take(3)
            .filter(|(_, on)| on.2 == row)
            .count();
        assert!(in_row >= 1);
        assert_eq!(
            fought.attacks.len(),
            6,
            "each row's two fall together, by 3 cleaves of 3"
        );
    }
    assert_eq!(seen, [true, true]);
}

#[test]
fn r9948002_left_right_and_leftmost_in_the_shop() {
    // Joon Juicer: "End of turn: Give the Unit to the right of this +2/+2."
    let mut lobby = lobby("neighbors");
    let juicer = "bg-joon-juicer";
    lobby.field(0, juicer, 1);
    let front = lobby.field(0, BODY, 2);
    let rear = back(&mut lobby, WHELP, 2);
    let was = (lobby.stats(0, front), lobby.stats(0, rear));
    lobby.with(|table| table.fire(0, super::BgTrigger::ShopEnd, None));
    assert_eq!(lobby.stats(0, front), (was.0.0 + 2, was.0.1 + 2));
    assert_eq!(lobby.stats(0, rear), was.1, "behind it is not beside it");

    // Behind, its neighbor is the next slot's Unit, never a Trap.
    back(&mut lobby, juicer, 1);
    lobby.with(|table| table.fire(0, super::BgTrigger::ShopEnd, None));
    assert_eq!(lobby.stats(0, rear), (was.1.0 + 2, was.1.1 + 2));

    // The leftmost: by lane, the one in front first.
    let first =
        |lobby: &Lobby| super::rules::leftmost(&lobby.content, lobby.seat(0)).map(|card| card.id.clone());
    assert_eq!(first(&lobby).as_deref(), Some(juicer));
    lobby.seat_mut(0).board[0] = None;
    let hind = lobby.seat(0).backrow[0].as_ref().map(|card| card.uid);
    let left = super::rules::leftmost(&lobby.content, lobby.seat(0)).map(|card| card.uid);
    assert_eq!(left, hind, "lane 1's slot before lane 2");
}

/// "To the left" and "to the right" look past an empty lane; "adjacent" is the lane beside.
#[test]
fn r9948002_the_unit_to_the_left_may_stand_past_a_gap() {
    let mut lobby = lobby("gaps");
    let (first, near) = (lobby.field(0, BODY, 1), lobby.field(0, BODY, 3));
    let was = [first, near].map(|uid| lobby.stats(0, uid));
    let hand = lobby.give(0, "bg-right-hand-felinor");
    let alone = lobby.stats(0, hand);
    lobby.act(0, put(hand, 5));
    assert_eq!(lobby.stats(0, hand), (alone.0 + 2, alone.1 + 2));
    assert_eq!(lobby.stats(0, near), (was[1].0 + 2, was[1].1 + 2));
    assert_eq!(lobby.stats(0, first), was[0], "the nearest alone");

    // Joon Juicer in lane 1's place reaches lane 3, and behind a Trap is no Unit.
    let mut lobby = self::lobby("gaps right");
    let juicer = "bg-joon-juicer";
    lobby.field(0, juicer, 1);
    let far = lobby.field(0, BODY, 4);
    back(&mut lobby, juicer, 1);
    back(&mut lobby, TRAP, 2);
    let rear = back(&mut lobby, WHELP, 3);
    let was = [far, rear].map(|uid| lobby.stats(0, uid));
    lobby.with(|table| table.fire(0, super::BgTrigger::ShopEnd, None));
    let grown = was.map(|(attack, health)| (attack + 2, health + 2));
    assert_eq!([far, rear].map(|uid| lobby.stats(0, uid)), grown);

    // A'Zoth's Cry of an adjacent Unit stays with the lane beside.
    let mut lobby = self::lobby("gaps adjacent");
    lobby.field(0, "bg-azoth", 3);
    lobby.field(0, BODY, 1);
    let trainer = lobby.field(0, "bg-personal-trainer", 5);
    let was = lobby.stats(0, trainer);
    lobby.with(|table| table.fire(0, super::BgTrigger::ShopEnd, None));
    assert_eq!(lobby.stats(0, trainer), was);
}
