//! A Lock refuses plays and nothing else (§3.2, R688, R5380000, issue #5380): every way a Unit enters a
//! zone but a play — a summon with or without a named zone, a fill, layered summons, a recruit, a summon
//! from the hand, a steal, a rotation, a board swap on either side and in either row, a Reborn return, an
//! animated card stepping down and back (onto its own pile too), a stacking summon onto a Unit, a Transform, a flicker, a pile uncovering its next card, a
//! GIGA's landing and a Crater Unit's own Lock — leaves it standing in the Locked zone, its damage and
//! buffs kept, with no event that takes it off the field. One table, so a new placement path that loses
//! a Unit to a Lock fails it (CLAUDE.md rule 15).

use jackioh_engine::effects::{
    SwapArgs, fill_board, flicker, recruit, rotate, steal, summon, summon_pile, summon_random_from_hand,
    swap, transform,
};
use jackioh_engine::state_check::state_check;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::field::{banner, playing, spatula};
use crate::rules::fixtures::harness::{
    Bench, in_hand, json_of, live, live_mut, new_game, put, run_effect, set_library, slot,
};

/// A Unit with no text.
const UNIT: &str = "stand-in (2) 2/2";
/// A Unit with no text, sturdier, told apart from `UNIT` by its id.
const MOVER: &str = "stand-in (2) 2/4";
/// A Flying Unit, which may stand in a backrow zone (R1081000, R3543000).
const FLYER: &str = "stand-in (2) 2/2 Flying";
/// A GIGA Unit, two lanes wide in both rows (R3546000).
const GIGA_UNIT: &str = "stand-in (4) 4/4 GIGA";
/// A Reborn Unit (R64).
const REBORN: &str = "stand-in (2) 2/2 Reborn";
/// A Crater Unit, which Locks its own zone as it arrives (R783010).
const CRATER: &str = "stand-in (2) 2/2 Crater";

/// The damage and the buffs a row gives its Unit before the path runs, which a move keeps (R14).
const HURT: i32 = 1;
const BUFFED: AttackHealth = AttackHealth { attack: 1, health: 1 };

/// The events that take a card off the field another way than dying.
const GONE: [&str; 4] = ["bounced", "exiled", "burned", "enteredGraveyard"];

/// What one row left: where its Unit must stand, and what to hold it to.
struct Outcome {
    state: GameState,
    events: Vec<GameEvent>,
    at: ZoneSlot,
    /// The zone that was Locked and must still be: `at`, or a zone a GIGA there covers.
    locked: ZoneSlot,
    def_id: String,
    /// The instance that must be there, or `None` when the path makes a new one (a Transform).
    id: Option<String>,
    /// The Unit was hurt and buffed before it moved, and must still be.
    kept: bool,
    /// How many `destroyed` events may name it (a Reborn Unit dies once on the way back).
    deaths: usize,
}

impl Outcome {
    fn new(state: GameState, events: Vec<GameEvent>, at: ZoneSlot, def_id: &str) -> Outcome {
        Outcome {
            state,
            events,
            at,
            locked: at,
            def_id: def_id.to_string(),
            id: None,
            kept: false,
            deaths: 0,
        }
    }

    fn of(mut self, id: &str) -> Outcome {
        self.id = Some(id.to_string());
        self
    }

    fn locked_at(mut self, locked: ZoneSlot) -> Outcome {
        self.locked = locked;
        self
    }

    fn kept(mut self) -> Outcome {
        self.kept = true;
        self
    }

    fn deaths(mut self, deaths: usize) -> Outcome {
        self.deaths = deaths;
        self
    }
}

/// p1's main phase on turn 3, the plain fixture decks dealt.
fn board(seed: &str) -> GameState {
    let mut state = new_game(seed, None);
    state.turn = 3;
    state.active = P1;
    state
}

fn units(player: PlayerId, lane: i32) -> ZoneSlot {
    slot(player, Row::Units, lane)
}

