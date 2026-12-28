//! BG5 in combat: each Trap where it springs and where it does not, each field card on both faces, and what a
//! replay names.

use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::layers::unit_view;
use jackioh_engine::skirmish::fighters_of;
use jackioh_engine::state::GameState;
use jackioh_engine::wire::{AttackHealth, GameEvent, Keyword, PlayerId, Winner};

use super::combat::*;
use super::content::{BgBackrow, BgBackrowKind, BgContent, bg_content};
use super::testing::Lobby;
use super::{BgAction, BgOutcome};

/// Core #8, Mr. Vanilla, whose stats each stage sets.
const VANILLA: &str = "core-008";
/// Battlegrounds #42, Salvage Tug: a Starship Piece with no other text in combat.
const TUG: &str = "battlegrounds-042";
/// Classic+ #76, Brother Lar: "Death: Summon a Brother Ping."
const LAR: &str = "classicplus-076";
/// Core #58, Rush Token Farm: "Start of combat: Summon a Rush Token."
const RUSH_FARM: &str = "core-058";

/// A side's Units as `(attack, health)`, from the first lane.
type Bodies = &'static [(i32, i32)];

fn bodies(card: &str, stats: &[(i32, i32)], keywords: &[Keyword]) -> Vec<WarbandUnit> {
    (1..)
        .zip(stats)
        .map(|(lane, (attack, health))| WarbandUnit {
            card: card.into(),
            lane,
            stats: Some(AttackHealth {
                attack: *attack,
                health: *health,
            }),
            keywords: keywords.to_vec(),
            ..WarbandUnit::default()
        })
        .collect()
}

fn units(stats: Bodies) -> Vec<WarbandUnit> {
    bodies(VANILLA, stats, &[])
}

/// p1's `card` behind `mine`, against `theirs`.
fn behind(card: &str, radiant: bool, mine: Vec<WarbandUnit>, theirs: Vec<WarbandUnit>) -> CombatInput {
    let set = WarbandCard {
        card: card.into(),
        lane: 1,
        radiant,
    };
    CombatInput {
        seed: format!("backrow {card}"),
        p1: Warband {
            units: mine,
            backrow: vec![set],
            ..Warband::default()
        },
        p2: Warband {
            units: theirs,
            ..Warband::default()
        },
        ..CombatInput::default()
    }
}

struct Fought {
    result: CombatResult,
    steps: Vec<Vec<GameEvent>>,
    /// Whether a card in p1's backrow is revealed, after each step.
    shown: Vec<bool>,
    last: GameState,
}

fn fight(input: &CombatInput) -> Fought {
    jackioh_cards::register_all();
    let mut steps = Vec::new();
    let mut shown = Vec::new();
    let mut last = None;
    let result = watch_combat(input, &mut |state| {
        steps.push(
            state
                .applied
                .last()
                .map_or(Vec::new(), |step| step.events.clone()),
        );
        let mut backrow = state.players[PlayerId::P1].backrow.iter().flatten();
        shown.push(backrow.any(|card| card.revealed == Some(true)));
        last = Some(state.clone());
    })
    .expect("the warbands fit the board");
    Fought {
        result,
        steps,
        shown,
        last: last.expect("a board"),
    }
}

impl Fought {
    /// The step in which `card` springs or, if a Field Trap reveals itself, is revealed.
    fn sprung(&self, card: &str) -> Option<usize> {
        self.steps.iter().zip(&self.shown).position(|(events, shown)| {
            let fires =
                |event: &GameEvent| matches!(event, GameEvent::TrapFired { def_id, .. } if def_id == card);
            *shown || events.iter().any(fires)
        })
    }

    fn times(&self, card: &str) -> usize {
        self.steps
            .iter()
            .flatten()
            .filter(|event| matches!(event, GameEvent::TrapFired { def_id, .. } if def_id == card))
            .count()
    }

    fn arrived(&self, card: &str) -> usize {
        self.steps
            .iter()
            .flatten()
            .filter(|event| matches!(event, GameEvent::Summoned { def_id, .. } if def_id == card))
            .count()
    }

