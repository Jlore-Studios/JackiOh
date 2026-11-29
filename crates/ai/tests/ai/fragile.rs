//! R5236010 in the AI's Taunt walk (`damage_past_taunts_with`, so `face_threat` and `ready_gap`): a Fragile
//! Unit falls to any hit that deals it 1 or more, Poisonous's twin on the target's side, so the walk reads a
//! Fragile Taunt as destroyed by the first hit that damages it (`breaks_alone` and the hit's step 7), a First
//! Strike attacker that fells one as struck back by nothing, and a Fragile attacker as destroyed by any First
//! Strike or strike back that damages it (`falls_to_first_strike`, `strike_back_spares`). A Divine Shield, an
//! Armor or a damage pool that takes the hit whole leaves it standing, and Indestructible holds a Fragile
//! attacker (no Taunt is Indestructible, R347), as in the engine. So does a Burn or a Toxic tick of 1 or more
//! (`ticks`): the unit's worth (`afflicted`) and the threat (`afflicted_before_swing`) read it as its death.
//! The keyword is newer than every flag's yardstick, so no flag gates the read and `GREEDY_EVAL`'s walk
//! reads it too. Each board is then stepped through the engine in the order the walk reads it.
//!
//! The cards: Core #19 Midrange Menace (Taunt) set to each wall's stats; Mr. Vanilla (Core #8); Core #67
//! Zoomerbin Oomen, a 1/2; and S+ #42 Force Projector, whose damage pool soaks 5.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, close, register_cards};

const MENACE: &str = "core-019";
const VANILLA: &str = "core-008";
const OOMEN: &str = "core-067";
const PROJECTOR: &str = "stinkyscapeplus-042";

/// A library for each side, so an end of turn draws a card and no fatigue moves a number.
const LIBRARY: &[&str] = &["core-008", "core-011", "core-008", "core-011"];

/// The AI's life on every board.
const LIFE: i32 = 30;

/// One side at `LIFE` with `field` on it.
fn side(field: Value) -> Value {
    json!({ "health": LIFE, "field": field, "library": LIBRARY })
}

/// A board of `p1` (the AI, on turn) against `p2` (the human).
fn game(seed: &str, p1: Value, p2: Value) -> Scenario {
    register_cards();
    scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }))
}

/// The AI's Taunt in `lane` at `attack`/`health`.
fn wall(lane: i32, attack: i32, health: i32) -> Value {
    json!({ "def": MENACE, "lane": lane, "statsOverride": { "attack": attack, "health": health } })
}

/// A unit of the human's in `lane` at `attack`/`health`.
fn body(def: &str, lane: i32, attack: i32, health: i32) -> Value {
    json!({ "def": def, "lane": lane, "statsOverride": { "attack": attack, "health": health } })
}

/// Gives the unit in `player`'s `lane` `keywords`.
fn grant(s: &mut Scenario, player: PlayerId, lane: i32, keywords: &[Keyword]) {
    let unit = s.unit_at(player, lane);
    s.card_mut(&unit)
        .granted_keywords
        .extend(keywords.iter().cloned());
}

/// The AI's Fragile 0/8 wall in lane 3, given `more` too, against the human's 1/2, 2/1 and 8/8.
fn three_on_a_fragile_wall(seed: &str, more: &[Keyword]) -> Scenario {
    let mut s = game(
        seed,
        side(json!([wall(3, 0, 8)])),
        side(json!([
            body(OOMEN, 1, 1, 2),
            body(OOMEN, 2, 2, 1),
            body(VANILLA, 4, 8, 8),
        ])),
    );
    grant(&mut s, AI, 3, &[Keyword::Fragile]);
    grant(&mut s, AI, 3, more);
    s
}

