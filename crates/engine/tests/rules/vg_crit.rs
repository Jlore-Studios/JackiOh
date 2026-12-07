//! Crit X (Vainglorious, tracker #5865; `docs/vainglorious-set.md` VG2 "Crit X", E1; R5865000 to R5865003),
//! on `vg-crit-` fixtures (from 5865200) through `scenario()` and the match rng. Crit is printed as a
//! `Keyword` value; a hit is dealt by an attack or straight through `deal_damage`.

use jackioh_engine::crit::{crit_chance, crit_on};
use jackioh_engine::damage::{DamageArgs, DamageFlags, DamageTarget, deal_damage};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{live, live_mut, setup_catalog};

/// A (0) 3/5 attacker with Crit 100: every hit crits.
const SURE: &str = "vg-crit-sure";
/// `SURE` with Trample.
const TRAMPLER: &str = "vg-crit-trampler";
/// A (0) 3/5 attacker with no Crit.
const PLAIN: &str = "vg-crit-plain";
/// A (0) 0/20 wall with Armor 2.
const ARMORED: &str = "vg-crit-armored";
/// A (0) 0/3 wall.
const THIN: &str = "vg-crit-thin";
/// A (0) 0/20 wall.
const WALL: &str = "vg-crit-wall";
/// A Field Spell with Crit 50, the source of `ping`'s hits.
const HALF: &str = "vg-crit-half";
/// `HALF` with Lucky 2.
const HALF_LUCKY: &str = "vg-crit-half-lucky";
/// A Field Spell with Crit 25.
const QUARTER: &str = "vg-crit-quarter";
/// A Field Spell with no Crit.
const NONE: &str = "vg-crit-none";

const ATTACK: i32 = 3;
const HEALTH: i32 = 5;
const WALL_HEALTH: i32 = 20;
const THIN_HEALTH: i32 = 3;
const ARMOR: i32 = 2;
const SURE_CRIT: i32 = 100;
const HALF_CRIT: i32 = 50;
const QUARTER_CRIT: i32 = 25;
const LUCKY: i32 = 2;
/// `CRIT_MULTIPLIER` as the rules state it (R5865000).
const TWICE: i32 = 2;
/// A ping's hit.
const PING: i32 = 2;
/// How many cursors a search for a miss or a crit tries.
const SEARCH: u32 = 400;

// Fixtures

fn keywords(crit: i32, more: Value) -> Value {
    let mut list = vec![];
    if crit > 0 {
        list.push(json!({ "kind": "Crit", "n": crit }));
    }
    if let Value::Array(more) = more {
        list.extend(more);
    }
    Value::Array(list)
}

fn card(index: u32, id: &str, type_: &str, stats: (i32, i32), printed: Value) -> CardDef {
    let (attack, health) = stats;
    let face = |scale: i32| {
        if type_ == "Unit" {
            json!({
                "attack": attack * scale,
                "health": health * scale,
                "keywords": printed.clone(),
                "text": id,
            })
        } else {
            json!({ "keywords": printed.clone(), "text": id })
        }
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (Crit fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face(1),
        "radiant": face(1),
    }))
}

fn defs() -> Vec<CardDef> {
    let attacker = (ATTACK, HEALTH);
    vec![
        card(5865200, SURE, "Unit", attacker, keywords(SURE_CRIT, json!([]))),
        card(
            5865201,
            TRAMPLER,
            "Unit",
            attacker,
            keywords(SURE_CRIT, json!([{ "kind": "Trample" }])),
        ),
        card(5865202, PLAIN, "Unit", attacker, keywords(0, json!([]))),
        card(
            5865203,
            ARMORED,
            "Unit",
            (0, WALL_HEALTH),
            keywords(0, json!([{ "kind": "Armor", "n": ARMOR }])),
        ),
        card(5865204, THIN, "Unit", (0, THIN_HEALTH), keywords(0, json!([]))),
        card(5865205, WALL, "Unit", (0, WALL_HEALTH), keywords(0, json!([]))),
        card(
            5865206,
            HALF,
            "Field Spell",
            (0, 0),
            keywords(HALF_CRIT, json!([])),
        ),
        card(
            5865207,
            HALF_LUCKY,
            "Field Spell",
            (0, 0),
            keywords(HALF_CRIT, json!([{ "kind": "Lucky", "n": LUCKY }])),
        ),
        card(
            5865208,
            QUARTER,
            "Field Spell",
            (0, 0),
            keywords(QUARTER_CRIT, json!([])),
        ),
        card(5865209, NONE, "Field Spell", (0, 0), keywords(0, json!([]))),
    ]
}

/// The engine's fixture catalog, plus this file's cards.
fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in defs() {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
}

/// p1's turn 9 main phase, p1 holding `p1_field` and `p1_backrow`, p2 holding `p2_field`.
fn board(seed: &str, p1_field: Value, p1_backrow: Value, p2_field: Value) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p1",
        "p1": { "field": p1_field, "backrow": p1_backrow, "hand": [], "library": [] },
        "p2": { "field": p2_field, "hand": [], "library": [] },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// An Attack Position field entry, so no Defense Position lends Armor.
