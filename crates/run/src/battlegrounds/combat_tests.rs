//! `combat` on the real catalog, and a sweep of random boards of every shipping Unit and backrow card.

use std::collections::BTreeSet;

use jackioh_engine::catalog::{registered_catalog, set_is_open};
use jackioh_engine::layers::unit_view;
use jackioh_engine::rng::Rng;
use jackioh_engine::starship::is_dormant_starship;
use jackioh_engine::state::{
    GameState, StarshipPieceRecord, every_instance, find_instance, find_instance_mut,
};
use jackioh_engine::wire::{
    AttackHealth, BackrowView, CardDef, CardType, GameEvent, Keyword, KeywordKind, PLAYER_IDS, PlayerId, Row,
    UnitView, Winner,
};
use jackioh_engine::zones::slot_of;

use super::combat::*;
use super::content::is_unused;
use crate::config::{BG_ATTACK_CAP, BG_OTHER_STEP_CAP, BG_QUIET_ATTACKS};

/// Core #8, Mr. Vanilla: a 4/4 with no text, whose stats the tests set.
const VANILLA: &str = "core-008";
/// Classic+ #76, Brother Lar: a 1/1, "Death: Summon a Brother Ping."
const LAR: &str = "classicplus-076";
/// Classic+ #76.1, Brother Ping: a 4/4.
const PING: &str = "classicplus-076-1";
/// Vainglorious #192.1, Vain Golem: an 8/8, "Death: Summon {units} random Minions" (3).
const VAIN_GOLEM: &str = "vainglorious-192-1";
/// Core #66, The Rock: a 10/10 Indestructible.
const ROCK: &str = "core-066";
/// Core #14, Jlockeed's Weapons: "Aura: Your Units have +1 Attack, Rush and First Strike."
const WEAPONS: &str = "core-014";
/// Felinors vs Humans #124, False Positive: cancels an attack and Freezes the attacker.
const FALSE_POSITIVE: &str = "felinorsvshumans-124";
/// Training Grounds #13, Explosive Trap, which waits for an attack on a hero.
const EXPLOSIVE_TRAP: &str = "traininggrounds-013";
/// Core #65, Anguish Amulet: "Start of turn: Choose one", one choice of which summons.
const AMULET: &str = "core-065";
/// Classic #82, Sheeople: a 1/1, "Death: Draw {draw}."
const SHEEOPLE: &str = "classic-082";
/// Classic+ #39, Book Worm: a 1/4, "Start of turn: Place a Plague Counter on this."
const BOOK_WORM: &str = "classicplus-039";
/// Meditative #49.2, Yile's Virus: "Start of turn: Deal {damage} damage to your hero…"
const VIRUS: &str = "meditative-049-2";

/// Stinkyscape #68, Stratos: a Flying Ranged Unit with no other text.
const STRATOS: &str = "stinkyscape-068";
/// Classic+ #51, Jlockeed's J15 Fighter: Flying and Ranged here (R9968000).
const J15: &str = "classicplus-051";
/// Felinors vs Humans #97, Paltry Felinor: a 1/1, "Death: Summon a random (3) Cost Unit. It is Dormant…"
const PALTRY: &str = "felinorsvshumans-097";

const SWEEP_SEEDS: usize = 300;
const DRAW_SEEDS: usize = 40;
const LANES: i32 = 5;
/// One in this many of the sweep's cards is Radiant.
const RADIANT_ONE_IN: i32 = 4;

fn unit(lane: i32, attack: i32, health: i32, keywords: &[Keyword]) -> WarbandUnit {
    WarbandUnit {
        card: VANILLA.to_string(),
        lane,
        stats: Some(AttackHealth { attack, health }),
        keywords: keywords.to_vec(),
        ..WarbandUnit::default()
    }
}

fn printed(card: &str, lane: i32) -> WarbandUnit {
    WarbandUnit {
        card: card.to_string(),
        lane,
        ..WarbandUnit::default()
    }
}

fn side(units: Vec<WarbandUnit>) -> Warband {
    Warband {
        units,
        ..Warband::default()
    }
}

fn behind(units: Vec<WarbandUnit>, backrow: &[&str]) -> Warband {
    let backrow = (1..)
        .zip(backrow)
        .map(|(lane, card)| WarbandCard {
            card: card.to_string(),
            lane,
            radiant: false,
            ..WarbandCard::default()
        })
        .collect();
    Warband {
        backrow,
        ..side(units)
    }
}

fn input(seed: &str, p1: Warband, p2: Warband) -> CombatInput {
    jackioh_cards::register_all();
    CombatInput {
        seed: seed.to_string(),
        p1,
        p2,
        ..CombatInput::default()
    }
}

/// A combat's result, every step's events, and each step's board.
struct Watched {
    result: CombatResult,
    steps: Vec<Vec<GameEvent>>,
    boards: Vec<GameState>,
}

fn watch(input: &CombatInput) -> Watched {
    let mut steps = Vec::new();
    let mut boards = Vec::new();
    let result = watch_combat(input, &mut |state| {
        steps.push(
            state
                .applied
                .last()
                .map_or(Vec::new(), |step| step.events.clone()),
        );
        boards.push(state.clone());
    })
    .expect("the warbands fit the board");
    Watched {
        result,
        steps,
        boards,
    }
}

impl Watched {
    fn events(&self) -> impl Iterator<Item = &GameEvent> {
        self.steps.iter().flatten()
    }

    /// Where a card stood when it was first seen: its side and lane.
    fn seat_of(&self, id: &str) -> (PlayerId, i32) {
        self.boards
            .iter()
            .find_map(|state| {
                let slot = jackioh_engine::zones::slot_of(state, find_instance(state, id)?)?;
                Some((slot.player, slot.lane))
            })
            .expect("a card seen on the field")
    }

    /// Each declared attack, as its attacker's and target's side and lane.
    fn attacks(&self) -> Vec<((PlayerId, i32), (PlayerId, i32))> {
        self.events()
            .filter_map(|event| match event {
                GameEvent::AttackDeclared {
                    attacker_id,
                    target_id,
                    ..
                } => Some((self.seat_of(attacker_id), self.seat_of(target_id))),
                _ => None,
            })
            .collect()
    }

    fn summoned(&self, player: PlayerId) -> usize {
        let opening: BTreeSet<String> = every_instance(&self.boards[0])
            .map(|card| card.id.clone())
            .collect();
        jackioh_engine::skirmish::fighters_of(self.boards.last().expect("a board"), player)
            .into_iter()
            .filter(|unit| !opening.contains(&unit.id))
            .count()
    }
}

#[test]
fn r9249023_equal_units_kill_each_other_and_the_combat_is_a_tie() {
    let fought = watch(&input(
        "tie",
        side(vec![unit(3, 4, 4, &[])]),
        side(vec![unit(3, 4, 4, &[])]),
    ));
    assert_eq!(fought.result.winner, Winner::Draw);
    assert_eq!(fought.result.end, CombatEnd::Wiped);
    assert_eq!(fought.result.attacks, 1);
    assert!(fought.result.survivors.p1.is_empty() && fought.result.survivors.p2.is_empty());
}

#[test]
fn the_side_left_standing_wins_and_its_survivors_keep_their_wounds() {
    let mut big = unit(2, 5, 9, &[]);
    big.buffs = Some(AttackHealth { attack: 1, health: 2 });
    let warband = side(vec![big, unit(4, 1, 1, &[])]);
    let given = input("win", side(vec![unit(3, 4, 6, &[])]), warband.clone());
    let result = run_combat(&given).expect("a fight");
    assert_eq!(result.winner, Winner::P2);
    let hurt = result
        .survivors
        .p2
        .iter()
        .find(|unit| unit.from == Some(0))
        .expect("the 6/11 lives");
    assert_eq!((hurt.attack, hurt.max_health, hurt.lane), (6, 11, 2));
    assert_eq!(given.p2, warband);
}

#[test]
fn an_empty_board_loses_and_two_tie_without_an_attack() {
    let fought = run_combat(&input(
        "empty",
        side(vec![unit(1, 1, 1, &[])]),
        Warband::default(),
    ));
    let result = fought.expect("a fight");
    assert_eq!((result.winner, result.attacks), (Winner::P1, 0));
    let none = run_combat(&input("none", Warband::default(), Warband::default())).expect("a fight");
    assert_eq!((none.winner, none.end), (Winner::Draw, CombatEnd::Wiped));
}

#[test]
fn r9249021_the_larger_side_attacks_first_and_the_seed_breaks_a_tie() {
    let one = || side(vec![unit(3, 1, 1, &[])]);
    let two = || side(vec![unit(1, 1, 1, &[]), unit(2, 1, 1, &[])]);
    let mut firsts = BTreeSet::new();
    for seed in 0..DRAW_SEEDS {
        let first = |p1, p2| {
            run_combat(&input(&format!("first-{seed}"), p1, p2))
                .expect("a fight")
                .first
        };
        assert_eq!(first(two(), one()), PlayerId::P1);
        assert_eq!(first(one(), two()), PlayerId::P2);
        firsts.insert(first(one(), one()).as_str());
    }
    assert_eq!(firsts.len(), 2, "either side can open an even fight");
}

#[test]
fn r9249021_sides_alternate_and_attackers_go_left_to_right_and_loop() {
    let row = || side((1..=3).map(|lane| unit(lane, 1, 40, &[])).collect());
    let mut p1 = row();
    p1.units.push(unit(5, 1, 40, &[]));
    let fought = watch(&input("order", p1, row()));
    let order: Vec<(PlayerId, i32)> = fought
        .attacks()
        .into_iter()
        .map(|(from, _)| from)
        .take(12)
        .collect();
    let ours = [1, 2, 3, 5, 1, 2].map(|lane| (PlayerId::P1, lane));
    let theirs = [1, 2, 3, 1, 2, 3].map(|lane| (PlayerId::P2, lane));
    let turns: Vec<(PlayerId, i32)> = ours.into_iter().zip(theirs).flat_map(|(a, b)| [a, b]).collect();
    assert_eq!(order, turns);
}