fn backrow(player: PlayerId, lane: i32) -> ZoneSlot {
    slot(player, Row::Backrow, lane)
}

/// `UNIT` in each of those unit lanes of `player`'s.
fn fill(state: &mut GameState, player: PlayerId, lanes: &[i32]) {
    for lane in lanes {
        put(state, UNIT, units(player, *lane), json!({}));
    }
}

/// `def_id` put at `at`, hurt and buffed: its id.
fn hurt(state: &mut GameState, def_id: &str, at: ZoneSlot) -> String {
    let id = put(state, def_id, at, json!({})).id;
    let card = live_mut(state, &id);
    card.damage = HURT;
    card.buffs = BUFFED;
    id
}

/// R59's state check over the board, its events added to `events`.
fn settle(state: &mut GameState, events: &mut Vec<GameEvent>) {
    let mut bench = Bench::new(state);
    state_check(&mut bench.sink(state));
    events.extend(bench.events);
}

/// `effect` run as p1's, then the state check.
fn resolve(state: &mut GameState, effect: Effect) -> Vec<GameEvent> {
    let mut events = run_effect(state, effect, P1);
    settle(state, &mut events);
    events
}

fn swap_board() -> Effect {
    swap(SwapArgs {
        what: Some(SwapWhat::Board),
    })
}

/// Why this row fails, or `None` when its Unit stands in its Locked zone, whole.
fn check(name: &str, outcome: &Outcome) -> Option<String> {
    let state = &outcome.state;
    let at = outcome.at;
    let Some(card) = card_at(state, at) else {
        return Some(format!(
            "{name}: nothing stands in {} {} {}",
            at.player, at.row, at.lane
        ));
    };
    if card.def_id != outcome.def_id {
        return Some(format!(
            "{name}: {} stands there, not {}",
            card.def_id, outcome.def_id
        ));
    }
    if let Some(id) = &outcome.id
        && card.id != *id
    {
        return Some(format!("{name}: {} stands there, not {id}", card.id));
    }
    if !is_locked(state, outcome.locked) {
        return Some(format!("{name}: the zone is no longer Locked"));
    }
    if outcome.kept && (card.damage != HURT || card.buffs != BUFFED) {
        return Some(format!(
            "{name}: damage {} and buffs {:?} were not kept",
            card.damage, card.buffs
        ));
    }
    let named: Vec<String> = outcome
        .events
        .iter()
        .map(json_of)
        .filter(|event| event["instanceId"] == json!(card.id))
        .filter_map(|event| event["type"].as_str().map(str::to_string))
        .collect();
    if let Some(gone) = named.iter().find(|kind| GONE.contains(&kind.as_str())) {
        return Some(format!("{name}: a `{gone}` event named it"));
    }
    let deaths = named.iter().filter(|kind| *kind == "destroyed").count();
    if deaths > outcome.deaths {
        return Some(format!("{name}: {deaths} `destroyed` events named it"));
    }
    None
}

/// A summon with no named zone, the only empty unit zone Locked: it enters it (R64, R688).
fn summon_into_the_last_zone() -> Outcome {
    let mut s = board("r5380000-summon");
    fill(&mut s, P1, &[1, 2, 3, 4]);
    lock_zone(&mut s, units(P1, 5));
    let events = resolve(&mut s, summon(json_as(json!({ "defId": UNIT }))));
    Outcome::new(s, events, units(P1, 5), UNIT)
}

/// The same for the enemy's side.
fn summon_for_the_enemy() -> Outcome {
    let mut s = board("r5380000-summon-enemy");
    fill(&mut s, P2, &[1, 2, 3, 4]);
    lock_zone(&mut s, units(P2, 5));
    let events = resolve(
        &mut s,
        summon(json_as(json!({ "defId": UNIT, "player": "enemy" }))),
    );
    Outcome::new(s, events, units(P2, 5), UNIT)
}

