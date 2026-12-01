//! SPEC §8.12 S+ #146 Scourge Mortar mk3 (R1420, R3535000, R4285001).
//! Equip fuses a piece into a Unit (R1086), which then takes the Activate (R1751000), a piece only if it was
//! one (R1852001). 1 use a turn on the base face, 2 on the Radiant (R384, R1857003); the target is a declared
//! enemy Unit, never a hero (R81, R1862000); the verb adds Toxic, no damage (R3540000, R3544000). The number
//! is the declared `toxic` (R386).

use jackioh_engine::effects::{AfflictArgs, TargetSpec, toxic};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-146";

const USES: i32 = 1;

const RADIANT_USES: i32 = 2;

fn mortar(uses: i32) -> Script {
    let activation = ActivationDecl {
        id: "toxic".into(),
        label: "Toxic an enemy Unit".into(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))],
        modes: vec![],
        can_activate: Some(condition_hook(|c| {
            // R430: needs an enemy Unit to name.
            !active_units_of(c.state, opponent_of(c.controller)).is_empty()
        })),
        has: None,
        run: hook(|ctx| {
            vec![toxic(AfflictArgs {
                to: TargetSpec::Chosen { index: None },
                amount: param(ctx, "toxic"),
            })]
        }),
    };
    Script {
        activations: vec![activation],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: mortar(USES),
        radiant: mortar(RADIANT_USES),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{hits, next_turn_of, upgrade_number, weapon_board};
    use jackioh_engine::query::{hero_toxic_of, toxic_on};
    use jackioh_engine::subsystems::activate::activate_actions_for;
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const TOUGH: &str = "stand-in (1) 2/30";
    const HOST: &str = "stand-in (1) 4/4 R12/12";

    const TOXIC: i32 = 2;
    const RADIANT_HEALTH: i32 = 4;

    fn at(target: &str) -> Value {
        json!({ "ability": "toxic", "targets": pick::id(target) })
    }

    fn at_hero() -> Value {
        json!({ "ability": "toxic", "targets": [{ "pick": "hero", "player": "p2" }] })
    }

    fn mortar_on(radiant: bool, p2: Value) -> Scenario {
        weapon_board(
            "s146",
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            p2,
        )
    }

    fn offers(s: &Scenario) -> usize {
        activate_actions_for(s.state(), P1, s.card(ID)).len()
    }

    fn toxic_of(s: &Scenario, id: &str) -> i32 {
        toxic_on(s.card(id))
    }

    mod base {
        use super::*;

        #[test]
        fn r3544000_toxics_the_chosen_enemy_unit_alone() {
            let mut s = mortar_on(false, json!({ "field": [TOUGH, TOUGH] }));
            let target = s.unit_at(P2, 1).id;
            let beside = s.unit_at(P2, 2).id;
            s.activate(ID, at(&target));
            assert_eq!(toxic_of(&s, &target), TOXIC);
            assert_eq!(toxic_of(&s, &beside), 0);
            assert!(hits(s.last_events()).is_empty());
            assert_eq!(hero_toxic_of(s.state(), P2), 0);
        }

        #[test]
        fn r3544000_its_target_is_an_enemy_unit_never_your_own_or_the_hero() {
            let mut s = weapon_board(
                "s146-target",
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
            let mut s = mortar_on(false, json!({}));
            assert_eq!(offers(&s), 0);
            s.expect_refused(|s| s.activate(ID, at_hero()));
            s.expect_health(P2, HERO_HEALTH);
        }

        #[test]
        fn r384_the_uses_are_spent_a_turn_and_come_back_the_next() {
            let mut s = mortar_on(false, json!({ "field": [TOUGH] }));
            let target = s.unit_at(P2, 1).id;
            for _ in 0..USES {
                assert_eq!(offers(&s), 1);
                s.activate(ID, at(&target));
            }
            // A second use adds to the first (R3540000).
            assert_eq!(toxic_of(&s, &target), USES * TOXIC);
            assert_eq!(offers(&s), 0);
            s.expect_refused(|s| s.activate(ID, at(&target)));
            next_turn_of(&mut s, P1);
            assert_eq!(offers(&s), 1);
        }

        #[test]
        fn r1086_r1751000_an_equipped_host_takes_the_activate() {
            let mut s = weapon_board(
                "s146-equip",
                json!({ "hand": [ID], "field": [HOST], "mana": 10 }),
                json!({ "field": [TOUGH] }),
            );
            let host = s.unit_at(P1, 1).id;
            let target = s.unit_at(P2, 1).id;
            crate::give_equip(&mut s, ID);
            s.play(ID, json!({ "zone": 1, "equip": true }));
            s.activate(host.as_str(), at(&target));
            assert_eq!(toxic_of(&s, &target), TOXIC);
            assert!(hits(s.last_events()).is_empty());
        }

        #[test]
        fn toxic_reads_through_param() {
            let mut s = mortar_on(false, json!({ "field": [TOUGH] }));
            let amount = upgrade_number(&mut s, ID, "toxic");
            let target = s.unit_at(P2, 1).id;
            s.activate(ID, at(&target));
            assert_eq!(toxic_of(&s, &target), amount);
        }

        #[test]
        fn r3540001_the_toxic_ticks_every_turn_and_stays() {
            let mut s = mortar_on(false, json!({ "field": [TOUGH] }));
            let target = s.unit_at(P2, 1).id;
            s.activate(ID, at(&target));
            s.end_turn();
            s.expect_stats(target.as_str(), json!({ "health": 30 - TOXIC }));
            assert_eq!(toxic_of(&s, &target), TOXIC);
            s.end_turn();
            s.end_turn();
            s.expect_stats(target.as_str(), json!({ "health": 30 - 2 * TOXIC }));
            assert_eq!(toxic_of(&s, &target), TOXIC);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r384_it_has_two_uses_a_turn_each_adding_its_toxic() {
            let mut s = mortar_on(true, json!({ "field": [TOUGH] }));
            let target = s.unit_at(P2, 1).id;
            for _ in 0..RADIANT_USES {
                assert_eq!(offers(&s), 1);
                s.activate(ID, at(&target));
            }
            assert_eq!(toxic_of(&s, &target), RADIANT_USES * TOXIC);
            assert_eq!(offers(&s), 0);
            s.expect_refused(|s| s.activate(ID, at(&target)));
            next_turn_of(&mut s, P1);
            assert_eq!(offers(&s), 1);
        }

        #[test]
        fn r3544000_the_hero_is_refused_here_too() {
            let mut s = mortar_on(true, json!({ "field": [TOUGH] }));
            assert_eq!(offers(&s), 1);
            s.expect_refused(|s| s.activate(ID, at_hero()));
            assert_eq!(hero_toxic_of(s.state(), P2), 0);
        }

        #[test]
        fn its_health_is_doubled() {
            let s = mortar_on(true, json!({}));
            let view = s.stats(ID);
            assert_eq!((view.attack, view.health), (0, RADIANT_HEALTH));
        }
    }
}