#[test]
fn an_attack_takes_a_taunt_while_one_stands_and_any_unit_otherwise() {
    let mut open = BTreeSet::new();
    let mut walled = BTreeSet::new();
    for seed in 0..DRAW_SEEDS {
        let hit = |keywords: &[Keyword]| {
            let theirs = (1..=LANES).map(|lane| {
                let walls = lane == 2 || lane == 4;
                unit(lane, 0, 90, if walls { keywords } else { &[] })
            });
            let fought = watch(&input(
                &format!("taunt-{seed}"),
                side(vec![unit(1, 1, 1, &[])]),
                side(theirs.collect()),
            ));
            let (_, (player, lane)) = fought.attacks()[0];
            assert_eq!(player, PlayerId::P2);
            lane
        };
        open.insert(hit(&[]));
        walled.insert(hit(&[Keyword::Taunt]));
    }
    assert_eq!(open.into_iter().collect::<Vec<_>>(), [1, 2, 3, 4, 5]);
    assert_eq!(walled.into_iter().collect::<Vec<_>>(), [2, 4]);
}

#[test]
fn r9249021_a_unit_with_no_attack_or_that_cannot_attack_is_passed_over() {
    let fought = watch(&input(
        "pass",
        side(vec![
            unit(1, 0, 9, &[]),
            unit(2, 5, 9, &[Keyword::CantAttack]),
            unit(3, 2, 9, &[]),
        ]),
        side(vec![unit(3, 0, 4, &[])]),
    ));
    let from: Vec<i32> = fought.attacks().into_iter().map(|((_, lane), _)| lane).collect();
    assert_eq!(from, [3, 3]);
    assert_eq!(fought.result.winner, Winner::P1);
}

#[test]
fn a_divine_shield_carried_in_takes_the_first_hit() {
    let shielded = side(vec![unit(3, 1, 1, &[Keyword::DivineShield])]);
    let fought = watch(&input("shield", shielded, side(vec![unit(3, 9, 1, &[])])));
    assert_eq!(fought.result.winner, Winner::P1);
    assert!(
        fought
            .events()
            .any(|event| matches!(event, GameEvent::DivineShieldLost { .. }))
    );
}

#[test]
fn a_reborn_unit_returns_once_and_fights_on() {
    let reborn = side(vec![unit(3, 1, 2, &[Keyword::Reborn])]);
    let foes = side(vec![unit(3, 1, 2, &[])]);
    // 1/2 against 1/2: both fall on the second exchange, and the Reborn one stands up at 1 Health.
    let fought = watch(&input("reborn", reborn.clone(), foes));
    assert_eq!(fought.result.winner, Winner::P1);
    assert_eq!(fought.result.survivors.p1[0].health, 1);
    // Only once: a 9/9 kills it twice.
    let result = run_combat(&input("reborn", reborn, side(vec![unit(3, 9, 9, &[])]))).expect("a fight");
    assert_eq!((result.winner, result.attacks), (Winner::P2, 2));
}

#[test]
fn r9249021_windfury_attacks_twice_in_its_turn() {
    let fought = watch(&input(
        "windfury",
        side(vec![unit(1, 1, 90, &[Keyword::Windfury]), unit(2, 1, 90, &[])]),
        side(vec![unit(3, 1, 90, &[])]),
    ));
    let from: Vec<(PlayerId, i32)> = fought
        .attacks()
        .into_iter()
        .map(|(from, _)| from)
        .take(8)
        .collect();
    let (us, them) = (PlayerId::P1, PlayerId::P2);
    assert_eq!(
        from,
        [
            (us, 1),
            (us, 1),
            (them, 3),
            (us, 2),
            (them, 3),
            (us, 1),
            (us, 1),
            (them, 3)
        ]
    );
}

#[test]
fn r9249020_a_death_summons_onto_the_row_and_what_it_summons_attacks() {
    let fought = watch(&input(
        "lar",
        side(vec![printed(LAR, 2)]),
        side(vec![unit(3, 1, 9, &[])]),
    ));
    assert_eq!(fought.result.winner, Winner::P1);
    let ping = &fought.result.survivors.p1[0];
    assert_eq!((ping.card.as_str(), ping.from), (PING, None));
    let attackers: Vec<&String> = fought
        .events()
        .filter_map(|event| match event {
            GameEvent::AttackDeclared { attacker_id, .. } => Some(attacker_id),
            _ => None,
        })
        .collect();
    let last = fought.boards.last().expect("a board");
    assert!(attackers.iter().any(|id| {
        find_instance(last, id).is_some_and(|card| card.def_id == PING && card.controller == PlayerId::P1)
    }));
}

#[test]
fn a_death_summons_only_what_a_full_row_has_room_for() {
    let golem = || {
        let mut golem = printed(VAIN_GOLEM, 3);
        golem.stats = Some(AttackHealth { attack: 1, health: 1 });
        golem.keywords = vec![Keyword::Taunt];
        golem
    };
    let foe = || side(vec![unit(3, 1, 1, &[])]);
    let roomy = watch(&input("golem", side(vec![golem()]), foe()));
    assert_eq!(roomy.summoned(PlayerId::P1), 3);
    let mut full: Vec<WarbandUnit> = [1, 2, 4, 5].map(|lane| unit(lane, 0, 9, &[])).to_vec();
    full.push(golem());
    // Minions are Flexible: with the unit row full they stand in the backrow (R1081000), so it is full too.
    let crowded = watch(&input("golem", behind(full, &[EXPLOSIVE_TRAP; 5]), foe()));
    assert_eq!(crowded.summoned(PlayerId::P1), 1, "its own lane alone is free");
}

#[test]
fn r9249021_a_trap_answers_a_declared_attack_and_a_frozen_unit_loses_its_turn_to_thaw() {
    let fought = watch(&input(
        "trap",
        side(vec![unit(2, 3, 9, &[])]),
        behind(vec![unit(3, 0, 5, &[])], &[FALSE_POSITIVE]),
    ));
    let marks: Vec<&str> = fought
        .events()
        .filter_map(|event| match event {
            GameEvent::AttackDeclared { .. } => Some("attack"),
            GameEvent::TrapFired { .. } => Some("trap"),
            GameEvent::AttackCancelled { .. } => Some("cancelled"),
            GameEvent::Marked { added: true, .. } => Some("frozen"),
            GameEvent::Marked { added: false, .. } => Some("thawed"),
            _ => None,
        })
        .collect();
    assert_eq!(
        marks,
        [
            "attack",
            "trap",
            "cancelled",
            "frozen",
            "thawed",
            "attack",
            "attack"
        ]
    );
    assert_eq!(fought.result.winner, Winner::P1);
}

#[test]
fn a_field_spells_aura_reaches_its_side() {
    let plain = || side(vec![unit(3, 1, 2, &[])]);
    let armed = behind(vec![unit(3, 1, 2, &[])], &[WEAPONS]);
    let result = run_combat(&input("aura", armed, plain())).expect("a fight");
    // +1 Attack and First Strike: one hit of 2, unanswered.
    assert_eq!((result.winner, result.attacks), (Winner::P1, 1));
    let left = &result.survivors.p1[0];
    assert_eq!((left.attack, left.health), (2, 2));
}

#[test]
fn r9249020_a_prompt_is_answered_from_the_seed() {
    let mut boards = BTreeSet::new();
    for seed in 0..DRAW_SEEDS {
        let given = input(
            &format!("amulet-{seed}"),
            behind(vec![unit(3, 1, 9, &[])], &[AMULET]),
            side(vec![unit(3, 1, 9, &[])]),
        );
        let fought = watch(&given);
        let count = |kind: fn(&GameEvent) -> bool| fought.events().filter(|event| kind(event)).count();
        let opened = count(|event| matches!(event, GameEvent::PromptOpened { .. }));
        assert_eq!(opened, 1, "its start of turn runs once");
        assert_eq!(
            count(|event| matches!(event, GameEvent::PromptAnswered { .. })),
            opened
        );
        assert!(fought.boards.iter().all(|state| state.pending.is_none()));
        boards.insert(jackioh_engine::skirmish::fighters_of(&fought.boards[2], PlayerId::P1).len());
    }
    assert_eq!(boards.len(), 2, "some answers summon the Pillow and some do not");
}

#[test]
fn r9249021_each_start_of_turn_runs_once_before_the_first_attack_and_no_end_of_turn_does() {
    let worms = || side(vec![printed(BOOK_WORM, 3)]);
    let fought = watch(&input("start", worms(), worms()));
    let kinds: Vec<&str> = fought
        .events()
        .filter_map(|event| match event {
            GameEvent::TurnStarted { .. } => Some("start"),
            GameEvent::CounterChanged { .. } => Some("counter"),
            GameEvent::AttackDeclared { .. } => Some("attack"),
            GameEvent::TurnEnded { .. } => Some("end"),
            _ => None,
        })
        .take(5)
        .collect();
    assert_eq!(kinds, ["start", "counter", "start", "counter", "attack"]);
    assert!(
        fought
            .boards
            .iter()
            .all(|state| state.turn == fought.boards[0].turn)
    );
}

