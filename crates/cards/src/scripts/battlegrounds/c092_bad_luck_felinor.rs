//! SPEC §8.18 BG #92 Bad Luck Felinor (R9249052, R9249053, R42, R361).
//! R42's killer, a Unit that still stands: a Buff takes its Attack as shown down to `attack`, never up.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{attack_of, instance};

pub const ID: &str = "battlegrounds-092";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|ctx| {
            let killer = killer_of(ctx.state, ctx.self_.as_ref()).map(|killer| killer.id.clone());
            let Some(killer) = killer else {
                return Vec::new();
            };
            let lost = attack_of(&*ctx.state, &killer) - param(&*ctx, "attack");
            if lost <= 0 {
                return Vec::new();
            }
            vec![buff(json_as(json!({ "target": instance(&killer), "attack": -lost })))]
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

    fn killer_after(radiant: bool, killer: &str) -> Vec<(i32, i32)> {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "field": [card_spec(ID, radiant), WALL], "library": crate::filler(4) },
            "p2": { "field": [killer], "library": crate::filler(4) },
        }));
        strike(&mut s, 1, 1);
        stats(&s, P2)
    }

    #[test]
    fn base_its_killer_has_1_attack_left() {
        assert_eq!(killer_after(false, "stand-in (1) 40/40"), [(1, 37)]);
    }

    #[test]
    fn radiant_does_the_same() {
        assert_eq!(killer_after(true, "stand-in (1) 40/40"), [(1, 34)]);
    }

    #[test]
    fn a_killer_that_fell_too_or_a_hit_it_lives_through_is_nothing() {
        assert!(killer_after(false, "stand-in (1) 40/1").is_empty());
        assert_eq!(killer_after(false, "stand-in (1) 2/9"), [(2, 6)]);
    }
}
