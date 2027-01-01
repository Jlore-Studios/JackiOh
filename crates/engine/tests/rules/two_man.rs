//! Two-Man (#10343, R10343020 to R10343025), on `fixtures/two_man.rs`.

use jackioh_engine::burn_on;
use jackioh_engine::combat::{declare_attack, why_cannot_attack};
use jackioh_engine::effects::{
    TuneDirection, TuneItem, TuneZone, TwoManWithArgs, flicker_card, menu_offers, tune_zone_of, two_man_with,
};
use jackioh_engine::query::combat_forecast;
use jackioh_engine::restrictions::REAR_REFUSAL;
use jackioh_engine::state_check::state_check;
use jackioh_engine::subsystems::board_history::{record_board_snapshot, restore_board};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::zones::{
    PairSide, PlaceOnFieldOptions, acting_units_of, is_rear, lies_on_unit_zone, place_standing_on_field,
    rears_at,
};

use super::fixtures::harness::{live, live_mut, run_on_sink, slot, tune};
use super::fixtures::two_man::*;

const FIGHTER: &str = "stand-in (0) 4/6";
const WALL: &str = "stand-in (0) 2/9";
const SHIELD_MATE: &str = "stand-in (0) 1/5 Stack, Two-Man-L";
const BACK_MATE: &str = "stand-in (0) 3/5 Stack, Two-Man-R";
const COVER: &str = "stand-in (0) 1/1 Stack";
const SPLITTER: &str = "stand-in (0) 3/9 Cleave";
const FLYER: &str = "stand-in (0) 2/3 Flying, Charge";
const FLYING_MATE: &str = "stand-in (0) 1/5 Flying, Stack, Two-Man-L";
const FLYING_BACK_MATE: &str = "stand-in (0) 3/5 Flying, Stack, Two-Man-R";
const FLYING_COVER: &str = "stand-in (0) 1/1 Flying, Stack";