#[test]
fn r9249020_no_hero_dies_and_nothing_draws_or_fatigues() {
    let mut sick = side(vec![printed(VIRUS, 1), printed(SHEEOPLE, 3)]);
    sick.health = Some(1);
    let fought = watch(&input("hero", sick, side(vec![unit(3, 4, 40, &[])])));
    assert_eq!(fought.result.winner, Winner::P2);
    assert!(fought.boards.iter().all(|state| {
        state.result.is_none() && state.players.p1.hero.health == 1 && state.players.p1.fatigue_count == 0
    }));
    assert!(!fought.events().any(|event| {
        matches!(
            event,
            GameEvent::GameOver { .. }
                | GameEvent::Fatigue { .. }
                | GameEvent::Drawn { .. }
                | GameEvent::DrawLimited { .. }
        )
    }));
}

#[test]
fn r9249023_units_that_cannot_attack_stand_off() {
    let still = || side(vec![unit(3, 0, 1, &[])]);
    let result = run_combat(&input("still", still(), still())).expect("a fight");
    assert_eq!(
        (result.winner, result.end, result.attacks),
        (Winner::Draw, CombatEnd::Standoff, 0)
    );
}

#[test]
fn r9264005_attacks_that_change_nothing_end_a_fight_and_one_that_hurts_starts_the_count_again() {
    let rock = || side(vec![printed(ROCK, 3)]);
    let result = run_combat(&input("rock", rock(), rock())).expect("a fight");
    assert_eq!(
        (result.winner, result.end, result.attacks),
        (Winner::Draw, CombatEnd::Standoff, 1 + BG_QUIET_ATTACKS)
    );
    // A point of damage an attack is slow, and still a fight.
    let wall = || side(vec![unit(3, 1, 999, &[])]);
    let result = run_combat(&input("wall", wall(), wall())).expect("a fight");
    assert_eq!(
        (result.winner, result.end, result.attacks),
        (Winner::Draw, CombatEnd::AttackCap, BG_ATTACK_CAP)
    );
}

#[test]
fn r9264002_fewer_than_three_pieces_launch_nothing_unless_the_ship_was_there_before() {
    let foe = || side(vec![unit(3, 99, 999, &[])]);
    let fallen = |count, held: usize| {
        let mut fleet = side((1..=count).map(|lane| piece(lane, 2, 4)).collect());
        fleet.starship = vec![kept(TUG); held];
        watch(&input("least", fleet, foe())).launches(PlayerId::P1)
    };
    assert_eq!([fallen(1, 0), fallen(2, 0), fallen(3, 0)], [0, 0, 1]);
    assert_eq!([fallen(0, 1), fallen(1, 1)], [1, 1]);
}

#[test]
fn r9249023_units_frozen_again_on_every_thaw_reach_the_cap_too() {
    let still = || side(vec![unit(2, 1, 9, &[]), unit(4, 1, 9, &[])]);
    let mut steps = 0;
    // No card freezes a Unit as it thaws, so the watcher does.
    let result = fight_out(&input("refrozen", still(), still()), &mut |state| {
        steps += 1;
        for card in ["c1", "c2", "c3", "c4"] {
            find_instance_mut(state, card).expect("a Unit").frozen = Some(1);
        }
    })
    .map(|(result, _)| result)
    .expect("a fight");
    assert_eq!(
        (result.winner, result.end, result.attacks),
        (Winner::Draw, CombatEnd::AttackCap, 0)
    );
    // The board and each side's start of combat, then the thaws.
    assert_eq!(steps, 3 + BG_ATTACK_CAP);
}

/// A Unit that cannot attack or die and burns again whenever it is burned: the watcher's doing, as no card says so.
#[test]
fn r9254008_a_fight_that_only_burns_ends_as_the_attack_cap_does() {
    // What a perk does counts too, so the steps are as many with them.
    let perks = [
        WarbandPerk::StartDamage { n: 1 },
        WarbandPerk::StartDamage { n: 2 },
    ];
    let still = || with_perks(side(vec![unit(3, 0, 9, &[])]), &perks);
    let mut steps = 0;
    let result = fight_out(&input("alight", still(), still()), &mut |state| {
        steps += 1;
        assert!(steps <= 2 * BG_OTHER_STEP_CAP, "it never ends");
        for card in ["c1", "c2"] {
            let unit = find_instance_mut(state, card).expect("a Unit");
            unit.damage = 0;
            unit.counters.burn = Some(1);
        }
    })
    .map(|(result, _)| result)
    .expect("a fight");
    assert_eq!(
        (result.winner, result.end, result.attacks),
        (Winner::Draw, CombatEnd::AttackCap, 0)
    );
    // The board as it is made, then every step there may be, each side's start of combat among them.
    assert_eq!(steps, 1 + BG_OTHER_STEP_CAP);
    assert_eq!(result.others, BG_OTHER_STEP_CAP - 2);
}

/// The Spells a side opens with count as well.
#[test]
fn r9254008_a_warband_casts_no_more_opening_spells_than_the_cap() {
    let coins = WarbandCast {
        card: "battlegrounds-059".into(),
        radiant: false,
    };
    let mut ours = side(vec![unit(3, 0, 9, &[])]);
    ours.opening = vec![coins; BG_OTHER_STEP_CAP + 5];
    let fought = watch(&input("many", ours, side(vec![unit(3, 0, 9, &[])])));
    assert_eq!(fought.result.end, CombatEnd::AttackCap);
    // Both starts of combat are told, whatever came before them.
    assert!(fought.steps.len() <= BG_OTHER_STEP_CAP + 3);
}

#[test]
fn r9249020_growth_from_earlier_rounds_is_carried_in() {
    let mut grown = printed(BOOK_WORM, 4);
    grown.radiant = true;
    grown.buffs = Some(AttackHealth { attack: 5, health: 6 });
    grown.keywords = vec![Keyword::Taunt];
    grown.memory.insert("kills".to_string(), serde_json::json!(3));
    let fought = watch(&input("grown", side(vec![grown]), Warband::default()));
    let board = &fought.boards[0];
    let card = &jackioh_engine::skirmish::fighters_of(board, PlayerId::P1)[0];
    let view = jackioh_engine::layers::unit_view(board, card);
    let face = registered_catalog()[BOOK_WORM].radiant.clone();
    assert_eq!(Some(view.attack), face.attack.map(|attack| attack + 5));
    assert_eq!(Some(view.max_health), face.health.map(|health| health + 6));
    assert!(view.keywords.contains(&Keyword::Taunt));
    assert_eq!(card.memory["kills"], 3);
}

#[test]
fn r9249022_a_lone_unit_out_of_reach_is_attacked_and_can_lose() {
    for card in [STRATOS, J15] {
        let ground = || side(vec![unit(2, 2, 40, &[]), unit(4, 2, 40, &[])]);
        let fought = watch(&input("reach", side(vec![printed(card, 3)]), ground()));
        assert_eq!(fought.result.winner, Winner::P2, "{card}");
        let on_it = fought
            .attacks()
            .into_iter()
            .find(|(_, to)| *to == (PlayerId::P1, 3));
        assert!(on_it.is_some(), "{card} is attacked");
    }
}

#[test]
fn r9249022_a_unit_out_of_reach_is_attacked_after_its_friends_in_reach() {
    for card in [STRATOS, J15] {
        let guarded = side(vec![printed(card, 1), unit(3, 0, 5, &[]), unit(5, 0, 5, &[])]);
        let fought = watch(&input("friend", guarded, side(vec![unit(3, 1, 300, &[])])));
        let hit: Vec<i32> = fought
            .attacks()
            .into_iter()
            .filter(|(_, (player, _))| *player == PlayerId::P1)
            .map(|(_, (_, lane))| lane)
            .collect();
        let friends = hit.iter().take_while(|lane| **lane != 1).count();
        assert_eq!(friends, 10, "{card}: five hits of 1 on each 0/5 first");
        assert!(hit[friends..].iter().all(|lane| *lane == 1), "{card}");
        assert_eq!(fought.result.winner, Winner::P2, "{card}");
    }
}

#[test]
fn r9249023_a_dormant_unit_does_not_keep_its_side_standing() {
    let fought = watch(&input(
        "dormant",
        side(vec![printed(PALTRY, 3)]),
        side(vec![unit(3, 1, 9, &[])]),
    ));
    assert_eq!((fought.result.winner, fought.result.attacks), (Winner::P2, 1));
    let last = fought.boards.last().expect("a board");
    let dormant = every_instance(last)
        .any(|card| card.controller == PlayerId::P1 && jackioh_engine::slumber::is_slumbering(card));
    assert!(dormant, "its Death's Unit lies Dormant on the field");
}

#[test]
fn a_warband_the_board_cannot_hold_is_refused() {
    let refused = |units: Vec<WarbandUnit>, backrow: &[&str]| {
        run_combat(&input("bad", behind(units, backrow), Warband::default())).expect_err("refused")
    };
    assert!(refused(vec![printed("no-such-card", 1)], &[]).contains("no-such-card"));
    assert!(refused(vec![unit(1, 1, 1, &[]), unit(1, 1, 1, &[])], &[]).contains("lane 1"));
    assert!(refused(vec![unit(6, 1, 1, &[])], &[]).contains("lane 6"));
    assert!(refused(vec![printed(WEAPONS, 1)], &[]).contains("the unit zones hold Units only"));
    assert!(refused(Vec::new(), &[VANILLA]).contains("the backrow holds"));
}

