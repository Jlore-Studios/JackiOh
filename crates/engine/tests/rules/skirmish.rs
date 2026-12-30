//! Whom a skirmish's attacker may name (R9249022), and what its cards print (R9251000); `crates/run/src/battlegrounds/combat_tests.rs` has the rest.

use jackioh_engine::combat::why_cannot_attack;
use jackioh_engine::config::{SKIRMISH_BACKROW_UNITS, SKIRMISH_KEYWORD_POOL, SKIRMISH_LACKS};
use jackioh_engine::effects::{
    Lasting, LastingTo, buff_this_turn, damage_all, destroy, fill_board, grant_keyword,
    grant_random_keywords, grow_starship, keep_for_good, launch_waiting_starship, random_pool_in,
    random_pool_keywords, set_stats, steal, summon,
};
use jackioh_engine::position::{GamePosition, build_position};
use jackioh_engine::replay::hash_state;
use jackioh_engine::skirmish::{
    FaceNumbers, Skirmish, WaitingStarship, act, attack, build_skirmish, burn_side, cast, death_again,
    launch_waiting, set_down, summon_again, take_back, unit_targets,
};
use jackioh_engine::starship::{dormant_starship_of, launched_starship_of};
use jackioh_engine::subsystems::fuse::{FuseArgs, fuse};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use super::fixtures::generation::{field_trap, register_generation};
use super::fixtures::harness::{
    back_slot, live, live_mut, new_game, put_at, run_as_p1, run_effect, run_on_sink, unit_slot,
};
use super::fixtures::keywords_783::{
    cloaked_mourner, crater_trap, flyer, flying_taunter, grunt, ranged, register_keywords_783,
};
use super::fixtures::spell_verbs::{ping, register_spell_verb_fixtures, riser};
use super::fixtures::starship::register_starship_fixtures;

/// What a grunt, a printed 3/3, is in these skirmishes.
const GRUNT: FaceNumbers = FaceNumbers {
    base: AttackHealth { attack: 2, health: 5 },
    radiant: AttackHealth {
        attack: 4,
        health: 10,
    },
};

fn board(seed: &str) -> GameState {
    let mut state = new_game(seed, None);
    register_keywords_783();
    state.turn = 4;
    state.active = P1;
    state.phase = Phase::Main;
    state
}

fn refusal(state: &GameState, attacker: &str, target: &str) -> String {
    let target = AttackTarget::Unit {
        instance: live(state, target),
    };
    why_cannot_attack(state, &live(state, attacker), &target)
        .err()
        .map(|error| error.message)
        .unwrap_or_default()
}

#[test]
fn r9249022_flying_is_attacked_last_in_a_skirmish_and_as_ever_in_a_game() {
    let mut state = board("r9249022-flying");
    let walker = put_at(&mut state, &grunt().id, unit_slot(P1, 1));
    let bird = put_at(&mut state, &flyer().id, unit_slot(P2, 1));
    assert!(unit_targets(&state, &walker.id).is_empty());
    assert!(refusal(&state, &walker.id, &bird.id).contains("Flying or Ranged"));

    state.skirmish = Some(Skirmish::default());
    assert_eq!(unit_targets(&state, &walker.id), std::slice::from_ref(&bird.id));
    assert_eq!(refusal(&state, &walker.id, &bird.id), "");

    let friend = put_at(&mut state, &grunt().id, unit_slot(P2, 2));
    let archer = put_at(&mut state, &ranged().id, unit_slot(P1, 2));
    assert_eq!(unit_targets(&state, &walker.id), std::slice::from_ref(&friend.id));
    assert!(refusal(&state, &walker.id, &bird.id).contains("Flying or Ranged"));
    assert!(attack(&mut state, &walker.id, &bird.id).is_err());
    assert_eq!(unit_targets(&state, &archer.id), [bird.id.clone(), friend.id]);
}

#[test]
fn r9249022_a_taunt_out_of_reach_binds_only_once_nothing_is_in_reach() {
    let mut state = board("r9249022-taunt");
    state.skirmish = Some(Skirmish::default());
    let walker = put_at(&mut state, &grunt().id, unit_slot(P1, 1));
    put_at(&mut state, &flyer().id, unit_slot(P2, 1));
    let wall = put_at(&mut state, &flying_taunter().id, unit_slot(P2, 3));
    assert_eq!(unit_targets(&state, &walker.id), [wall.id]);
    let ground = put_at(&mut state, &grunt().id, unit_slot(P2, 5));
    assert_eq!(unit_targets(&state, &walker.id), [ground.id]);
}

