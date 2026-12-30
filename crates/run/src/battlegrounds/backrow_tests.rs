//! BG5 in combat: each Trap where it springs and where it does not, each field card on both faces, and what a
//! replay names.

use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::layers::unit_view;
use jackioh_engine::skirmish::fighters_of;
use jackioh_engine::state::{GameState, StarshipPieceRecord};
use jackioh_engine::wire::{AttackHealth, GameEvent, Keyword, PLAYER_IDS, PlayerId, Winner};

use super::combat::*;
use super::content::{BG_TRIBES, BgBackrow, BgBackrowKind, BgContent, BgPassive, BgTrigger, bg_content};
use super::hero_tests::{bodies as standing, seen};
use super::rules::tribes_of;
use super::shop::passives;
use super::testing::Lobby;
use super::{BgAction, BgHeld, BgOutcome, bg_view};

/// Core #8, Mr. Vanilla, whose stats each stage sets.
const VANILLA: &str = "core-008";
/// Battlegrounds #42, Salvage Tug: a Starship Piece with no other text in combat.
const TUG: &str = "battlegrounds-042";
/// Classic+ #76, Brother Lar: "Death: Summon a Brother Ping."
const LAR: &str = "classicplus-076";
/// Battlegrounds #9, Guerilla Felinor: "Start of combat: Deal 6 damage randomly split among enemy Units."
const GUERILLA: &str = "battlegrounds-009";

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
        ..WarbandCard::default()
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
    /// Whether one is face up.
    up: Vec<bool>,
    last: GameState,
}

fn fight(input: &CombatInput) -> Fought {
    jackioh_cards::register_all();
    let mut steps = Vec::new();
    let mut shown = Vec::new();
    let mut up = Vec::new();
    let mut last = None;
    let result = watch_combat(input, &mut |state| {
        steps.push(
            state
                .applied
                .last()
                .map_or(Vec::new(), |step| step.events.clone()),
        );
        let backrow = || state.players[PlayerId::P1].backrow.iter().flatten();
        shown.push(backrow().any(|card| card.revealed == Some(true)));
        up.push(backrow().any(|card| card.face_up == Some(true)));
        last = Some(state.clone());
    })
    .expect("the warbands fit the board");
    Fought {
        result,
        steps,
        shown,
        up,
        last: last.expect("a board"),
    }
}