/// The human's turn on `s`, its units attacking in `swings` (lane, `None` for the AI's hero, else the AI's
/// lane), and the AI's life after.
fn played(s: &mut Scenario, swings: &[(i32, Option<i32>)]) -> i32 {
    s.end_turn();
    for &(lane, target) in swings {
        let attacker = s.unit_at(HUMAN, lane);
        match target {
            Some(at) => {
                let target = s.unit_at(AI, at);
                s.attack(&attacker, &target)
            }
            None => s.attack(&attacker, "hero"),
        };
    }
    s.state().players[AI].hero.health
}

/// The 1/2's 1 destroys the Fragile wall, so the 2/1 and the 8/8 reach the AI: 10. Read as a plain 0/8, the
/// 1 and the 2 chip it and the 8/8 breaks it: 0, or 3 once the 8/8 goes in first. The greedy yardstick's
/// smallest-first walk reads the keyword too.
#[test]
fn r5236010_a_fragile_taunt_falls_to_the_first_hit_that_damages_it_in_the_walk() {
    let mut s = three_on_a_fragile_wall("ai-fragile-walk", &[]);
    assert_eq!(face_threat(s.state(), HUMAN), 10);
    assert_eq!(face_threat_with(s.state(), HUMAN, &GREEDY_EVAL), 10);

    let wall = s.unit_at(AI, 3);
    let after = played(&mut s, &[(1, Some(3)), (2, None), (4, None)]);
    s.expect_in_zone(&wall, "graveyard");
    assert_eq!(after, LIFE - 10);
}

/// §4.4 step 1: a Divine Shield takes the 1/2's hit whole, so the 2/1's 2 destroys the wall and the 8/8 alone
/// goes on: 8. Step 2: an Armor of 1 takes the 1/2's 1 whole, so the 1/2 waits on the wall while the 2/1's 1
/// destroys it, and both the 1/2 and the 8/8 go on: 9.
#[test]
fn r5236010_a_hit_a_shield_or_armor_takes_whole_leaves_a_fragile_taunt_standing() {
    let mut s = three_on_a_fragile_wall("ai-fragile-shield", &[Keyword::DivineShield]);
    assert_eq!(face_threat(s.state(), HUMAN), 8);
    let wall = s.unit_at(AI, 3);
    s.end_turn();
    s.attack(s.unit_at(HUMAN, 1), &wall)
        .expect_in_zone(&wall, "field");
    s.attack(s.unit_at(HUMAN, 2), &wall)
        .expect_in_zone(&wall, "graveyard");
    s.attack(s.unit_at(HUMAN, 4), "hero").expect_health(AI, LIFE - 8);

    let mut s = three_on_a_fragile_wall("ai-fragile-armor", &[Keyword::Armor { n: 1 }]);
    assert_eq!(face_threat(s.state(), HUMAN), 9);
    let mut tried = three_on_a_fragile_wall("ai-fragile-armor", &[Keyword::Armor { n: 1 }]);
    let wall = tried.unit_at(AI, 3);
    tried.end_turn();
    tried
        .attack(tried.unit_at(HUMAN, 1), &wall)
        .expect_in_zone(&wall, "field");
    let wall = s.unit_at(AI, 3);
    let after = played(&mut s, &[(2, Some(3)), (1, None), (4, None)]);
    s.expect_in_zone(&wall, "graveyard");
    assert_eq!(after, LIFE - 9);
}

