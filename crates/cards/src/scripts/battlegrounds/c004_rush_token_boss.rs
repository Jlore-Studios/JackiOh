//! SPEC §8.18 BG #4 Rush Token Boss (R9249052, R9249053, R9249020, R53, R129).
//! FvH #108 at the start of combat, a skirmish's start of turn (R9249020): `tokens` Rush Tokens, on their base
//! face from either, then one forced attack each on a random enemy Unit (R53), never the hero.

use jackioh_engine::effects::forced_attack_random;
use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-004";

const RUSH_TOKEN: &str = "core-t-rush";

pub fn script() -> CardScripts {
    let base = Script {
        start_of_turn: Some(hook(|ctx| {
            let mut effects: Vec<Effect> = (0..param(&*ctx, "tokens"))
                .map(|_| summon(json_as(json!({ "defId": RUSH_TOKEN }))))
                .collect();
            effects.push(for_each_card(ForEachCardArgs {
                cards: Arc::new(|ctx: &mut EffectContext<'_>| summoned_so_far(ctx)),
                each: Arc::new(|id: &str| {
                    forced_attack_random(ForcedAttackRandomArgs {
                        attacker: TargetSpec::Instance { instance_id: id.to_string() },
                        among: Some(AttackAmong::EnemyUnits),
                        times: None,
                    })
                }),
            }));
            effects
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::{ID, RUSH_TOKEN};
    use crate::testing::*;

    fn opened(radiant: bool, tokens: usize) {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "library": crate::filler(6) },
            "p2": { "field": ["stand-in (1) 0/40"], "library": crate::filler(6) },
        }));
        let health = s.state().players[P2].hero.health;
        crate::next_turn_of(&mut s, P1);
        let summoned: Vec<_> = units_of(&s, P1).into_iter().filter(|unit| unit.def_id == RUSH_TOKEN).collect();
        assert_eq!(summoned.len(), tokens);
        assert!(summoned.iter().all(|token| !token.radiant));
        assert_eq!(s.unit_at(P2, 1).damage as usize, 3 * tokens, "each hits the one enemy Unit");
        s.expect_health(P2, health);
    }

    #[test]
    fn base_summons_1_that_attacks_a_unit() {
        opened(false, 1);
    }

    #[test]
    fn radiant_summons_2_that_attack_a_unit_each() {
        opened(true, 2);
    }

    #[test]
    fn with_no_enemy_unit_the_token_stands_and_attacks_nobody() {
        let mut s = scenario(json!({
            "p1": { "field": [ID], "library": crate::filler(6) },
            "p2": { "library": crate::filler(6) },
        }));
        let health = s.state().players[P2].hero.health;
        crate::next_turn_of(&mut s, P1);
        assert_eq!(units_of(&s, P1).len(), 2);
        s.expect_health(P2, health);
    }
}