fn attacking(def: &str) -> Value {
    json!({ "def": def, "position": "ATK" })
}

// Reads and steps

fn damage_of(state: &GameState, card: &str) -> i32 {
    live(state, card).damage
}

fn spent_of(state: &GameState, card: &str) -> Option<i32> {
    live(state, card).crit_spent
}

/// The `crit` of every `damage` event in `events` landing on `target`.
fn crits_on(events: &[GameEvent], target: &str) -> Vec<Option<bool>> {
    events
        .iter()
        .filter_map(|event| match event {
            GameEvent::Damage { target_id, crit, .. } if target_id == target => Some(*crit),
            _ => None,
        })
        .collect()
}

/// One hit of `amount` from `source` (or none) onto `target` under `flags`, the rng read from and written
/// back to `state`; its events.
fn hit(
    state: &mut GameState,
    source: Option<&str>,
    target: &str,
    amount: i32,
    flags: Option<DamageFlags>,
) -> Vec<GameEvent> {
    let source = source.map(|id| live(state, id));
    let instance = live(state, target);
    let mut events: Vec<GameEvent> = Vec::new();
    let mut rng = Rng::new(&state.seed.clone(), state.rng_cursor);
    {
        let mut sink = EngineSink::new(state, &mut events, &mut rng);
        deal_damage(
            &mut sink,
            DamageArgs {
                source,
                target: DamageTarget::Unit { instance },
                amount,
                flags,
            },
        );
    }
    state.rng_cursor = rng.cursor();
    events
}

/// `QUARTER`'s, `HALF`'s or `HALF_LUCKY`'s board: the Field Spell in p1's backrow, p2's wall facing it.
fn pinger(seed: &str, def: &str) -> (Scenario, String, String) {
    let s = board(seed, json!([]), json!([def]), json!([attacking(WALL)]));
    let source = s.state().players[P1].backrow[0]
        .clone()
        .expect("the pinger stands in p1's first backrow zone")
        .id;
    let wall = s.unit_at(P2, 1).id;
    (s, source, wall)
}

/// The first cursor from 0 at which `source`'s first ping onto `wall` lands as `crit`, and the state after.
fn first_cursor_where(s: &Scenario, source: &str, wall: &str, crit: bool) -> (u32, GameState) {
    (0..SEARCH)
        .find_map(|cursor| {
            let mut state = s.state().clone();
            state.rng_cursor = cursor;
            let events = hit(&mut state, Some(source), wall, PING, None);
            let landed = crits_on(&events, wall) == vec![crit.then_some(true)];
            landed.then_some((cursor, state))
        })
        .expect("some cursor lands the roll asked for")
}

mod r5865000_a_crit_doubles_the_hit_and_gives_it_pierce {
    use super::*;

    #[test]
    fn r5865000_a_crit_100_attack_deals_twice_past_armor_and_marks_its_damage() {
        let mut s = board(
            "r5865000-armor",
            json!([attacking(SURE)]),
            json!([]),
            json!([attacking(ARMORED)]),
        );
        let attacker = s.unit_at(P1, 1).id;
        let wall = s.unit_at(P2, 1).id;
        s.attack(attacker.as_str(), wall.as_str());
        assert_eq!(damage_of(s.state(), &wall), ATTACK * TWICE);
        assert_eq!(crits_on(s.last_events(), &wall), vec![Some(true)]);
    }

    #[test]
    fn r5865000_a_hit_with_no_crit_is_untouched_and_draws_nothing() {
        let mut s = board(
            "r5865000-plain",
            json!([attacking(PLAIN)]),
            json!([]),
            json!([attacking(ARMORED)]),
        );
        let attacker = s.unit_at(P1, 1).id;
        let wall = s.unit_at(P2, 1).id;
        let cursor = s.state().rng_cursor;
        s.attack(attacker.as_str(), wall.as_str());
        assert_eq!(damage_of(s.state(), &wall), ATTACK - ARMOR);
        assert_eq!(crits_on(s.last_events(), &wall), vec![None]);
        assert_eq!(s.state().rng_cursor, cursor);
    }

    #[test]
    fn r5865000_trample_excess_carries_the_crit_and_is_not_doubled_again() {
        let mut s = board(
            "r5865000-trample",
            json!([attacking(TRAMPLER)]),
            json!([]),
            json!([attacking(THIN)]),
        );
        let attacker = s.unit_at(P1, 1).id;
        let wall = s.unit_at(P2, 1).id;
        let hero_before = s.state().players[P2].hero.health;
        s.attack(attacker.as_str(), wall.as_str());
        s.expect_in_zone(wall.as_str(), "graveyard");
        let excess = ATTACK * TWICE - THIN_HEALTH;
        assert_eq!(s.state().players[P2].hero.health, hero_before - excess);
    }

    #[test]
    fn r5865000_a_field_spells_hit_crits_by_its_crit() {
        let (mut s, source, wall) = pinger("r5865000-field", HALF);
        live_mut(s.state_mut(), source.as_str()).crit_spent = Some(HALF_CRIT);
        let events = hit(s.state_mut(), Some(&source), &wall, PING, None);
        assert_eq!(crits_on(&events, &wall), vec![Some(true)]);
        assert_eq!(damage_of(s.state(), &wall), PING * TWICE);
    }