/// R3937000: behind the AI's Force Projector (5), the Fragile 0/8 wall meets a 3, a 4 and a 6. Smallest first,
/// the pool soaks the 3 whole and 3 of the 4, whose 1 destroys the wall, and the 6 goes on through what is left:
/// 6. The 6 alone gets 1 past the pool and destroys it, so it goes in first and the 3 and the 4 reach the AI:
/// 7. Read as a plain 0/8, no attacker breaks it alone and the smallest-first walk's 6 is all.
#[test]
fn r5236010_the_walk_sends_in_first_the_attacker_that_destroys_a_fragile_taunt_alone() {
    let fragile_wall = || {
        let mut s = game(
            "ai-fragile-breaker",
            json!({
                "health": LIFE,
                "field": [wall(3, 0, 8)],
                "backrow": [{ "def": PROJECTOR, "faceUp": true }],
                "library": LIBRARY,
            }),
            side(json!([
                body(OOMEN, 1, 3, 3),
                body(OOMEN, 2, 4, 4),
                body(VANILLA, 4, 6, 6),
            ])),
        );
        grant(&mut s, AI, 3, &[Keyword::Fragile]);
        s
    };
    let mut s = fragile_wall();
    assert_eq!(face_threat(s.state(), HUMAN), 7);

    let wall = s.unit_at(AI, 3);
    let after = played(&mut s, &[(4, Some(3)), (1, None), (2, None)]);
    s.expect_in_zone(&wall, "graveyard");
    assert_eq!(after, LIFE - 7);

    let mut s = fragile_wall();
    let after = played(&mut s, &[(1, Some(3)), (2, Some(3)), (4, None)]);
    s.expect_in_zone(&wall, "graveyard");
    assert_eq!(after, LIFE - 6);
}

/// §4.3 step 1: a First Strike attacker whose hit destroys a Taunt without First Strike is not struck back. The
/// human's 2/2 First Strike and Windfury Oomen's 2 destroys the AI's Fragile 3/8 wall, so it takes nothing back
/// and its second swing reaches the AI: 2. Read as struck back, the wall's 3 destroys it after its first swing:
/// 0.
#[test]
fn r5236010_a_first_strike_attacker_that_fells_a_fragile_taunt_takes_no_strike_back() {
    let mut s = game(
        "ai-fragile-first-strike-attacker",
        side(json!([wall(3, 3, 8)])),
        side(json!([body(OOMEN, 1, 2, 2)])),
    );
    grant(&mut s, AI, 3, &[Keyword::Fragile]);
    grant(&mut s, HUMAN, 1, &[Keyword::FirstStrike, Keyword::Windfury]);
    assert_eq!(face_threat(s.state(), HUMAN), 2);

    let (wall, oomen) = (s.unit_at(AI, 3), s.unit_at(HUMAN, 1));
    let after = played(&mut s, &[(1, Some(3)), (1, None)]);
    s.expect_in_zone(&wall, "graveyard")
        .expect_in_zone(&oomen, "field");
    assert_eq!(after, LIFE - 2);
}

/// §4.3 step 1: the AI's First Strike 1/8 wall strikes the human's Fragile 8/8 first, and its 1 destroys it
/// before it lands a hit; the 2/1 falls to the 1 too, so nothing gets past: 0. Read as an 8/8 the 1 cannot
/// destroy, the 8/8 breaks the wall and the 2/1 goes on: 2. A Divine Shield takes the first strike whole, and
/// Indestructible holds the 8/8 it damages, so either 8/8 breaks the wall: 2.
#[test]
fn r5236010_a_first_strike_taunt_stops_a_fragile_attacker_it_damages_whole() {
    let guarded = |seed: &str, more: &[Keyword]| {
        let mut s = game(
            seed,
            side(json!([wall(3, 1, 8)])),
            side(json!([body(OOMEN, 1, 2, 1), body(VANILLA, 4, 8, 8)])),
        );
        grant(&mut s, AI, 3, &[Keyword::FirstStrike]);
        grant(&mut s, HUMAN, 4, &[Keyword::Fragile]);
        grant(&mut s, HUMAN, 4, more);
        s
    };
    let mut s = guarded("ai-fragile-first-strike-taunt", &[]);
    assert_eq!(face_threat(s.state(), HUMAN), 0);
    let (wall, big) = (s.unit_at(AI, 3), s.unit_at(HUMAN, 4));
    s.end_turn();
    s.attack(&big, &wall)
        .expect_in_zone(&big, "graveyard")
        .expect_in_zone(&wall, "field");
    assert_eq!(
        unit_view(s.state(), s.card(&wall)).health,
        8,
        "the 8/8 landed nothing"
    );

    for keyword in [Keyword::DivineShield, Keyword::Indestructible] {
        let mut s = guarded("ai-fragile-first-strike-held", std::slice::from_ref(&keyword));
        assert_eq!(face_threat(s.state(), HUMAN), 2, "{keyword:?}");
        let (wall, big) = (s.unit_at(AI, 3), s.unit_at(HUMAN, 4));
        let after = played(&mut s, &[(4, Some(3)), (1, None)]);
        s.expect_in_zone(&wall, "graveyard").expect_in_zone(&big, "field");
        assert_eq!(after, LIFE - 2, "{keyword:?}");
    }
}