fn board(p1: Value, p2: Value) -> Scenario {
    register_two_man_fixtures();
    let side = |mut side: Value| {
        side["library"] = json!([FIGHTER, FIGHTER, FIGHTER, FIGHTER]);
        side
    };
    let mut s = scenario(json!({ "seed": "two-man", "active": "p1", "p1": side(p1), "p2": side(p2) }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// A new `def_id` set down on `player`'s unit zone, over what is there.
fn land(s: &mut Scenario, def_id: &str, player: PlayerId, lane: i32) -> String {
    land_at(s, def_id, slot(player, Row::Units, lane))
}

fn land_at(s: &mut Scenario, def_id: &str, at: ZoneSlot) -> String {
    let player = at.player;
    let state = s.state_mut();
    let mut card = new_instance(state, def_id, player, Zone::Hand { player });
    let options = PlaceOnFieldOptions { stack: Some(true) };
    assert!(place_standing_on_field(state, &mut card, at, options));
    run_on_sink(state, state_check);
    card.id
}

fn pile(s: &Scenario, player: PlayerId, lane: usize) -> Vec<String> {
    let pile = s.state().players[player].units[lane - 1].iter().flatten();
    pile.map(|card| card.id.clone()).collect()
}

fn aims(s: &Scenario, player: PlayerId, attacker: &str) -> Vec<String> {
    legal_actions(s.state(), player)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Attack {
                attacker_id,
                target_id,
            } if attacker_id == attacker => Some(target_id),
            _ => None,
        })
        .collect()
}

/// An attack by `player` that names `rear` is refused by the validator, by `declare_attack` and by the
/// reducer (which finds no such target), and none of them changes anything.
fn refuses_the_rear(s: &mut Scenario, player: PlayerId, attacker: &str, rear: &str) {
    assert!(is_rear(s.state(), &live(s.state(), rear)));
    let before = hash_state(s.state());
    let unit = live(s.state(), attacker);
    let target = AttackTarget::Unit {
        instance: live(s.state(), rear),
    };
    let refusal = why_cannot_attack(s.state(), &unit, &target).expect_err("the validator refuses");
    assert_eq!(refusal.message, REAR_REFUSAL);

    let (declared, events) = run_on_sink(s.state_mut(), |sink| declare_attack(sink, &unit, &target));
    let refusal = declared.expect_err("the declaration is refused");
    assert_eq!(refusal.message, REAR_REFUSAL);
    assert!(events.is_empty(), "{events:?}");
    assert_eq!(live(s.state(), attacker).exertion, unit.exertion);
    assert_eq!(hash_state(s.state()), before);

    let action = ActionInput {
        body: ActionBody::Attack {
            attacker_id: attacker.into(),
            target_id: rear.into(),
        },
        player_id: player,
    };
    let result = reduce(s.state(), &action.with_nonce("names the rear"));
    assert_eq!(result.error, Some(format!("no target {rear}")));
    assert!(result.events.is_empty(), "{:?}", result.events);
    assert_eq!(hash_state(&result.state), before);
}

fn damage_on(s: &Scenario, id: &str) -> i32 {
    find_instance(s.state(), id).map_or(0, |card| card.damage)
}

fn fighter(s: &Scenario, player: PlayerId) -> String {
    s.unit_at(player, 1).id
}

#[test]
fn r10343020_a_two_man_card_stands_at_its_side_of_the_unit_and_both_act() {
    for (mate, front) in [(SHIELD_MATE, true), (BACK_MATE, false)] {
        let mut s = board(json!({ "field": [FIGHTER] }), json!({ "field": [WALL] }));
        let me = fighter(&s, P1);
        let mate = land(&mut s, mate, P1, 1);
        let (left, right) = if front { (&mate, &me) } else { (&me, &mate) };
        assert_eq!(pile(&s, P1, 1), [left.clone(), right.clone()]);
        assert!(is_rear(s.state(), &live(s.state(), right)) && !is_rear(s.state(), &live(s.state(), left)));
        let acting: Vec<&str> = acting_units_of(s.state(), P1)
            .into_iter()
            .map(|unit| unit.id.as_str())
            .collect();
        assert_eq!(acting, [left.as_str(), right.as_str()]);
        assert!(
            !aims(&s, P1, &me).is_empty(),
            "the Unit that stood there still attacks"
        );
    }
}

#[test]
fn r10343020_a_card_behind_keeps_its_triggers_turn_effects_and_spell_damage() {
    const BLANK: &str = "stand-in (0) Spell";
    const SPARKER: &str = "stand-in (0) 4/4 Spell Damage 1";
    let mut s = board(json!({ "field": [DRUMMER, SPARKER], "hand": [BLANK] }), json!({}));
    let drummer = fighter(&s, P1);
    for lane in [1, 2] {
        land(&mut s, SHIELD_MATE, P1, lane);
    }
    assert!(is_rear(s.state(), &live(s.state(), &drummer)));
    assert_eq!(spell_damage_of(s.state(), P1), 1);
    let health = |s: &Scenario| s.state().players[P2].hero.health;
    let full = health(&s);
    s.play(BLANK, json!({}));
    assert_eq!(full - health(&s), 1, "a card played");
    s.end_turn();
    assert_eq!(full - health(&s), 2, "its end of turn");
    s.end_turn();
    assert_eq!(full - health(&s), 3, "its start of turn");
}

#[test]
fn r10343023_a_unit_behind_a_field_spell_in_the_backrow_acts_every_turn() {
    const BIRD: &str = "stand-in (0) 2/3 Flying, Charge";
    let mut s = board(json!({}), json!({ "field": [WALL] }));
    let bird = land_at(&mut s, BIRD, slot(P1, Row::Backrow, 1));
    land_at(&mut s, HAZE, slot(P1, Row::Backrow, 1));
    assert!(is_rear(s.state(), &live(s.state(), &bird)));
    let wall = s.unit_at(P2, 1).id;
    for hits in 1..=2 {
        assert!(aims(&s, P1, &bird).contains(&wall), "turn {hits}");
        s.attack(bird.as_str(), wall.as_str());
        assert_eq!(damage_on(&s, &wall), 2 * hits);
        s.end_turn().end_turn();
    }
    let switch = ActionBody::SwitchPosition {
        instance_id: bird.clone(),
    };
    assert!(legal_actions(s.state(), P1).contains(&switch));
    s.switch_position(bird.as_str());
    assert_eq!(live(s.state(), &bird).position, Some(Position::Def));
}

#[test]
fn r10343020_a_card_stacked_on_a_pair_covers_both_and_the_pair_comes_back() {
    let mut s = board(json!({ "field": [FIGHTER] }), json!({}));
    let me = fighter(&s, P1);
    let mate = land(&mut s, SHIELD_MATE, P1, 1);
    let cover = land(&mut s, COVER, P1, 1);
    assert_eq!(pile(&s, P1, 1), [cover.clone(), mate.clone(), me.clone()]);
    assert!(
        [&mate, &me]
            .iter()
            .all(|id| is_buried(s.state(), &live(s.state(), *id)))
    );
    live_mut(s.state_mut(), &cover).damage = 1;
    run_on_sink(s.state_mut(), state_check);
    assert_eq!(pile(&s, P1, 1), [mate.clone(), me.clone()]);
    assert!(is_rear(s.state(), &live(s.state(), &me)));
    assert!(aims(&s, P1, &me).is_empty(), "both came back sick (R1829000)");
}

#[test]
fn r10343020_the_monitor_notes_a_covered_pair_that_comes_back_in_either_row() {
    for row in [Row::Units, Row::Backrow] {
        let mut s = board(json!({}), json!({}));
        let at = slot(P1, row, 1);
        let rear = land_at(&mut s, FLYER, at);
        let mut monitor = create_invariant_monitor(s.state());
        let entered: GameEvent = json_as(json!({
            "type": "summoned", "player": "p1", "instanceId": rear, "defId": FLYER, "row": row, "lane": 1,
        }));
        monitor.after(&[entered], s.state());
        s.state_mut().turn += 2;
        let front = land_at(&mut s, HAZE, at);
        let cover = land_at(&mut s, FLYING_COVER, at);
        let turn = s.state().turn;
        let started: GameEvent = json_as(json!({ "type": "turnStarted", "player": "p1", "turn": turn }));
        monitor.after(&[started], s.state());
        for leaving in [&cover, &front] {
            live_mut(s.state_mut(), leaving).marked_destroyed = Some(true);
            let ((), events) = run_on_sink(s.state_mut(), state_check);
            let found = monitor.after(&events, s.state());
            assert!(
                !found.iter().any(|finding| finding.starts_with("I4")),
                "{row:?}: {found:?}"
            );
        }
        assert_eq!(
            live(s.state(), &rear).summoned_turn,
            Some(turn),
            "{row:?}: {rear} came back with its front"
        );
    }
}

#[test]
fn r10343021_the_front_is_aimed_at_and_takes_the_hits_and_strike_backs_of_both() {
    let mut s = board(
        json!({ "field": [FIGHTER] }),
        json!({ "field": [WALL, SPLITTER] }),
    );
    let me = fighter(&s, P1);
    let mate = land(&mut s, SHIELD_MATE, P1, 1);
    let wall = s.unit_at(P2, 1).id;
    let forecast = combat_forecast(s.state(), P1);
    let read = forecast
        .attacks
        .iter()
        .find(|entry| entry.attacker_id == me && entry.target_id == wall);
    let read = read.expect("the back Unit's attack is forecast");
    assert_eq!((read.dealt, read.taken, read.survives), (4, 2, true));
    s.attack(me.as_str(), wall.as_str());
    assert_eq!(
        (damage_on(&s, &wall), damage_on(&s, &me), damage_on(&s, &mate)),
        (4, 0, 2)
    );
    s.end_turn();
    let enemy = s.unit_at(P2, 2).id;
    let offered = aims(&s, P2, &enemy);
    assert!(offered.contains(&mate) && !offered.contains(&me));
    s.attack(enemy.as_str(), mate.as_str());
    assert_eq!(pile(&s, P1, 1), [me.as_str()], "the front fell");
    let me = live(s.state(), &me);
    assert_eq!((me.damage, me.two_man), (0, None));
    s.end_turn();
    assert!(!aims(&s, P1, &me.id).is_empty());
}

#[test]
fn r10343021_an_attack_that_names_the_back_unit_is_refused() {
    const TAUNT_MATE: &str = "stand-in (0) 1/5 Stack, Two-Man-L, Taunt";
    for front in [SHIELD_MATE, TAUNT_MATE] {
        let mut s = board(json!({ "field": [FIGHTER] }), json!({ "field": [WALL] }));
        let me = fighter(&s, P1);
        let mate = land(&mut s, front, P1, 1);
        let enemy = fighter(&s, P2);
        s.end_turn();
        refuses_the_rear(&mut s, P2, &enemy, &me);
        s.attack(enemy.as_str(), mate.as_str());
        assert_eq!((damage_on(&s, &mate), damage_on(&s, &me)), (2, 0), "{front}");
    }
}

#[test]
fn r10343021_a_front_falling_on_its_own_turn_leaves_the_back_unit_awake() {
    let mut s = board(json!({ "field": [FIGHTER] }), json!({ "field": [WALL] }));
    let me = fighter(&s, P1);
    let mate = land(&mut s, SHIELD_MATE, P1, 1);
    live_mut(s.state_mut(), &mate).damage = 5;
    run_on_sink(s.state_mut(), state_check);
    assert_eq!(pile(&s, P1, 1), [me.as_str()]);
    assert!(!aims(&s, P1, &me).is_empty(), "it was in play all along");
}

#[test]
fn r10343022_the_verb_moves_a_unit_to_the_side_its_player_picks() {
    for (side, front) in [(PairSide::Left, true), (PairSide::Right, false)] {
        let mut s = board(json!({ "field": [FIGHTER, WALL] }), json!({}));
        let (me, friend) = (fighter(&s, P1), s.unit_at(P1, 2).id);
        let this = live(s.state(), &me);
        let target = json_as(json!({ "of": "instance", "instanceId": friend }));
        run_on_sink(s.state_mut(), |sink| {
            let options = HookOptions {
                controller: Some(P1),
                ..HookOptions::default()
            };
            let mut ctx = make_context(sink, Some(&this), options);
            (two_man_with(TwoManWithArgs { target, side }).apply)(&mut ctx);
        });
        let (left, right) = if front { (&me, &friend) } else { (&friend, &me) };
        assert_eq!(
            (pile(&s, P1, 1), pile(&s, P1, 2)),
            (vec![], vec![left.clone(), right.clone()])
        );
        assert!(!aims(&s, P1, &me).is_empty() && !aims(&s, P1, &friend).is_empty());
    }
}

#[test]
fn r10343023_a_unit_behind_a_field_spell_attacks_and_nothing_reaches_it() {
    let mut s = board(json!({ "field": [FIGHTER] }), json!({ "field": [WALL] }));
    let me = fighter(&s, P1);
    let haze = land(&mut s, HAZE, P1, 1);
    assert_eq!(pile(&s, P1, 1), [haze.clone(), me.clone()]);
    let wall = s.unit_at(P2, 1).id;
    s.attack(me.as_str(), wall.as_str());
    assert_eq!(
        (damage_on(&s, &wall), damage_on(&s, &me), damage_on(&s, &haze)),
        (4, 0, 0)
    );
    s.end_turn();
    assert_eq!(aims(&s, P2, &wall), ["hero-p1"], "neither card can be attacked");
    assert!(jackioh_engine::zones::active_units_of(s.state(), P1).is_empty());
}

#[test]
fn r10343023_an_attack_that_names_a_unit_behind_a_field_spell_is_refused() {
    const BIRD: &str = "stand-in (0) 2/3 Flying";
    for row in [Row::Units, Row::Backrow] {
        // The attacker flies, so that it reaches the backrow too.
        let mut s = board(json!({}), json!({ "field": [BIRD] }));
        let me = land_at(&mut s, BIRD, slot(P1, row, 1));
        let enemy = fighter(&s, P2);
        s.end_turn();
        assert!(
            aims(&s, P2, &enemy).contains(&me),
            "{row:?}: alone, it is a target"
        );
        land_at(&mut s, HAZE, slot(P1, row, 1));
        refuses_the_rear(&mut s, P2, &enemy, &me);
    }
}

#[test]
fn r10343024_an_enemy_behind_the_named_card_holds_burn_that_comes_back() {
    let mut s = board(json!({ "field": [STOKER] }), json!({ "field": [WALL] }));
    let wall = s.unit_at(P2, 1).id;
    land(&mut s, HAZE, P2, 1);
    let burn = |s: &Scenario| burn_on(&live(s.state(), &wall));
    assert_eq!(burn(&s), STOKER_BURN);
    land(&mut s, HAZE, P1, 1);
    let stoker = pile(&s, P1, 1).pop().expect("the Stoker");
    assert_eq!(burn_on(&live(s.state(), &stoker)), 0, "an ally's is not");
    s.end_turn().end_turn();
    assert_eq!(
        (damage_on(&s, &wall), burn(&s)),
        (STOKER_BURN, STOKER_BURN),
        "its own Burn hits it"
    );
    live_mut(s.state_mut(), &stoker).damage = 9;
    run_on_sink(s.state_mut(), state_check);
    s.end_turn().end_turn();
    assert_eq!(
        (damage_on(&s, &wall), burn(&s)),
        (2 * STOKER_BURN, 0),
        "nothing gives it again"
    );
}

#[test]
fn r10343025_the_view_lists_a_rear_beside_its_front_with_what_it_can_do() {
    let mut s = board(json!({ "field": [FIGHTER] }), json!({ "field": [WALL] }));
    let me = fighter(&s, P1);
    let mate = land(&mut s, SHIELD_MATE, P1, 1);
    let shown = |s: &Scenario, viewer| {
        let view = view_for(s.state(), viewer);
        let side = if viewer == P1 { view.you } else { view.opponent };
        side.units[0].clone().expect("the front")
    };
    let front = shown(&s, P1);
    assert_eq!(
        (&front.instance_id, front.buried, &front.beneath),
        (&mate, 0, &None)
    );
    let [rear] = front.rears.as_deref().expect("a pair") else {
        panic!("one rear")
    };
    assert_eq!(
        (&rear.instance_id, rear.can_act, rear.attack, &rear.rears),
        (&me, true, 4, &None)
    );
    let theirs = shown(&s, P2).rears.expect("public");
    assert_eq!((&theirs[0].instance_id, theirs[0].can_act), (&me, true));

    land(&mut s, COVER, P1, 1);
    let cover = shown(&s, P1);
    assert_eq!(
        (cover.buried, &cover.rears),
        (2, &None),
        "covered, the pair is dormant"
    );
}

/// `pair_shape_findings`, each cut to its id and name.
fn shape_labels(state: &GameState) -> Vec<String> {
    let label = |found: String| found.split(':').next().unwrap_or_default().to_string();
    pair_shape_findings(state).into_iter().map(label).collect()
}

fn clean(s: &Scenario, what: &str) {
    assert_eq!(pair_shape_findings(s.state()), Vec::<String>::new(), "{what}");
}

fn fall(s: &mut Scenario, id: &str) {
    live_mut(s.state_mut(), id).marked_destroyed = Some(true);
    run_on_sink(s.state_mut(), state_check);
    assert!(
        !matches!(live(s.state(), id).zone, Zone::Field { .. }),
        "{id} fell"
    );
}

fn rears(s: &Scenario, at: ZoneSlot) -> Vec<String> {
    let rears = jackioh_engine::zones::rears_at(s.state(), at).iter();
    rears.map(|rear| rear.id.clone()).collect()
}

#[test]
fn r10343020_a_lawful_pair_has_no_shape_finding() {
    for row in [Row::Units, Row::Backrow] {
        let at = slot(P1, row, 1);
        let mut s = board(json!({}), json!({}));
        let unit = land_at(&mut s, FLYER, at);
        let left = land_at(&mut s, FLYING_MATE, at);
        assert_eq!(rears(&s, at), [unit.as_str()]);
        clean(&s, "joined on the left");
        let right = land_at(&mut s, FLYING_BACK_MATE, at);
        assert_eq!(rears(&s, at), [unit.as_str(), right.as_str()]);
        clean(&s, "joined on the right too");
        let cover = land_at(&mut s, FLYING_COVER, at);
        assert!(rears(&s, at).is_empty() && live(s.state(), &unit).two_man == Some(true));
        clean(&s, "covered");
        fall(&mut s, &cover);
        assert_eq!(rears(&s, at), [unit.as_str(), right.as_str()]);
        clean(&s, "uncovered");
        fall(&mut s, &left);
        assert_eq!(rears(&s, at), [right.as_str()]);
        clean(&s, "its front fallen");

        let mut s = board(json!({}), json!({}));
        let unit = land_at(&mut s, FLYER, at);
        let first = land_at(&mut s, HAZE, at);
        clean(&s, "a Unit behind a Field Spell");
        land_at(&mut s, HAZE, at);
        assert_eq!(rears(&s, at), [first.as_str(), unit.as_str()]);
        clean(&s, "behind two");
        fall(&mut s, &unit);
        assert_eq!(rears(&s, at), [first.as_str()]);
        clean(&s, "two Field Spells left together");
    }
}

#[test]
fn r10343020_a_pair_restored_from_a_kept_board_has_no_shape_finding() {
    for (row, covered) in [Row::Units, Row::Backrow]
        .map(|row| [(row, false), (row, true)])
        .concat()
    {
        let at = slot(P1, row, 1);
        let mut s = board(json!({}), json!({}));
        let rear = land_at(&mut s, FLYER, at);
        let front = land_at(&mut s, FLYING_MATE, at);
        let cover = covered.then(|| land_at(&mut s, FLYING_COVER, at));
        s.state_mut().board_history = None;
        record_board_snapshot(s.state_mut());
        for card in cover.iter().chain([&front]) {
            fall(&mut s, card);
        }
        assert_eq!(live(s.state(), &rear).two_man, None);
        clean(&s, "the pair broken up");
        let (back, _) = run_on_sink(s.state_mut(), |sink| restore_board(sink, P1, 0, &[P1, P2]));
        assert_eq!(back, Some(0));
        assert_eq!(
            live(s.state(), &rear).two_man,
            Some(true),
            "{row:?} covered {covered}"
        );
        assert_eq!(rears(&s, at).is_empty(), covered);
        clean(&s, "restored");
    }
}

/// A Unit behind another in p1's backrow zone 1, under a cover if `covered`: the state, the front and the rear.
fn backrow_pair(covered: bool) -> (GameState, String, String) {
    let at = slot(P1, Row::Backrow, 1);
    let mut s = board(json!({}), json!({}));
    let rear = land_at(&mut s, FLYER, at);
    let front = land_at(&mut s, FLYING_MATE, at);
    if covered {
        land_at(&mut s, FLYING_COVER, at);
    }
    clean(&s, "before the break");
    (s.state().clone(), front, rear)
}

#[test]
fn i35_each_broken_pair_shape_is_named() {
    type Break = fn(&mut GameState, &str, &str);
    let breaks: [(&str, bool, Break); 8] = [
        ("I35 rear without a front", false, |state, _, _| {
            state.players[P1].backrow[0] = None;
        }),
        ("I35 rear without a front", false, |state, _, rear| {
            let mut carried = live(state, rear);
            carried.id = "carried".to_string();
            state.players[P1].backrow_piles = None;
            state.players[P1].carried = Some(vec![Some(carried)]);
        }),
        ("I35 flag on a pile top", false, |state, front, _| {
            live_mut(state, front).two_man = Some(true);
        }),
        ("I35 wrong taker", false, |state, front, _| {
            live_mut(state, front).position = None;
        }),
        ("I35 wrong taker", false, |state, _, rear| {
            live_mut(state, rear).zone = Zone::Field {
                player: P1,
                row: Row::Backrow,
                lane: 2,
            };
        }),
        ("I35 rear of several zones", false, |state, _, rear| {
            live_mut(state, rear).giga = Some(true);
        }),
        ("I35 rear of several zones", true, |state, _, rear| {
            live_mut(state, rear).giga = Some(true);
        }),
        ("I35 rear of several zones", true, |state, _, rear| {
            live_mut(state, rear).wide = Some(true);
        }),
    ];
    for (at, (label, covered, break_it)) in breaks.into_iter().enumerate() {
        let (mut state, front, rear) = backrow_pair(covered);
        break_it(&mut state, &front, &rear);
        assert_eq!(shape_labels(&state), [label], "break {at}");
    }
}

#[test]
fn i35_a_stale_flag_atop_a_unit_pile_is_named() {
    let mut s = board(json!({ "field": [FIGHTER] }), json!({}));
    let me = fighter(&s, P1);
    clean(&s, "a Unit alone");
    live_mut(s.state_mut(), &me).two_man = Some(true);
    assert_eq!(shape_labels(s.state()), ["I35 flag on a pile top"]);
}

#[test]
fn i35_the_monitor_reports_a_broken_pair() {
    let (lawful, front, _) = backrow_pair(false);
    let i35 = |state: &GameState| {
        let mut found = create_invariant_monitor(state).after(&[], state);
        found.retain(|finding| finding.starts_with("I35"));
        found
    };
    assert_eq!(i35(&lawful), Vec::<String>::new());
    let mut broken = lawful;
    live_mut(&mut broken, &front).two_man = Some(true);
    let found = i35(&broken);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("I35 flag on a pile top") && found[0].contains(&front),
        "{found:?}"
    );
}