#[test]
fn r9249022_an_attacker_barred_for_its_own_reasons_stays_barred() {
    let mut state = board("r9249022-own");
    state.skirmish = Some(Skirmish::default());
    let walker = put_at(&mut state, &grunt().id, unit_slot(P1, 1));
    let bird = put_at(&mut state, &flyer().id, unit_slot(P2, 1));
    let card = find_instance_mut(&mut state, &walker.id).expect("the walker");
    card.frozen = Some(9);
    assert!(unit_targets(&state, &walker.id).is_empty());
    assert!(refusal(&state, &walker.id, &bird.id).contains("Frozen"));
}

/// `view`'s Attack and maximum Health.
fn stats(state: &GameState, id: &str) -> (i32, i32) {
    let view = unit_view(state, &live(state, id));
    (view.attack, view.max_health)
}

/// The Units standing in a side's backrow.
fn behind(state: &GameState, player: PlayerId) -> usize {
    standing_units_of(state, player).len()
}

#[test]
fn r9948000_a_skirmishs_backrow_takes_no_more_units_than_fit_however_they_come() {
    let flier = flyer().id;
    let summon_one = || summon(json_as(json!({ "defId": flyer().id })));
    let fill = || fill_board(json_as(json!({ "defId": flyer().id })));
    for (skirmish, most) in [(true, SKIRMISH_BACKROW_UNITS), (false, 5)] {
        let full = || {
            let mut state = board("r9948000");
            state.skirmish = skirmish.then(Skirmish::default);
            for lane in 1..=5 {
                put_at(&mut state, &grunt().id, unit_slot(P1, lane));
            }
            state
        };
        let mut state = full();
        for _ in 0..6 {
            run_as_p1(&mut state, summon_one());
        }
        assert_eq!(behind(&state, P1), most, "summoned one by one");
        let mut state = full();
        run_as_p1(&mut state, fill());
        assert_eq!(behind(&state, P1), most, "summoned at once");
    }

    // One taken from the other side's backrow has a lane, or nowhere to go.
    let mut state = board("r9948000-steal");
    state.skirmish = Some(Skirmish::default());
    for player in [P2, P1] {
        for lane in 1..=5 {
            put_at(&mut state, &grunt().id, unit_slot(player, lane));
        }
    }
    for _ in 0..SKIRMISH_BACKROW_UNITS {
        run_as_p1(&mut state, summon_one());
        run_effect(&mut state, summon_one(), P2);
    }
    let gone = live(&state, &active_units_of(&state, P1)[0].id);
    let target = json!({ "of": "instance", "instanceId": gone.id });
    run_as_p1(&mut state, destroy(json_as(json!({ "target": target }))));
    run_on_sink(&mut state, state_check);
    let taken = standing_units_of(&state, P2)[0].id.clone();
    run_as_p1(&mut state, steal(json_as(json!({ "instanceId": taken }))));
    assert_eq!(
        (behind(&state, P1), behind(&state, P2)),
        (SKIRMISH_BACKROW_UNITS, 1)
    );
    let slot = slot_of(&state, &live(&state, &taken)).expect("it stands");
    assert_eq!(
        (slot.player, slot.row, slot.lane),
        (P1, Row::Units, gone_lane(&gone))
    );
    assert_eq!(live(&state, &taken).def_id, flier);
}

fn gone_lane(card: &CardInstance) -> i32 {
    match card.zone {
        Zone::Field { lane, .. } => lane,
        _ => 0,
    }
}