/// R4402000: the AI's 1/2 wall's strike back of 1 destroys the human's Fragile 2/8 Windfury Vanilla, which still
/// lands its 2 and destroys the wall (R59) but makes no second swing: 0. Read as an 8-health attacker it
/// survives the 1 and swings at the AI again: 2. A Divine Shield takes the strike back whole, and Indestructible
/// holds the Vanilla it damages: 2.
#[test]
fn r5236010_a_fragile_attacker_a_strike_back_damages_makes_no_later_swing() {
    let windfury = |seed: &str, more: &[Keyword]| {
        let mut s = game(
            seed,
            side(json!([wall(3, 1, 2)])),
            side(json!([body(VANILLA, 4, 2, 8)])),
        );
        grant(&mut s, HUMAN, 4, &[Keyword::Fragile, Keyword::Windfury]);
        grant(&mut s, HUMAN, 4, more);
        s
    };
    let mut s = windfury("ai-fragile-strike-back", &[]);
    assert_eq!(face_threat(s.state(), HUMAN), 0);
    let (wall, vanilla) = (s.unit_at(AI, 3), s.unit_at(HUMAN, 4));
    s.end_turn();
    s.attack(&vanilla, &wall)
        .expect_in_zone(&wall, "graveyard")
        .expect_in_zone(&vanilla, "graveyard");

    for keyword in [Keyword::DivineShield, Keyword::Indestructible] {
        let mut s = windfury("ai-fragile-strike-back-held", std::slice::from_ref(&keyword));
        assert_eq!(face_threat(s.state(), HUMAN), 2, "{keyword:?}");
        let after = played(&mut s, &[(4, Some(3)), (4, None)]);
        assert_eq!(after, LIFE - 2, "{keyword:?}");
    }
}

/// R5236010 under the ticks (R3540001, R4154000): a Burn or a Toxic tick that deals a Fragile Unit 1 or more
/// destroys it, as Poisonous does on a hit, so the reads of what a unit's own ticks do to it (`afflicted` in
/// its worth, R3822000, and `afflicted_before_swing` in the threat, R4065000) read such a tick as its death.
/// Each tick meets the unit as `afflicted::tick_burn_at_turn_end` and `tick_at_turn_start` do: Burn's meets
/// its Armor, Toxic's pierces it, a Divine Shield takes the first whole, its side's damage pools soak what
/// they can, and Indestructible holds it. Each board then plays the ticks out through the engine.
mod ticks {
    use super::*;

    const ARCHIVIST: &str = "core-030";
    /// Core #25, a 7/7 with Armor 7: the AI's body on the threat's board, which nothing gets past.
    const BIG: &str = "core-025";

    /// The human's Fragile Mr. Vanilla 4/4 in lane 3 carrying `counters`, given `more` too, against the AI's
    /// empty field; `backrow` is the human's.
    fn afflicted(seed: &str, counters: Value, more: &[Keyword], backrow: Value) -> Scenario {
        let mut s = game(
            seed,
            side(json!([])),
            json!({
                "health": LIFE,
                "field": [{ "def": VANILLA, "lane": 3, "counters": counters }],
                "backrow": backrow,
                "library": LIBRARY,
            }),
        );
        grant(&mut s, HUMAN, 3, &[Keyword::Fragile]);
        grant(&mut s, HUMAN, 3, more);
        s
    }

