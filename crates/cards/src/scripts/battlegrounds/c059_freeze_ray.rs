//! SPEC §8.18 BG #59 Freeze Ray (R9249052, R9249053, R9254000, R9249021).
//! S #1 on a target it finds: the enemy Unit with the most Attack as shown, a tie by the seed.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::instance;

pub const ID: &str = "battlegrounds-059";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let highest = extreme_units_of(
                &*ctx.state,
                opponent_of(ctx.controller),
                UnitExtreme::HighestAttack,
            );
            let Some(aim) = ctx.rng.pick(&highest).map(|unit| instance(&unit.id)) else {
                return Vec::new();
            };
            let beside = adjacent_to(ctx, &json_as(aim.clone()), &BoardScope::default());
            let beside = beside.into_iter().map(|unit| instance(&unit.id));
            std::iter::once(aim)
                .chain(beside)
                .map(|target| freeze(json_as(json!({ "target": target }))))
                .collect()
        })),
        ..Script::default()
    };
    let radiant = base.clone();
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
        s.play(&s.hand(P1)[0].clone(), json!({}));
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
    fn radiant_does_the_same_and_an_empty_board_is_nothing() {
        assert_eq!(frozen(true, &FOES), [true, true, true, false]);
        assert!(frozen(true, &[]).is_empty());
    }
}
