//! R5236010 in the AI's Taunt walk (`damage_past_taunts_with`, so `face_threat` and `ready_gap`): a Fragile
//! Unit falls to any hit dealing it 1 or more, Poisonous's twin on the target's side. So the walk reads a
//! Fragile Taunt as destroyed by the first hit that damages it (`breaks_alone`, the hit's step 7), a First
//! Strike attacker that fells one as struck back by nothing, and a Fragile attacker as destroyed by any First
//! Strike or strike back that damages it (`falls_to_first_strike`, `strike_back_spares`). A Divine Shield,
//! Armor or damage pool that takes the hit whole leaves it standing, and Indestructible holds a Fragile
//! attacker (no Taunt is Indestructible, R347). So does a Burn or Toxic tick of 1 or more (`ticks`). No
//! flag gates the read, so `GREEDY_EVAL`'s walk reads it too. Each board is then stepped through the engine.
//!
//! The cards: Core #19 Midrange Menace (Taunt) set to each wall's stats; Mr. Vanilla; Core #67 Zoomerbin
//! Oomen (1/2); S+ #42 Force Projector (its damage pool soaks 5).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, close, register_cards};

const MENACE: &str = "core-019";
const VANILLA: &str = "core-008";
const OOMEN: &str = "core-067";
const PROJECTOR: &str = "stinkyscapeplus-042";

const LIBRARY: &[&str] = &["core-008", "core-011", "core-008", "core-011"];

const LIFE: i32 = 30;

fn side(field: Value) -> Value {
    json!({ "health": LIFE, "field": field, "library": LIBRARY })
}

fn game(seed: &str, p1: Value, p2: Value) -> Scenario {
    register_cards();
    scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }))
}

fn wall(lane: i32, attack: i32, health: i32) -> Value {
    json!({ "def": MENACE, "lane": lane, "statsOverride": { "attack": attack, "health": health } })
}

fn body(def: &str, lane: i32, attack: i32, health: i32) -> Value {
    json!({ "def": def, "lane": lane, "statsOverride": { "attack": attack, "health": health } })
}

fn grant(s: &mut Scenario, player: PlayerId, lane: i32, keywords: &[Keyword]) {
    let unit = s.unit_at(player, lane);
    s.card_mut(&unit)
        .granted_keywords
        .extend(keywords.iter().cloned());
}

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

/// The 1/2's 1 destroys the Fragile wall, so the 2/1 and the 8/8 reach the AI: 10 (`GREEDY_EVAL` too).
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
/// goes on: 8. Step 2: an Armor of 1 takes the 1/2's 1, so the 2/1's 1 destroys the wall: 9.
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

/// R3937000: behind the AI's Force Projector (5), the Fragile 0/8 wall meets a 3, a 4 and a 6. Smallest first
/// the pool soaks the 3 and 3 of the 4, whose 1 destroys the wall: 6. The 6 alone gets 1 past it, so it goes
/// first: 7.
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

/// §4.3 step 1: a First Strike attacker whose hit destroys a Taunt without First Strike is not struck back:
/// the human's 2/2 First Strike Windfury Oomen destroys the AI's Fragile 3/8 wall and swings again: 2.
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

/// §4.3 step 1: the AI's First Strike 1/8 wall strikes the human's Fragile 8/8 first and its 1 destroys it,
/// as it does the 2/1: 0. A Divine Shield takes the first strike whole and Indestructible holds the 8/8: 2.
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

/// R4402000: the AI's 1/2 wall's strike back of 1 destroys the human's Fragile 2/8 Windfury Vanilla, which
/// still lands its 2 and destroys the wall (R59) but swings no second time: 0. A Divine Shield or
/// Indestructible holds it: 2.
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

/// §4.4 step 2: the AI's First Strike, Poisonous 1/8 wall strikes the human's 8/8 first. Its 1 destroys the 8/8,
/// as it does the 2/1: 0. An Armor of 1 takes the 1 whole, so Poisonous has no damage to destroy it with, and it
/// fells the wall for the 2/1: 2.
#[test]
fn r5236010_a_poisonous_first_strike_armor_takes_whole_fells_no_attacker() {
    let guarded = |seed: &str, more: &[Keyword]| {
        let mut s = game(
            seed,
            side(json!([wall(3, 1, 8)])),
            side(json!([body(OOMEN, 1, 2, 1), body(VANILLA, 4, 8, 8)])),
        );
        grant(&mut s, AI, 3, &[Keyword::FirstStrike, Keyword::Poisonous]);
        grant(&mut s, HUMAN, 4, more);
        s
    };
    let mut s = guarded("ai-poisonous-first-strike", &[]);
    assert_eq!(face_threat(s.state(), HUMAN), 0);
    let (wall, big) = (s.unit_at(AI, 3), s.unit_at(HUMAN, 4));
    s.end_turn();
    s.attack(&big, &wall)
        .expect_in_zone(&big, "graveyard")
        .expect_in_zone(&wall, "field");

    let mut s = guarded("ai-poisonous-first-strike-armor", &[Keyword::Armor { n: 1 }]);
    assert_eq!(face_threat(s.state(), HUMAN), 2);
    let (wall, big) = (s.unit_at(AI, 3), s.unit_at(HUMAN, 4));
    let after = played(&mut s, &[(4, Some(3)), (1, None)]);
    s.expect_in_zone(&wall, "graveyard").expect_in_zone(&big, "field");
    assert_eq!(after, LIFE - 2);
}