const TWO_MAN: [KeywordKind; 2] = [KeywordKind::TwoManL, KeywordKind::TwoManR];

/// A p1 copy of `def_id` that a Nerf or a Buff reads in `zone`: a graveyard's has Flashback, so it can be
/// played from there, and a face-down one, set as a Cloaked card is, was given its keywords, since its
/// printed ones are not read until it reveals.
fn copy_in(s: &mut Scenario, def_id: &str, zone: TuneZone) -> String {
    let state = s.state_mut();
    let hand = Zone::Hand { player: P1 };
    let mut card = new_instance(state, def_id, P1, hand);
    let id = card.id.clone();
    let pile = match zone {
        TuneZone::Deck => {
            card.zone = Zone::Library { player: P1 };
            &mut state.players[P1].library
        }
        TuneZone::Hand | TuneZone::Played => &mut state.players[P1].hand,
        TuneZone::Graveyard => {
            card.zone = Zone::Graveyard { player: P1 };
            card.granted_keywords.push(Keyword::Flashback);
            &mut state.players[P1].graveyard
        }
        TuneZone::FaceDown | TuneZone::Field => {
            if zone == TuneZone::FaceDown {
                card.granted_keywords = card_keywords(state, &card);
                card.set_as = Some(SetAs {
                    reveal: RevealAt::Cloaked,
                    set_turn: state.turn,
                    echo: None,
                    revealing: None,
                });
            } else {
                card.face_up = Some(true);
            }
            let row = if zone == TuneZone::Field && def_id != HAZE {
                Row::Units
            } else {
                Row::Backrow
            };
            let options = PlaceOnFieldOptions::default();
            assert!(place_standing_on_field(
                state,
                &mut card,
                slot(P1, row, 1),
                options
            ));
            return id;
        }
        TuneZone::Dormant | TuneZone::Exile => panic!("no copy in {zone:?}"),
    };
    pile.push(card);
    id
}

