//! SPEC §8.15 S++ #4 Axnit Launcher (R1852000, R384, R2250001, R5682001, R946).
//! Casts an Axnit at a declared enemy, no Credits.

use jackioh_engine::prelude::*;

use crate::scripts::stinkyscape::t_axnit::ID as AXNIT;

pub const ID: &str = "stinkyscapeplusplus-004";

const USES: i32 = 1;

fn launch(radiant: bool) -> Script {
    let label = if radiant {
        "Cast a Radiant Axnit at an enemy"
    } else {
        "Cast an Axnit at an enemy"
    };
    let activation = ActivationDecl {
        id: "launchAxnit".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit", "hero"] }),
        )],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let Some(aim) = ctx.targets.first().map(option_key) else {
                return Vec::new();
            };
            vec![cast_new(json_as(json!({
                "def": AXNIT,
                "radiant": radiant,
                "aimAt": aim,
                "aimOnly": true,
            })))]
        }),
    };
    Script {
        activations: vec![activation],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: launch(false),
        radiant: launch(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;

    const AXNIT: &str = "stinkyscape-t-axnit";
    const AXNIT_DAMAGE: i32 = 3;
    const TOUGH: &str = "stand-in (1) 0/30";
    const TOUGH_HEALTH: i32 = 30;
    const BODY: &str = "stand-in (2) 2/2";
    const OWN_HEALTH: i32 = 20;
    const ENEMY_HEALTH: i32 = 30;

    /// The Launcher in lane 1, a friendly Unit in lane 2; p2 a Unit; p1 hurt, so Lifesteal shows.
    fn board(radiant: bool) -> Scenario {
        crate::weapon_board(
            "spp-004",
            json!({ "field": [{ "def": ID, "radiant": radiant }, BODY], "health": OWN_HEALTH }),
            json!({ "field": [TOUGH], "health": ENEMY_HEALTH }),
        )
    }

    /// The Axnits cast since setup: (caster, cost paid).
    fn axnits_cast(s: &Scenario) -> Vec<(PlayerId, i32)> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::CardPlayed {
                    player,
                    def_id,
                    cost_paid,
                    ..
                } if def_id == AXNIT => Some((*player, *cost_paid)),
                _ => None,
            })
            .collect()
    }

    /// The faces the Axnits resolved as since setup.
    fn axnit_faces(s: &Scenario) -> Vec<Option<bool>> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::CardResolved { def_id, radiant, .. } if def_id == AXNIT => Some(*radiant),
                _ => None,
            })
            .collect()
    }

    /// A Radiant Axnit's Echo may ask for its repeat's target: the enemy hero.
    fn answer_any_echo(s: &mut Scenario) {
        if s.state().pending.is_some() {
            s.answer(pick::hero(P2));
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r946_it_casts_an_axnit_at_the_enemy_hero_for_3_with_lifesteal() {
            let mut s = board(false);
            s.activate(ID, pick::targets(pick::hero(P2)));
            assert!(
                s.state().pending.is_none(),
                "the cast is aimed at the declared enemy"
            );
            s.expect_health(P2, ENEMY_HEALTH - AXNIT_DAMAGE);
            s.expect_health(P1, OWN_HEALTH + AXNIT_DAMAGE);
            assert_eq!(axnits_cast(&s), vec![(P1, 0)]);
            let faces = nonempty(axnit_faces(&s), "a resolved Axnit");
            assert!(faces.iter().all(|face| *face != Some(true)), "{faces:?}");
        }

        #[test]
        fn r946_it_casts_an_axnit_at_an_enemy_unit() {
            let mut s = board(false);
            let target = s.unit_at(P2, 1);
            s.activate(ID, pick::targets(pick::instance(&target)));
            s.expect_stats(&target, json!({ "health": TOUGH_HEALTH - AXNIT_DAMAGE }));
            s.expect_health(P1, OWN_HEALTH + AXNIT_DAMAGE);
            s.expect_health(P2, ENEMY_HEALTH);
            assert_eq!(axnits_cast(&s), vec![(P1, 0)]);
        }

        #[test]
        fn r2250001_the_cast_pays_no_credits() {
            let mut s = board(false);
            s.activate(ID, pick::targets(pick::hero(P2)));
            assert_eq!(axnits_cast(&s).len(), 1);
            assert_eq!(s.state().players[P1].market_credits, None);
            assert_eq!(s.count("marketCreditsChanged"), 0);
        }

        #[test]
        fn its_own_hero_is_refused() {
            let mut s = board(false);
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P1))));
            assert!(axnits_cast(&s).is_empty());
            s.expect_health(P1, OWN_HEALTH);
        }

        #[test]
        fn a_friendly_unit_is_refused() {
            let mut s = board(false);
            let launcher = s.unit_at(P1, 1);
            let own = s.unit_at(P1, 2);
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&own))));
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&launcher))));
            assert!(axnits_cast(&s).is_empty());
        }

        #[test]
        fn r384_a_second_activate_in_the_turn_is_refused() {
            let mut s = board(false);
            s.activate(ID, pick::targets(pick::hero(P2)));
            s.expect_refused_with(
                |s| s.activate(ID, pick::targets(pick::hero(P2))),
                "already been used",
            );
            s.expect_health(P2, ENEMY_HEALTH - AXNIT_DAMAGE);
            assert_eq!(axnits_cast(&s).len(), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r946_it_casts_a_radiant_axnit_at_the_declared_enemy() {
            let mut s = board(true);
            s.activate(ID, pick::targets(pick::hero(P2)));
            answer_any_echo(&mut s);
            let health = s.state().players[P2].hero.health;
            assert!(
                health <= ENEMY_HEALTH - AXNIT_DAMAGE,
                "the enemy hero is at {health}"
            );
            let faces = nonempty(axnit_faces(&s), "a resolved Axnit");
            assert!(faces.iter().all(|face| *face == Some(true)), "{faces:?}");
            assert!(axnits_cast(&s).iter().all(|cast| *cast == (P1, 0)));
        }

        #[test]
        fn r2250001_radiant_the_cast_pays_no_credits() {
            let mut s = board(true);
            s.activate(ID, pick::targets(pick::hero(P2)));
            answer_any_echo(&mut s);
            assert_eq!(s.state().players[P1].market_credits, None);
            assert_eq!(s.count("marketCreditsChanged"), 0);
        }

        #[test]
        fn radiant_its_own_side_is_refused() {
            let mut s = board(true);
            let own = s.unit_at(P1, 2);
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P1))));
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&own))));
            assert!(axnits_cast(&s).is_empty());
            s.expect_health(P1, OWN_HEALTH);
        }
    }

    #[test]
    fn r5682001_an_axnit_that_cannot_aim_at_the_declared_enemy_is_not_cast() {
        let mut s = crate::weapon_board(
            "spp-004-r5682001",
            json!({ "field": [ID], "health": OWN_HEALTH }),
            json!({ "field": ["stand-in (1) 0/30 Immune to Spells"], "health": ENEMY_HEALTH }),
        );
        let immune = s.unit_at(P2, 1);
        s.activate(ID, pick::targets(pick::instance(&immune)));
        assert!(axnits_cast(&s).is_empty());
        assert!(s.state().pending.is_none(), "no other pick is asked for");
        s.expect_stats(&immune, json!({ "health": TOUGH_HEALTH }));
        s.expect_health(P2, ENEMY_HEALTH);
        assert!(s.activations_of(ID).is_empty(), "the use is spent");
    }
}