    fn stands(&self, player: PlayerId) -> Vec<(i32, i32)> {
        fighters_of(&self.last, player)
            .into_iter()
            .map(|unit| unit_view(&self.last, unit))
            .map(|view| (view.attack, view.health))
            .collect()
    }
}

/// The boards `(mine, theirs)` a Trap or Field Trap of the mode springs on, and the like boards it does not. An
/// entry with none here fails, so a new one gets its stage.
struct Stage {
    springs: (Vec<WarbandUnit>, Vec<WarbandUnit>),
    waits: Option<(Vec<WarbandUnit>, Vec<WarbandUnit>)>,
}

fn stage(entry: &BgBackrow) -> Stage {
    let staged = |springs, waits| Stage {
        springs,
        waits: Some(waits),
    };
    let plain = |mine, theirs| (units(mine), units(theirs));
    match entry.id.as_str() {
        // An enemy attacks; only its own Unit does.
        "bg-plagiarized-false-positive"
        | "bg-plagiarized-honeypot-protocol"
        | "bg-plagiarized-swarm-shield"
        | "bg-explosive-trap"
        | "bg-sheepish"
        | "bg-aerelret"
        | "bg-motion-sensor" => staged(
            plain(&[(0, 60)], &[(1, 30), (1, 30)]),
            plain(&[(9, 9)], &[(0, 9)]),
        ),
        // The attacker has a neighbour; it stands alone.
        "bg-traitorous-blood" => staged(plain(&[(0, 9)], &[(1, 3), (1, 3)]), plain(&[(0, 9)], &[(1, 9)])),
        // A Unit of its own dies; none does.
        "bg-plagiarized-redundant-copy" | "bg-pocket-peptides" | "bg-shadowstep" => {
            staged(plain(&[(0, 1)], &[(1, 9)]), plain(&[(9, 9)], &[(1, 1)]))
        }
        // One dies beside another; the only one does.
        "bg-unlicensed-experimentation" => {
            staged(plain(&[(0, 1), (0, 1)], &[(1, 9)]), plain(&[(0, 1)], &[(1, 9)]))
        }
        "bg-prepare-for-liftoff" => staged(
            (bodies(TUG, &[(1, 1), (1, 1)], &[]), units(&[(1, 9)])),
            plain(&[(0, 1), (0, 1)], &[(1, 9)]),
        ),
        // Three die; two do, and the third Unit wins.
        "bg-plagiarized-overflow-error" => {
            staged(plain(&[(0, 1), (0, 1), (0, 1)], &[(1, 9)]), two_of_three())
        }
        // The last dies; one stands to the end.
        "bg-groom-shroom" | "bg-doom-shroom" | "bg-my-pawn" | "bg-insurance-fraud" | "bg-final-gambit" => {
            staged(plain(&[(0, 1)], &[(2, 9)]), two_of_three())
        }
        "bg-surprise-audit" => staged(
            plain(&[(1, 9)], &[(5, 5), (2, 5)]),
            plain(&[(9, 9)], &[(1, 1), (0, 1)]),
        ),
        // An enemy arrives; none does.
        "bg-tesla" => staged(
            (units(&[(5, 40)]), bodies(LAR, &[(1, 1)], &[])),
            plain(&[(5, 40)], &[(1, 1)]),
        ),
        // It reveals itself, whatever stands there.
        "bg-siphon-squad" => Stage {
            springs: plain(&[(2, 9)], &[(3, 9)]),
            waits: None,
        },
        id => panic!("{id} has no stage"),
    }
}

/// Two of three die behind their Taunt, and the third outlives the enemy.
fn two_of_three() -> (Vec<WarbandUnit>, Vec<WarbandUnit>) {
    let mut mine = bodies(VANILLA, &[(0, 1), (0, 1), (9, 90)], &[Keyword::Taunt]);
    mine[2].keywords.clear();
    (mine, units(&[(2, 19)]))
}