    #[test]
    fn r5865000_crit_sums_its_entries() {
        let (mut s, source, _) = pinger("r5865000-sum", QUARTER);
        live_mut(s.state_mut(), source.as_str())
            .granted_keywords
            .push(Keyword::Crit { n: QUARTER_CRIT });
        assert_eq!(
            crit_on(s.state(), &live(s.state(), source.as_str())),
            QUARTER_CRIT * TWICE
        );
    }

    #[test]
    fn r5865000_a_sourceless_hit_never_rolls() {
        let (mut s, _, wall) = pinger("r5865000-sourceless", HALF);
        let cursor = s.state().rng_cursor;
        let events = hit(s.state_mut(), None, &wall, PING, None);
        assert_eq!(crits_on(&events, &wall), vec![None]);
        assert_eq!(s.state().rng_cursor, cursor);
    }
}

mod r5865001_bad_luck_protection {
    use super::*;

    #[test]
    fn r5865001_each_miss_takes_x_off_the_bottom_until_a_crit_is_sure() {
        let (mut s, source, _) = pinger("r5865001-chance", QUARTER);
        let chances: Vec<f64> = (0..4)
            .map(|misses| {
                live_mut(s.state_mut(), source.as_str()).crit_spent =
                    (misses > 0).then_some(misses * QUARTER_CRIT);
                crit_chance(s.state(), &live(s.state(), source.as_str()))
            })
            .collect();
        assert_eq!(chances, vec![0.25, 0.25 / 0.75, 0.5, 1.0]);
    }

    #[test]
    fn r5865001_a_miss_spends_x_and_the_next_roll_is_then_sure() {
        let (s, source, wall) = pinger("r5865001-miss", HALF);
        let (_, mut state) = first_cursor_where(&s, &source, &wall, false);
        assert_eq!(spent_of(&state, &source), Some(HALF_CRIT));
        let cursor = state.rng_cursor;
        let events = hit(&mut state, Some(&source), &wall, PING, None);
        assert_eq!(crits_on(&events, &wall), vec![Some(true)]);
        assert_eq!(state.rng_cursor, cursor, "a sure chance draws nothing");
        assert_eq!(spent_of(&state, &source), None, "a crit starts the count over");
    }

    #[test]
    fn r5865001_a_rolled_crit_clears_the_count() {
        let (mut s, source, wall) = pinger("r5865001-crit", QUARTER);
        live_mut(s.state_mut(), source.as_str()).crit_spent = Some(QUARTER_CRIT);
        let (_, state) = first_cursor_where(&s, &source, &wall, true);
        assert_eq!(spent_of(&state, &source), None);
    }
}

mod r5865002_a_sure_crit {
    use super::*;

    #[test]
    fn r5865002_a_sure_crit_crits_without_a_roll_and_leaves_the_count() {
        let (mut s, source, wall) = pinger("r5865002-sure", NONE);
        let cursor = s.state().rng_cursor;
        let sure = DamageFlags {
            crit: Some(true),
            ..DamageFlags::default()
        };
        let events = hit(s.state_mut(), Some(&source), &wall, PING, Some(sure));
        assert_eq!(crits_on(&events, &wall), vec![Some(true)]);
        assert_eq!(damage_of(s.state(), &wall), PING * TWICE);
        assert_eq!(s.state().rng_cursor, cursor);
        assert_eq!(spent_of(s.state(), &source), None);
    }
}

mod r5865003_lucky_rolls_again_and_keeps_a_crit {
    use super::*;

    #[test]
    fn r5865003_lucky_x_draws_x_more_times() {
        let (mut s, source, wall) = pinger("r5865003-draws", HALF_LUCKY);
        let cursor = s.state().rng_cursor;
        hit(s.state_mut(), Some(&source), &wall, PING, None);
        assert_eq!(s.state().rng_cursor, cursor + 1 + LUCKY as u32);
    }

    #[test]
    fn r5865003_a_roll_whose_every_draw_misses_is_one_miss() {
        let (s, source, wall) = pinger("r5865003-miss", HALF_LUCKY);
        let (_, state) = first_cursor_where(&s, &source, &wall, false);
        assert_eq!(spent_of(&state, &source), Some(HALF_CRIT));
    }

    #[test]
    fn r5865003_lucky_crits_more_often_than_no_luck() {
        let (plain, plain_source, plain_wall) = pinger("r5865003-odds", HALF);
        let (lucky, lucky_source, lucky_wall) = pinger("r5865003-odds", HALF_LUCKY);
        let crits = |s: &Scenario, source: &str, wall: &str| {
            (0..SEARCH)
                .filter(|cursor| {
                    let mut state = s.state().clone();
                    state.rng_cursor = *cursor;
                    crits_on(&hit(&mut state, Some(source), wall, PING, None), wall) == vec![Some(true)]
                })
                .count()
        };
        assert!(crits(&lucky, &lucky_source, &lucky_wall) > crits(&plain, &plain_source, &plain_wall));
    }
}
