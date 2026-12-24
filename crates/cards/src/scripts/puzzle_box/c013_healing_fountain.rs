//! SPEC §8.17 PB #13 Healing Fountain (R8363000, R62).
//! Before the enemy's turn begins, so a Survive puzzle's hero meets the attacks healed.

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-013";

pub fn script() -> CardScripts {
    let base = Script {
        end_of_turn: Some(hook(|ctx| {
            vec![heal(json_as(json!({ "target": { "of": "selfHero" }, "amount": param(&*ctx, "heal") })))]
        })),
        ..Script::default()
    };
    // The same script: the numbers are catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn after_a_turn(radiant: bool) -> i32 {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "health": 12, "library": crate::filler(2) },
            "p2": { "hand": [FILLER], "library": crate::filler(2) },
        }));
        s.play(ID, json!({}));
        s.expect_health(P1, 12);
        s.end_turn();
        s.state().players[P1].hero.health
    }

    #[test]
    fn base_heals_its_hero_5_as_the_turn_ends() {
        assert_eq!(after_a_turn(false), 17);
    }

    #[test]
    fn radiant_heals_its_hero_10_as_the_turn_ends() {
        assert_eq!(after_a_turn(true), 22);
    }
}
