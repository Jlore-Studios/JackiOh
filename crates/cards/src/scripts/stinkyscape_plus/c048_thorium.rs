//! SPEC §8.12 S+ #48 Thorium (§6.1, §6.3; R81, R385, R441, R1420, R3535000, R3547000, R5382015, R767000).
//! A declared target, any Unit (R81, R3547000), then `buff` of attack and health by the same number
//! and `give_brittle`, which sets the count to N whatever it had (R385: "Give Brittle N", never
//! `gain_brittle`'s "+N"). The first tick waits a turn cycle (`BRITTLE_FIRST_TICK_TURNS`). `buff`
//! and `buff2` are tuned per face; `brittle2` is the one count both read. Disenchant is catalog data
//! (R7760020); Disenchanted, the same go to a random Unit in the deck, its count held there (R7867001, §6.1
//! Brittle).

use jackioh_engine::prelude::*;

use crate::minerals::{MineralEffects, chosen, disenchant_cast};

pub const ID: &str = "stinkyscapeplus-048";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))]
}

fn effects(key: &'static str) -> MineralEffects {
    Arc::new(move |ctx, target, _in_deck| {
        let n = param(ctx, key);
        vec![
            buff(json_as(json!({ "target": target, "attack": n, "health": n }))),
            give_brittle(json_as(json!({ "target": target, "n": param(ctx, "brittle2") }))),
        ]
    })
}

/// `disenchant` false: through Stinkyscape++ Balance Changes V (R767000).
fn thorium(key: &'static str, disenchant: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| effects(key)(&*ctx, chosen(), false))),
        graveyard_triggers: if disenchant {
            vec![disenchant_cast("splus-048-disenchanted", effects(key))]
        } else {
            Vec::new()
        },
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: thorium("buff", true),
        radiant: thorium("buff2", true),
    }
}

/// R767000: before Stinkyscape++ Balance Changes V gave it Disenchant.
pub fn script_before_balance_v() -> CardScripts {
    CardScripts {
        base: thorium("buff", false),
        radiant: thorium("buff2", false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const THORIUM: &str = "stinkyscapeplus-048";
    const BRITTLE: &str = "stand-in (1) 4/4 Brittle 3";

    fn board(radiant: bool, mine: Value, theirs: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(THORIUM, radiant), FILLER], "field": mine },
            "p2": { "hand": [FILLER], "field": theirs },
        }))
    }

    fn brittle(s: &Scenario, card: &CardInstance) -> Option<i32> {
        s.card(card).brittle.map(|counter| counter.count)
    }

    mod base {
        use super::*;

        #[test]
        fn r3547000_it_offers_any_unit_on_either_side_and_no_hero() {
            let s = board(false, json!([VANILLA]), json!([VANILLA]));
            let offered = s.play_targets(THORIUM);
            for unit in [s.unit_at(P1, 1), s.unit_at(P2, 1)] {
                assert!(offered.contains(&Selection::Instance { instance_id: unit.id }));
            }
            assert!(!offered.iter().any(|pick| matches!(pick, Selection::Hero { .. })));
        }

        #[test]
        fn r5382015_stats_up_6_6_and_brittle_1() {
            let mut s = board(false, json!([VANILLA]), json!([]));
            let unit = s.unit_at(P1, 1);
            assert_eq!(brittle(&s, &unit), None);
            s.play(THORIUM, pick::targets(pick::instance(&unit)));
            s.expect_stats(&unit, json!({ "attack": 10, "health": 10 }));
            assert_eq!(s.stats(&unit).max_health, 10);
            assert_eq!(brittle(&s, &unit), Some(1));
            s.expect_in_zone(&unit, "field");
        }

        #[test]
        fn an_enemy_unit_takes_both() {
            let mut s = board(false, json!([]), json!([VANILLA]));
            let theirs = s.unit_at(P2, 1);
            s.play(THORIUM, pick::targets(pick::instance(&theirs)));
            s.expect_stats(&theirs, json!({ "attack": 10, "health": 10 }));
            assert_eq!(brittle(&s, &theirs), Some(1));
        }

        #[test]
        fn it_gives_brittle_one_and_never_adds_it_to_a_count_in_force() {
            let mut s = board(false, json!([BRITTLE]), json!([]));
            let unit = s.unit_at(P1, 1);
            assert_eq!(brittle(&s, &unit), Some(3), "the printed Brittle 3 is running");
            s.play(THORIUM, pick::targets(pick::instance(&unit)));
            assert_eq!(brittle(&s, &unit), Some(1), "R385: Give Brittle N sets the count to N");
        }

        #[test]
        fn the_numbers_read_through_param() {
            let mut s = board(false, json!([VANILLA]), json!([]));
            assert_eq!(upgrade_number(&mut s, THORIUM, "buff"), 7);
            assert_eq!(upgrade_number(&mut s, THORIUM, "brittle2"), 2);
            let unit = s.unit_at(P1, 1);
            s.play(THORIUM, pick::targets(pick::instance(&unit)));
            s.expect_stats(&unit, json!({ "attack": 11, "health": 11 }));
            assert_eq!(brittle(&s, &unit), Some(2));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5382015_stats_up_12_12_and_brittle_2() {
            let mut s = board(true, json!([VANILLA]), json!([]));
            let unit = s.unit_at(P1, 1);
            s.play(THORIUM, pick::targets(pick::instance(&unit)));
            s.expect_stats(&unit, json!({ "attack": 16, "health": 16 }));
            assert_eq!(s.stats(&unit).max_health, 16);
            assert_eq!(brittle(&s, &unit), Some(2));
        }

        #[test]
        fn the_numbers_read_through_param_on_their_own_face() {
            let mut s = board(true, json!([VANILLA]), json!([]));
            assert_eq!(upgrade_number(&mut s, THORIUM, "buff2"), 13);
            assert_eq!(upgrade_number(&mut s, THORIUM, "brittle2"), 3);
            let unit = s.unit_at(P1, 1);
            s.play(THORIUM, pick::targets(pick::instance(&unit)));
            s.expect_stats(&unit, json!({ "attack": 17, "health": 17 }));
            assert_eq!(brittle(&s, &unit), Some(3));
        }
    }

    mod disenchant {
        use crate::minerals::testing::{disenchanted, no_unit_changes_nothing, one_unit_deck, the_deck_unit};

        /// §6.1 Brittle: a count given in a deck is held there, unstarted.
        fn gains(radiant: bool, stats: i32, brittle: i32) {
            let s = disenchanted(super::super::ID, radiant, one_unit_deck());
            let unit = the_deck_unit(&s);
            assert_eq!((unit.buffs.attack, unit.buffs.health), (stats, stats), "radiant {radiant}");
            assert_eq!(unit.brittle.map(|counter| counter.count), Some(brittle), "radiant {radiant}");
        }

        #[test]
        fn r7867001_base_a_random_unit_in_the_deck_gains_6_6_and_brittle_1() {
            gains(false, 6, 1);
        }

        #[test]
        fn r7867001_radiant_a_random_unit_in_the_deck_gains_12_12_and_brittle_2() {
            gains(true, 12, 2);
        }

        #[test]
        fn r7867001_with_no_unit_in_the_deck_nothing_happens() {
            no_unit_changes_nothing(super::super::ID, false);
            no_unit_changes_nothing(super::super::ID, true);
        }
    }
}