#[test]
fn r9251000_a_skirmish_keeps_a_cards_numbers_through_reborn_resummon_and_radiant() {
    let mut state = board("r9251000");
    let id = grunt().id;
    let unit = put_at(&mut state, &id, unit_slot(P1, 1));
    assert_eq!(stats(&state, &unit.id), (3, 3), "a game reads the card");
    state.skirmish = Some(Skirmish {
        numbers: [(id.clone(), GRUNT)].into(),
        ..Skirmish::default()
    });
    assert_eq!(stats(&state, &unit.id), (2, 5));
    let bird = put_at(&mut state, &flyer().id, unit_slot(P2, 1));
    let printed = flyer().base;
    assert_eq!(
        stats(&state, &bird.id),
        (printed.attack.unwrap(), printed.health.unwrap()),
        "a card it does not name"
    );

    live_mut(&mut state, &unit.id).radiant = true;
    assert_eq!(stats(&state, &unit.id), (4, 10));
    live_mut(&mut state, &unit.id).radiant = false;

    // Back by Reborn, then from the graveyard: R78 resets it each time.
    let target = json!({ "of": "instance", "instanceId": unit.id });
    let reborn = json_as(json!({ "target": target, "keyword": { "kind": "Reborn" } }));
    run_as_p1(&mut state, grant_keyword(reborn));
    run_as_p1(&mut state, destroy(json_as(json!({ "target": target }))));
    run_on_sink(&mut state, state_check);
    let back = active_units_of(&state, P1)[0].clone();
    let spent = !has_keyword(&unit_view(&state, &back).keywords, KeywordKind::Reborn);
    assert!(back.id == unit.id && spent, "it came back by Reborn");
    assert_eq!(stats(&state, &back.id), (2, 5));
    run_as_p1(&mut state, destroy(json_as(json!({ "target": target }))));
    run_on_sink(&mut state, state_check);
    assert!(active_units_of(&state, P1).is_empty());
    run_as_p1(&mut state, summon(json_as(json!({ "instance": target }))));
    assert_eq!(stats(&state, &unit.id), (2, 5));

    let set = json_as(json!({ "target": target, "attack": 7, "health": 8 }));
    run_as_p1(&mut state, set_stats(set));
    assert_eq!(stats(&state, &unit.id), (7, 8), "Set Stats wins");
}

#[test]
fn r9251000_a_fusion_sums_a_skirmishs_numbers() {
    let mut state = board("r9251000-fuse");
    let id = grunt().id;
    state.skirmish = Some(Skirmish {
        numbers: [(id.clone(), GRUNT)].into(),
        ..Skirmish::default()
    });
    let [kept, other] = [1, 2].map(|lane| put_at(&mut state, &id, unit_slot(P1, lane)));
    let fused = run_on_sink(&mut state, |sink| {
        fuse(
            sink,
            FuseArgs {
                ingredients: vec![kept.clone(), other],
                target: Some(kept),
                ..FuseArgs::default()
            },
        )
    })
    .0
    .expect("the fusion is made");
    assert_eq!(stats(&state, &fused.id), (4, 10));
    live_mut(&mut state, &fused.id).radiant = true;
    assert_eq!(stats(&state, &fused.id), (8, 20));
}

#[test]
fn r9251000_a_skirmish_settles_at_its_numbers() {
    register_keywords_783();
    let id = grunt().id;
    let position: GamePosition = json_as(json!({
        "seed": "settled", "turn": 1, "active": "p1",
        "p1": { "field": [{ "def": id, "damage": 4 }] },
    }));
    assert!(
        active_units_of(&build_position(&position).expect("a game"), P1).is_empty(),
        "a 3/3"
    );
    let state = build_skirmish(&position, [(id, GRUNT)].into()).expect("a skirmish");
    let unit = active_units_of(&state, P1)[0].clone();
    assert_eq!((stats(&state, &unit.id), unit.damage), ((2, 5), 4));
}

/// `board`, with a Dormant Starship to summon.
fn fleet_board(seed: &str) -> GameState {
    let state = board(seed);
    register_starship_fixtures();
    register_keywords_783();
    state
}

/// A grunt that is a Starship Piece dies on p1's lane 1.
fn piece_dies(state: &mut GameState) -> String {
    let unit = put_at(state, &grunt().id, unit_slot(P1, 1));
    let target = json!({ "of": "instance", "instanceId": unit.id });
    let piece = json_as(json!({ "target": target, "keyword": { "kind": "Starship Piece" } }));
    run_as_p1(state, grant_keyword(piece));
    run_as_p1(state, destroy(json_as(json!({ "target": target }))));
    run_on_sink(state, state_check);
    unit.id
}

fn moored(state: &GameState) -> Option<CardInstance> {
    dormant_starship_of(state, P1).cloned()
}

