//! SPEC §8.18 BG #44 Explosive Trap (R9249052, R9249053, R121, R220).
//! TG #13 on any attack an enemy Unit declares, there being no hero to hit: an attacker it kills never strikes.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::enemy_attacks;

pub const ID: &str = "battlegrounds-044";

fn explosive_trap() -> TriggerDef {
    TriggerDef::new(
        "explosive-trap",
        &[GameEventType::AttackDeclared],
        |ctx, _event| {
            vec![damage_all(json_as(
                json!({ "amount": param(&*ctx, "damage"), "side": "enemy", "heroes": false }),
            ))]
        },
    )
    .with_when(enemy_attacks)
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![explosive_trap()],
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

    fn left(radiant: bool) -> Vec<(i32, i32)> {
        let mut s = staged(ID, radiant, &[PREY], &["stand-in (1) 3/2", "stand-in (1) 1/6"]);
        let health = s.state().players[P2].hero.health;
        strike(&mut s, 1, 1);
        assert_eq!(springs(&s), 1);
        assert_eq!(stats(&s, P1), [(0, 1)], "a dead attacker does not strike");
        s.expect_health(P2, health);
        stats(&s, P2)
    }

    #[test]
    fn base_deals_2_to_every_enemy_unit() {
        assert_eq!(left(false), [(1, 4)]);
    }

    #[test]
    fn radiant_deals_4() {
        assert_eq!(left(true), [(1, 2)]);
    }

    #[test]
    fn its_own_sides_attack_leaves_it_set() {
        let mut s = scenario(json!({
            "p1": { "field": ["stand-in (1) 1/9"], "backrow": [ID], "library": crate::filler(4) },
            "p2": { "field": [WALL], "library": crate::filler(4) },
        }));
        s.attack(s.unit_at(P1, 1), s.unit_at(P2, 1));
        assert_eq!(springs(&s), 0);
    }
}
