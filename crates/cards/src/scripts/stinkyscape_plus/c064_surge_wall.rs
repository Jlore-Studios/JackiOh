//! SPEC §8.12 S+ #64 Surge Wall (R1420, R3535000; R62, R346, R3555001, R3935000, R767000, R1878001, R3546002,
//! R5700001, R8341000). The Walls' shared embiggened text (R3555001) plus an end-of-turn hit on every enemy (R62):
//! `damage` unembiggened, `embiggenedDamage` embiggened, both declared. The Radiant face's Pierce and
//! Armor 2 are catalog data and gone (R767000), so its hits stop at Armor as the base's do (R346).

use jackioh_engine::effects::damage_all;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-064";

fn surge_wall(text: Script) -> Script {
    Script {
        end_of_turn: Some(hook(|ctx| {
            let key = if ctx.live_self().and_then(|me| me.embiggened) == Some(true) {
                "embiggenedDamage"
            } else {
                "damage"
            };
            vec![damage_all(json_as(json!({
                "side": "enemy",
                "amount": param(&*ctx, key),
                "heroes": true,
            })))]
        })),
        ..text
    }
}

pub fn script() -> CardScripts {
    // The Radiant face's keywords are catalog data.
    CardScripts {
        base: surge_wall(super::c065_thorium_wall::embiggened_wall()),
        radiant: surge_wall(super::c065_thorium_wall::embiggened_wall()),
    }
}

/// R767000: before Stinkyscape++ Balance Changes VI, four times its face embiggened (R8341000).
pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: surge_wall(super::c065_thorium_wall::embiggened_wall_before_balance_vi()),
        radiant: surge_wall(super::c065_thorium_wall::embiggened_wall_before_balance_vi()),
    }
}

/// R767000: the scripts through v0.6.5c, whose Walls' bonus a set or a Buff multiplied (R3935000).
pub fn script_v0_6_5c() -> CardScripts {
    CardScripts {
        base: surge_wall(super::c065_thorium_wall::embiggened_wall_v0_6_5c()),
        radiant: surge_wall(super::c065_thorium_wall::embiggened_wall_v0_6_5c()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const WALL: &str = "stand-in (1) 1/30";
    const ARMORED: &str = "stand-in (0) 1/9 Armor 5";

    fn standing(radiant: bool, seed: &str, enemies: Value) -> Scenario {
        weapon_board(
            seed,
            json!({ "field": [card_spec(ID, radiant)] }),
            json!({ "field": enemies }),
        )
    }

    fn holding(radiant: bool, seed: &str) -> Scenario {
        weapon_board(
            seed,
            json!({ "hand": [card_spec(ID, radiant)], "mana": 10 }),
            json!({}),
        )
    }

    #[test]
    fn r3935000_a_set_stands_at_the_stats_it_sets() {
        super::super::c065_thorium_wall::fixture::assert_a_set_stands_at_its_stats(ID);
    }

    #[test]
    fn r3935000_a_buff_counts_once() {
        super::super::c065_thorium_wall::fixture::assert_a_buff_counts_once(ID, [5, 10]);
    }

    #[test]
    fn r62_its_own_hero_and_units_are_spared() {
        crate::register_all();
        for (radiant, hit) in [(false, 1), (true, 2)] {
            let mut s = weapon_board(
                "s64-spared",
                json!({ "field": [card_spec(ID, radiant), WALL] }),
                json!({ "field": [WALL] }),
            );
            let own = s.unit_at(P1, 2).id;
            s.end_turn();
            s.expect_health(P1, HERO_HEALTH);
            assert_eq!(s.stats(&own).health, 30, "its controller's own Unit is spared");
            let wall = s.stats(ID);
            assert_eq!(wall.health, wall.max_health, "the Wall spares itself");
            // The premise: the enemy side was hit.
            assert_eq!(s.stats(&s.unit_at(P2, 1).id).health, 30 - hit);
            s.expect_health(P2, HERO_HEALTH - hit);
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r62_end_of_turn_deals_1_to_every_enemy_and_the_hero() {
            let mut s = standing(false, "s64-base", json!([WALL, WALL]));
            s.end_turn();
            assert_eq!(s.stats(&s.unit_at(P2, 1).id).health, 30 - 1);
            assert_eq!(s.stats(&s.unit_at(P2, 2).id).health, 30 - 1);
            s.expect_health(P2, 30 - 1);
        }

        #[test]
        fn r3555001_r8341000_r5700001_embiggened_it_is_0_25_and_deals_3() {
            let mut s = holding(false, "s64-embiggened");
            s.play(ID, json!({ "zone": 1, "embiggen": true }));
            assert_eq!(s.card(ID).giga, Some(true));
            s.expect_stats(ID, json!({ "attack": 0, "maxHealth": 25 }));
            s.end_turn();
            s.expect_health(P2, 30 - 3);
        }

        #[test]
        fn cant_attack() {
            let mut s = standing(false, "s64-cant", json!([WALL]));
            let wall = s.unit_at(P2, 1).id;
            s.expect_refused(|s| s.attack(ID, wall.as_str()));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r62_end_of_turn_deals_2_to_every_enemy_and_the_hero() {
            let mut s = standing(true, "s64-radiant", json!([WALL, WALL]));
            s.end_turn();
            assert_eq!(s.stats(&s.unit_at(P2, 1).id).health, 30 - 2);
            assert_eq!(s.stats(&s.unit_at(P2, 2).id).health, 30 - 2);
            s.expect_health(P2, 30 - 2);
        }

        #[test]
        fn r3555001_r8341000_r5700001_embiggened_it_is_0_50_and_deals_6() {
            let mut s = holding(true, "s64-radiant-embiggened");
            s.play(ID, json!({ "zone": 1, "embiggen": true }));
            assert_eq!(s.card(ID).giga, Some(true));
            s.expect_stats(ID, json!({ "attack": 0, "maxHealth": 50 }));
            s.end_turn();
            s.expect_health(P2, 30 - 6);
        }

        #[test]
        fn r346_its_hits_pierce_no_armor_since_issue_4292() {
            let mut s = standing(true, "s64-pierce", json!([ARMORED]));
            assert_eq!(s.stats(ID).armor, 0);
            s.end_turn();
            // Pierce reads off the source (R346), which has none: Armor 5 takes the whole 2.
            assert_eq!(s.stats(&s.unit_at(P2, 1).id).health, 9);
        }
    }
}