#[test]
fn r9253000_a_piece_outside_a_skirmish_still_builds_its_ship_on_the_board() {
    let mut state = fleet_board("r9253000-game");
    piece_dies(&mut state);
    let ship = moored(&state).expect("a Dormant Starship");
    assert_eq!(stats(&state, &ship.id), (3, 3));
    assert!(state.skirmish.is_none());
    // In a skirmish the same death takes no zone, and the ship is made as it launches.
    let mut state = fleet_board("r9253000-skirmish");
    state.skirmish = Some(Skirmish {
        numbers: [(grunt().id, GRUNT)].into(),
        ..Skirmish::default()
    });
    let other = put_at(&mut state, &grunt().id, unit_slot(P1, 2));
    piece_dies(&mut state);
    assert!(moored(&state).is_none());
    assert_eq!(state.skirmish.as_ref().expect("one").starships.p1.pieces.len(), 1);
    assert!(!launch_waiting(&mut state, P1), "a Unit still stands");

    // Once a skirmish.
    state.skirmish.as_mut().expect("one").starships.p1.ready = true;
    launched_with_nobody_left(&mut state, &other.id);
    piece_dies(&mut state);
    run_as_p1(&mut state, launch_waiting_starship());
    assert!(!launch_waiting(&mut state, P1) && !launch_waiting(&mut state, P2));
    assert!(pieces_waiting(&state).is_empty());
}

fn kill(state: &mut GameState, id: &str) {
    let target = json!({ "of": "instance", "instanceId": id });
    run_as_p1(state, destroy(json_as(json!({ "target": target }))));
    run_on_sink(state, state_check);
}

fn pieces_waiting(state: &GameState) -> &[StarshipPieceRecord] {
    &state.skirmish.as_ref().expect("one").starships.p1.pieces
}

/// p1's own Starship, launched as its Unit `last` falls: its Attack and Health.
fn launched_with_nobody_left(state: &mut GameState, last: &str) -> (i32, i32) {
    kill(state, last);
    assert!(launch_waiting(state, P1));
    let ship = active_units_of(state, P1).last().expect("launched").id.clone();
    stats(state, &ship)
}

#[test]
fn r9264002_a_piece_brings_half_its_stats_rounded_up() {
    let mut state = fleet_board("r9264002");
    state.skirmish = Some(Skirmish {
        numbers: [(grunt().id, GRUNT)].into(),
        ..Skirmish::default()
    });
    let last = put_at(&mut state, &grunt().id, unit_slot(P1, 2));
    piece_dies(&mut state);
    piece_dies(&mut state);
    let mut two = state.clone();
    kill(&mut two, &last.id);
    assert!(!launch_waiting(&mut two, P1), "two pieces are too few");
    two.skirmish.as_mut().expect("one").starships.p1.ready = true;
    assert!(
        launch_waiting(&mut two, P1),
        "but for one that waited from the start"
    );
    piece_dies(&mut state);
    // Three 2/5s, each a 1/3 in the Starship.
    assert_eq!(launched_with_nobody_left(&mut state, &last.id), (3, 9));
}

#[test]
fn r9264003_a_starship_a_card_asks_for_is_a_copy_and_the_pieces_wait_on() {
    let mut state = fleet_board("r9264003");
    state.skirmish = Some(Skirmish {
        numbers: [(grunt().id, GRUNT)].into(),
        ..Skirmish::default()
    });
    let last = put_at(&mut state, &grunt().id, unit_slot(P1, 2));
    piece_dies(&mut state);
    run_as_p1(&mut state, launch_waiting_starship());
    assert!(launch_waiting(&mut state, P1));
    let copy = launched_starship_of(&state, P1).expect("launched").id.clone();
    assert_eq!(stats(&state, &copy), (1, 3));
    assert_eq!(active_units_of(&state, P1).len(), 2);
    assert!(!launch_waiting(&mut state, P1), "it was asked for once");
    assert_eq!(pieces_waiting(&state).len(), 1);

    // The side's own still comes, with that piece and the next two.
    piece_dies(&mut state);
    piece_dies(&mut state);
    kill(&mut state, &copy);
    assert_eq!(launched_with_nobody_left(&mut state, &last.id), (3, 9));
    assert!(pieces_waiting(&state).is_empty());
}