#[test]
fn a_replay_hides_the_other_sides_traps_and_its_views_share_a_window() {
    let given = input(
        "replay",
        side(vec![unit(2, 3, 9, &[]), unit(4, 1, 1, &[])]),
        behind(vec![unit(3, 1, 5, &[])], &[AMULET, FALSE_POSITIVE]),
    );
    let fought = watch(&given);
    for seat in [PlayerId::P1, PlayerId::P2] {
        let replay = replay_combat(&given, seat).expect("a fight");
        assert_eq!(replay.result, fought.result);
        assert_eq!(replay.steps.len(), fought.steps.len());
        let opening = serde_json::to_string(&replay.steps[0].view).expect("JSON");
        assert_eq!(opening.contains(FALSE_POSITIVE), seat == PlayerId::P2);
        for (at, pair) in replay.steps.windows(2).enumerate() {
            assert_eq!(pair[1].step, at + 1);
            let kept = fought.steps[at].len();
            let new = fought.steps[at + 1].len();
            assert!(new > 0 && pair[1].view.events.len() <= kept + new);
            assert!(pair[1].view.events.len() >= new);
        }
    }
}

/// A Unit that makes one attack again and again fills view after view with the same events.
#[test]
fn r9261000_a_replay_counts_each_steps_own_events() {
    let given = input(
        "again",
        side(vec![unit(1, 1, 9, &[])]),
        behind(vec![unit(1, 0, 9, &[])], &[]),
    );
    let fought = watch(&given);
    assert_eq!(fought.result.attacks, 9);
    for seat in [PlayerId::P1, PlayerId::P2] {
        let replay = replay_combat(&given, seat).expect("a fight");
        let own: Vec<usize> = fought.steps.iter().map(Vec::len).collect();
        assert_eq!(replay.fresh, own);
        let mut attacks = 0;
        let mut same = 0;
        for (at, step) in replay.steps.iter().enumerate() {
            let events = &step.view.events;
            let newest = &events[events.len() - replay.fresh[at]..];
            assert_eq!(newest, fought.steps[at].as_slice());
            attacks += newest
                .iter()
                .filter(|event| matches!(event, GameEvent::AttackDeclared { .. }))
                .count();
            same += usize::from(at > 0 && *events == replay.steps[at - 1].view.events);
        }
        assert_eq!(attacks, fought.result.attacks);
        assert!(same > 0, "some views read alike");
    }
}

/// The client draws nothing but these views, though the fight's input names every Trap.
#[test]
fn r9261000_a_face_down_trap_is_named_in_no_view_before_it_springs() {
    let given = input(
        "sprung",
        side(vec![unit(1, 1, 9, &[]), unit(2, 3, 9, &[])]),
        behind(vec![unit(3, 0, 9, &[])], &[EXPLOSIVE_TRAP, FALSE_POSITIVE]),
    );
    let sprung = watch(&given)
        .steps
        .iter()
        .position(|events| {
            events
                .iter()
                .any(|event| matches!(event, GameEvent::TrapFired { .. }))
        })
        .expect("one springs");
    assert!(sprung > 0);
    let replay = replay_combat(&given, PlayerId::P1).expect("a fight");
    assert!(replay.steps.len() > sprung + 1, "it goes on afterwards");
    let names = |card: &str| [card.to_string(), registered_catalog()[card].name.clone()];
    for (at, step) in replay.steps.iter().enumerate() {
        let view = serde_json::to_string(&step.view).expect("JSON");
        for name in names(EXPLOSIVE_TRAP) {
            assert!(
                !view.contains(&name),
                "step {at} names {name}, which never springs"
            );
        }
        for name in names(FALSE_POSITIVE) {
            assert!(
                at >= sprung || !view.contains(&name),
                "step {at} names {name} early"
            );
        }
        assert!(
            at != sprung || view.contains(FALSE_POSITIVE),
            "it is shown as it springs"
        );
    }
}