/// A named-lane summon ("this lane", Reborn's zone) enters its Locked zone (R47).
fn summon_into_a_named_lane() -> Outcome {
    let mut s = board("r5380000-named-lane");
    lock_zone(&mut s, units(P1, 3));
    let events = resolve(&mut s, summon(json_as(json!({ "defId": UNIT, "lane": 3 }))));
    Outcome::new(s, events, units(P1, 3), UNIT)
}

/// A Flying Unit with the unit row full stands in the backrow, Locked zones and all (R2248000).
fn summon_a_flyer_into_the_backrow() -> Outcome {
    let mut s = board("r5380000-flyer");
    fill(&mut s, P1, &[1, 2, 3, 4, 5]);
    for lane in 1..=5 {
        lock_zone(&mut s, backrow(P1, lane));
    }
    let events = resolve(&mut s, summon(json_as(json!({ "defId": FLYER }))));
    Outcome::new(s, events, backrow(P1, 1), FLYER)
}

/// "Fill your board" fills a Locked zone too (R1136000).
fn fill_the_board() -> Outcome {
    let mut s = board("r5380000-fill");
    lock_zone(&mut s, units(P1, 2));
    let events = resolve(&mut s, fill_board(json_as(json!({ "defId": UNIT }))));
    Outcome::new(s, events, units(P1, 2), UNIT)
}

/// Layered summons, the only empty zone Locked: the whole pile enters it, its top acting (R1842000).
fn summon_a_pile_into_the_last_zone() -> Outcome {
    let mut s = board("r5380000-pile");
    fill(&mut s, P1, &[1, 2, 3, 4]);
    lock_zone(&mut s, units(P1, 5));
    let events = resolve(&mut s, summon_pile(json_as(json!({ "defIds": [UNIT, MOVER] }))));
    Outcome::new(s, events, units(P1, 5), MOVER)
}

/// Recruit, the only empty zone Locked (R64, R688).
fn recruit_into_the_last_zone() -> Outcome {
    let mut s = board("r5380000-recruit");
    fill(&mut s, P1, &[1, 2, 3, 4]);
    lock_zone(&mut s, units(P1, 5));
    let id = set_library(&mut s, P1, &[MOVER])[0].id.clone();
    let events = resolve(&mut s, recruit(json_as(json!({}))));
    Outcome::new(s, events, units(P1, 5), MOVER).of(&id)
}

/// M #63's summon from the hand, the only empty zone Locked (R1083, R5380002).
fn summon_from_the_hand() -> Outcome {
    let mut s = board("r5380000-from-hand");
    fill(&mut s, P1, &[1, 2, 3, 4]);
    lock_zone(&mut s, units(P1, 5));
    s.players.p1.hand.clear();
    let id = in_hand(&mut s, MOVER, P1, 1)[0].id.clone();
    let events = resolve(&mut s, summon_random_from_hand(json_as(json!({}))));
    Outcome::new(s, events, units(P1, 5), MOVER).of(&id)
}

/// A steal whose only room is a Locked zone takes it there, hurt and buffed as it was (R15, R14).
fn steal_into_a_locked_zone() -> Outcome {
    let mut s = board("r5380000-steal");
    let id = hurt(&mut s, MOVER, units(P2, 2));
    fill(&mut s, P1, &[1, 3, 4, 5]);
    lock_zone(&mut s, units(P1, 2));
    let events = resolve(&mut s, steal(json_as(json!({ "instanceId": id }))));
    Outcome::new(s, events, units(P1, 2), MOVER).of(&id).kept()
}

/// A stolen GIGA whose only fit spans a Locked zone lands there (R3546003).
fn steal_a_giga_over_a_locked_zone() -> Outcome {
    let mut s = board("r5380000-steal-giga");
    let id = put(&mut s, GIGA_UNIT, units(P2, 1), json!({})).id;
    fill(&mut s, P1, &[3, 4, 5]);
    lock_zone(&mut s, units(P1, 1));
    let events = resolve(&mut s, steal(json_as(json!({ "instanceId": id }))));
    Outcome::new(s, events, units(P1, 1), GIGA_UNIT).of(&id)
}