/// R4402000: the AI's Poisonous 1/2 wall's strike back of 1 destroys the human's 2/8 Windfury Vanilla, health to
/// spare, as its hit destroys the wall (R59), so it swings no second time: 0. Without Poisonous it does: 2.
#[test]
fn r4402000_a_poisonous_strike_back_ends_a_windfury_attackers_swings() {
    let windfury = |seed: &str, more: &[Keyword]| {
        let mut s = game(
            seed,
            side(json!([wall(3, 1, 2)])),
            side(json!([body(VANILLA, 4, 2, 8)])),
        );
        grant(&mut s, AI, 3, more);
        grant(&mut s, HUMAN, 4, &[Keyword::Windfury]);
        s
    };
    let mut s = windfury("ai-poisonous-strike-back", &[Keyword::Poisonous]);
    assert_eq!(face_threat(s.state(), HUMAN), 0);
    let (wall, vanilla) = (s.unit_at(AI, 3), s.unit_at(HUMAN, 4));
    s.end_turn();
    s.attack(&vanilla, &wall)
        .expect_in_zone(&wall, "graveyard")
        .expect_in_zone(&vanilla, "graveyard");

    let mut s = windfury("ai-plain-strike-back", &[]);
    assert_eq!(face_threat(s.state(), HUMAN), 2);
    let after = played(&mut s, &[(4, Some(3)), (4, None)]);
    assert_eq!(after, LIFE - 2);
}

/// R5236010 under the ticks (R3540001, R4154000): a Burn or Toxic tick dealing a Fragile Unit 1 or more
/// destroys it, so `afflicted` (R3822000) and `afflicted_before_swing` (R4065000) read it as its death. Each
/// tick meets the unit as `afflicted::tick_burn_at_turn_end` and `tick_at_turn_start` do.
mod ticks {
    use super::*;

    const ARCHIVIST: &str = "core-030";
    const BIG: &str = "core-025";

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

    /// The unit's worth and its worth with no counters but the Attack its Burn takes kept off (R7203001).
    fn worths(s: &Scenario) -> (f64, f64) {
        let unit = s.unit_at(HUMAN, 3);
        let mut clean = unit.clone();
        clean.buffs.attack -= clean.counters.burn.take().unwrap_or(0);
        clean.counters.toxic = None;
        (
            unit_worth(s.state(), &unit, &AI_EVAL, Prices::NONE),
            unit_worth(s.state(), &clean, &AI_EVAL, Prices::NONE),
        )
    }

    /// The AI's turn ends, then the human's: Toxic ticks at the human's turn start, Burn at its end (R7203000).
    fn ticked(s: &mut Scenario, zone: &str) {
        let unit = s.unit_at(HUMAN, 3);
        s.end_turn();
        assert_eq!(s.state().active, HUMAN);
        s.end_turn();
        s.expect_in_zone(&unit.id, zone);
    }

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

    /// §4.4 step 1: a Divine Shield takes the Burn's tick whole, so only its worth goes; beside Toxic 1 the
    /// Toxic's 1 pops it and the Burn's 1 destroys it. Step 2: both pierce Armor 1 (R7203000). Step 3b: the
    /// human's full Force Projector soaks the Burn's 1. Step 4: Indestructible takes none.
    #[test]
    fn r5236010_r7203000_a_tick_a_shield_pool_or_indestructible_takes_whole_leaves_a_fragile_unit_standing() {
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
        close(worth, (clean - a * hp) * (1.0 - d));
        ticked(&mut s, "graveyard");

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

    /// R4065000: Toxic 1 destroys the Fragile 4/4 before it can swing, so only the 3/3's 3 comes. On Burn 1
    /// it swings first (R7203005), at 3 (R7203001): 6.
    #[test]
    fn r5236010_r7203005_a_fragile_unit_its_first_tick_destroys_adds_nothing_to_the_face_threat() {
        let mut s = threatened("ai-fragile-tick-threat", json!({ "toxic": 1 }), &[]);
        assert_eq!(face_threat(s.state(), HUMAN), 3);
        let unit = s.unit_at(HUMAN, 2);
        s.end_turn();
        s.expect_in_zone(&unit.id, "graveyard");
        s.attack(s.unit_at(HUMAN, 4), "hero").expect_health(AI, 4);

        let mut s = threatened("ai-fragile-tick-threat-burn", json!({ "burn": 1 }), &[]);
        assert_eq!(face_threat(s.state(), HUMAN), 6);
        s.end_turn();
        let unit = s.unit_at(HUMAN, 2);
        s.attack(&unit, "hero").expect_health(AI, 4);
        s.end_turn();
        s.expect_in_zone(&unit.id, "graveyard");
    }

    /// R83: a Toxic that destroys a Fragile Reborn 4/4 leaves its body summoning sick: 3. On Burn the 4/4
    /// swings first, at 3 (R7203001): 6.
    #[test]
    fn r5236010_r7203005_a_fragile_reborn_unit_its_tick_destroys_swings_only_if_the_burn_waits() {
        let mut s = threatened("ai-fragile-tick-reborn", json!({ "burn": 1 }), &[Keyword::Reborn]);
        assert_eq!(face_threat(s.state(), HUMAN), 6);
        s.end_turn();
        let unit = s.unit_at(HUMAN, 2);
        assert_eq!(s.stats(&unit).attack, 3);
        s.attack(&unit, "hero").expect_health(AI, 4);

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