#[test]
fn r9253000_a_card_that_asks_with_no_piece_waiting_asks_for_nothing() {
    let mut state = fleet_board("r9253000-early");
    state.skirmish = Some(Skirmish::default());
    put_at(&mut state, &grunt().id, unit_slot(P1, 2));
    run_as_p1(&mut state, launch_waiting_starship());
    piece_dies(&mut state);
    assert!(!launch_waiting(&mut state, P1));
}

#[test]
fn r9255005_with_every_zone_taken_and_nobody_to_fight_a_starship_lands_on_a_dormant_unit() {
    let mut state = fleet_board("r9255005");
    state.skirmish = Some(Skirmish::default());
    piece_dies(&mut state);
    let sleepers: Vec<String> = (1..=UNIT_ZONES)
        .map(|lane| put_at(&mut state, &grunt().id, unit_slot(P1, lane)).id)
        .collect();
    for lane in 1..=BACKROW_ZONES {
        put_at(&mut state, &crater_trap().id, back_slot(P1, lane));
    }
    run_as_p1(&mut state, launch_waiting_starship());
    assert!(
        !launch_waiting(&mut state, P1),
        "one asked for waits for a zone while a Unit fights"
    );
    for id in &sleepers {
        live_mut(&mut state, id).slumber = Some(Slumber { turns: None });
    }
    assert!(launch_waiting(&mut state, P1));
    let ship = launched_starship_of(&state, P1).expect("launched").id.clone();
    let fighting: Vec<String> = active_units_of(&state, P1)
        .iter()
        .map(|unit| unit.id.clone())
        .collect();
    assert_eq!(fighting, [ship]);
    assert!(
        sleepers.iter().all(|id| find_instance(&state, id).is_some()),
        "it lies on one"
    );
}

#[test]
fn r9253002_a_reborn_unit_outside_a_skirmish_resets_as_ever() {
    let mut state = board("r9253002");
    let unit = put_at(&mut state, &grunt().id, unit_slot(P1, 1));
    let target = json!({ "of": "instance", "instanceId": unit.id });
    let set = json_as(json!({ "target": target, "attack": 7, "health": 8 }));
    run_as_p1(&mut state, set_stats(set));
    let reborn = json_as(json!({ "target": target, "keyword": { "kind": "Reborn" } }));
    run_as_p1(&mut state, grant_keyword(reborn));
    run_as_p1(&mut state, destroy(json_as(json!({ "target": target }))));
    run_on_sink(&mut state, state_check);
    let back = active_units_of(&state, P1)[0].clone();
    assert_eq!(back.id, unit.id);
    assert_eq!(unit_view(&state, &back).attack, 3, "what it prints");
    assert_eq!(unit_view(&state, &back).health, 1);
}

#[test]
fn r9253001_burn_ticks_for_the_side_named_and_no_other() {
    let mut state = board("r9253001");
    state.skirmish = Some(Skirmish::default());
    let [ours, theirs] = [P1, P2].map(|player| put_at(&mut state, &grunt().id, unit_slot(player, 1)).id);
    assert!(!burn_side(&mut state, P1), "nothing burns");
    for id in [&ours, &theirs] {
        live_mut(&mut state, id).counters.burn = Some(2);
    }
    assert!(burn_side(&mut state, P1));
    let damage = |state: &GameState, id: &str| live(state, id).damage;
    assert_eq!((damage(&state, &ours), damage(&state, &theirs)), (2, 0));
    assert!(!burn_side(&mut state, P1), "it is gone");
}

#[test]
fn r9254000_a_skirmish_casts_a_spell_for_a_side() {
    let mut state = board("r9254000");
    // In place of the keywords' cards: the state is made first, the cards of the Spell after it.
    register_spell_verb_fixtures();
    let unit = put_at(&mut state, &riser.id, unit_slot(P1, 3));
    let before = hash_state(&state);
    assert!(cast(&mut state, P2, &ping.id, false).is_err(), "not a skirmish");
    assert_eq!(hash_state(&state), before);

    state.skirmish = Some(Skirmish::default());
    let before = hash_state(&state);
    for wrong in [&riser.id, "no-such-card"] {
        assert!(cast(&mut state, P2, wrong, false).is_err(), "{wrong} is no Spell");
    }
    assert_eq!(hash_state(&state), before, "a refused cast changes nothing");

    let mana = state.players.p2.mana.current;
    cast(&mut state, P2, &ping.id, true).expect("a cast");
    assert!(state.pending.is_none(), "it asks for no target");
    assert_eq!(live(&state, &unit.id).damage, 1);
    assert_eq!(state.players.p2.mana.current, mana, "it is free");
    let step = &state.applied.last().expect("a step").events;
    let played = step.iter().find_map(|event| match event {
        GameEvent::CardPlayed {
            player,
            def_id,
            cost_paid,
            ..
        } => Some((*player, def_id.as_str(), *cost_paid)),
        _ => None,
    });
    assert_eq!(played, Some((P2, ping.id.as_str(), 0)));
    let spent = &state.players.p2.graveyard;
    assert!(
        spent
            .last()
            .is_some_and(|card| card.def_id == ping.id && card.radiant)
    );
}

