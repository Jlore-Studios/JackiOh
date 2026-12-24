//! SPEC §8.17 PB #8 Counterweight (R8363000, R8363003).
//! The Unit's Attack and Health as they stand are read as the Cry resolves and set the other way round
//! (`setStats`, R1185002), so a Unit with 0 Attack is left with 0 Health and dies.

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-008";

pub fn script() -> CardScripts {
    let base = Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"], "excludeSelf": true }))],
        cry: Some(hook(|ctx| {
            let Some(unit) = instance_of(ctx, &TargetSpec::Chosen { index: None }) else {
                return vec![];
            };
            let now = unit_view(ctx.state, &unit);
            vec![set_stats(json_as(json!({
                "target": { "of": "chosen" },
                "attack": now.health,
                "health": now.attack,
            })))]
        })),
        ..Script::default()
    };
    // The same script: the Radiant face adds stats and Rush, catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const LOPSIDED: &str = "stand-in (1) 2/7";

    fn board(radiant: bool, damage: i32) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": crate::filler(2) },
            "p2": {
                "field": [{ "def": LOPSIDED, "damage": damage }, "stand-in (1) 0/4"],
                "library": crate::filler(2),
            },
        }))
    }

    fn weigh(s: &mut Scenario, lane: i32) -> CardInstance {
        let unit = s.unit_at(P2, lane);
        s.play(ID, pick::targets(pick::instance(&unit)));
        unit
    }

    #[test]
    fn r8363003_base_swaps_the_attack_and_health_a_unit_has_now() {
        let mut s = board(false, 2);
        let unit = weigh(&mut s, 1);
        s.expect_stats(&unit, json!({ "attack": 5, "health": 2 }));
        let own = s.unit_at(P1, 1);
        s.expect_stats(&own, json!({ "attack": 1, "health": 3 }));
        assert!(s.attacks_of(&own).is_empty());
    }

    #[test]
    fn r8363003_a_unit_with_0_attack_dies_of_the_swap() {
        let mut s = board(false, 0);
        let unit = weigh(&mut s, 2);
        s.expect_in_zone(&unit, "graveyard");
    }

    #[test]
    fn radiant_swaps_too_and_rushes() {
        let mut s = board(true, 0);
        let unit = weigh(&mut s, 1);
        s.expect_stats(&unit, json!({ "attack": 7, "health": 2 }));
        let own = s.unit_at(P1, 1);
        s.expect_stats(&own, json!({ "attack": 2, "health": 6 }));
        assert!(!s.attacks_of(&own).is_empty());
    }
}