/// SPEC §6.1's Two-Man-L row: never picked by a Buff or a Nerf, in any zone where the keyword is live.
#[test]
fn r10343020_no_nerf_or_buff_takes_two_man_off_or_gives_it() {
    use TuneDirection::{Degrade, Upgrade};
    const LIVE: [TuneZone; 5] = [
        TuneZone::Hand,
        TuneZone::Deck,
        TuneZone::Played,
        TuneZone::Graveyard,
        TuneZone::FaceDown,
    ];
    for def_id in [SHIELD_MATE, BACK_MATE, HAZE, FIGHTER] {
        for zone in LIVE.into_iter().chain([TuneZone::Field]) {
            let mut s = board(json!({}), json!({}));
            let id = copy_in(&mut s, def_id, zone);
            let card = live(s.state(), &id);
            let as_played = zone == TuneZone::Played;
            assert!(as_played || tune_zone_of(s.state(), &card) == Some(zone));
            for direction in [Degrade, Upgrade] {
                let offers = menu_offers(s.state(), &card, direction, as_played);
                let offered = |item: TuneItem| offers.iter().any(|offer| offer.item.as_ref() == Some(&item));
                for kind in TWO_MAN {
                    assert!(
                        !offered(TuneItem::Remove(kind)) && !offered(TuneItem::Add(kind)),
                        "{def_id} in {zone:?}, {direction:?}: {kind:?} is offered"
                    );
                }
                // Stack acts as the card is played too: its removal shows the zone reads such keywords.
                if direction == Degrade && def_id != FIGHTER {
                    assert_eq!(
                        offered(TuneItem::Remove(KeywordKind::Stack)),
                        zone != TuneZone::Field,
                        "{def_id} in {zone:?}: Stack"
                    );
                }
            }
        }
    }
    for (def_id, kind) in [
        (SHIELD_MATE, KeywordKind::TwoManL),
        (BACK_MATE, KeywordKind::TwoManR),
    ] {
        for (direction, n) in [Degrade, Upgrade]
            .into_iter()
            .flat_map(|to| (0..60).map(move |n| (to, n)))
        {
            register_two_man_fixtures();
            let mut s = scenario(json!({
                "seed": format!("r10343020-tune-{n}"), "active": "p1", "p1": { "hand": [def_id], "field": [def_id] },
            }));
            let hand = s.state().players[P1].hand[0].id.clone();
            for id in [hand, fighter(&s, P1)] {
                tune(&mut s, &id, direction);
                let held = card_keywords(s.state(), s.card(id.as_str()));
                assert!(has_keyword(&held, kind), "{def_id}, {direction:?} {n}: {id}");
            }
        }
    }
}

