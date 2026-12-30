//! SPEC §8.18 BG #58 Siphon Squad (R9249052, R9249053, R9254001, R9947000).
//! C #88 without its aura and its Tribute: a loss for the Units that stand as it springs, as BG #17's.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{attack_of, enemy_units, field_trap, instance, my_unit_hurt, times_tier};

pub const ID: &str = "battlegrounds-058";

fn siphon(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    if my_unit_hurt(ctx, event).is_none() {
        return Vec::new();
    }
    let x = times_tier(ctx);
    let losses = enemy_units(ctx).into_iter().map(|id| {
        let loss = x.min(attack_of(&*ctx.state, &id).max(0));
        buff(json_as(json!({ "target": instance(&id), "attack": -loss, "health": 0 })))
    });
    losses.collect()
}

pub fn script() -> CardScripts {
    let base = field_trap("siphon-squad", GameEventType::Damage, siphon);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    /// The enemies' Attacks after the first of them has hit p1's wall, and after the second.
    fn attacks(tier: i32, radiant: bool) -> [Vec<i32>; 2] {
        let foes = ["stand-in (1) 20/9", "stand-in (1) 13/9", "stand-in (1) 1/9"];
        let mut s = staged_at(tier, ID, radiant, &["stand-in (1) 5/90"], &foes);
        [1, 2].map(|from| {
            strike(&mut s, from, 1);
            assert_eq!((stats(&s, P1)[0].0, springs(&s)), (5, 1));
            stats(&s, P2).into_iter().map(|(attack, _)| attack).collect()
        })
    }

    #[test]
    fn r9947000_base_takes_the_tavern_tier_from_each_enemy_once() {
        assert_eq!(attacks(3, false), [[17, 10, 0]; 2]);
        assert_eq!(attacks(6, false), [[14, 7, 0]; 2]);
    }

    #[test]
    fn r9947000_radiant_takes_twice_the_tavern_tier() {
        assert_eq!(attacks(3, true), [[14, 7, 0]; 2]);
        assert_eq!(attacks(6, true), [[8, 1, 0]; 2]);
    }

    #[test]
    fn r9947000_takes_attack_once_and_not_from_a_later_arrival() {
        const FOE: &str = "stand-in (1) 9/9";
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "field": [WALL], "backrow": [ID], "library": crate::filler(4) },
            "p2": { "field": [FOE], "hand": [FOE], "library": crate::filler(4) },
        }));
        strike(&mut s, 1, 1);
        let late = s.hand(P2)[0].clone();
        s.play(&late, json!({}));
        let left: Vec<i32> = stats(&s, P2).into_iter().map(|(attack, _)| attack).collect();
        assert_eq!(left, [8, 9]);
    }

    #[test]
    fn r9947000_a_hit_that_kills_a_token_counts() {
        for (radiant, left) in [(false, 6), (true, 3)] {
            let mut s = staged_at(3, ID, radiant, &[TOKEN], &["stand-in (1) 9/9"]);
            strike(&mut s, 1, 1);
            assert_eq!((board(&s, P1).len(), springs(&s)), (0, 1));
            assert_eq!(stats(&s, P2), [(left, 6)]);
        }
    }
}
