//! SPEC §8.18 BG #35 Twin Tyrant (R9249052, R9249053, R9249020, R60).
//! FvH #93's Cry at the start of combat, a skirmish's start of turn (R9249020), and no Lucky on either face.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-035";

pub fn script() -> CardScripts {
    let original = crate::scripts::felinors_vs_humans::c093_twin_tyrant::script().base;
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
            "p2": {
                "field": ["stand-in (1) 0/40", "stand-in (1) 0/40", "stand-in (1) 0/40"],
                "library": crate::filler(6),
            },
        }));
        let health = s.state().players[P2].hero.health;
        crate::next_turn_of(&mut s, P1);
        let mut hurt: Vec<i32> = units_of(&s, P2).iter().map(|unit| unit.damage).collect();
        hurt.sort_unstable();
        assert_eq!(hurt, [0, damage, damage]);
        s.expect_health(P2, health);
    }

    #[test]
    fn base_hits_two_enemy_units_for_4() {
        opened(false, 4);
    }

    #[test]
    fn radiant_hits_two_for_8() {
        opened(true, 8);
    }
}