const LONE_LEFT: &str = "stand-in (0) 1/5 Two-Man-L";
const LONE_RIGHT: &str = "stand-in (0) 3/5 Two-Man-R";
const ANY_WAY: &str = "stand-in (0) 2/5 Stack, Two-Man-L, Two-Man-R";

/// The ways `def` in p1's hand may enter p1's unit zone 1, as the engine lists them.
fn ways_in(s: &Scenario, def: &str) -> Vec<Option<PlaceAt>> {
    s.plays_of(def)
        .into_iter()
        .filter_map(|action| match action {
            ActionBody::Play { zone: Some(zone), .. } if zone.row == Row::Units && zone.lane == 1 => {
                Some(zone.place)
            }
            _ => None,
        })
        .collect()
}

fn rear_ids(s: &Scenario, player: PlayerId, lane: i32) -> Vec<String> {
    rears_at(s.state(), slot(player, Row::Units, lane))
        .iter()
        .map(|card| card.id.clone())
        .collect()
}

#[test]
fn r10742011_two_man_alone_goes_beside_a_unit_and_one_way_in_is_not_asked() {
    for (def, in_front) in [(LONE_LEFT, true), (LONE_RIGHT, false)] {
        let mut s = board(
            json!({ "hand": [def], "field": [{ "def": FIGHTER, "lane": 1 }] }),
            json!({}),
        );
        let unit = fighter(&s, P1);
        assert_eq!(ways_in(&s, def), [None], "{def}");
        s.play(def, json!({ "zone": 1 }));
        let mate = s.card(def).id.clone();
        let (front, rear) = if in_front { (&mate, &unit) } else { (&unit, &mate) };
        assert_eq!(&s.unit_at(P1, 1).id, front, "{def}");
        assert_eq!(rear_ids(&s, P1, 1), std::slice::from_ref(rear), "{def}");
    }
}

