//! No mana ceiling (SPEC §2.3, R7372001, replacing R5148000's): a player holds what every gain, refresh and
//! steal gives, current or maximum, temporary included; `MANA_OVERFLOW_GUARD` only keeps the sums from
//! overflowing. An X-cost card chooses or counts an X of at most `X_CEILING` (10); Lil' Kenny's count is
//! no price, so uncapped. Costs are not capped (R5148000): infinite mana (R3548004) or a credit line (R1223)
//! pays a dearer card.

use jackioh_engine::config::{MANA_OVERFLOW_GUARD, X_CEILING};
use jackioh_engine::play_choices::legal_x_values;
use jackioh_engine::testkit::*;
use jackioh_engine::tuning::x_of;

use PlayerId::{P1, P2};

const FILLER: &str = "core-005";
const MENACE: &str = "core-019";
const DIVIDEND: &str = "core-024";
const VOID: &str = "core-100";
const ME_NO_LIKEY: &str = "meditative-006";
const LIL_KENNY: &str = "meditativeplus-020-1";
const JLARNA: &str = "meditative-089";
const REACTOR: &str = "stinkyscapeplus-056";
/// The mana held while the Void tests run: the old ceiling, past which the Void costs more.
const HELD: i32 = 15;

fn setup(opts: Value) -> Scenario {
    jackioh_cards::register_all();
    let mut s = scenario(opts);
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn mana_of(s: &Scenario, player: PlayerId) -> (i32, i32) {
    let mana = &s.state().players[player].mana;
    (mana.current, mana.max)
}

#[test]
fn r7372001_the_x_ceiling_is_10_and_the_overflow_guard_is_no_game_number() {
    assert_eq!(X_CEILING, 10);
    const { assert!(MANA_OVERFLOW_GUARD > 1_000_000) };
}

#[test]
fn r7372001_temporary_mana_passes_15_and_nothing_is_lost() {
    // Radiant Me no Likey (0) gains twice the Menace's (3): 12 + 6 is 18, all of it held.
    let mut s = setup(json!({
        "seed": "r7372001-float",
        "p1": { "hand": [{ "def": ME_NO_LIKEY, "radiant": true }, FILLER], "mana": 12, "field": [MENACE] },
        "p2": { "hand": [FILLER] },
    }));
    let menace = s.unit(P1, 1).expect("the Menace").id.clone();
    s.play(ME_NO_LIKEY, json!({ "targets": pick::card(&s, menace.as_str()) }));
    s.expect_mana(P1, 18);
    let side = &mut s.state_mut().players[P1];
    mana::gain_mana(side, 100);
    assert_eq!(side.mana.current, 118);
    mana::gain_mana(side, -4);
    assert_eq!(side.mana.current, 114);
    mana::gain_mana(side, i32::MAX);
    assert_eq!(side.mana.current, MANA_OVERFLOW_GUARD, "a sum that would overflow stops at the guard");
}

#[test]
fn r7372001_a_refresh_gives_max_and_its_whole_rider() {
    let mut s =
        setup(json!({ "seed": "r7372001-refresh", "p1": { "hand": [FILLER] }, "p2": { "hand": [FILLER] } }));
    let side = &mut s.state_mut().players[P1];
    side.mana.next_turn_mod = 40;
    mana::refresh_mana_with_bonus(side, true, 7);
    assert_eq!(side.mana.current, side.mana.max + 47);
    assert_eq!(side.mana.next_turn_mod, 0, "the rider is spent");
    // Without natural mana (MD-B2) the rider alone is given, all of it.
    side.mana.next_turn_mod = 40;
    mana::refresh_mana_with(side, false);
    assert_eq!(side.mana.current, 40);
}

#[test]
fn r7372001_max_mana_passes_15() {
    let mut s =
        setup(json!({ "seed": "r7372001-max", "p1": { "hand": [FILLER] }, "p2": { "hand": [FILLER] } }));
    let side = &mut s.state_mut().players[P1];
    let natural = mana::max_mana_for(side);
    side.mana.perm_mod = 30;
    side.stolen_mana_crystals = Some(9);
    assert_eq!(mana::max_mana_for(side), natural + 39);
    mana::refresh_mana(side);
    assert_eq!((side.mana.current, side.mana.max), (natural + 39, natural + 39));
    assert!(side.mana.max > 15);
}

#[test]
fn r7372001_a_crystal_steal_fills_the_thief_past_15() {
    let mut s =
        setup(json!({ "seed": "r7372001-steal", "p1": { "hand": [FILLER] }, "p2": { "hand": [FILLER] } }));
    {
        let victim = &mut s.state_mut().players[P2];
        victim.turns_started = 5;
        victim.mana.max = mana::max_mana_for(victim);
    }
    let held_max = {
        let thief = &mut s.state_mut().players[P1];
        thief.mana.perm_mod = 10;
        thief.mana.max = mana::max_mana_for(thief);
        thief.mana.current = 15;
        thief.mana.max
    };
    let (_, gained) = mana::move_mana_crystals(s.state_mut(), P1, P2, mana::CrystalGain::PastTheCap);
    assert!(gained > 0, "the victim had crystals to steal");
    assert_eq!(mana_of(&s, P1), (15 + gained, held_max + gained));
}

#[test]
fn r7372001_r1223_an_x_stops_at_10_though_more_is_spendable() {
    // 15 held and 5 more lent (Jlarna's credit since issue #8566): the picker still offers 1 to 10, and a
    // play for X = 11 is refused.
    let mut s = setup(json!({
        "seed": "r7372001-x",
        "p1": { "hand": [DIVIDEND, FILLER], "backrow": [JLARNA], "mana": 15 },
        "p2": { "hand": [FILLER] },
    }));
    assert_eq!(jackioh_engine::credit::spendable_mana(s.state(), P1), 20);
    let dividend = s.hand(P1).into_iter().find(|card| card.def_id == DIVIDEND).expect("the Dividend");
    assert_eq!(legal_x_values(s.state(), P1, &dividend), (1..=X_CEILING).collect::<Vec<_>>());
    // The mana mode names no target (R5691009).
    s.expect_refused_with(
        |s| s.play(DIVIDEND, json!({ "x": X_CEILING + 1, "modes": ["mana"] })),
        "X is at most 10",
    );
    s.play(DIVIDEND, json!({ "x": X_CEILING, "modes": ["mana"] }));
    assert_eq!(s.state().players[P1].mana.next_turn_mod, X_CEILING);
}

#[test]
fn r7372001_an_x_cost_cards_x_counts_at_most_10_a_set_x_included_and_an_x_that_is_no_price_is_not_capped() {
    let s = setup(json!({
        "seed": "r7372001-count",
        "p1": { "hand": [DIVIDEND, LIL_KENNY] },
        "p2": { "hand": [FILLER] },
    }));
    let mut card = s.hand(P1).into_iter().find(|card| card.def_id == DIVIDEND).expect("the Dividend");
    card.x = Some(40);
    assert_eq!(mana::counted_x(s.state(), &card), X_CEILING);
    card.x = None;
    card.fixed_x = Some(22);
    assert_eq!(mana::counted_x(s.state(), &card), X_CEILING);
    // Lil' Kenny's X/X is the count of KY's Competition's right answers, not mana.
    let mut kenny = s.hand(P1).into_iter().find(|card| card.def_id == LIL_KENNY).expect("Lil' Kenny");
    kenny.x = Some(30);
    assert_eq!(mana::counted_x(s.state(), &kenny), 30);
    assert_eq!(x_of(&kenny), 30);
}

#[test]
fn r5148000_r3548004_infinite_mana_still_plays_a_ceaseless_void_costing_16_or_more() {
    let mut s = setup(json!({
        "seed": "r5148000-void",
        "p1": { "hand": [VOID, FILLER], "backrow": [REACTOR], "mana": HELD },
        "p2": { "hand": [FILLER] },
    }));
    assert_eq!(s.view(P1).you.infinite_mana, Some(true), "the Reactor is awake");
    let void = s.hand(P1).into_iter().find(|card| card.def_id == VOID).expect("the Void");
    assert!(mana::play_cost(s.state(), &void) > HELD, "the Void costs 16 or more");
    assert!(s.can_play(VOID));
    s.play(VOID, json!({ "zone": 4 }));
    s.expect_in_zone(VOID, "field");
    assert_eq!(mana_of(&s, P1).0, HELD, "nothing spent");
}

#[test]
fn r5148000_without_infinite_mana_a_void_costing_16_or_more_is_out_of_reach_of_15() {
    let s = setup(json!({
        "seed": "r5148000-no-void",
        "p1": { "hand": [VOID, FILLER], "mana": HELD },
        "p2": { "hand": [FILLER] },
    }));
    assert!(!s.can_play(VOID));
}

#[test]
fn r7372001_r3548004_under_infinite_mana_an_x_is_still_chosen_out_of_at_most_10() {
    let s = setup(json!({
        "seed": "r7372001-infinite-x",
        "p1": { "hand": [DIVIDEND, FILLER], "backrow": [REACTOR], "mana": HELD },
        "p2": { "hand": [FILLER] },
    }));
    assert_eq!(s.view(P1).you.infinite_mana, Some(true));
    let dividend = s.hand(P1).into_iter().find(|card| card.def_id == DIVIDEND).expect("the Dividend");
    assert_eq!(legal_x_values(s.state(), P1, &dividend), (1..=X_CEILING).collect::<Vec<_>>());
}
