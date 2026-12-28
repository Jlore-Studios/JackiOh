//! SPEC §8.18 BG #67 Masochism Unmasked (R9249052, R9249053, R9254001, R9947000).
//! S #5 for a Unit's damage in place of a hero's, dealt again rather than redirected: the Unit keeps its own.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{field_trap, hit_random_enemy, my_unit_hurt, times_tier};

pub const ID: &str = "battlegrounds-067";

fn pass_on(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    let Some(taken) = my_unit_hurt(ctx, event) else {
        return Vec::new();
    };
    let x = times_tier(ctx);
    hit_random_enemy(ctx, taken + x)
}

pub fn script() -> CardScripts {
    let base = field_trap("masochism-unmasked", GameEventType::Damage, pass_on);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    /// The damage on p2's 7/90 once it has hit p1's 0-Attack `mine`.
    fn passed(tier: i32, radiant: bool, mine: &str) -> i32 {
        let mut s = staged_at(tier, ID, radiant, &[mine], &["stand-in (1) 7/90"]);
        strike(&mut s, 1, 1);
        assert_eq!(springs(&s), 1);
        s.unit_at(P2, 1).damage
    }

    #[test]
    fn r9947000_base_deals_the_damage_taken_and_the_tavern_tier() {
        assert_eq!(passed(4, false, WALL), 11);
        assert_eq!(passed(6, false, WALL), 13);
        assert_eq!(passed(4, false, PREY), 11, "a hit that kills counts, all of it");
    }

    #[test]
    fn r9947000_radiant_adds_twice_the_tavern_tier() {
        assert_eq!(passed(4, true, WALL), 15);
        assert_eq!(passed(6, true, WALL), 19);
    }

    #[test]
    fn r9947000_springs_once() {
        let foe = "stand-in (1) 7/90";
        let mut s = staged_at(4, ID, false, &[WALL], &[foe, foe]);
        strike(&mut s, 1, 1);
        strike(&mut s, 2, 1);
        assert_eq!((hurt(&s, P2).iter().sum::<i32>(), springs(&s)), (11, 1));
    }

    #[test]
    fn r9947000_an_absorbed_hit_leaves_it_set() {
        for keyword in [json!({ "kind": "Armor", "n": 2 }), json!({ "kind": "Divine Shield" })] {
            let mut s = staged_at(4, ID, false, &[WALL], &["stand-in (1) 2/90"]);
            let wall = s.unit_at(P1, 1).clone();
            s.card_mut(&wall).granted_keywords.push(json_as(keyword));
            strike(&mut s, 1, 1);
            assert_eq!((hurt(&s, P1), hurt(&s, P2), springs(&s)), (vec![0], vec![0], 0));
        }
    }

    #[test]
    fn r9947000_a_hit_that_kills_a_token_counts() {
        const HIT_BACK: i32 = 3;
        assert_eq!(passed(4, false, TOKEN), HIT_BACK + 11);
        assert_eq!(passed(4, true, TOKEN), HIT_BACK + 15);
    }

    #[test]
    fn r9947000_an_enemy_tokens_death_leaves_it_set() {
        let mut s = staged_at(4, ID, false, &["stand-in (1) 5/40"], &[TOKEN, WALL]);
        let mine = s.unit_at(P1, 1).clone();
        let shield = json_as(json!({ "kind": "Divine Shield" }));
        s.card_mut(&mine).granted_keywords.push(shield);
        strike(&mut s, 1, 1);
        assert_eq!((hurt(&s, P1), hurt(&s, P2), springs(&s)), (vec![0], vec![0], 0));
    }
}
