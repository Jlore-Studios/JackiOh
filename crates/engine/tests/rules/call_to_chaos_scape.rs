//! Stinkyscape #151's entry builders (`subsystems/call_to_chaos_scape.rs`; the table is the cards crate's
//! data) summoning or adding the set's cards, on `fixtures::call_to_chaos_stinkyscape`: the Corvettes, the
//! Drone Battleship's pile (R1842000), the Interceptor in every zone (R1882007), the Starship Pieces
//! (R1878000), the Weapons, numbers tuned (R3135001, R5700058, R9131006); each `_before_5700` or `_before_9131`
//! builder as before that issue.

use jackioh_engine::config::{
    BACKROW_ZONES, CHAOS_SCAPE_CORVETTE_INTERCEPTORS, CHAOS_SCAPE_CORVETTES, CHAOS_SCAPE_CREDITS,
    CHAOS_SCAPE_FUSED_PIECES, CHAOS_SCAPE_HAND_PIECES, CHAOS_SCAPE_LOT_PRICE,
    CHAOS_SCAPE_STACKED_INTERCEPTORS, CHAOS_SCAPE_SYSTEMS, CHAOS_SCAPE_WEAPONS, CHAOS_STINKYSCAPE_COST,
    UNIT_ZONES,
};
use jackioh_engine::subsystems::call_to_chaos_scape::{
    scape_battleship, scape_corvettes, scape_corvettes_before_5700, scape_corvettes_before_9131,
    scape_interceptors, scape_interceptors_before_5700, scape_interceptors_before_9131, scape_pieces,
    scape_weapons, scape_weapons_before_5700,
};
use jackioh_engine::testkit::PlayerId::P1;
use jackioh_engine::testkit::*;

use crate::rules::fixtures::call_to_chaos_stinkyscape::{
    CORVETTE, INTERCEPTOR, MELTDOWN, PIECES, PROPAGATION, SHIELD, WEAPONS, stinkyscape_game as game,
};
use crate::rules::fixtures::harness::{put_at, slot};

/// Run `effect` as p1's from a resolving fixture card, then the check.
fn run(state: &mut GameState, effect: Effect) -> Vec<GameEvent> {
    let me = new_instance(&mut *state, CORVETTE, P1, Zone::Resolving { player: P1 });
    let (mut events, mut rng) = events_and_rng(state);
    {
        let mut sink = EngineSink::new(&mut *state, &mut events, &mut rng);
        let options = HookOptions {
            controller: Some(P1),
            ..HookOptions::default()
        };
        {
            let mut ctx = make_context(&mut sink, Some(&me), options);
            apply_effects(&[effect], &mut ctx);
        }
        state_check(&mut sink);
    }
    state.rng_cursor = rng.cursor();
    events
}

/// p1's unit zones, each pile's definitions top first (§3.2).
fn piles(state: &GameState) -> Vec<Vec<String>> {
    state
        .players
        .p1
        .units
        .iter()
        .map(|pile| pile.iter().flatten().map(|card| card.def_id.clone()).collect())
        .collect()
}

/// p1's backrow, each zone's top.
fn backrow_tops(state: &GameState) -> Vec<Option<String>> {
    (1..=BACKROW_ZONES)
        .map(|lane| card_at(state, slot(P1, Row::Backrow, lane)).map(|card| card.def_id.clone()))
        .collect()
}

#[test]
fn r3135001_r5700058_the_tuned_numbers_and_the_modes_left_alone() {
    assert_eq!(
        (
            CHAOS_SCAPE_CORVETTES,
            CHAOS_SCAPE_CORVETTE_INTERCEPTORS,
            CHAOS_SCAPE_HAND_PIECES,
            CHAOS_SCAPE_FUSED_PIECES
        ),
        (1, 1, 3, 2)
    );
    assert_eq!(
        (
            CHAOS_SCAPE_SYSTEMS,
            CHAOS_SCAPE_WEAPONS,
            CHAOS_SCAPE_LOT_PRICE,
            CHAOS_SCAPE_CREDITS
        ),
        (2, 3, 20, 20)
    );
}