/// `board` as a skirmish, whose steps the driver's perks are made of.
fn perk_board(seed: &str) -> GameState {
    let mut state = board(seed);
    state.skirmish = Some(Skirmish::default());
    state
}

#[test]
fn r9255000_effects_run_for_the_side_named_as_one_step() {
    let mut state = perk_board("r9255000-act");
    put_at(&mut state, &grunt().id, unit_slot(P1, 1));
    let theirs = put_at(&mut state, &grunt().id, unit_slot(P2, 1));
    let hit = damage_all(json_as(json!({ "amount": 3, "side": "enemy" })));
    let call = summon(json_as(json!({ "defId": grunt().id })));
    act(&mut state, P1, &[hit, call]).expect("a step");
    assert_eq!(state.skirmish.as_ref().map(|skirmish| skirmish.steps), Some(1));
    assert!(find_instance(&state, &theirs.id).is_none_or(|unit| unit.zone.z() == ZoneName::Graveyard));
    assert_eq!(active_units_of(&state, P1).len(), 2);
    assert_eq!(active_units_of(&state, P2).len(), 0);
}

#[test]
fn r9255000_a_death_runs_again_off_the_card_as_it_stood() {
    let mut state = perk_board("r9255000-death");
    let unit = put_at(&mut state, &cloaked_mourner().id, unit_slot(P1, 1));
    let stood = live(&state, &unit.id);
    let target = json!({ "of": "instance", "instanceId": unit.id });
    act(&mut state, P1, &[destroy(json_as(json!({ "target": target })))]).expect("a step");
    let deaths = |state: &GameState| {
        let events = &state.applied.last().expect("a step").events;
        let hook = |event: &&GameEvent| matches!(event, GameEvent::HookResolving { source_id, hook: HookKind::Death, .. } if *source_id == unit.id);
        events.iter().filter(hook).count()
    };
    assert_eq!(deaths(&state), 1);
    death_again(&mut state, &stood, 2).expect("a step");
    assert_eq!(deaths(&state), 2);
    death_again(&mut state, &stood, 0).expect("a step");
    assert_eq!(deaths(&state), 0);
}

#[test]
fn r9255000_a_unit_gone_is_summoned_again_as_it_stood() {
    let mut state = perk_board("r9255000-again");
    let unit = put_at(&mut state, &grunt().id, unit_slot(P1, 4));
    let card = live_mut(&mut state, &unit.id);
    card.radiant = true;
    card.buffs = AttackHealth { attack: 2, health: 1 };
    card.granted_keywords = vec![Keyword::Taunt];
    card.damage = 1;
    let (stood, was) = (live(&state, &unit.id), stats(&state, &unit.id));
    let target = json!({ "of": "instance", "instanceId": unit.id });
    act(&mut state, P1, &[destroy(json_as(json!({ "target": target })))]).expect("a step");
    summon_again(&mut state, &stood).expect("a step");
    let back = active_units_of(&state, P1)[0].clone();
    assert_eq!((stats(&state, &back.id), back.damage), (was, 0));
    assert!(back.radiant && has_keyword(&unit_view(&state, &back).keywords, KeywordKind::Taunt));
    assert_eq!(
        back.zone,
        Zone::Field {
            player: P1,
            row: Row::Units,
            lane: 1
        }
    );
}

