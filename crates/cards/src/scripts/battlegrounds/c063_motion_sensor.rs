//! SPEC §8.18 BG #63 Motion Sensor (R9249052, R9254001, R9947000, R121, R220).
//! It answers the declaration, so an attacker it kills never strikes.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{enemy_attacker, field_trap, instance, times_tier};

pub const ID: &str = "battlegrounds-063";

fn sense(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    let x = times_tier(ctx);
    let attacker = enemy_attacker(ctx, event).into_iter();
    attacker
        .map(|id| damage(json_as(json!({ "to": instance(&id), "amount": x }))))
        .collect()
}

pub fn script() -> CardScripts {
    let base = field_trap("motion-sensor", GameEventType::AttackDeclared, sense);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    /// The Health left on two attackers of `health` that strike in turn.
    fn after_two(tier: i32, radiant: bool, health: i32) -> Vec<i32> {
        let foe = format!("stand-in (1) 5/{health}");
        let mut s = staged_at(tier, ID, radiant, &[WALL], &[&foe, &foe]);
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
    fn r9254001_base_deals_twice_the_tavern_tier_to_the_first_attacker_alone() {
        assert_eq!(after_two(2, false, 30), [26, 30]);
        assert_eq!(after_two(6, false, 30), [18, 30]);
        assert_eq!(after_two(2, false, 4), [4]);
    }

    #[test]
    fn r9947000_radiant_deals_4_times_the_tavern_tier() {
        assert_eq!(after_two(2, true, 30), [22, 30]);
        assert_eq!(after_two(6, true, 30), [6, 30]);
    }
}