    /// The worth of the human's unit in lane 3, and of the same unit with no counter on it.
    fn worths(s: &Scenario) -> (f64, f64) {
        let unit = s.unit_at(HUMAN, 3);
        let mut clean = unit.clone();
        clean.counters.burn = None;
        clean.counters.toxic = None;
        (
            unit_worth(s.state(), &unit, &AI_EVAL, Prices::NONE),
            unit_worth(s.state(), &clean, &AI_EVAL, Prices::NONE),
        )
    }

    /// Ends the AI's turn, so the Burn ticks at its end and the human's Toxic at the human's turn start, and
    /// says where the human's unit went.
    fn ticked(s: &mut Scenario, zone: &str) {
        let unit = s.unit_at(HUMAN, 3);
        s.end_turn();
        assert_eq!(s.state().active, HUMAN);
        s.expect_in_zone(&unit.id, zone);
    }

    /// Burn 1 and Toxic 1 each deal the Fragile 4/4 1 at its first tick, which destroys it: it keeps
    /// `1 − unit_doomed` of itself less the 1 the tick deals. Read as a 4-health body, either leaves it at 3
    /// and it keeps all of itself but that 1.
    #[test]
    fn r5236010_a_tick_that_deals_a_fragile_unit_1_dooms_it_in_its_worth() {
        let (a, d, hp) = (AI_EVAL.unit_affliction, AI_EVAL.unit_doomed, AI_EVAL.health);
        for counters in [json!({ "burn": 1 }), json!({ "toxic": 1 })] {
            let mut s = afflicted("ai-fragile-tick", counters.clone(), &[], json!([]));
            let (worth, clean) = worths(&s);
            close(worth, (clean - a * hp) * (1.0 - d));
            ticked(&mut s, "graveyard");
        }
    }

    /// §4.4 step 1: a Divine Shield takes the Burn's tick whole, so the unit stands and only the shield's worth
    /// goes; with Toxic 1 beside it, the shield takes the Burn and the Toxic's 1 destroys it. Step 2: an Armor
    /// of 1 takes the Burn's 1 whole and Toxic pierces it. Step 3b: the human's Force Projector, full at the
    /// AI's turn end, soaks the Burn's 1. Step 4: an Indestructible unit takes none.
    #[test]
    fn r5236010_a_tick_a_shield_armor_pool_or_indestructible_takes_whole_leaves_a_fragile_unit_standing() {
        let (a, d, hp) = (AI_EVAL.unit_affliction, AI_EVAL.unit_doomed, AI_EVAL.health);
        let shield = AI_EVAL.keyword.divine_shield;
        let burn = json!({ "burn": 1 });
        let projector = json!([{ "def": PROJECTOR, "faceUp": true }]);

        let mut s = afflicted(
            "ai-fragile-tick-shield",
            burn.clone(),
            &[Keyword::DivineShield],
            json!([]),
        );
        let (worth, clean) = worths(&s);
        close(worth, clean - a * shield);
        ticked(&mut s, "field");

        let both = json!({ "burn": 1, "toxic": 1 });
        let mut s = afflicted(
            "ai-fragile-tick-shield-toxic",
            both,
            &[Keyword::DivineShield],
            json!([]),
        );
        let (worth, clean) = worths(&s);
        close(worth, (clean - a * (shield + hp)) * (1.0 - d));
        ticked(&mut s, "graveyard");

        let armor = [Keyword::Armor { n: 1 }];
        let mut s = afflicted("ai-fragile-tick-armor", burn.clone(), &armor, json!([]));
        let (worth, clean) = worths(&s);
        close(worth, clean);
        ticked(&mut s, "field");

        let mut s = afflicted(
            "ai-fragile-tick-armor-toxic",
            json!({ "toxic": 1 }),
            &armor,
            json!([]),
        );
        let (worth, clean) = worths(&s);
        close(worth, (clean - a * hp) * (1.0 - d));
        ticked(&mut s, "graveyard");

        let mut s = afflicted("ai-fragile-tick-pool", burn.clone(), &[], projector);
        let (worth, clean) = worths(&s);
        close(worth, clean);
        ticked(&mut s, "field");

        let mut s = afflicted(
            "ai-fragile-tick-indestructible",
            burn,
            &[Keyword::Indestructible],
            json!([]),
        );
        let (worth, clean) = worths(&s);
        close(worth, clean);
        ticked(&mut s, "field");
    }

