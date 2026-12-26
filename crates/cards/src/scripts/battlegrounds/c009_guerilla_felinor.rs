//! SPEC §8.18 BG #9 Guerilla Felinor (R9249052, R9249053, R9249020, R59, R60).
//! TG #33's Cry at the start of combat, a skirmish's start of turn (R9249020), and no Pierce on either face.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-009";

pub fn script() -> CardScripts {
    let original = crate::scripts::training_grounds::c033_guerilla_felinor::script().base;
    let base = Script {
        start_of_turn: original.cry.clone(),
        cry: None,
        ..original
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn opened(radiant: bool, damage: i32) {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "library": crate::filler(6) },
            "p2": { "field": ["stand-in (1) 0/40", "stand-in (1) 0/40"], "library": crate::filler(6) },
        }));
        let health = s.state().players[P2].hero.health;
        crate::next_turn_of(&mut s, P1);
        assert_eq!(units_of(&s, P2).iter().map(|unit| unit.damage).sum::<i32>(), damage);
        s.expect_health(P2, health);
    }

    #[test]
    fn base_splits_6_among_enemy_units() {
        opened(false, 6);
    }

    #[test]
    fn radiant_splits_12() {
        opened(true, 12);
    }
}