#[test]
fn r10742011_each_open_way_in_is_listed_and_the_picked_one_is_taken() {
    let set = || {
        board(
            json!({ "hand": [ANY_WAY, COVER], "field": [{ "def": FIGHTER, "lane": 1 }] }),
            json!({}),
        )
    };
    let s = set();
    let mut ways = ways_in(&s, ANY_WAY);
    ways.sort_by_key(|way| format!("{way:?}"));
    assert_eq!(
        ways,
        [Some(PlaceAt::Left), Some(PlaceAt::Right), Some(PlaceAt::Stack)]
    );
    assert_eq!(ways_in(&s, COVER), [None], "Stack alone asks nothing");
    // The last is an older log's play, which names none.
    for (place, top_is_new, rears) in [
        (Some("stack"), true, 0),
        (Some("left"), true, 1),
        (Some("right"), false, 1),
        (None, true, 1),
    ] {
        let mut s = set();
        let unit = fighter(&s, P1);
        let mut play = json!({ "zone": 1 });
        if let Some(place) = place {
            play["place"] = json!(place);
        }
        s.play(ANY_WAY, play);
        assert_eq!(s.unit_at(P1, 1).id != unit, top_is_new, "{place:?}");
        assert_eq!(rear_ids(&s, P1, 1).len(), rears, "{place:?}");
    }
}