impl Fought {
    /// The step in which `card` springs, or is revealed.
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
        | "bg-sacked"
        | "bg-wormhole"
        | "bg-aerelret"
        | "bg-motion-sensor" => staged(
            plain(&[(0, 60)], &[(1, 30), (1, 30)]),
            plain(&[(9, 9)], &[(0, 9)]),
        ),
        // The attacker has a neighbour; it stands alone.
        "bg-traitorous-blood" => staged(plain(&[(0, 9)], &[(1, 3), (1, 3)]), plain(&[(0, 9)], &[(1, 9)])),
        // A Unit of its own dies; none does.
        "bg-plagiarized-redundant-copy"
        | "bg-pocket-peptides"
        | "bg-shadowstep"
        | "bg-intern-stimmy"
        | "bg-plagiarized-core-dump" => staged(plain(&[(0, 1)], &[(1, 9)]), plain(&[(9, 9)], &[(1, 1)])),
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
        // An enemy dies beside another; the only one does.
        "bg-tesla" => staged(
            plain(&[(5, 40)], &[(1, 1), (1, 40)]),
            plain(&[(5, 40)], &[(1, 1)]),
        ),
        // A Unit of its own is hurt; none can be.
        "bg-siphon-squad" | "bg-masochism-unmasked" => {
            staged(plain(&[(2, 90)], &[(3, 90)]), plain(&[(9, 9)], &[(0, 9)]))
        }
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

fn field_traps(content: &BgContent) -> Vec<&BgBackrow> {
    traps(content)
        .filter(|card| card.kind == BgBackrowKind::FieldTrap)
        .collect()
}

/// `behind` with a Field Trap set at tavern `tier`.
fn behind_at(tier: i32, card: &str, mine: Vec<WarbandUnit>, theirs: Vec<WarbandUnit>) -> CombatInput {
    let mut given = behind(card, false, mine, theirs);
    given.p1.backrow[0].memory = [("tavernTier".to_string(), tier.into())].into();
    given
}

/// Each moment comes more than once, and each combat hides it again.
#[test]
fn r9254001_a_field_trap_springs_once_a_combat_and_is_hidden_again_in_the_next() {
    let content = bg_content();
    for entry in field_traps(&content) {
        let card = &entry.def;
        let mine = units(&[(3, 9), (3, 9), (3, 9)]);
        let given = behind(card, false, mine, units(&[(3, 9), (3, 9), (3, 9)]));
        let fought = fight(&given);
        assert!(fought.result.attacks > 5, "{card}: moments enough");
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

/// Corpse Recycler answers so many deaths.
#[test]
fn bg5_field_cards_count_what_they_say() {
    let content = bg_content();
    let recycler = &content.backrow["bg-corpse-recycler"].def;
    for (radiant, times) in [(false, 2), (true, 4)] {
        let mine = units(&[(0, 1), (0, 1), (0, 1), (0, 1), (0, 1)]);
        let fought = fight(&behind(recycler, radiant, mine, units(&[(1, 90)])));
        assert_eq!(fought.arrived("core-t-rush"), times, "radiant: {radiant}");
    }
}

/// Every Trap of the brief waits behind the Units of a side that opens and starts its combat first.
#[test]
fn a_trap_answers_what_a_start_of_combat_does() {
    let content = bg_content();
    let squad = &content.backrow["bg-siphon-squad"].def;
    let mut given = behind(squad, false, units(&[(1, 90)]), units(&[(1, 9)]));
    given.p2.units[0] = WarbandUnit {
        card: GUERILLA.into(),
        lane: 1,
        ..WarbandUnit::default()
    };
    let fought = fight(&given);
    assert!(
        fought.sprung(squad).expect("it springs") <= 2,
        "at the damage split before any attack"
    );
}

/// R9947000: X on the board, and what the shop hands the fight and the face.
#[test]
fn r9947000_a_field_trap_grows_with_its_players_tavern_tier() {
    let content = bg_content();
    let mut lobby = Lobby::new("grows", 3);
    let entries = field_traps(&content);
    for seat in 0..3 {
        lobby.seat_mut(seat).health = 500;
        lobby.field_strong(seat);
    }
    for tier in [2, 6] {
        lobby.seat_mut(0).tier = tier;
        for entry in &entries {
            lobby.seat_mut(0).backrow.fill(None);
            lobby.seat_mut(0).hand.clear();
            let uid = lobby.give(0, &entry.id);
            let shown = bg_view(&lobby.state, &content, 0);
            let hand = shown
                .own
                .hand
                .iter()
                .find(|card| card.uid == uid)
                .expect("in hand");
            assert_eq!(hand.grown.get("tavernTier"), Some(&tier), "{}", entry.id);
            lobby.play(0, uid, 1, None);
            let fielded = lobby.with(|table| table.field(0));
            let set = &fielded.warband.backrow[0];
            assert_eq!(set.memory.get("tavernTier"), Some(&tier.into()), "{}", entry.id);
        }
    }
    // A Trap and a Field Spell get nothing.
    for id in ["bg-explosive-trap", "bg-rush-token-farm"] {
        lobby.seat_mut(0).backrow[1] = None;
        let uid = lobby.give(0, id);
        lobby.play(0, uid, 2, None);
        let fielded = lobby.with(|table| table.field(0));
        assert!(fielded.warband.backrow[1].memory.is_empty(), "{id}");
    }
    let sensor = &content.backrow["bg-motion-sensor"].def;
    for (tier, left) in [(2, 96), (6, 88)] {
        let given = behind_at(tier, sensor, units(&[(0, 90)]), units(&[(1, 100)]));
        assert_eq!(fight(&given).stands(PlayerId::P2), [(1, left)]);
    }
}

/// A lobby saved by a build before R9947000 has warbands that name no tier.
#[test]
fn r9947000_a_warband_saved_without_a_tier_still_fights() {
    let content = bg_content();
    let sensor = &content.backrow["bg-motion-sensor"].def;
    let set: WarbandCard =
        serde_json::from_value(serde_json::json!({ "card": sensor, "lane": 1 })).expect("a card");
    let mut given = behind(sensor, false, units(&[(0, 90)]), units(&[(1, 100)]));
    given.p1.backrow = vec![set];
    assert_eq!(fight(&given).stands(PlayerId::P2), [(1, 98)], "as at tier 1");
}

const NEITHER: &[WarbandPerk] = &[];

/// Each different board p1 had, in order, as its Units' `(attack, health)`.
fn boards_of(input: &CombatInput) -> Vec<Vec<(i32, i32)>> {
    let mut boards: Vec<_> = seen(input).1.iter().map(|board| standing(board, 0)).collect();
    boards.dedup();
    boards
}

/// p1's last Unit, a 0/1, dies with `card` set, a Starship of one 3/3 piece waiting and One More Chance.
fn wiped(card: &str, theirs: Vec<WarbandUnit>) -> CombatInput {
    let mut given = behind(card, false, units(&[(0, 1)]), theirs);
    given.p1.starship = vec![StarshipPieceRecord {
        def_id: TUG.into(),
        radiant: None,
        stats: Some(AttackHealth { attack: 3, health: 3 }),
    }];
    given.p1.perks = vec![WarbandPerk::SummonAgain];
    given
}

#[test]
fn r9255001_a_trap_then_the_starship_then_one_more_chance_answer_an_empty_board() {
    let content = bg_content();
    let def = |id: &str| content.backrow[id].def.as_str();
    let big = || units(&[(9, 900)]);

    // Groom Shroom's Tokens hold the board until the last of them is dead; only then does the ship launch.
    let boards = boards_of(&wiped(def("bg-groom-shroom"), big()));
    let empty = boards.iter().position(Vec::is_empty);
    let ship = boards
        .iter()
        .position(|units| units[..] == [(3, 3)])
        .expect("a launch");
    let back = boards
        .iter()
        .rposition(|units| units[..] == [(0, 1)])
        .expect("a return");
    assert_eq!(boards[0], [(0, 1)]);
    assert_eq!(
        boards[1].len(),
        5,
        "the Tokens stand in the step of the death: {boards:?}"
    );
    assert!(
        boards[1..ship]
            .iter()
            .all(|units| units.len() <= 5 && units != &[(0, 1)])
    );
    assert!(ship < back && back + 2 == boards.len(), "{boards:?}");
    assert!(empty.is_some_and(|empty| empty < ship), "{boards:?}");

    // Doom Shroom leaves nobody, so the ship launches, and One More Chance is not asked for.
    let boards = boards_of(&wiped(def("bg-doom-shroom"), big()));
    assert_eq!(boards, [vec![(0, 1)], vec![], vec![(3, 3)]]);

    // My Pawn leaves a Unit to fight, and the last enemy is gone with it.
    let boards = boards_of(&wiped(def("bg-my-pawn"), units(&[(9, 9)])));
    assert_eq!(boards.last().expect("a board"), &[(9, 9)]);
    assert!(boards.iter().all(|units| units[..] != [(3, 3)]));
}

#[test]
fn r9255000_a_field_trap_set_again_springs_once_more_in_its_combat() {
    let content = bg_content();
    let sensor = content.backrow["bg-motion-sensor"].def.as_str();
    let tesla = content.backrow["bg-tesla"].def.as_str();
    let scare = content.backrow["bg-doom-shroom"].def.as_str();
    let falling = units(&[(1, 1), (1, 1), (1, 1), (1, 90)]);
    for (card, mine, theirs) in [
        (sensor, units(&[(0, 90)]), units(&[(1, 30), (1, 30)])),
        (tesla, units(&[(9, 90)]), falling),
    ] {
        for (perks, times) in [(NEITHER, 1), (&[WarbandPerk::ResetTrap], 2)] {
            let mut given = behind(card, false, mine.clone(), theirs.clone());
            given.p1.perks = perks.to_vec();
            let fought = fight(&given);
            assert_eq!(fought.times(card), times, "{card}");
            // Between the two it is face down once more, and stays where it was set.
            let sprung = fought.sprung(card).expect("it springs");
            assert_eq!(
                fought.steps.len() > sprung + 1 && !fought.up[sprung + 1],
                times == 2
            );
            assert!(*fought.up.last().expect("a step"), "it has revealed again");
            if card == sensor {
                let mut given = behind_at(5, card, mine.clone(), theirs.clone());
                given.p1.perks = perks.to_vec();
                let left: i32 = fight(&given)
                    .stands(PlayerId::P2)
                    .iter()
                    .map(|(_, health)| health)
                    .sum();
                assert_eq!(left, 60 - 10 * times as i32, "the same X each time");
            }
        }
    }
    // The first to spring is the one set again, whichever kind it is.
    let mut given = behind(sensor, false, units(&[(0, 1)]), units(&[(1, 30), (1, 30)]));
    given.p1.backrow.push(WarbandCard {
        card: scare.into(),
        lane: 2,
        radiant: false,
        ..WarbandCard::default()
    });
    given.p1.perks = vec![WarbandPerk::ResetTrap];
    let fought = fight(&given);
    assert_eq!((fought.times(sensor), fought.times(scare)), (1, 1));
}

/// The lobby's reading of a fight, as `Lobby` has it once the fight is over.
fn bunked(seed: &str, backrow: &[&str]) -> Lobby {
    let mut lobby = Lobby::new(seed, 2);
    lobby.seat_mut(0).health = 40;
    lobby.seat_mut(0).tier = 3;
    lobby.seat_mut(0).augments.push(BgHeld {
        id: "bg-aug-bunk-bed".into(),
        ..BgHeld::default()
    });
    for (lane, id) in (1..).zip(backrow) {
        let uid = lobby.give(0, id);
        lobby.play(0, uid, lane, None);
    }
    lobby.field(0, "bg-spikey-steven", 1);
    lobby.give(0, "bg-4-mana-7-7");
    lobby.field_strong(1);
    lobby
}

#[test]
fn r9255000_a_unit_from_under_a_bunk_bed_is_no_death_of_the_board() {
    let mut lobby = bunked("bunk", &["bg-shadowstep", "bg-insurance-fraud"]);
    let hat = Some("bg-scandalous-top-hat".into());
    lobby.with(|table| table.seat_mut(0).hand[0].will = hat);
    let board = lobby.seat(0).board[0].as_ref().expect("it").uid;
    lobby.end();
    let mine = usize::from(lobby.state.pairs[0].a != 0);
    let fight = &lobby.state.fights[0];
    assert_eq!((&fight.fell[mine][..], fight.deaths[mine]), (&[1][..], 1));
    let died = seen(&fight.input).0.iter().filter(|event| {
        matches!(event, GameEvent::Destroyed { controller, .. } if *controller == PLAYER_IDS[mine])
    }).count();
    assert_eq!(died, 2, "both fell in the fight");
    lobby.end();
    let own = lobby.seat(0);
    assert_eq!(own.fallen, [board]);
    let hand: Vec<_> = own.hand.iter().map(|card| card.id.as_str()).collect();
    assert_eq!(
        hand,
        ["bg-4-mana-7-7", "bg-spikey-steven"],
        "no hat, and the copy is the board's"
    );
    assert_eq!(
        own.gold,
        crate::config::BG_GOLD_START + 1 + 1,
        "one death insured"
    );
}

/// In the fight itself the Unit beneath is one of the side's: it takes the fused card, and its death is a death.
#[test]
fn r9255000_the_backrow_answers_a_unit_from_under_a_bunk_bed_in_the_fight() {
    let content = bg_content();
    let mut lobby = bunked("beneath", &["bg-unlicensed-experimentation"]);
    lobby.end();
    let fight = &lobby.state.fights[0];
    let mine = usize::from(fight.pair.a != 0);
    let (events, boards) = seen(&fight.input);
    let card = &content.backrow["bg-unlicensed-experimentation"].def;
    let fires = |event: &&GameEvent| matches!(event, GameEvent::TrapFired { def_id, .. } if def_id == card);
    assert_eq!(events.iter().filter(fires).count(), 1);
    // The 7/7 beneath takes the 4/3 that fell from above it.
    assert!(boards.iter().any(|board| standing(board, mine) == [(11, 10)]));

    let mut lobby = bunked("recycled", &["bg-corpse-recycler"]);
    lobby.end();
    let (events, _) = seen(&lobby.state.fights[0].input);
    let rushes =
        |event: &&GameEvent| matches!(event, GameEvent::Summoned { def_id, .. } if def_id == "core-t-rush");
    assert_eq!(events.iter().filter(rushes).count(), 2, "one for each of the two");
}

#[test]
fn r9254005_passives_are_the_heros_the_augments_and_the_backrows_alike() {
    let mut lobby = Lobby::new("alike", 2);
    lobby.seat_mut(0).gold = 9;
    lobby.seat_mut(0).tier = 6;
    lobby.seat_mut(0).hero = Some("bg-hero-xxfreshjack".into());
    let uid = lobby.give(0, "bg-joint-filing");
    lobby.play(0, uid, 1, None);
    let runt = lobby.field(0, "bg-runt", 1);
    let held = |lobby: &Lobby| passives(&lobby.content, lobby.seat(0));
    let again = |on, times| BgPassive::Again { on, times };
    let ship = BgPassive::Starship {
        card: "bg-more-padding".into(),
    };
    assert_eq!(
        held(&lobby),
        [
            ship.clone(),
            again(BgTrigger::Combat, 1),
            again(BgTrigger::ShopEnd, 1)
        ]
    );
    // Gifted Program makes the backrow Radiant, and Unification Mandate reads the Units: each asks for the passives.
    for id in ["bg-aug-gifted-program", "bg-aug-unification-mandate"] {
        lobby.seat_mut(0).augments.push(BgHeld {
            id: id.into(),
            ..BgHeld::default()
        });
    }
    let every = BgPassive::EveryTribe;
    assert_eq!(
        held(&lobby),
        [
            ship,
            BgPassive::RadiantFields,
            every,
            again(BgTrigger::Combat, 2),
            again(BgTrigger::ShopEnd, 2)
        ]
    );
    let tribes = tribes_of(&lobby.content, lobby.seat(0), lobby.card(0, runt));
    assert_eq!(tribes, BG_TRIBES);
}
