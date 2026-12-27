//! `combat` on the real catalog, and a sweep of random boards of every shipping Unit and backrow card.

use std::collections::BTreeSet;

use jackioh_engine::catalog::{registered_catalog, set_is_open};
use jackioh_engine::rng::Rng;
use jackioh_engine::state::{GameState, every_instance, find_instance, find_instance_mut};
use jackioh_engine::wire::{AttackHealth, CardDef, CardType, GameEvent, Keyword, PlayerId, Row, Winner};

use super::combat::*;
use crate::config::BG_ATTACK_CAP;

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
/// Vainglorious #125, Blackfeather: a 1/6 Evasive.
const BLACKFEATHER: &str = "vainglorious-125";
/// Classic+ #51, Jlockeed's J15 Fighter: Flying, Ranged, Evasive.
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
fn r9249023_units_that_cannot_attack_stand_off_and_units_that_cannot_die_reach_the_cap() {
    let still = || side(vec![unit(3, 0, 1, &[])]);
    let result = run_combat(&input("still", still(), still())).expect("a fight");
    assert_eq!(
        (result.winner, result.end, result.attacks),
        (Winner::Draw, CombatEnd::Standoff, 0)
    );
    let rock = || side(vec![printed(ROCK, 3)]);
    let result = run_combat(&input("rock", rock(), rock())).expect("a fight");
    assert_eq!(
        (result.winner, result.end, result.attacks),
        (Winner::Draw, CombatEnd::AttackCap, BG_ATTACK_CAP)
    );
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
    .expect("a fight");
    assert_eq!(
        (result.winner, result.end, result.attacks),
        (Winner::Draw, CombatEnd::AttackCap, 0)
    );
    // The board and each side's start of combat, then the thaws.
    assert_eq!(steps, 3 + BG_ATTACK_CAP);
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
    for card in [STRATOS, BLACKFEATHER, J15] {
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
    for card in [STRATOS, BLACKFEATHER, J15] {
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
                    WarbandCard { card, lane, radiant }
                })
                .collect(),
            health: None,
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