#[test]
fn r9255000_a_spent_trap_is_set_again_face_down() {
    let mut state = perk_board("r9255000-trap");
    let mut spent = new_instance(&mut state, &crater_trap().id, P1, Zone::Graveyard { player: P1 });
    spent.radiant = true;
    state.players[P1].graveyard.push(spent.clone());
    let target = json!({ "of": "instance", "instanceId": spent.id });
    let set = json_as(json!({ "instance": target, "lane": 2, "radiant": true }));
    act(&mut state, P1, &[summon(set)]).expect("a step");
    let set = card_at(&state, back_slot(P1, 2)).expect("the Trap").clone();
    assert_eq!((set.def_id.as_str(), set.radiant), (spent.def_id.as_str(), true));
    assert!(state.players[P1].graveyard.is_empty());
    let seen = serde_json::to_string(&view_for(&state, P2)).expect("a view");
    assert!(!seen.contains(&crater_trap().id), "face down");
}

#[test]
fn r9255000_a_field_trap_that_revealed_is_set_again_where_it_stands() {
    let mut state = perk_board("r9255000-field-trap");
    register_generation();
    let trap = put_at(&mut state, &field_trap.id, back_slot(P1, 2));
    let plain = put_at(&mut state, &crater_trap().id, back_slot(P1, 3));
    let card = live_mut(&mut state, &trap.id);
    card.memory.insert("tavernTier".into(), json!(4));
    let was = card.clone();
    card.face_up = Some(true);
    card.memory.insert("sprung".into(), json!(true));
    let named = |state: &GameState| {
        let seen = serde_json::to_string(&view_for(state, P2)).expect("a view");
        seen.contains(&format!("\"{}\"", field_trap.id))
    };
    assert!(named(&state));
    set_down(&mut state, &was).expect("a step");
    let card = live(&state, &trap.id);
    assert_eq!((card.face_up, &card.memory), (Some(false), &was.memory));
    assert_eq!(card.zone, trap.zone);
    assert!(!named(&state), "face down");
    let before = hash_state(&state);
    assert!(
        set_down(&mut state, &plain).is_err(),
        "a Trap is spent as it springs"
    );
    assert_eq!(hash_state(&state), before);
}

#[test]
fn r9255000_a_keyword_lent_is_taken_back() {
    let mut state = perk_board("r9255000-lend");
    let unit = put_at(&mut state, &grunt().id, unit_slot(P1, 1));
    let strikes_first = |state: &GameState| {
        let keywords = unit_view(state, &live(state, &unit.id)).keywords;
        has_keyword(&keywords, KeywordKind::FirstStrike)
    };
    let target = json!({ "of": "instance", "instanceId": unit.id });
    let lend = json_as(json!({ "target": target, "keyword": { "kind": "First Strike" } }));
    act(&mut state, P1, &[grant_keyword(lend)]).expect("a step");
    assert!(strikes_first(&state));
    take_back(&mut state, &unit.id, KeywordKind::FirstStrike);
    assert!(!strikes_first(&state));
}

/// R9944000's three and R9968000's five.
const GONE: [Keyword; 9] = [
    Keyword::Immutable,
    Keyword::Lifesteal,
    Keyword::Rush,
    Keyword::Deft,
    Keyword::Evasive,
    Keyword::Frenzy,
    Keyword::Pierce,
    Keyword::Trample,
    Keyword::ImmuneToSpells,
];

#[test]
fn r9964002_r9944000_r9968000_a_skirmish_strips_what_it_lacks_and_lands_no_grant_of_one() {
    assert!(GONE.iter().map(Keyword::kind).eq(SKIRMISH_LACKS));
    let mut state = board("r9944000-strip");
    let unit = put_at(&mut state, &grunt().id, unit_slot(P1, 1));
    let card = live_mut(&mut state, &unit.id);
    card.granted_keywords = GONE.into_iter().chain([Keyword::Taunt]).collect();
    let held = |state: &GameState| unit_view(state, &live(state, &unit.id)).keywords;
    assert_eq!(held(&state).len(), GONE.len() + 1, "a game keeps them all");
    assert!(is_immutable(&state, &live(&state, &unit.id)));

    state.skirmish = Some(Skirmish::default());
    assert_eq!(held(&state), [Keyword::Taunt]);
    assert!(!is_immutable(&state, &live(&state, &unit.id)));

    let target = json!({ "of": "instance", "instanceId": unit.id });
    let give = |keyword: Keyword| grant_keyword(json_as(json!({ "target": target, "keyword": keyword })));
    let lend = buff_this_turn(json_as(
        json!({ "target": target, "attack": 1, "keywords": [Keyword::Rush, Keyword::Cleave] }),
    ));
    let grants: Vec<_> = GONE
        .into_iter()
        .chain([Keyword::Reborn])
        .map(give)
        .chain([lend])
        .collect();
    act(&mut state, P1, &grants).expect("a step");
    let told: Vec<&Keyword> = collect_events!(
        &state.applied.last().expect("a step").events,
        GameEvent::KeywordGranted { keyword, .. } => keyword
    );
    assert_eq!(told, [&Keyword::Reborn, &Keyword::Cleave]);
    assert_eq!(held(&state), [Keyword::Taunt, Keyword::Reborn, Keyword::Cleave]);
}

