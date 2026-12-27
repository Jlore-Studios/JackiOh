//! SPEC §8.18 BG #63 Motion Sensor (R9249052, R9254001, R121, R220).
//! A card new to the mode. It answers the declaration, so an attacker it kills never strikes.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{enemy_attacker, enemy_attacks, instance, once_a_combat, sprung};

pub const ID: &str = "battlegrounds-063";

fn sensor() -> TriggerDef {
    TriggerDef::new(
        "motion-sensor",
        &[GameEventType::AttackDeclared],
        |ctx, event| match enemy_attacker(ctx, event) {
            Some(id) if !sprung(ctx) => {
                let amount = param(&*ctx, "damage");
                once_a_combat(damage(json_as(json!({ "to": instance(&id), "amount": amount }))))
            }
            _ => Vec::new(),
        },
    )
    .with_when(|ctx, event| !sprung(ctx) && enemy_attacks(ctx, event))
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![sensor()],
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

    /// The Health left on two attackers of `health` that strike in turn, a dead one left out.
    fn after_two(radiant: bool, health: i32) -> Vec<i32> {
        let foe = format!("stand-in (1) 5/{health}");
        let mut s = staged(ID, radiant, &[WALL], &[&foe, &foe]);
        strike(&mut s, 1, 1);
        let struck = s.unit_at(P1, 1).damage;
        strike(&mut s, 2, 1);
        let left: Vec<i32> = stats(&s, P2).into_iter().map(|(_, health)| health).collect();
        assert_eq!(
            struck,
            if left.len() == 2 { 5 } else { 0 },
            "a dead attacker does not strike"
        );
        assert_eq!(springs(&s), 1);
        left
    }

    #[test]
    fn base_deals_3_to_the_first_attacker_alone() {
        assert_eq!(after_two(false, 9), [6, 9]);
        assert_eq!(after_two(false, 3), [3]);
    }

    #[test]
    fn radiant_deals_6() {
        assert_eq!(after_two(true, 9), [3, 9]);
    }
}
