//! SPEC §8.18 BG #60 Hit Job (R9249052, R9249053, R9254000, R59).
//! Core #16 on `units` different enemy Units the seed picks, or on as many as there are.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::instance;

pub const ID: &str = "battlegrounds-060";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let units = param(&*ctx, "units") as usize;
            let enemies: Vec<String> = active_units_of(&*ctx.state, opponent_of(ctx.controller))
                .into_iter()
                .map(|unit| unit.id.clone())
                .collect();
            let picked = ctx.rng.shuffle(&enemies).into_iter().take(units);
            picked
                .map(|id| destroy(json_as(json!({ "target": instance(&id) }))))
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

    fn left(radiant: bool, foes: usize) -> usize {
        let mut s = scenario(json!({
            "p1": { "field": [WALL], "hand": [card_spec(ID, radiant)], "mana": 9, "library": crate::filler(4) },
            "p2": { "field": vec![WALL; foes], "library": crate::filler(4) },
        }));
        s.play(&s.hand(P1)[0].clone(), json!({}));
        assert_no_prompt(&s);
        assert_eq!(units_of(&s, P1).len(), 1);
        units_of(&s, P2).len()
    }

    #[test]
    fn base_destroys_1_enemy_unit() {
        assert_eq!([0, 1, 4].map(|foes| left(false, foes)), [0, 0, 3]);
    }

    #[test]
    fn radiant_destroys_2() {
        assert_eq!([1, 4].map(|foes| left(true, foes)), [0, 2]);
    }
}