/// The keywords `IDLE_KEYWORDS` names are on real cards here, and one Unit has attacked by the second step.
#[test]
fn r10317000_a_fights_boards_show_nothing_of_the_card_game_alone() {
    let idle = |view: &UnitView| {
        view.keywords.iter().any(|keyword| is_unused(keyword.kind()))
            || view.brittle.is_some()
            || view.activations.is_some()
            || view.attack_reason.is_some()
            || view.switch_reason.is_some()
            || !view.can_act
    };
    let carriers: Vec<&CardDef> = pools()
        .0
        .into_iter()
        .filter(|def| def.base.keywords.iter().any(|keyword| is_unused(keyword.kind())))
        .collect();
    assert!(carriers.len() > 2, "cards with such a keyword");
    for def in carriers {
        let ours = side(vec![printed(&def.id, 1), unit(4, 1, 9, &[]), unit(5, 1, 9, &[])]);
        let theirs = behind(vec![unit(3, 1, 9, &[])], &[FALSE_POSITIVE]);
        for seat in PLAYER_IDS {
            let replay = replay_combat(&input("shown", ours.clone(), theirs.clone()), seat).expect("a fight");
            for step in &replay.steps {
                for side in [&step.view.you, &step.view.opponent] {
                    assert!(
                        !side.units.iter().flatten().any(idle),
                        "{} at {}",
                        def.name,
                        step.step
                    );
                    for card in side.backrow.iter().flatten() {
                        match card {
                            BackrowView::FaceDown(back) => assert_eq!(back.cost, None),
                            BackrowView::Public(card) => assert!(!card.unit.as_ref().is_some_and(idle)),
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn r10354001_no_hero_of_a_fight_wears_jade_counters() {
    let glyph = "felinorsvshumans-084";
    let replay = replay_combat(
        &input(
            "jade",
            side(vec![printed(glyph, 1)]),
            side(vec![unit(1, 9, 90, &[])]),
        ),
        PlayerId::P1,
    )
    .expect("a fight");
    let mut given = 0;
    for step in &replay.steps {
        let events = step.view.events.iter();
        given += events
            .filter(|event| matches!(event, GameEvent::JadeChanged { .. }))
            .count();
        assert_eq!((step.view.you.jade, step.view.opponent.jade), (None, None));
    }
    assert!(given > 0, "its Death gives some");
}

/// Only the step that launches it says the name; the one it falls in has it on no board.
#[test]
fn r10317000_a_starship_that_fell_is_still_known_by_the_name_it_launched_under() {
    let tug = "battlegrounds-042";
    let ours = side((1..=3).map(|lane| printed(tug, lane)).collect());
    let theirs = side(vec![unit(1, 9, 90, &[])]);
    let replay = replay_combat(&input("ship", ours, theirs), PlayerId::P1).expect("a fight");
    let name = replay
        .steps
        .iter()
        .flat_map(|step| &step.view.events)
        .find_map(|event| match event {
            GameEvent::StarshipLaunched { name, .. } => Some(name.clone()),
            _ => None,
        })
        .expect("it launches");
    let fell = replay
        .steps
        .iter()
        .find_map(|step| {
            step.view.events.iter().find_map(|event| match event {
                GameEvent::Destroyed { def_id, .. } if def_id.contains("dormant-starship") => {
                    Some(step.view.defs.as_ref()?.get(def_id)?.name.clone())
                }
                _ => None,
            })
        })
        .expect("it falls");
    assert_eq!(fell, name);
}

#[test]
fn r9249020_a_combat_is_a_function_of_its_input_sent_as_json_too() {
    let (units, backrow) = pools();
    let mut hashes = BTreeSet::new();
    for seed in 0..DRAW_SEEDS {
        let given = fitted(dealt(seed, &units, &backrow));
        let once = run_combat(&given).expect("a fight");
        assert_eq!(run_combat(&given).expect("a fight"), once);
        let sent = serde_json::to_string(&given).expect("JSON");
        let read: CombatInput = serde_json::from_str(&sent).expect("the same input");
        assert_eq!(replay_combat(&read, PlayerId::P2).expect("a fight").result, once);
        hashes.insert(once.hash);
    }
    assert_eq!(hashes.len(), DRAW_SEEDS, "each seed its own fight");
}

/// Every shipping Unit, and every shipping Trap, Field Trap and Field Spell, tokens included.
fn pools() -> (Vec<&'static CardDef>, Vec<&'static CardDef>) {
    jackioh_cards::register_all();
    registered_catalog()
        .values()
        .filter(|def| set_is_open(def.set) && def.type_ != CardType::Spell)
        .partition(|def| def.type_ == CardType::Unit)
}

fn dealt(seed: usize, units: &[&CardDef], backrow: &[&CardDef]) -> CombatInput {
    let mut rng = Rng::new(&format!("bg-deal-{seed}"), 0);
    let mut warband = || {
        let mut draw = |pool: &[&CardDef]| {
            let card = rng.pick(pool).expect("a pool").id.clone();
            (card, rng.int(RADIANT_ONE_IN) == 0)
        };
        Warband {
            units: (1..=LANES)
                .map(|lane| {
                    let (card, radiant) = draw(units);
                    WarbandUnit {
                        card,
                        lane,
                        radiant,
                        ..WarbandUnit::default()
                    }
                })
                .collect(),
            backrow: (1..=LANES)
                .map(|lane| {
                    let (card, radiant) = draw(backrow);
                    WarbandCard {
                        card,
                        lane,
                        radiant,
                        ..WarbandCard::default()
                    }
                })
                .collect(),
            ..Warband::default()
        }
    };
    let (p1, p2) = (warband(), warband());
    input(&format!("bg-{seed}"), p1, p2)
}

/// `input` without what a GIGA or wide card (R3546000, R5865215) leaves no zone for.
fn fitted(mut input: CombatInput) -> CombatInput {
    while let Err(refusal) = run_combat(&input) {
        let (_, lane) = refusal
            .split_once(" lane ")
            .filter(|_| refusal.contains("would not take"))
            .unwrap_or_else(|| panic!("a sweep's board was refused: {refusal}"));
        let lane: i32 = lane[..1].parse().expect("a lane");
        let side = if refusal.starts_with("p1") {
            &mut input.p1
        } else {
            &mut input.p2
        };
        if refusal.contains(&format!(" {} lane", Row::Units.as_str())) {
            side.units.retain(|unit| unit.lane != lane);
        } else {
            side.backrow.retain(|card| card.lane != lane);
        }
    }
    input
}

#[test]
fn random_boards_of_every_shipping_card_always_end() {
    let (units, backrow) = pools();
    let mut decided = 0;
    for seed in 0..SWEEP_SEEDS {
        let given = fitted(dealt(seed, &units, &backrow));
        let mut steps = 0;
        let result = watch_combat(&given, &mut |state| {
            steps += 1;
            assert!(state.result.is_none() && state.pending.is_none(), "seed {seed}");
        })
        .unwrap_or_else(|refusal| panic!("seed {seed}: {refusal}"));
        assert!(result.attacks <= BG_ATTACK_CAP, "seed {seed}");
        assert!(steps >= result.attacks, "seed {seed}");
        assert_ne!(result.end, CombatEnd::Stuck, "seed {seed}");
        let (ours, theirs) = (&result.survivors.p1, &result.survivors.p2);
        match result.winner {
            Winner::P1 => assert!(!ours.is_empty() && theirs.is_empty(), "seed {seed}"),
            Winner::P2 => assert!(ours.is_empty() && !theirs.is_empty(), "seed {seed}"),
            Winner::Draw => assert_eq!(ours.is_empty(), theirs.is_empty(), "seed {seed}"),
        }
        decided += usize::from(result.winner != Winner::Draw);
    }
    assert!(
        decided * 2 > SWEEP_SEEDS,
        "only {decided} of {SWEEP_SEEDS} fights had a winner"
    );
}

/// Battlegrounds #42, Salvage Tug: a 2/3 Starship Piece with no other text in combat.
const TUG: &str = "battlegrounds-042";
/// Battlegrounds #31, Starfleet Commander: a 5/6, "Your Starship launches as soon as it has 3 Starship Pieces."
const COMMANDER: &str = "battlegrounds-031";
/// Stinkyscape++ #37, Splicing Matrix: a Starship Piece, "When launched, summon a copy of its Starship."
const MATRIX: &str = "stinkyscapeplusplus-037";
/// Stinkyscape #74, Paragon-X: a 10/1 that prints Immutable.
const PARAGON: &str = "stinkyscape-074";

fn piece(lane: i32, attack: i32, health: i32) -> WarbandUnit {
    unit(lane, attack, health, &[Keyword::StarshipPiece])
}

fn kept(card: &str) -> StarshipPieceRecord {
    StarshipPieceRecord {
        def_id: card.to_string(),
        ..StarshipPieceRecord::default()
    }
}

impl Watched {
    /// `player`'s Starships on each board, as Attack and Health.
    fn ships(&self, player: PlayerId) -> Vec<Vec<(i32, i32)>> {
        self.boards
            .iter()
            .map(|state| {
                jackioh_engine::skirmish::fighters_of(state, player)
                    .into_iter()
                    .filter(|unit| unit.starship.is_some())
                    .map(|unit| {
                        let view = unit_view(state, unit);
                        (view.attack, view.max_health)
                    })
                    .collect()
            })
            .collect()
    }

    fn launches(&self, player: PlayerId) -> usize {
        self.events()
            .filter(|event| matches!(event, GameEvent::Awakened { instance_id, .. } if self.seat_of(instance_id).0 == player))
            .count()
    }
}

#[test]
fn r9253000_a_starship_launches_when_the_last_unit_dies_and_can_win() {
    let fleet = || side(vec![piece(1, 3, 1), piece(2, 2, 6), piece(3, 2, 4)]);
    let foe = || side(vec![unit(3, 4, 13, &[])]);
    let fought = watch(&input("ship", fleet(), foe()));
    assert_eq!(
        (fought.result.winner, fought.result.end),
        (Winner::P1, CombatEnd::Wiped)
    );
    // Every piece at half the stats it fought with (R9264002), and all of them gone before it.
    let ships = fought.ships(PlayerId::P1);
    let launched = ships
        .iter()
        .position(|ships| !ships.is_empty())
        .expect("it launched");
    assert_eq!(ships[launched], [(4, 6)]);
    assert_eq!(
        jackioh_engine::skirmish::fighters_of(&fought.boards[launched], PlayerId::P1).len(),
        1
    );
    let survivor = &fought.result.survivors.p1[0];
    assert_eq!((survivor.max_health, survivor.from), (6, None));
    // The same Units with no pieces among them lose.
    let mut plain = fleet();
    for unit in &mut plain.units {
        unit.keywords.clear();
    }
    let lost = run_combat(&input("ship", plain, foe())).expect("a fight");
    assert_eq!(lost.winner, Winner::P2);
}

#[test]
fn r9253000_both_sides_launch_and_the_fight_goes_on() {
    let fleet = |health| Warband {
        starship: vec![kept(TUG)],
        ..side(vec![piece(1, 5, health)])
    };
    let fought = watch(&input("both", fleet(3), fleet(4)));
    let first = fought
        .ships(PlayerId::P1)
        .iter()
        .zip(fought.ships(PlayerId::P2))
        .any(|(ours, theirs)| ours == &[(5, 5)] && theirs == [(5, 5)]);
    assert!(first, "both stand at once");
    assert_eq!(
        (fought.launches(PlayerId::P1), fought.launches(PlayerId::P2)),
        (1, 1)
    );
    assert_eq!((fought.result.winner, fought.result.attacks), (Winner::Draw, 2));
}

#[test]
fn r9253000_a_side_with_pieces_and_no_unit_left_has_not_lost() {
    let mut empty = Warband {
        starship: vec![kept(TUG), kept(TUG)],
        ..Warband::default()
    };
    let foe = || side(vec![unit(3, 1, 4, &[])]);
    let fought = watch(&input("held", empty.clone(), foe()));
    assert!(fought.ships(PlayerId::P1).iter().any(|ships| ships == &[(4, 6)]));
    assert_eq!(fought.result.winner, Winner::P1);
    empty.starship.clear();
    let result = run_combat(&input("held", empty, foe())).expect("a fight");
    assert_eq!((result.winner, result.attacks), (Winner::P2, 0));
}

#[test]
fn r9253000_a_side_launches_once_and_later_pieces_fuse_nothing() {
    // The Commander launches three; the Tugs on the board then die and nothing comes of them.
    let mut fleet = side(vec![printed(COMMANDER, 1), printed(TUG, 2), printed(TUG, 3)]);
    fleet.starship = vec![kept(TUG); 3];
    let fought = watch(&input("once", fleet, side(vec![unit(3, 99, 999, &[])])));
    assert_eq!(fought.launches(PlayerId::P1), 1);
    assert!(
        fought
            .ships(PlayerId::P1)
            .iter()
            .all(|ships| ships.is_empty() || ships == &[(6, 9)])
    );
    assert_eq!(fought.result.winner, Winner::P2);
    let last = fought.boards.last().expect("a board");
    let waiting = &last.skirmish.as_ref().expect("a skirmish").starships.p1;
    assert!(waiting.launched && waiting.pieces.is_empty());
}

#[test]
fn r9253000_a_starship_due_launches_between_the_attacks_of_a_windfury() {
    let taunt = |lane| unit(lane, 0, 1, &[Keyword::StarshipPiece, Keyword::Taunt]);
    let mut commander = printed(COMMANDER, 3);
    commander.stats = Some(AttackHealth { attack: 0, health: 9 });
    // The first attack makes the Commander's third piece, or takes a side's last Unit.
    let early = (vec![taunt(1), taunt(2), commander], 2, (4, 7), 3);
    let last = (vec![taunt(1)], 1, (2, 4), 1);
    for (units, waiting, stats, standing) in [early, last] {
        let mut fleet = side(units);
        fleet.starship = vec![kept(TUG); waiting];
        let foe = side(vec![unit(3, 99, 999, &[Keyword::Windfury])]);
        let fought = watch(&input("between", fleet, foe));
        let ships = fought.ships(PlayerId::P1);
        let launched = ships.iter().position(|ships| !ships.is_empty());
        let launched = launched.expect("it launched");
        assert_eq!(ships[launched], [stats]);
        let fighters = jackioh_engine::skirmish::fighters_of(&fought.boards[launched], PlayerId::P1);
        assert_eq!(fighters.len(), standing);
        let declared = |steps: &[Vec<GameEvent>]| {
            let events = steps.iter().flatten();
            events
                .filter(|event| matches!(event, GameEvent::AttackDeclared { .. }))
                .count()
        };
        assert_eq!(declared(&fought.steps[..=launched]), 1);
        // The second attack follows, before the Starship's side has its turn.
        assert_eq!(fought.attacks()[1].0.0, PlayerId::P2);
    }
}

#[test]
fn r9253000_no_piece_takes_a_lane_before_the_launch() {
    let fleet = side(vec![piece(1, 0, 1), piece(2, 0, 1), unit(3, 1, 60, &[])]);
    let fought = watch(&input("lanes", fleet, side(vec![unit(3, 1, 60, &[])])));
    let mut waited = 0;
    for state in &fought.boards {
        let waiting = &state.skirmish.as_ref().expect("a skirmish").starships.p1;
        waited = waited.max(waiting.pieces.len());
        if !waiting.launched {
            assert!(!every_instance(state).any(is_dormant_starship));
        }
    }
    assert_eq!(waited, 2);
}

#[test]
fn r9253000_a_reborn_starship_returns_awake() {
    // Overdrive Module, whose Reborn is printed and so fuses in.
    let mut overdrive = printed("stinkyscape-101", 1);
    overdrive.stats = Some(AttackHealth { attack: 4, health: 2 });
    let mut fleet = side(vec![overdrive]);
    fleet.starship = vec![kept(TUG)];
    let fought = watch(&input("reborn-ship", fleet, side(vec![unit(3, 9, 99, &[])])));
    let ships = fought.ships(PlayerId::P1);
    let stood: usize = ships.iter().filter(|ships| !ships.is_empty()).count();
    assert!(stood >= 2, "launched, and back after its Death: {ships:?}");
    assert_eq!(fought.launches(PlayerId::P1), 1);
}

/// An Indestructible Unit is Immutable of itself (R4353000), in this mode too.
#[test]
fn r9253000_an_immutable_first_piece_refuses_none_after_it() {
    let mut fleet = side(vec![piece(2, 1, 1)]);
    fleet.starship = vec![
        StarshipPieceRecord {
            stats: Some(AttackHealth { attack: 1, health: 1 }),
            ..kept(ROCK)
        },
        kept(TUG),
        kept(TUG),
    ];
    let fought = watch(&input("immutable", fleet, side(vec![unit(3, 99, 999, &[])])));
    let ships = fought.ships(PlayerId::P1);
    assert!(ships.iter().any(|ships| ships == &[(6, 8)]), "{ships:?}");
}

#[test]
fn r9253000_a_copied_starship_has_the_modes_stats() {
    // The Matrix is a 9/7 here, and brings a 5/4 to the Starship and to its copy.
    let mut matrix = printed(MATRIX, 1);
    matrix.stats = Some(AttackHealth { attack: 9, health: 7 });
    let mut fleet = side(vec![matrix]);
    fleet.starship = vec![kept(TUG)];
    let fought = watch(&input("copied", fleet, side(vec![unit(3, 99, 999, &[])])));
    let ships = fought.ships(PlayerId::P1);
    assert!(ships.iter().any(|ships| ships == &[(7, 7); 2]), "{ships:?}");
}

#[test]
fn r9253000_the_same_seed_fights_the_same_twice() {
    for seed in 0..DRAW_SEEDS {
        let fleet = || {
            let mut fleet = side(vec![piece(1, 3, 2), printed(COMMANDER, 2), piece(4, 2, 5)]);
            fleet.starship = vec![kept(TUG)];
            fleet
        };
        let given = input(&format!("twice-{seed}"), fleet(), fleet());
        let result = run_combat(&given).expect("a fight");
        assert_eq!(run_combat(&given).expect("a fight"), result);
        let text = serde_json::to_string(&given).expect("it is JSON");
        let read: CombatInput = serde_json::from_str(&text).expect("and back");
        assert_eq!(read, given);
        assert_eq!(run_combat(&read).expect("a fight").hash, result.hash);
    }
}

/// Battlegrounds #38, Blackclaw: "Damage Burns."
const BLACKCLAW: &str = "battlegrounds-038";

#[test]
fn r9253001_burn_ticks_once_after_its_sides_turn() {
    let mut claw = printed(BLACKCLAW, 1);
    claw.stats = Some(AttackHealth {
        attack: 5,
        health: 30,
    });
    // The larger side opens: a foe hits, Blackclaw burns it.
    let foes = side(vec![unit(1, 1, 900, &[]), unit(2, 1, 900, &[])]);
    let fought = watch(&input("burn", side(vec![claw]), foes));
    let burns: Vec<(usize, i32)> = fought
        .steps
        .iter()
        .enumerate()
        .flat_map(|(at, step)| {
            step.iter().filter_map(move |event| match event {
                GameEvent::Damage {
                    amount,
                    via: Some(KeywordKind::Burn),
                    ..
                } => Some((at, *amount)),
                _ => None,
            })
        })
        .collect();
    assert!(burns.len() > 3, "{burns:?}");
    let owner = |event: &GameEvent| match event {
        GameEvent::AttackDeclared { attacker_id, .. } => Some(fought.seat_of(attacker_id).0),
        _ => None,
    };
    for (at, _) in &burns {
        let before = fought.steps[at - 1].iter().find_map(owner);
        assert_eq!(
            before,
            Some(PlayerId::P2),
            "right after its own side's attack, never the other's"
        );
        assert!(fought.steps[*at].iter().find_map(owner).is_none());
    }
    // One step a turn, however many of its Units burn.
    let theirs = fought
        .steps
        .iter()
        .filter(|step| step.iter().find_map(owner) == Some(PlayerId::P2))
        .count();
    let ticked: BTreeSet<usize> = burns.iter().map(|(at, _)| *at).collect();
    assert!(ticked.len() <= theirs);
}

#[test]
fn r9253002_a_reborn_unit_returns_with_its_entrys_attack() {
    // Vanilla prints 4/4: the entry says 7/3, its Radiant face twice that.
    for (radiant, attack) in [(false, 7), (true, 14)] {
        let mut back = printed(VANILLA, 3);
        back.radiant = radiant;
        back.keywords = vec![Keyword::Reborn];
        let mut given = input("entry", side(vec![back]), side(vec![unit(3, 99, 999, &[])]));
        let content = super::content::bg_content();
        let mut entry = content.units["bg-boulder-fist-ogre"].clone();
        (entry.attack, entry.health) = (7, 3);
        given.numbers = [(VANILLA.to_string(), entry.numbers())].into();
        let fought = watch(&given);
        let returned = fought.boards.iter().find_map(|state| {
            let units = jackioh_engine::skirmish::fighters_of(state, PlayerId::P1);
            let view = unit_view(state, units.first()?);
            (view.health == 1).then_some(view.attack)
        });
        assert_eq!(returned, Some(attack));
        assert_eq!(fought.result.attacks, 2);
    }
}

/// Battlegrounds #59, Freeze Ray: "Freeze the enemy Unit with the highest Attack and the Units adjacent to it."
const FREEZE_RAY: &str = "battlegrounds-059";
/// Battlegrounds #60, Hit Job: "Destroy a random enemy Unit."
const HIT_JOB: &str = "battlegrounds-060";
/// Core #58, Rush Token Farm: "Start of combat: Summon a Rush Token."
const RUSH_FARM: &str = "core-058";

fn opens(warband: Warband, spells: &[&str]) -> Warband {
    let casts = spells.iter().map(|card| WarbandCast {
        card: (*card).into(),
        radiant: false,
    });
    Warband {
        opening: casts.collect(),
        ..warband
    }
}

#[test]
fn r9254000_openings_are_cast_before_the_first_attack_first_side_first() {
    let ours = || opens(side(vec![unit(1, 1, 9, &[])]), &[HIT_JOB, FREEZE_RAY]);
    let theirs = || {
        let units = vec![unit(1, 2, 9, &[]), unit(2, 3, 9, &[]), unit(4, 1, 9, &[])];
        opens(behind(units, &[RUSH_FARM]), &[FREEZE_RAY])
    };
    let fought = watch(&input("openings", ours(), theirs()));
    let place = |wanted: &dyn Fn(&GameEvent) -> bool| {
        let has = |events: &Vec<GameEvent>| events.iter().any(wanted);
        fought.steps.iter().position(has).expect("it happens")
    };
    let cast = |player: PlayerId, card: &str| {
        place(
            &|event| matches!(event, GameEvent::CardPlayed { player: by, def_id, .. } if *by == player && def_id == card),
        )
    };
    let summoned = place(&|event| matches!(event, GameEvent::Summoned { .. }));
    let attack = place(&|event| matches!(event, GameEvent::AttackDeclared { .. }));
    // p2 has more Units, so it is first: its Spell, its start of combat, then p1's Spells in their order.
    let order = [
        cast(PlayerId::P2, FREEZE_RAY),
        summoned,
        cast(PlayerId::P1, HIT_JOB),
        cast(PlayerId::P1, FREEZE_RAY),
        attack,
    ];
    assert!(order.is_sorted_by(|one, next| one < next), "{order:?}");
    let refused = watch_combat(
        &input("openings", opens(ours(), &[VANILLA]), theirs()),
        &mut |_| {},
    );
    assert_eq!(refused.map(|_| ()), Err(format!("no Spell is {VANILLA}")));
    // Either seat reads both sides' Spells, each as it is cast.
    for seat in [PlayerId::P1, PlayerId::P2] {
        let replay = replay_combat(&input("openings", ours(), theirs()), seat).expect("a fight");
        let first = serde_json::to_string(&replay.steps[0].view).expect("JSON");
        assert!(!first.contains(HIT_JOB) && !first.contains(FREEZE_RAY));
        let view = serde_json::to_string(&replay.steps[order[2]].view).expect("JSON");
        assert!(view.contains(HIT_JOB));
    }
}

/// The mode's own entries, whose cards no other set's sweep deals: every Unit, backrow card and opening Spell.
#[test]
fn random_boards_of_the_modes_own_entries_always_end() {
    jackioh_cards::register_all();
    let content = super::content::bg_content();
    let catalog = registered_catalog();
    let units: Vec<&CardDef> = content.units.values().map(|unit| &catalog[&unit.def]).collect();
    let backrow: Vec<&CardDef> = content.backrow.values().map(|card| &catalog[&card.def]).collect();
    let spells = [FREEZE_RAY, HIT_JOB, "core-062"];
    let mut sprung = BTreeSet::new();
    for seed in 0..SWEEP_SEEDS {
        let mut given = fitted(dealt(seed, &units, &backrow));
        given.numbers = super::fights::numbers_of(&content, [&given.p1, &given.p2]);
        given.p1.opening = opens(Warband::default(), &spells[..seed % 4]).opening;
        given.p2.opening = opens(Warband::default(), &spells[..seed / 4 % 4]).opening;
        let fought = watch(&given);
        assert!(fought.result.attacks <= BG_ATTACK_CAP, "seed {seed}");
        assert_ne!(fought.result.end, CombatEnd::Stuck, "seed {seed}");
        sprung.extend(fought.events().filter_map(|event| match event {
            GameEvent::TrapFired { def_id, .. } => Some(def_id.clone()),
            _ => None,
        }));
    }
    let traps = backrow.iter().filter(|card| card.type_ == CardType::Trap);
    let quiet: Vec<&str> = traps
        .map(|card| card.id.as_str())
        .filter(|id| !sprung.contains(*id))
        .collect();
    assert!(quiet.is_empty(), "never sprang: {quiet:?}");
}

fn with_perks(mut warband: Warband, perks: &[WarbandPerk]) -> Warband {
    warband.perks = perks.to_vec();
    warband
}

#[test]
fn r9255000_a_perk_runs_after_its_sides_start_and_is_the_same_on_replay() {
    let opening = [WarbandPerk::StartDamage { n: 1 }];
    let foes = || side(vec![unit(1, 3, 6, &[]), unit(3, 3, 6, &[])]);
    // Book Worm places a Plague Counter on itself as its side starts, so its start is seen.
    let watched = watch(&input(
        "perks",
        with_perks(side(vec![printed(BOOK_WORM, 1), unit(3, 3, 3, &[])]), &opening),
        foes(),
    ));
    let first = |seen: fn(&GameEvent) -> bool| {
        let step = watched.steps.iter().position(|step| step.iter().any(seen));
        step.expect("a step with it")
    };
    let started = first(|event| matches!(event, GameEvent::CounterChanged { .. }));
    let hit = first(|event| matches!(event, GameEvent::Damage { .. }));
    let attacked = first(|event| matches!(event, GameEvent::AttackDeclared { .. }));
    assert!(started < hit && hit < attacked, "{started}, {hit}, {attacked}");

    let perks: Vec<WarbandPerk> = opening
        .into_iter()
        .chain([
            WarbandPerk::FallSummon {
                card: "felinorsvshumans-019-1".into(),
                health: 4,
            },
            WarbandPerk::AttackFirst,
            WarbandPerk::FirstStrikes,
            WarbandPerk::AttackAgain,
            WarbandPerk::ResetTrap,
            WarbandPerk::SummonAgain,
            WarbandPerk::DeathAgain { times: 2 },
        ])
        .collect();
    let input = input(
        "every",
        with_perks(
            behind(vec![printed(LAR, 1), unit(3, 3, 3, &[])], &[FALSE_POSITIVE]),
            &perks,
        ),
        with_perks(foes(), &perks),
    );
    let watched = watch(&input);
    let result = watched.result;
    // R9254008: the clock has each of a perk's steps. The first look is the board, and each side has a start.
    assert_eq!(
        watched.steps.len(),
        1 + PLAYER_IDS.len() + result.attacks + result.others
    );
    let sent: CombatInput =
        serde_json::from_str(&serde_json::to_string(&input).expect("json")).expect("the same input");
    assert_eq!(sent, input);
    assert_eq!(run_combat(&sent), Ok(result));
}

/// A recorded combat names each fired perk's step and side, so the client can light the granting augment
/// or hero power. Each perk type has one granter (fights.rs builds warbands from them), so the perk is the
/// source: the test holds each firing to a perk its side's warband brought, on a real replay step.
#[test]
fn perk_firings_name_their_step_and_source() {
    let wall = WarbandPerk::FallSummon {
        card: "felinorsvshumans-019-1".into(),
        health: 4,
    };
    let opening = [WarbandPerk::StartDamage { n: 1 }, wall.clone()];
    let given = input(
        "firings",
        with_perks(side(vec![printed(BOOK_WORM, 1), unit(3, 3, 3, &[])]), &opening),
        side(vec![unit(1, 3, 6, &[]), unit(3, 3, 6, &[])]),
    );
    let replay = replay_combat(&given, PlayerId::P1).expect("a fight");
    for perk in &opening {
        let firing = replay
            .perk_firings
            .iter()
            .find(|firing| firing.side == PlayerId::P1 && firing.perk == *perk)
            .unwrap_or_else(|| panic!("no firing of {perk:?}: {:?}", replay.perk_firings));
        assert!(firing.step < replay.steps.len(), "firing past the last step");
    }
    // AttackFirst decides the opener with no step of its own: it fires on the first look.
    let one = with_perks(side(vec![unit(1, 1, 9, &[])]), &[WarbandPerk::AttackFirst]);
    let two = side(vec![unit(1, 1, 9, &[]), unit(2, 1, 9, &[])]);
    let replay = replay_combat(&input("firings-first", one, two), PlayerId::P1).expect("a fight");
    assert!(
        replay
            .perk_firings
            .iter()
            .any(|firing| firing.side == PlayerId::P1
                && firing.perk == WarbandPerk::AttackFirst
                && firing.step == 0),
        "no opening firing: {:?}",
        replay.perk_firings
    );
    // Nothing spent, nothing recorded.
    let replay = replay_combat(
        &input(
            "firings-none",
            side(vec![unit(3, 4, 4, &[])]),
            side(vec![unit(3, 4, 4, &[])]),
        ),
        PlayerId::P1,
    )
    .expect("a fight");
    assert_eq!(replay.perk_firings, Vec::new());
}

#[test]
fn r9255000_attacking_first_is_one_sides_or_nobodys() {
    let first = |ours: &[WarbandPerk], theirs: &[WarbandPerk]| {
        let one = with_perks(side(vec![unit(1, 1, 9, &[])]), ours);
        let two = with_perks(side(vec![unit(1, 1, 9, &[]), unit(2, 1, 9, &[])]), theirs);
        watch(&input("first", one, two)).attacks()[0].0.0
    };
    let perk = [WarbandPerk::AttackFirst];
    assert_eq!(first(&[], &[]), PlayerId::P2, "the larger side");
    assert_eq!(first(&perk, &[]), PlayerId::P1);
    assert_eq!(first(&perk, &perk), PlayerId::P2);
}

#[test]
fn r9255000_first_strike_is_lent_for_one_attack() {
    let perks = [WarbandPerk::FirstStrikes, WarbandPerk::AttackFirst];
    let ours = with_perks(
        side(vec![
            unit(1, 2, 20, &[]),
            unit(2, 2, 20, &[]),
            unit(3, 2, 20, &[]),
        ]),
        &perks,
    );
    let watched = watch(&input("lent", ours, side(vec![unit(1, 2, 90, &[])])));
    let ids: Vec<String> = jackioh_engine::skirmish::fighters_of(&watched.boards[0], PlayerId::P1)
        .iter()
        .map(|unit| unit.id.clone())
        .collect();
    let mut struck = vec![Vec::new(); 3];
    for (step, board) in watched.steps.iter().zip(&watched.boards) {
        for event in step {
            if let GameEvent::AttackDeclared { attacker_id, .. } = event
                && let Some(at) = ids.iter().position(|id| id == attacker_id)
            {
                let unit = find_instance(board, attacker_id).expect("it stands");
                struck[at].push(unit_view(board, unit).keywords.contains(&Keyword::FirstStrike));
            }
        }
    }
    assert!(struck[0].len() > 1 && struck[0][0] && struck[0][1..].iter().all(|lent| !lent));
    assert!(
        struck[1].iter().all(|lent| !lent),
        "the middle one is at neither end"
    );
    assert!(struck[2][0] && struck[2][1..].iter().all(|lent| !lent));
}

/// xxFreshJack's side: a Starship of one piece waits, and its Unit dies first.
fn shipped(attack: i32, perks: &[WarbandPerk]) -> Warband {
    let mut warband = with_perks(side(vec![unit(1, 1, 1, &[])]), perks);
    let mut hold = kept(TUG);
    hold.stats = Some(AttackHealth { attack, health: 2 });
    warband.starship = vec![hold];
    warband
}

#[test]
fn r9255001_a_starship_launches_once_when_the_last_unit_dies() {
    let ours = shipped(2, &[WarbandPerk::SummonAgain]);
    let watched = watch(&input("ship", ours, side(vec![unit(1, 5, 60, &[])])));
    let standing: Vec<Vec<(i32, i32)>> = watched
        .boards
        .iter()
        .map(|board| {
            let units = jackioh_engine::skirmish::fighters_of(board, PlayerId::P1);
            let views = units.into_iter().map(|unit| unit_view(board, unit));
            views.map(|view| (view.attack, view.health)).collect()
        })
        .collect();
    let mut order: Vec<&Vec<(i32, i32)>> = standing.iter().filter(|units| !units.is_empty()).collect();
    order.dedup();
    assert_eq!(
        order,
        [&vec![(1, 1)], &vec![(2, 2)], &vec![(1, 1)]],
        "the ship, then the first dead"
    );
    assert_eq!(watched.result.winner, Winner::P2);
}

#[test]
fn r9255001_both_sides_last_units_are_answered() {
    let perk = [WarbandPerk::SummonAgain];
    let one = |health| with_perks(side(vec![unit(1, 3, health, &[])]), &perk);
    let watched = watch(&input("both", one(3), one(2)));
    // They kill each other, both return, and kill each other again.
    assert_eq!(watched.attacks().len(), 2);
    assert_eq!(watched.result.winner, Winner::Draw);
}

const US: PlayerId = PlayerId::P1;
const THEM: PlayerId = PlayerId::P2;

impl Watched {
    /// The side and lane of the first `n` attackers.
    fn attackers(&self, n: usize) -> Vec<(PlayerId, i32)> {
        self.attacks().into_iter().map(|(from, _)| from).take(n).collect()
    }
}

fn wall(lane: i32, keywords: &[Keyword]) -> WarbandUnit {
    unit(lane, 1, 90, keywords)
}

/// R9949002: right after the step the first Unit falls in, on its lane, or beside it when its own Death fills that.
#[test]
fn r9949002_the_first_to_fall_leaves_a_unit_in_its_place() {
    let wall = [WarbandPerk::FallSummon {
        card: "felinorsvshumans-019-1".into(),
        health: 9,
    }];
    let stands = |fallen: WarbandUnit| -> Vec<(i32, i32, i32)> {
        let ours = with_perks(side(vec![fallen, unit(5, 0, 90, &[])]), &wall);
        let fought = watch(&input(
            "fall",
            ours,
            side(vec![unit(3, 5, 99, &[Keyword::Cleave])]),
        ));
        let boards = fought.boards.iter().map(|board| {
            let units = jackioh_engine::skirmish::fighters_of(board, US);
            let units = units.into_iter().map(|unit| {
                let view = unit_view(board, unit);
                (
                    slot_of(board, unit).map_or(0, |slot| slot.lane),
                    view.attack,
                    view.health,
                )
            });
            units.collect::<Vec<_>>()
        });
        let walled = |board: &Vec<(i32, i32, i32)>| board.iter().any(|unit| (unit.1, unit.2) == (0, 9));
        boards.into_iter().find(walled).expect("a wall")
    };
    assert_eq!(stands(unit(2, 1, 1, &[]))[0], (2, 0, 9));
    let after_reborn = stands(unit(2, 1, 1, &[Keyword::Reborn]));
    assert_eq!(after_reborn[..2], [(1, 0, 9), (2, 4, 1)]);
}

#[test]
fn r9944000_a_unit_summoned_from_the_catalog_fights_without_them() {
    jackioh_cards::register_all();
    let gone = jackioh_engine::config::SKIRMISH_LACKS;
    let mut seen = BTreeSet::new();
    for card in registered_catalog().values() {
        let prints = |kind: &KeywordKind| jackioh_engine::wire::has_keyword(&card.base.keywords, *kind);
        if card.type_ != CardType::Unit || !gone.iter().any(prints) {
            continue;
        }
        let summon = [WarbandPerk::FallSummon {
            card: card.id.clone(),
            health: 1,
        }];
        let ours = with_perks(side(vec![unit(1, 0, 1, &[])]), &summon);
        let fought = watch(&input("drawn", ours, side(vec![unit(3, 99, 999, &[])])));
        for board in &fought.boards {
            for unit in jackioh_engine::skirmish::fighters_of(board, US) {
                let keywords = unit_view(board, unit).keywords;
                let left = keywords.iter().find(|keyword| gone.contains(&keyword.kind()));
                assert_eq!(left, None, "{}", unit.def_id);
                if unit.def_id == card.id {
                    seen.extend(gone.iter().filter(|kind| prints(kind)).map(|kind| kind.as_str()));
                }
            }
        }
    }
    assert_eq!(seen.len(), gone.len(), "each was on a Unit that stood: {seen:?}");
}

#[test]
fn r9944000_an_aura_reaches_a_unit_that_prints_immutable() {
    let ours = behind(vec![printed(PARAGON, 1)], &[WEAPONS]);
    let fought = watch(&input("reached", ours, side(vec![wall(3, &[])])));
    let board = &fought.boards[0];
    let paragon = jackioh_engine::skirmish::fighters_of(board, US)[0];
    assert_eq!(unit_view(board, paragon).attack, 10 + 1);
}

#[test]
fn r9944001_a_unit_with_charge_attacks_once_before_the_first_turn_and_keeps_its_place() {
    let charger = wall(2, &[Keyword::Charge, Keyword::Windfury]);
    let fought = watch(&input(
        "charge",
        side(vec![wall(1, &[]), charger]),
        side(vec![wall(3, &[])]),
    ));
    let order = [(US, 2), (US, 1), (THEM, 3), (US, 2), (US, 2), (THEM, 3), (US, 1)];
    assert_eq!(fought.attackers(order.len()), order);
    let events: Vec<&GameEvent> = fought.events().collect();
    let attack = |event: &&GameEvent| matches!(event, GameEvent::AttackDeclared { .. });
    let start = |event: &&GameEvent| matches!(event, GameEvent::TurnStarted { .. });
    let first = events.iter().position(attack).expect("it attacked");
    let last_start = events.iter().rposition(start).expect("each side's start");
    assert!(first > last_start, "both starts of combat come before it");
}

#[test]
fn r9944001_a_trap_springs_on_a_charge() {
    let ours = side(vec![wall(1, &[]), wall(2, &[Keyword::Charge])]);
    let fought = watch(&input(
        "sprung",
        ours,
        behind(vec![wall(3, &[])], &[FALSE_POSITIVE]),
    ));
    let sprung = |step: &&Vec<GameEvent>| {
        step.iter()
            .any(|event| matches!(event, GameEvent::TrapFired { .. }))
    };
    let charge = fought.steps.iter().find(sprung).expect("the Trap sprang");
    let declared = charge.iter().find_map(|event| match event {
        GameEvent::AttackDeclared { attacker_id, .. } => Some(fought.seat_of(attacker_id)),
        _ => None,
    });
    assert_eq!(declared, Some((US, 2)));
    assert!(
        charge
            .iter()
            .any(|event| matches!(event, GameEvent::AttackCancelled { .. }))
    );
    assert_eq!(fought.attackers(3), [(US, 2), (US, 1), (THEM, 3)]);
}

#[test]
fn r9944001_a_frozen_unit_loses_its_charge_and_a_reborn_one_has_no_second() {
    let ours = side(vec![wall(1, &[]), wall(2, &[Keyword::Charge])]);
    let mut attackers: Vec<String> = Vec::new();
    let mut frozen = false;
    fight_out(&input("iced", ours, side(vec![wall(3, &[])])), &mut |state| {
        if !std::mem::replace(&mut frozen, true) {
            find_instance_mut(state, "c2").expect("a Unit").frozen = Some(1);
        }
        for event in state.applied.last().into_iter().flat_map(|step| &step.events) {
            if let GameEvent::AttackDeclared { attacker_id, .. } = event {
                attackers.push(attacker_id.clone());
            }
        }
    })
    .expect("a fight");
    assert_eq!(
        attackers[..5],
        ["c1", "c3", "c1", "c3", "c2"],
        "it thaws in its turn"
    );

    let reborn = unit(2, 1, 1, &[Keyword::Charge, Keyword::Reborn]);
    let fought = watch(&input(
        "reborn",
        side(vec![wall(1, &[]), reborn]),
        side(vec![wall(3, &[])]),
    ));
    assert_eq!(fought.attackers(3), [(US, 2), (US, 1), (THEM, 3)]);
}

#[test]
fn r9944001_a_charge_is_the_first_attack_a_perk_waits_for() {
    let perks = [WarbandPerk::AttackAgain, WarbandPerk::FirstStrikes];
    let ours = with_perks(side(vec![wall(1, &[]), wall(2, &[Keyword::Charge])]), &perks);
    let fought = watch(&input("perked", ours, side(vec![wall(3, &[])])));
    assert_eq!(fought.attackers(4), [(US, 2), (US, 2), (US, 1), (THEM, 3)]);
    let lent = fought.events().find(|event| {
        matches!(
            event,
            GameEvent::KeywordGranted { .. } | GameEvent::AttackDeclared { .. }
        )
    });
    assert!(
        matches!(lent, Some(GameEvent::KeywordGranted { instance_id, .. }) if fought.seat_of(instance_id) == (US, 2)),
        "{lent:?}"
    );
}

#[test]
fn r9944002_the_side_that_attacks_first_charges_first_in_lane_order() {
    let two = |lanes: [i32; 2]| side(lanes.map(|lane| wall(lane, &[Keyword::Charge])).to_vec());
    let first = |warband| with_perks(warband, &[WarbandPerk::AttackFirst]);
    let ours = watch(&input("ours", first(two([2, 3])), two([1, 4])));
    assert_eq!(
        ours.attackers(5),
        [(US, 2), (US, 3), (THEM, 1), (THEM, 4), (US, 2)]
    );
    let theirs = watch(&input("theirs", two([2, 3]), first(two([1, 4]))));
    assert_eq!(
        theirs.attackers(5),
        [(THEM, 1), (THEM, 4), (US, 2), (US, 3), (THEM, 1)]
    );
}

#[test]
fn r9944002_a_unit_with_charge_summoned_in_the_fight_attacks_before_the_next_turn() {
    let ours = || side(vec![printed(LAR, 2), wall(4, &[])]);
    let order = |charges: bool| {
        let mut attackers: Vec<String> = Vec::new();
        // No Death on this board summons a Unit with Charge, so the watcher gives it.
        fight_out(&input("late", ours(), side(vec![wall(3, &[])])), &mut |state| {
            for event in state.applied.last().into_iter().flat_map(|step| &step.events) {
                if let GameEvent::AttackDeclared { attacker_id, .. } = event {
                    let card = every_instance(state).find(|card| card.id == *attacker_id);
                    attackers.push(card.map_or("gone".into(), |card| card.def_id.clone()));
                }
            }
            let fresh = every_instance(state).find(|card| card.def_id == PING).cloned();
            if let Some(ping) = fresh.filter(|ping| charges && ping.granted_keywords.is_empty()) {
                let ping = find_instance_mut(state, &ping.id).expect("it stands");
                ping.granted_keywords.push(Keyword::Charge);
            }
        })
        .expect("a fight");
        attackers.truncate(4);
        attackers
    };
    assert_eq!(order(true), [LAR, PING, VANILLA, VANILLA]);
    assert_eq!(order(false)[1], VANILLA);
}
