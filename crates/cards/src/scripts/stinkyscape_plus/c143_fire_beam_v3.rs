//! SPEC §8.12 S+ #143 Fire Beam mk3 (R1420, R3535000, R4285001, R1852000, R430, R767000, R4154000, R4334000,
//! R7203000, R1086, R1751000, R1852001, R384, R1857003, R81, R1862000, R3540000, R3544000, R3544001, R386).

use crate::scripts::series::fire_beam;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-143";

const USES: i32 = 1;

pub fn script() -> CardScripts {
    fire_beam::script(USES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stinkyscape_family as fam;
    use jackioh_engine::query::{burn_on, hero_burn_of};
    use jackioh_engine::subsystems::activate::activate_actions_for;
    use crate::testing::*;

    const TOUGH: &str = "stand-in (1) 2/30";
    const HOST: &str = "stand-in (1) 4/4 R12/12";

    const BURN: i32 = 2;
    const RADIANT_BURN: i32 = 4;
    const RADIANT_HEALTH: i32 = 4;

    fn at(target: &str) -> Value {
        json!({ "ability": "burn", "targets": pick::id(target) })
    }

    fn at_hero() -> Value {
        json!({ "ability": "burn", "targets": [{ "pick": "hero", "player": "p2" }] })
    }

    fn beam_on(radiant: bool, p2: Value) -> Scenario {
        weapon_board(
            "s143",
            json!({ "field": [card_spec(ID, radiant)] }),
            p2,
        )
    }

    fn offers(s: &Scenario) -> usize {
        activate_actions_for(s.state(), P1, s.card(ID)).len()
    }

    fn burn_of(s: &Scenario, id: &str) -> i32 {
        burn_on(s.card(id))
    }

    fn placed(events: &[GameEvent]) -> Vec<(String, i32)> {
        let mut out: Vec<(String, i32)> = events
            .iter()
            .filter_map(|event| match event {
                GameEvent::CounterChanged {
                    instance_id,
                    counter: CounterKind::Burn,
                    placed: Some(n),
                    ..
                } => Some((instance_id.clone(), *n)),
                _ => None,
            })
            .collect();
        out.sort();
        out
    }

    /// R3544001: the chosen Unit and each neighbour gain N Burn, no damage.
    fn cleaves(radiant: bool, amount: i32) {
        let mut s = beam_on(
            radiant,
            json!({ "field": [TOUGH, TOUGH, TOUGH, TOUGH] }),
        );
        let lanes: Vec<String> = [1, 2, 3, 4].map(|lane| s.unit_at(P2, lane).id).to_vec();
        s.activate(ID, at(&lanes[1]));
        assert_eq!(burn_of(&s, &lanes[0]), amount, "radiant {radiant}");
        assert_eq!(burn_of(&s, &lanes[1]), amount, "radiant {radiant}");
        assert_eq!(burn_of(&s, &lanes[2]), amount, "radiant {radiant}");
        assert_eq!(burn_of(&s, &lanes[3]), 0, "radiant {radiant}");
        assert!(hits(s.last_events()).is_empty(), "radiant {radiant}");
        let mut want = vec![
            (lanes[0].clone(), amount),
            (lanes[1].clone(), amount),
            (lanes[2].clone(), amount),
        ];
        want.sort();
        assert_eq!(placed(s.last_events()), want, "radiant {radiant}");
        assert_eq!(hero_burn_of(s.state(), P2), 0, "radiant {radiant}");
    }

    mod base {
        use super::*;

        #[test]
        fn r3544001_burns_the_chosen_unit_and_each_unit_beside_it_and_no_other() {
            cleaves(false, BURN);
        }

        #[test]
        fn r3544000_its_target_is_an_enemy_unit_never_your_own_or_the_hero() {
            let mut s = weapon_board(
                "s143-target",
                json!({ "field": [ID, HOST] }),
                json!({ "field": [TOUGH, TOUGH] }),
            );
            let mine = s.unit_at(P1, 2).id;
            s.expect_refused(|s| s.activate(ID, at(&mine)));
            s.expect_refused(|s| s.activate(ID, at_hero()));
            assert_eq!(offers(&s), 2);
        }

        #[test]
        fn r3544000_it_is_not_offered_while_the_enemy_has_no_unit() {
            let mut s = beam_on(false, json!({}));
            assert_eq!(offers(&s), 0);
            s.expect_refused(|s| s.activate(ID, at_hero()));
            assert!(placed(s.events()).is_empty());
            s.expect_health(P2, HERO_HEALTH);
        }

        #[test]
        fn r384_the_uses_are_spent_a_turn_and_come_back_the_next() {
            let mut s = beam_on(false, json!({ "field": [TOUGH] }));
            let target = s.unit_at(P2, 1).id;
            for _ in 0..USES {
                assert_eq!(offers(&s), 1);
                s.activate(ID, at(&target));
            }
            // A second use adds to the first (R3540000).
            assert_eq!(burn_of(&s, &target), USES * BURN);
            assert_eq!(offers(&s), 0);
            s.expect_refused(|s| s.activate(ID, at(&target)));
            next_turn_of(&mut s, P1);
            assert_eq!(offers(&s), 1);
        }

        #[test]
        fn r1086_r1751000_an_equipped_host_takes_the_activate() {
            let mut s = weapon_board(
                "s143-equip",
                json!({ "hand": [ID], "field": [HOST], "mana": 10 }),
                json!({ "field": [TOUGH, TOUGH] }),
            );
            let host = s.unit_at(P1, 1).id;
            let target = s.unit_at(P2, 1).id;
            let beside = s.unit_at(P2, 2).id;
            crate::give_equip(&mut s, ID);
            s.play(ID, json!({ "zone": 1, "equip": true }));
            s.activate(host.as_str(), at(&target));
            assert_eq!(burn_of(&s, &target), BURN);
            assert_eq!(burn_of(&s, &beside), BURN);
            assert!(hits(s.last_events()).is_empty());
        }

        #[test]
        fn burn_reads_through_param() {
            let mut s = beam_on(false, json!({ "field": [TOUGH] }));
            let amount = upgrade_number(&mut s, ID, "burn");
            let target = s.unit_at(P2, 1).id;
            s.activate(ID, at(&target));
            assert_eq!(burn_of(&s, &target), amount);
        }

        #[test]
        fn r4154000_r7203000_the_burn_ticks_at_the_end_of_the_enemys_turn() {
            let mut s = beam_on(false, json!({ "field": [TOUGH] }));
            let target = s.unit_at(P2, 1).id;
            s.activate(ID, at(&target));
            s.end_turn();
            s.expect_stats(target.as_str(), json!({ "health": 30 }));
            s.end_turn();
            s.expect_stats(target.as_str(), json!({ "health": 30 - BURN }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3544001_burns_the_chosen_unit_and_each_unit_beside_it_too() {
            cleaves(true, RADIANT_BURN);
        }

        #[test]
        fn r3544000_the_hero_is_refused_here_too() {
            let mut s = beam_on(true, json!({ "field": [TOUGH] }));
            assert_eq!(offers(&s), 1);
            s.expect_refused(|s| s.activate(ID, at_hero()));
            assert_eq!(hero_burn_of(s.state(), P2), 0);
        }

        #[test]
        fn its_health_is_doubled() {
            let s = beam_on(true, json!({}));
            let view = s.stats(ID);
            assert_eq!((view.attack, view.health), (0, RADIANT_HEALTH));
        }

        /// R4334000: a launched Starship holding a Radiant copy Burns for the Radiant `burn`.
        #[test]
        fn r4334000_a_starship_holding_a_radiant_copy_uses_its_radiant_number() {
            for (radiant, amount) in [(true, RADIANT_BURN), (false, BURN)] {
                let (mut s, ship) = fam::piece_ship(
                    ID,
                    "s143-piece-ship",
                    radiant,
                    json!({}),
                    json!({ "field": [{ "def": TOUGH, "lane": 1 }] }),
                );
                let target = s.unit_at(P2, 1).id;
                s.activate(ship.as_str(), at(&target));
                assert_eq!(burn_of(&s, &target), amount, "radiant {radiant}");
                assert_eq!(
                    fam::shown_number(&s, &ship, "burn"),
                    Some(amount),
                    "radiant {radiant}"
                );
            }
        }
    }
}