#[test]
fn r5700058_r9131006_the_corvettes_entry_summons_a_drone_corvette_and_an_interceptor_and_as_before() {
    let mut state = game("scape-corvettes");
    run(&mut state, scape_corvettes());
    let drones = piles(&state).concat();
    assert_eq!(drones, vec![CORVETTE, INTERCEPTOR]);
    let mut state = game("scape-corvettes");
    run(&mut state, scape_corvettes_before_9131());
    assert_eq!(piles(&state).concat(), vec![CORVETTE, INTERCEPTOR, INTERCEPTOR]);
    let mut state = game("scape-corvettes");
    run(&mut state, scape_corvettes_before_5700());
    assert_eq!(piles(&state).concat(), vec![CORVETTE.to_string(); 2]);
}

#[test]
fn r1842000_the_battleship_entry_summons_its_three_layers_as_one_pile_the_shield_on_top() {
    let mut state = game("scape-battleship");
    run(&mut state, scape_battleship());
    let piles: Vec<Vec<String>> = piles(&state)
        .into_iter()
        .filter(|pile| !pile.is_empty())
        .collect();
    assert_eq!(
        piles,
        vec![vec![
            SHIELD.to_string(),
            PROPAGATION.to_string(),
            MELTDOWN.to_string()
        ]]
    );
}

#[test]
fn r5700059_r9131006_the_interceptors_entry_tops_three_backrow_zones_before_9131_all_before_5700_none() {
    let mut state = game("scape-interceptors-backrow");
    put_at(&mut state, INTERCEPTOR, slot(P1, Row::Backrow, 2));
    run(&mut state, scape_interceptors());
    let topped = CHAOS_SCAPE_STACKED_INTERCEPTORS - UNIT_ZONES;
    assert_eq!(topped, 3, "eight in all, the unit zones first");
    let expected: Vec<Option<String>> = (1..=BACKROW_ZONES)
        .map(|lane| (lane <= topped).then(|| INTERCEPTOR.to_string()))
        .collect();
    assert_eq!(backrow_tops(&state), expected);
    let beneath: Vec<&str> = beneath_at(&state, slot(P1, Row::Backrow, 2))
        .iter()
        .map(|card| card.def_id.as_str())
        .collect();
    assert_eq!(beneath, vec![INTERCEPTOR]);
    let mut state = game("scape-interceptors-backrow");
    run(&mut state, scape_interceptors_before_9131());
    assert_eq!(
        backrow_tops(&state),
        vec![Some(INTERCEPTOR.to_string()); BACKROW_ZONES as usize]
    );
    let mut state = game("scape-interceptors-backrow");
    run(&mut state, scape_interceptors_before_5700());
    assert_eq!(backrow_tops(&state), vec![None; BACKROW_ZONES as usize]);
}

#[test]
fn r1882007_the_interceptors_entry_tops_every_unit_zone_a_unit_standing_in_one_included() {
    let mut state = game("scape-interceptors");
    put_at(&mut state, CORVETTE, slot(P1, Row::Units, 2));
    run(&mut state, scape_interceptors());
    let piles = piles(&state);
    assert_eq!(piles.len(), UNIT_ZONES as usize);
    for (lane, pile) in piles.iter().enumerate() {
        assert_eq!(
            pile.first().map(String::as_str),
            Some(INTERCEPTOR),
            "lane {}",
            lane + 1
        );
    }
    assert_eq!(piles[1], vec![INTERCEPTOR.to_string(), CORVETTE.to_string()]);
}

#[test]
fn r1878000_r3135001_the_pieces_entry_adds_three_starship_pieces_at_zero() {
    let mut state = game("scape-pieces");
    run(&mut state, scape_pieces());
    let hand = &state.players.p1.hand;
    assert_eq!(hand.len(), 3);
    for card in hand {
        assert!(PIECES.contains(&card.def_id.as_str()), "{}", card.def_id);
        assert_eq!(card.cost_override, Some(CHAOS_STINKYSCAPE_COST));
    }
}

#[test]
fn r5700058_the_weapons_entry_adds_three_base_weapons_at_zero_before_5700_two_radiant_ones() {
    for (effect, count, radiant) in [
        (scape_weapons(), CHAOS_SCAPE_WEAPONS, false),
        (scape_weapons_before_5700(), 2, true),
    ] {
        let mut state = game("scape-weapons");
        run(&mut state, effect);
        let hand = &state.players.p1.hand;
        assert_eq!(hand.len() as i32, count);
        for card in hand {
            assert!(WEAPONS.contains(&card.def_id.as_str()), "{}", card.def_id);
            assert_eq!(card.radiant, radiant);
            assert_eq!(card.cost_override, Some(CHAOS_STINKYSCAPE_COST));
        }
    }
}
