//! SPEC §8.18 BG #59 Freeze Ray (R9249052, R9249053, R9254000, R9249021).
//! S #1 on a target it finds: the enemy Unit with the most Attack as shown, a tie by the seed.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{beside, enemy_units, instance, strongest};

pub const ID: &str = "battlegrounds-059";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let enemies = enemy_units(ctx);
            let enemies = ctx.rng.shuffle(&enemies);
            let Some(aim) = strongest(&*ctx.state, enemies, 1).pop() else {
                return Vec::new();
            };
            let others = beside(ctx, &aim);
            std::iter::once(aim)
                .chain(others)
                .map(|id| freeze(json_as(json!({ "target": instance(&id) }))))
                .collect()
        })),
        ..Script::default()
    };
    let radiant = Script {
        cry: Some(hook(|_ctx| vec![freeze_all(json_as(json!({ "side": "enemy" })))])),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    /// Which of p2's four Units are Frozen.
    fn frozen(radiant: bool, theirs: &[&str]) -> Vec<bool> {
        let mut s = scenario(json!({
            "p1": { "field": ["stand-in (1) 9/9"], "hand": [card_spec(ID, radiant)], "mana": 9, "library": crate::filler(4) },
            "p2": { "field": theirs, "library": crate::filler(4) },
        }));
        s.play(s.hand(P1)[0].clone(), json!({}));
        assert_no_prompt(&s);
        assert!(s.unit_at(P1, 1).frozen.is_none());
        units_of(&s, P2)
            .iter()
            .map(|unit| unit.frozen.is_some())
            .collect()
    }

    const FOES: [&str; 4] = ["stand-in (1) 1/5", "stand-in (1) 6/5", WALL, "stand-in (1) 5/5"];

    #[test]
    fn base_freezes_the_highest_attack_and_its_neighbours() {
        assert_eq!(frozen(false, &FOES), [true, true, true, false]);
    }

    #[test]
    fn radiant_freezes_all_and_an_empty_board_is_nothing() {
        assert_eq!(frozen(true, &FOES), [true; 4]);
        assert!(frozen(false, &[]).is_empty() && frozen(true, &[]).is_empty());
    }
}