fn traps(content: &BgContent) -> impl Iterator<Item = &BgBackrow> {
    let cards = content.backrow.values();
    cards.filter(|card| card.kind != BgBackrowKind::FieldSpell)
}

/// BG5: combat plays no cards, so one that waits for a card would never spring.
#[test]
fn bg5_every_trap_and_field_trap_springs_in_its_stage() {
    let content = bg_content();
    for card in traps(&content) {
        for radiant in [false, true] {
            let (mine, theirs) = stage(card).springs;
            let fought = fight(&behind(&card.def, radiant, mine, theirs));
            assert!(fought.sprung(&card.def).is_some(), "{} never sprang", card.id);
            assert_ne!(fought.result.end, CombatEnd::Stuck, "{}", card.id);
        }
    }
}

#[test]
fn bg5_no_trap_springs_without_its_moment() {
    let content = bg_content();
    for card in traps(&content) {
        let Some((mine, theirs)) = stage(card).waits else {
            continue;
        };
        let fought = fight(&behind(&card.def, false, mine, theirs));
        assert_eq!(fought.sprung(&card.def), None, "{} sprang", card.id);
        assert!(fought.result.attacks > 0, "{}: a fight", card.id);
        let set = fought.last.players[PlayerId::P1].backrow.iter().flatten();
        assert_eq!(set.count(), 1, "{} is still set", card.id);
    }
}

/// What each field card's Radiant face does that its base does not, in the same fight.
#[test]
fn bg5_every_field_card_fights_on_its_radiant_face() {
    let content = bg_content();
    let mut fought = 0;
    for card in content
        .backrow
        .values()
        .filter(|card| card.kind != BgBackrowKind::Trap)
    {
        assert_ne!(card.text, card.radiant_text, "{}", card.id);
        if !card.rules.is_empty() || !card.passives.is_empty() {
            let (rules, passives) = (card.radiant_rules.as_ref(), card.radiant_passives.as_ref());
            assert!(
                rules.is_some_and(|rules| *rules != card.rules)
                    || passives.is_some_and(|passives| *passives != card.passives),
                "{}: its rules are the same on both faces",
                card.id
            );
            continue;
        }
        let (mine, theirs) = match card.kind {
            BgBackrowKind::FieldTrap => stage(card).springs,
            // Deaths, damage and attacks that destroy, for every one of them to answer.
            _ => (
                units(&[(3, 9), (2, 1), (2, 1), (2, 1)]),
                units(&[(2, 3), (1, 30), (2, 9), (2, 9)]),
            ),
        };
        let faces =
            [false, true].map(|radiant| fight(&behind(&card.def, radiant, mine.clone(), theirs.clone())));
        assert_ne!(faces[0].result.hash, faces[1].result.hash, "{}", card.id);
        let [base, radiant] = faces.map(|face| face.steps);
        assert_ne!(base, radiant, "{}: one fight on both faces", card.id);
        fought += 1;
    }
    assert!(fought >= 8, "{fought} fought");
}

/// The enemy's client draws these views alone, in the fight and in its replay.
#[test]
fn bg5_no_trap_is_named_to_the_enemy_before_it_springs() {
    let content = bg_content();
    for card in traps(&content) {
        let Stage { springs, waits } = stage(card);
        for (mine, theirs) in [Some(springs), waits].into_iter().flatten() {
            let given = behind(&card.def, false, mine, theirs);
            let sprung = fight(&given).sprung(&card.def).unwrap_or(usize::MAX);
            let replay = replay_combat(&given, PlayerId::P2).expect("a fight");
            let name = &registered_catalog()[&card.def].name;
            for (at, step) in replay.steps.iter().enumerate().take(sprung) {
                let view = serde_json::to_string(&step.view).expect("JSON");
                assert!(
                    !view.contains(&card.def) && !view.contains(name),
                    "step {at} names {}",
                    card.id
                );
            }
        }
    }
}