/// A rotation (Silly Silas) carries a Unit into a Locked zone (R831000).
fn rotate_into_a_locked_zone() -> Outcome {
    let mut s = board("r5380000-rotate");
    let id = hurt(&mut s, MOVER, units(P1, 1));
    lock_zone(&mut s, units(P1, 2));
    let events = resolve(&mut s, rotate(json_as(json!({ "direction": "right" }))));
    Outcome::new(s, events, units(P1, 2), MOVER).of(&id).kept()
}

/// Pocket Chaos's board swap, p1's Unit bound for p2's Locked zone (R5380000).
fn swap_into_the_enemys_locked_zone() -> Outcome {
    let mut s = board("r5380000-swap-mine");
    let id = hurt(&mut s, MOVER, units(P1, 3));
    lock_zone(&mut s, units(P2, 3));
    let events = resolve(&mut s, swap_board());
    Outcome::new(s, events, units(P2, 3), MOVER).of(&id).kept()
}

/// The same, p2's Unit bound for p1's Locked zone.
fn swap_into_my_locked_zone() -> Outcome {
    let mut s = board("r5380000-swap-theirs");
    let id = hurt(&mut s, MOVER, units(P2, 4));
    lock_zone(&mut s, units(P1, 4));
    let events = resolve(&mut s, swap_board());
    Outcome::new(s, events, units(P1, 4), MOVER).of(&id).kept()
}

/// The same for a Flying Unit standing in a backrow zone (R1081000).
fn swap_a_flyer_into_a_locked_backrow_zone() -> Outcome {
    let mut s = board("r5380000-swap-flyer");
    let id = put(&mut s, FLYER, backrow(P1, 2), json!({})).id;
    lock_zone(&mut s, backrow(P2, 2));
    let events = resolve(&mut s, swap_board());
    Outcome::new(s, events, backrow(P2, 2), FLYER).of(&id)
}

/// The same for a GIGA one of whose four zones is Locked (R3546003).
fn swap_a_giga_over_a_locked_zone() -> Outcome {
    let mut s = board("r5380000-swap-giga");
    let id = put(&mut s, GIGA_UNIT, units(P1, 1), json!({})).id;
    lock_zone(&mut s, units(P2, 2));
    let events = resolve(&mut s, swap_board());
    Outcome::new(s, events, units(P2, 1), GIGA_UNIT)
        .of(&id)
        .locked_at(units(P2, 2))
}

/// A Reborn Unit dies in its Locked zone and comes back into it (R64).
fn reborn_returns_into_its_locked_zone() -> Outcome {
    let mut s = board("r5380000-reborn");
    let id = put(&mut s, REBORN, units(P1, 1), json!({})).id;
    lock_zone(&mut s, units(P1, 1));
    live_mut(&mut s, &id).damage = 2;
    let mut events = Vec::new();
    settle(&mut s, &mut events);
    Outcome::new(s, events, units(P1, 1), REBORN).of(&id).deaths(1)
}

/// An "Animated on your turn" card steps down into its lane's Locked unit zone (B3.1 rule 2).
fn animate_into_a_locked_zone() -> Outcome {
    let mut s = playing("r5380000-animate");
    fill(&mut s, P1, &[1, 2, 4, 5]);
    let id = put(&mut s, &spatula.id, backrow(P1, 3), json!({})).id;
    lock_zone(&mut s, units(P1, 3));
    let mut bench = Bench::new(&s);
    animate_at_turn_start(&mut bench.sink(&mut s), P1);
    let mut events = bench.events;
    settle(&mut s, &mut events);
    Outcome::new(s, events, units(P1, 3), &spatula.id).of(&id)
}