#[test]
fn r9968000_a_random_keyword_in_a_skirmish_is_from_its_own_list_and_none_comes_twice() {
    let mut state = board("r9968000-pool");
    let unit = put_at(&mut state, &grunt().id, unit_slot(P1, 1));
    assert_eq!(random_pool_in(&state), random_pool_keywords());
    state.skirmish = Some(Skirmish::default());
    let target = json!({ "of": "instance", "instanceId": unit.id });
    let every = random_pool_keywords().len();
    let roll = grant_random_keywords(json_as(json!({ "target": target, "count": every })));
    act(&mut state, P1, &[roll]).expect("a step");
    let mut given: Vec<&str> = live(&state, &unit.id)
        .granted_keywords
        .iter()
        .map(|keyword| keyword.kind().as_str())
        .collect();
    let mut list = SKIRMISH_KEYWORD_POOL.to_vec();
    given.sort_unstable();
    list.sort_unstable();
    assert_eq!(given, list);
}

#[test]
fn r9965000_what_a_skirmish_leaves_for_good_is_added_up_by_player_and_by_whose_it_is() {
    let gain = |attack: i32, health: i32| AttackHealth { attack, health };
    let beasts = || LastingTo::Kin { name: "Beast".into() };
    let unit = LastingTo::Unit {
        instance_id: "u1".into(),
    };
    let mut state = board("r9965000");
    run_as_p1(&mut state, keep_for_good(beasts(), gain(1, 1)));
    assert!(state.skirmish.is_none(), "a game keeps none of it");
    state.skirmish = Some(Skirmish::default());
    let own = [
        keep_for_good(beasts(), gain(1, 2)),
        keep_for_good(unit.clone(), gain(5, 0)),
        keep_for_good(beasts(), gain(1, 1)),
    ];
    act(&mut state, P1, &own).expect("a step");
    act(&mut state, P2, &own[..1]).expect("a step");
    let kept = |player, to, gained| Lasting { player, to, gained };
    assert_eq!(
        state.skirmish.expect("one").lasting,
        [
            kept(P1, beasts(), gain(2, 3)),
            kept(P1, unit, gain(5, 0)),
            kept(P2, beasts(), gain(1, 2)),
        ]
    );
}

#[test]
fn r9965002_a_starship_that_waits_or_flies_has_what_its_side_gave_it() {
    let mut state = fleet_board("r9965002");
    state.skirmish = Some(Skirmish {
        numbers: [(grunt().id, GRUNT)].into(),
        ..Skirmish::default()
    });
    let give = || grow_starship(AttackHealth { attack: 2, health: 1 });
    let last = put_at(&mut state, &grunt().id, unit_slot(P1, 2));
    piece_dies(&mut state);
    act(&mut state, P1, &[give(), launch_waiting_starship()]).expect("a step");
    assert!(launch_waiting(&mut state, P1));
    let copy = launched_starship_of(&state, P1).expect("launched").id.clone();
    assert_eq!(
        stats(&state, &copy),
        (3, 4),
        "a 1/3 of one piece, and what it was given"
    );
    act(&mut state, P1, &[give()]).expect("a step");
    assert_eq!(stats(&state, &copy), (5, 5), "it flies already");
    assert_eq!(stats(&state, &last.id), (2, 5));

    // Its own Starship, with all of it. The other side's has none.
    state.skirmish.as_mut().expect("one").starships.p1.ready = true;
    kill(&mut state, &copy);
    assert_eq!(launched_with_nobody_left(&mut state, &last.id), (5, 5));
    let skirmish = state.skirmish.as_ref().expect("one");
    assert_eq!(skirmish.starships.p2, WaitingStarship::default());
    assert_eq!(skirmish.lasting.len(), 1);
}