/// Two enemies arrive and many attacks come, and each combat hides it again.
#[test]
fn r9254001_a_field_trap_springs_once_a_combat_and_is_hidden_again_in_the_next() {
    let content = bg_content();
    let sensor = &content.backrow["bg-motion-sensor"].def;
    let tesla = &content.backrow["bg-tesla"].def;
    let attacks = || behind(sensor, false, units(&[(0, 9)]), units(&[(1, 30), (1, 30)]));
    let arrivals = || {
        behind(
            tesla,
            false,
            units(&[(9, 90)]),
            bodies(LAR, &[(1, 1), (1, 1)], &[]),
        )
    };
    for (card, given) in [(sensor, attacks()), (tesla, arrivals())] {
        let fought = fight(&given);
        assert_eq!(fought.times(card), 1, "{card}");
        let next = replay_combat(&given, PlayerId::P2).expect("a fight");
        let opening = serde_json::to_string(&next.steps[0].view).expect("JSON");
        assert!(!opening.contains(card.as_str()));
    }
    let mut lobby = Lobby::new("sensor", 2);
    lobby.seat_mut(0).gold = 9;
    lobby.seat_mut(0).tier = 2;
    let set = lobby.give(0, "bg-motion-sensor");
    lobby.act(
        0,
        BgAction::Play {
            uid: set,
            lane: Some(1),
            target: None,
        },
    );
    for _ in 0..2 {
        lobby.end();
        let warband = &lobby.seat(0).fielded.as_ref().expect("a warband").warband;
        assert_eq!(warband.backrow.len(), 1, "it is set for every combat");
        lobby.end();
    }
}

#[test]
fn r9254003_shadowstep_and_insurance_fraud_pay_after_the_fight() {
    let mut lobby = Lobby::new("paid", 2);
    lobby.seat_mut(0).health = 40;
    lobby.seat_mut(0).tier = 3;
    lobby.field_strong(1);
    let set = |lobby: &mut Lobby| {
        for (lane, id) in (1..).zip(["bg-shadowstep", "bg-insurance-fraud"]) {
            let uid = lobby.give(0, id);
            lobby.play(0, uid, lane, None);
        }
    };
    set(&mut lobby);
    let grown = lobby.field(0, "bg-spikey-steven", 1);
    lobby.with(|table| {
        let steven = table.seat_mut(0).board[0].as_mut().expect("it");
        steven.attack = 2;
    });
    let other = lobby.field(0, "bg-felinorsvshumans-084", 3);
    lobby.end();
    assert!(lobby.seat(0).hand.is_empty(), "nothing during the fight");
    let first = lobby.state.fights[0].fell[usize::from(lobby.state.pairs[0].a != 0)][0];
    let first = if first == 1 { grown } else { other };
    let first = lobby.card(0, first).id.clone();
    lobby.end();
    assert_eq!(
        lobby.seat(0).results.last().map(|result| result.outcome),
        Some(BgOutcome::Lost)
    );
    let hand = &lobby.seat(0).hand;
    assert_eq!(hand.iter().map(|card| &card.id).collect::<Vec<_>>(), [&first]);
    assert_eq!((hand[0].attack, hand[0].radiant), (0, false), "a plain copy");
    assert_eq!(
        lobby.seat(0).gold,
        crate::config::BG_GOLD_START + 1 + 3,
        "one for each death: 𓃠 has Reborn"
    );
    assert!(
        lobby.seat(0).backrow.iter().flatten().next().is_none(),
        "both are gone"
    );
}

#[test]
fn r9254003_a_radiant_shadowstep_adds_2_copies() {
    let mut lobby = Lobby::new("twice", 2);
    lobby.seat_mut(0).health = 40;
    lobby.seat_mut(0).tier = 3;
    lobby.field_strong(1);
    let uid = lobby.give(0, "bg-shadowstep");
    lobby.play(0, uid, 1, None);
    lobby.with(|table| table.seat_mut(0).backrow[0].as_mut().expect("it").radiant = true);
    lobby.field(0, "bg-spikey-steven", 1);
    lobby.next_shop();
    // The one on the board and 2 copies are three, which fuse (R9249002).
    let own = lobby.seat(0);
    let hand: Vec<_> = own
        .hand
        .iter()
        .map(|card| (card.id.as_str(), card.radiant))
        .collect();
    assert_eq!(hand, [("bg-spikey-steven", true)]);
    assert!(own.board.iter().flatten().next().is_none(), "it went into them");
}

