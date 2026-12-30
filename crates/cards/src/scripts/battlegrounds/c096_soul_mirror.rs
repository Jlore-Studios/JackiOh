//! SPEC §8.18 BG #96 Soul Mirror (R9249052, R9249053, R9254000).
//! The target as Freeze Ray's (BG #59): the most Attack as shown, a tie by the seed. It is hit for that Attack.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{attack_of, enemy_units, instance, strongest};

pub const ID: &str = "battlegrounds-096";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let enemies = enemy_units(ctx);
            let enemies = ctx.rng.shuffle(&enemies);
            let n = param(&*ctx, "units");
            strongest(&*ctx.state, enemies, n)
                .into_iter()
                .map(|id| (attack_of(&*ctx.state, &id), id))
                .filter(|(own, _)| *own > 0)
                .map(|(own, id)| damage(json_as(json!({ "to": instance(&id), "amount": own }))))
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

    fn cast(radiant: bool, theirs: &[&str]) -> Vec<(i32, i32)> {
        let mut s = scenario(json!({
            "p1": { "field": ["stand-in (1) 99/9"], "hand": [card_spec(ID, radiant)], "mana": 9, "library": crate::filler(4) },
            "p2": { "field": theirs, "library": crate::filler(4) },
        }));
        s.play(s.hand(P1)[0].clone(), json!({}));
        assert_no_prompt(&s);
        assert_eq!(hurt(&s, P1), [0]);
        stats(&s, P2)
    }

    const FOES: [&str; 3] = ["stand-in (1) 5/9", "stand-in (1) 7/7", "stand-in (1) 6/9"];

    #[test]
    fn base_the_strongest_is_hit_for_its_own_attack() {
        assert_eq!(cast(false, &FOES), [(5, 9), (6, 9)]);
    }

    #[test]
    fn radiant_so_are_the_2_strongest() {
        assert_eq!(cast(true, &FOES), [(5, 9), (6, 3)]);
    }

    #[test]
    fn nobody_and_nobody_with_attack_are_nothing() {
        assert!(cast(false, &[]).is_empty());
        assert_eq!(cast(false, &[WALL]), [(0, 40)]);
    }
}