#[test]
fn r10742011_a_way_in_the_card_has_not_is_refused() {
    let mut s = board(
        json!({ "hand": [LONE_LEFT, FIGHTER], "field": [{ "def": FIGHTER, "lane": 1 }] }),
        json!({}),
    );
    for place in ["stack", "right"] {
        s.expect_refused(|s| s.play(LONE_LEFT, json!({ "zone": 1, "place": place })));
    }
    // An empty zone has one way in, which is no placement.
    s.expect_refused(|s| s.play(LONE_LEFT, json!({ "zone": 2, "place": "left" })));
    zones::lock_zone(s.state_mut(), slot(P1, Row::Units, 1));
    assert!(ways_in(&s, LONE_LEFT).is_empty(), "a Locked zone takes none");
}

/// p1 sets a Snare behind its Fighter in lane 1.
fn snared() -> Scenario {
    let mut s = board(
        json!({ "hand": [SNARE], "field": [{ "def": FIGHTER, "lane": 1 }] }),
        json!({ "hand": [NOD] }),
    );
    s.play(SNARE, json!({ "zone": 1, "row": "units" }));
    s
}

#[test]
fn r10742012_a_trap_beside_a_unit_lies_face_down_and_only_its_side_knows_it() {
    let s = snared();
    let snare = s.card(SNARE).clone();
    assert!(lies_on_unit_zone(s.state(), &snare));
    assert!(snare.face_up != Some(true));
    let own = serde_json::to_value(s.view(P1)).unwrap();
    assert_eq!(own["you"]["setInUnits"][0]["card"]["instanceId"], json!(snare.id));
    let other = serde_json::to_value(s.view(P2)).unwrap();
    let set = &other["opponent"]["setInUnits"][0];
    assert_eq!(
        (&set["lane"], &set["behind"], &set["card"]["faceDown"]),
        (&json!(1), &json!(true), &json!(true))
    );
    for hidden in [SNARE, snare.id.as_str()] {
        let seen = serde_json::to_string(&other["opponent"]).unwrap();
        assert!(
            !seen.contains(&format!("\"{hidden}\"")),
            "{hidden} shows to the other seat"
        );
    }
    assert!(other["opponent"]["units"][0].get("rears").is_none());
}

