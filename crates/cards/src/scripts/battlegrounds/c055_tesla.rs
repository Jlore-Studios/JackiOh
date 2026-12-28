//! SPEC §8.18 BG #55 Tesla (R9249052, R9249053, R9254001, R9947000, R1081000).
//! C #5 as a Field Trap alone: no body, no Lifesteal. It answers a death, since many warbands summon nothing.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{field_trap, hit_random_enemy, times_tier};

pub const ID: &str = "battlegrounds-055";

fn zap(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    let theirs = matches!(event, GameEvent::Destroyed { controller, .. } if *controller != ctx.controller);
    if !theirs || !is_unit_death(&*ctx.state, event) {
        return Vec::new();
    }
    let x = times_tier(ctx);
    hit_random_enemy(ctx, x)
}

pub fn script() -> CardScripts {
    let base = field_trap("tesla", GameEventType::Destroyed, zap);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    const FOE: &str = "stand-in (1) 1/30";

    fn after_two(tier: i32, radiant: bool) -> Vec<i32> {
        let prey = "stand-in (1) 1/1";
        let mut s = staged_at(tier, ID, radiant, &["stand-in (1) 5/40"], &[prey, prey, FOE]);
        strike(&mut s, 1, 1);
        let after_one = hurt(&s, P2);
        assert_eq!(springs(&s), 1);
        if after_one.len() == 2 {
            strike(&mut s, 2, 1);
        }
        assert_eq!(springs(&s), 1, "once");
        hurt(&s, P2)
    }

    /// The first death's zap hits one of the two left: the other 1/1, or the 1/30 for all of it.
    fn deals(radiant: bool, tier: i32, x: i32) {
        let left = after_two(tier, radiant);
        assert!(left == [x] || left == [0], "{left:?}");
        let mut s = staged_at(tier, ID, radiant, &["stand-in (1) 5/40"], &["stand-in (1) 1/1", FOE]);
        strike(&mut s, 1, 1);
        assert_eq!(hurt(&s, P2), [x]);
    }

    #[test]
    fn r9947000_base_deals_twice_the_tavern_tier_to_another_enemy() {
        deals(false, 3, 6);
        deals(false, 6, 12);
    }

    #[test]
    fn r9947000_radiant_deals_4_times_the_tavern_tier() {
        deals(true, 3, 12);
        deals(true, 6, 24);
    }

    #[test]
    fn r9947000_waits_when_no_other_enemy_stands() {
        let mut s = staged_at(3, ID, false, &["stand-in (1) 5/40"], &["stand-in (1) 1/1"]);
        strike(&mut s, 1, 1);
        assert_eq!((hurt(&s, P2), springs(&s)), (vec![], 0));
    }

    #[test]
    fn a_friendly_death_leaves_it_set() {
        let mut s = staged_at(3, ID, false, &[PREY, WALL], &[FOE, FOE]);
        strike(&mut s, 1, 1);
        assert_eq!((hurt(&s, P2), springs(&s)), (vec![0, 0], 0));
    }
}