/// It returns to its Locked home at cleanup (B3.1 rule 6, R688).
fn return_home_into_a_locked_zone() -> Outcome {
    let mut s = playing("r5380000-return");
    let id = put(&mut s, &spatula.id, backrow(P1, 3), json!({})).id;
    let mut bench = Bench::new(&s);
    animate_at_turn_start(&mut bench.sink(&mut s), P1);
    lock_zone(&mut s, backrow(P1, 3));
    return_at_cleanup(&mut bench.sink(&mut s), P1);
    let mut events = bench.events;
    settle(&mut s, &mut events);
    Outcome::new(s, events, backrow(P1, 3), &spatula.id).of(&id)
}

/// It returns at cleanup onto the pile it stepped off, its Locked home: it tops the pile again, the move
/// stacking past the Lock (B5 E21, R688, `accepts_stack_card`'s `move_`).
fn return_onto_a_locked_pile() -> Outcome {
    let mut s = playing("r5380000-return-pile");
    let under = put(&mut s, &banner.id, backrow(P1, 3), json!({})).id;
    let mut top = new_instance(&mut s, &spatula.id, P1, Zone::Hand { player: P1 });
    assert!(place_on_field(
        &mut s,
        &mut top,
        backrow(P1, 3),
        json_as(json!({ "stack": true })),
    ));
    let mut bench = Bench::new(&s);
    animate_at_turn_start(&mut bench.sink(&mut s), P1);
    assert_eq!(
        card_at(&s, backrow(P1, 3)).map(|card| card.id.clone()),
        Some(under.clone()),
        "it stepped off the pile"
    );
    lock_zone(&mut s, backrow(P1, 3));
    return_at_cleanup(&mut bench.sink(&mut s), P1);
    let mut events = bench.events;
    settle(&mut s, &mut events);
    assert!(
        beneath_at(&s, backrow(P1, 3)).iter().any(|card| card.id == under),
        "it tops its pile"
    );
    Outcome::new(s, events, backrow(P1, 3), &spatula.id).of(&top.id)
}

/// A summon told to stack onto a named lane whose zone is occupied and Locked tops that pile (§3.2, R47,
/// R688).
fn stack_onto_a_locked_unit() -> Outcome {
    let mut s = board("r5380000-stack");
    let under = put(&mut s, UNIT, units(P1, 3), json!({})).id;
    lock_zone(&mut s, units(P1, 3));
    let events = resolve(
        &mut s,
        summon(json_as(json!({ "defId": MOVER, "lane": 3, "stack": true }))),
    );
    let pile: Vec<String> = pile_at(&s, units(P1, 3))
        .into_iter()
        .flatten()
        .map(|card| card.id.clone())
        .collect();
    assert_eq!(pile.len(), 2, "it tops the pile");
    assert_eq!(pile[1], under, "it tops the pile");
    Outcome::new(s, events, units(P1, 3), MOVER)
}

/// A Transform in a Locked zone leaves the new Unit in its place (R35, R691).
fn transform_in_a_locked_zone() -> Outcome {
    let mut s = board("r5380000-transform");
    let id = put(&mut s, UNIT, units(P1, 2), json!({})).id;
    lock_zone(&mut s, units(P1, 2));
    let events = resolve(
        &mut s,
        transform(json_as(json!({ "instanceId": id, "defId": MOVER }))),
    );
    Outcome::new(s, events, units(P1, 2), MOVER)
}

/// A flicker leaves and re-enters the same Locked zone (R688).
fn flicker_in_a_locked_zone() -> Outcome {
    let mut s = board("r5380000-flicker");
    let id = put(&mut s, UNIT, units(P1, 2), json!({})).id;
    lock_zone(&mut s, units(P1, 2));
    let events = resolve(
        &mut s,
        flicker(json_as(
            json!({ "target": { "of": "instance", "instanceId": id } }),
        )),
    );
    Outcome::new(s, events, units(P1, 2), UNIT).of(&id)
}