    /// The AI at 7 with its 7/7 in lane 3, against the human's Fragile 4/4 in lane 2 carrying `counters` and
    /// given `more`, beside a 3/3 in lane 4.
    fn threatened(seed: &str, counters: Value, more: &[Keyword]) -> Scenario {
        let mut s = game(
            seed,
            json!({ "health": 7, "field": [{ "def": BIG, "lane": 3 }], "library": LIBRARY }),
            side(json!([
                { "def": VANILLA, "lane": 2, "counters": counters },
                body(ARCHIVIST, 4, 3, 3),
            ])),
        );
        grant(&mut s, HUMAN, 2, &[Keyword::Fragile]);
        grant(&mut s, HUMAN, 2, more);
        s
    }

    /// R4065000: Burn 1 destroys the Fragile 4/4 at the end of the AI's turn and Toxic 1 at the human's turn
    /// start, each before the 4/4 can swing, so only the 3/3's 3 can come. Read as a 4-health body, either
    /// leaves it at 3 and both swing: 7, the AI's whole life.
    #[test]
    fn r5236010_a_fragile_unit_its_first_tick_destroys_adds_nothing_to_the_face_threat() {
        for counters in [json!({ "burn": 1 }), json!({ "toxic": 1 })] {
            let mut s = threatened("ai-fragile-tick-threat", counters.clone(), &[]);
            assert_eq!(face_threat(s.state(), HUMAN), 3, "{counters}");
            let unit = s.unit_at(HUMAN, 2);
            s.end_turn();
            s.expect_in_zone(&unit.id, "graveyard");
            s.attack(s.unit_at(HUMAN, 4), "hero").expect_health(AI, 4);
        }
    }

    /// R83, R4154000: a Burn alone that destroys a Fragile Reborn 4/4 ticks at the end of the AI's turn, so its
    /// body is back before the human's turn starts and swings: 7. A Toxic that destroys it ticks at that turn's
    /// start, and the body comes back summoning sick: 3.
    #[test]
    fn r5236010_a_fragile_reborn_unit_its_burn_destroys_comes_back_in_time_to_swing() {
        let mut s = threatened("ai-fragile-tick-reborn", json!({ "burn": 1 }), &[Keyword::Reborn]);
        assert_eq!(face_threat(s.state(), HUMAN), 7);
        s.end_turn();
        let body = s.unit_at(HUMAN, 2);
        assert_eq!((body.def_id.as_str(), s.stats(&body).health), (VANILLA, 1));
        s.attack(&body, "hero").expect_health(AI, 3);

        let mut s = threatened(
            "ai-fragile-tick-reborn-toxic",
            json!({ "toxic": 1 }),
            &[Keyword::Reborn],
        );
        assert_eq!(face_threat(s.state(), HUMAN), 3);
        s.end_turn();
        let body = s.unit_at(HUMAN, 2);
        assert_eq!((body.def_id.as_str(), s.stats(&body).health), (VANILLA, 1));
        assert!(s.attacks_of(&body).is_empty(), "{:?}", s.attacks_of(&body));
    }
}