/// A won combat pays no insurance, though Units died.
#[test]
fn r9254003_insurance_fraud_pays_on_a_loss_alone_and_four_at_most() {
    for (wins, paid) in [(false, 4), (true, 0)] {
        let mut lobby = Lobby::new("insured", 2);
        lobby.seat_mut(0).health = 40;
        lobby.seat_mut(1).health = 40;
        lobby.seat_mut(0).tier = 3;
        let uid = lobby.give(0, "bg-insurance-fraud");
        lobby.play(0, uid, 1, None);
        if wins {
            lobby.field_strong(0);
            lobby.field(1, "bg-spikey-steven", 1);
        } else {
            for lane in 1..=5 {
                // Two of each at most: a third would fuse them.
                let ids = [
                    "bg-spikey-steven",
                    "bg-felinorsvshumans-084",
                    "bg-personal-trainer",
                ];
                lobby.field(0, ids[lane as usize % 3], lane);
            }
            lobby.field_strong(1);
        }
        lobby.next_shop();
        let base = crate::config::BG_GOLD_START + 1;
        assert_eq!(lobby.seat(0).gold - base, paid, "wins: {wins}");
    }
}

#[test]
fn r9254001_the_last_unit_is_read_as_its_moment_comes() {
    let content = bg_content();
    let groom = &content.backrow["bg-groom-shroom"].def;
    let mut given = behind(groom, false, bodies(LAR, &[(0, 1)], &[]), units(&[(2, 90)]));
    let fought = fight(&given);
    assert_eq!(fought.times(groom), 1);
    assert_eq!(
        fought.arrived("core-t-felinor"),
        5,
        "after its Brother Ping fell too"
    );
    given.p1.units = units(&[(0, 1)]);
    let my_pawn = &content.backrow["bg-my-pawn"].def;
    let pawn = behind(my_pawn, false, units(&[(0, 1)]), units(&[(2, 9), (5, 9)]));
    let fought = fight(&pawn);
    assert_eq!(fought.times(my_pawn), 1);
    assert_eq!(
        fought.result.winner,
        Winner::P1,
        "the stolen 5/9 beats the 2/9 left"
    );
}

/// Siphon Squad counts who stands there now, and Corpse Recycler answers so many deaths.
#[test]
fn bg5_field_cards_count_what_they_say() {
    let content = bg_content();
    let squad = &content.backrow["bg-siphon-squad"].def;
    let fought = fight(&behind(squad, false, units(&[(0, 9)]), units(&[(5, 9), (5, 9)])));
    assert_eq!(fought.stands(PlayerId::P2), [(3, 9), (3, 9)]);
    let recycler = &content.backrow["bg-corpse-recycler"].def;
    for (radiant, times) in [(false, 2), (true, 4)] {
        let mine = units(&[(0, 1), (0, 1), (0, 1), (0, 1), (0, 1)]);
        let fought = fight(&behind(recycler, radiant, mine, units(&[(1, 90)])));
        assert_eq!(fought.arrived("core-t-rush"), times, "radiant: {radiant}");
    }
}

/// Every Trap of the brief waits behind the Units of a side that opens and starts its combat first.
#[test]
fn a_trap_answers_what_a_start_of_combat_summons() {
    let content = bg_content();
    let tesla = &content.backrow["bg-tesla"].def;
    let mut given = behind(tesla, false, units(&[(1, 9)]), units(&[(1, 9)]));
    given.p2.backrow.push(WarbandCard {
        card: RUSH_FARM.into(),
        lane: 1,
        radiant: false,
    });
    let fought = fight(&given);
    assert!(
        fought.sprung(tesla).expect("it springs") <= 2,
        "as the Rush Token arrives"
    );
}