/// The card beneath a pile's top (a captor's capture, R1284) resumes in the Locked zone when the top dies.
fn uncovered_in_a_locked_zone() -> Outcome {
    let mut s = board("r5380000-uncovered");
    let top = put(&mut s, UNIT, units(P1, 2), json!({})).id;
    let mut captive = new_instance(&mut s, MOVER, P2, Zone::Hand { player: P2 });
    assert!(place_beneath_top(&mut s, &mut captive, units(P1, 2)));
    lock_zone(&mut s, units(P1, 2));
    live_mut(&mut s, &top).damage = 2;
    let mut events = Vec::new();
    settle(&mut s, &mut events);
    Outcome::new(s, events, units(P1, 2), MOVER).of(&captive.id)
}

/// A GIGA summoned with no named zone whose only fit spans a Locked zone (R3546000, R688).
fn summon_a_giga_over_a_locked_zone() -> Outcome {
    let mut s = board("r5380000-summon-giga");
    fill(&mut s, P1, &[3, 4, 5]);
    lock_zone(&mut s, units(P1, 2));
    let events = resolve(&mut s, summon(json_as(json!({ "defId": GIGA_UNIT }))));
    Outcome::new(s, events, units(P1, 1), GIGA_UNIT).locked_at(units(P1, 2))
}

/// A Crater Unit Locks its own zone as it arrives and stays there (R783010).
fn crater_locks_its_own_zone() -> Outcome {
    let mut s = board("r5380000-crater");
    let events = resolve(&mut s, summon(json_as(json!({ "defId": CRATER, "lane": 2 }))));
    Outcome::new(s, events, units(P1, 2), CRATER)
}

/// One row of the table: the path's name and the scenario that runs it.
type Path = (&'static str, fn() -> Outcome);

#[test]
fn r5380000_every_way_but_a_play_that_a_unit_enters_a_locked_zone_leaves_it_standing_there() {
    let rows: [Path; 25] = [
        ("a summon with no named zone", summon_into_the_last_zone),
        ("a summon for the enemy", summon_for_the_enemy),
        ("a named-lane summon", summon_into_a_named_lane),
        (
            "a Flying summon into the backrow",
            summon_a_flyer_into_the_backrow,
        ),
        ("fill your board", fill_the_board),
        ("layered summons", summon_a_pile_into_the_last_zone),
        ("recruit", recruit_into_the_last_zone),
        ("a summon from the hand", summon_from_the_hand),
        ("a steal", steal_into_a_locked_zone),
        ("a GIGA steal", steal_a_giga_over_a_locked_zone),
        ("a rotation", rotate_into_a_locked_zone),
        (
            "a board swap onto the enemy's side",
            swap_into_the_enemys_locked_zone,
        ),
        ("a board swap onto my side", swap_into_my_locked_zone),
        (
            "a board swap in the backrow",
            swap_a_flyer_into_a_locked_backrow_zone,
        ),
        ("a GIGA board swap", swap_a_giga_over_a_locked_zone),
        ("a Reborn return", reborn_returns_into_its_locked_zone),
        ("an animated card stepping down", animate_into_a_locked_zone),
        ("an animated card's return home", return_home_into_a_locked_zone),
        (
            "an animated card's return onto its pile",
            return_onto_a_locked_pile,
        ),
        ("a stacking summon onto a Unit", stack_onto_a_locked_unit),
        ("a Transform", transform_in_a_locked_zone),
        ("a flicker", flicker_in_a_locked_zone),
        ("an uncovered capture", uncovered_in_a_locked_zone),
        ("a GIGA summon", summon_a_giga_over_a_locked_zone),
        ("a Crater Unit's own Lock", crater_locks_its_own_zone),
    ];
    let failures: Vec<String> = rows
        .iter()
        .filter_map(|(name, row)| check(name, &row()))
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn r5380000_the_swapped_unit_keeps_its_controller_change_and_raises_no_bounce() {
    let outcome = swap_into_the_enemys_locked_zone();
    let id = outcome.id.clone().unwrap_or_default();
    assert_eq!(live(&outcome.state, &id).controller, P2);
    assert!(
        outcome
            .events
            .iter()
            .map(json_of)
            .any(|event| event["type"] == "controlChanged" && event["instanceId"] == json!(id)),
        "it changed sides as it landed (R73)"
    );
}