/// Beside a Unit standing in the backrow it is as unseen: no `rears` entry, and a back to the other seat.
#[test]
fn r10742012_a_trap_beside_a_backrow_unit_shows_the_other_seat_a_back() {
    let mut s = board(json!({ "hand": [FLYER, SNARE] }), json!({}));
    s.play(FLYER, json!({ "zone": 1, "row": "backrow" }));
    s.play(SNARE, json!({ "zone": 1, "row": "backrow" }));
    let snare = s.card(SNARE).clone();
    assert!(is_rear(s.state(), &snare) && snare.face_up != Some(true));
    let own = serde_json::to_value(s.view(P1)).unwrap();
    assert_eq!(own["you"]["setInUnits"][0]["card"]["instanceId"], json!(snare.id));
    let other = serde_json::to_value(s.view(P2)).unwrap();
    let side = &other["opponent"];
    let set = &side["setInUnits"][0];
    assert_eq!(
        (&set["row"], &set["lane"], &set["card"]["faceDown"]),
        (&json!("backrow"), &json!(1), &json!(true))
    );
    assert!(side["backrow"][0].get("rears").is_none());
    assert!(
        !serde_json::to_string(&other)
            .unwrap()
            .contains(&format!("\"{}\"", snare.id)),
        "events too"
    );
}

#[test]
fn r10742012_a_trap_on_a_unit_zone_answers_the_enemy() {
    let mut s = snared();
    let before = s.state().players[P2].hero.health;
    s.end_turn();
    s.play(NOD, json!({}));
    assert_eq!(s.state().players[P2].hero.health, before - 1);
    s.expect_in_zone(SNARE, "graveyard");
    assert!(rear_ids(&s, P1, 1).is_empty());
}

#[test]
fn r10742012_a_flickered_trap_on_a_unit_zone_lies_face_down_again() {
    let mut s = snared();
    let snare = s.card(SNARE).clone();
    assert!(run_on_sink(s.state_mut(), |sink| flicker_card(sink, &snare)).0);
    let back = s.card(SNARE).clone();
    assert_ne!(back.id, snare.id, "a fresh id (R227)");
    assert!(lies_on_unit_zone(s.state(), &back));
    assert!(back.face_up != Some(true));
}

#[test]
fn r10742020_the_dead_card_and_the_one_it_leaves_are_cards_like_any_other() {
    for front_dies in [true, false] {
        let mut s = board(
            json!({ "field": [{ "def": FIGHTER, "lane": 1 }] }),
            json!({ "field": [{ "def": WALL, "lane": 1 }] }),
        );
        let unit = fighter(&s, P1);
        let mate = s.state_mut().players[P1].hand.len();
        assert_eq!(mate, 0);
        let mut given = new_instance(s.state_mut(), FIGHTER, P1, Zone::Hand { player: P1 });
        given.granted_keywords.push(Keyword::TwoManR);
        let at = slot(P1, Row::Units, 1);
        let options = PlaceOnFieldOptions { stack: Some(true) };
        assert!(place_standing_on_field(s.state_mut(), &mut given, at, options));
        let rear = given.id.clone();
        assert!(is_rear(s.state(), &live(s.state(), &rear)));
        let (dies, stays) = if front_dies {
            (&unit, &rear)
        } else {
            (&rear, &unit)
        };
        live_mut(s.state_mut(), dies).marked_destroyed = Some(true);
        run_on_sink(s.state_mut(), state_check);
        let dead = s.card(dies.as_str()).clone();
        s.expect_in_zone(dies.as_str(), "graveyard");
        assert_eq!(
            (dead.two_man, dead.granted_keywords.len()),
            (None, 0),
            "front dies: {front_dies}"
        );
        assert_eq!(&s.unit_at(P1, 1).id, stays);
        assert!(!is_rear(s.state(), &live(s.state(), stays)) && rear_ids(&s, P1, 1).is_empty());
        let wall = s.unit_at(P2, 1).id;
        s.end_turn();
        assert!(
            aims(&s, P2, &wall).contains(stays),
            "it is attacked as any Unit is"
        );
    }
}
