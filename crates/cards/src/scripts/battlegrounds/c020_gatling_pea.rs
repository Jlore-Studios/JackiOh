//! SPEC §8.18 BG #20 Gatling Pea (R9252001, R9249052, R9249053, R9249020, R59).
//! M #13 at the start of combat, a skirmish's start of turn: one hit on a random enemy Unit, never the hero, of its
//! declared `damage` and what its shop rule has added since, which it is handed in its memory.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-020";

/// The declared number, and the memory key of its growth.
const DAMAGE: &str = "damage";

pub fn script() -> CardScripts {
    let base = Script {
        start_of_turn: Some(hook(|ctx| {
            let grown = recalled(ctx, DAMAGE).and_then(|n| n.as_i64()).unwrap_or(0);
            let damage = i64::from(param(&*ctx, DAMAGE)) + grown;
            vec![damage_split(json_as(json!({
                "amount": damage,
                "perHit": damage,
                "among": "enemyUnits",
            })))]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn shot(radiant: bool, grown: i32) -> Vec<i32> {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "library": crate::filler(6) },
            "p2": { "field": ["stand-in (1) 0/40", "stand-in (1) 0/40"], "library": crate::filler(6) },
        }));
        let me = s.unit_at(P1, 1);
        s.card_mut(&me).memory.insert(super::DAMAGE.into(), json!(grown));
        let health = s.state().players[P2].hero.health;
        crate::next_turn_of(&mut s, P1);
        s.expect_health(P2, health);
        let mut hurt: Vec<i32> = units_of(&s, P2).iter().map(|unit| unit.damage).collect();
        hurt.sort_unstable();
        hurt
    }

    #[test]
    fn r9252001_base_hits_one_enemy_unit_for_1_and_its_growth() {
        assert_eq!(shot(false, 0), [0, 1]);
        assert_eq!(shot(false, 4), [0, 5]);
    }

    #[test]
    fn r9252001_radiant_hits_for_2_and_its_growth() {
        assert_eq!(shot(true, 4), [0, 6]);
    }
}
