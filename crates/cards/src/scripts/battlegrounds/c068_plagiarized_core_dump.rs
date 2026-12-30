//! SPEC §8.18 BG #68 Plagiarized: Core Dump (R9249052, R9249053, R9254001, R9947000, R349).
//! FvH #142 with no deck to shuffle into. The copy is on its base face, so X is all of its Attack and Health.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{field_trap, has_open_lane, my_card_died, times_tier};

pub const ID: &str = "battlegrounds-068";

fn restore(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    if my_card_died(ctx, event).is_none() || !has_open_lane(ctx) {
        return Vec::new();
    }
    let x = times_tier(ctx);
    let copy = DeadCopy::of_event(event).map(|dead| {
        summon(SummonArgs {
            def_id: Some(dead.def_id),
            stats_override: Some(AttackHealth { attack: x, health: x }),
            ..SummonArgs::default()
        })
    });
    copy.into_iter().collect()
}

pub fn script() -> CardScripts {
    let base = field_trap("core-dump", GameEventType::Destroyed, restore);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    const FOE: &str = "stand-in (1) 90/90";

    /// p1's Units after one of them, `dead`, has died, and how often it sprang.
    fn after(tier: i32, radiant: bool, dead: Value) -> (Vec<(String, i32, i32)>, bool, usize) {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "field": [dead], "backrow": [card_spec(ID, radiant)], "library": crate::filler(4) },
            "p2": { "field": [FOE], "library": crate::filler(4) },
        }));
        let set = s.backrow(P1, 1).expect("it").id.clone();
        s.card_mut(&set).memory.insert("tavernTier".into(), json!(tier));
        strike(&mut s, 1, 1);
        let shines = units_of(&s, P1).iter().any(|unit| unit.radiant);
        (board(&s, P1), shines, springs(&s))
    }

    const DUMMY: &str = "core-008";

    #[test]
    fn r9947000_base_brings_a_copy_back_at_the_tavern_tier() {
        for tier in [2, 6] {
            assert_eq!(after(tier, false, json!(DUMMY)), (vec![(DUMMY.to_string(), tier, tier)], false, 1));
        }
    }

    #[test]
    fn r9947000_a_radiant_unit_comes_back_plain_at_x() {
        for tier in [2, 6] {
            let x = 2 * tier;
            assert_eq!(after(tier, true, card_spec(DUMMY, true)), (vec![(DUMMY.to_string(), x, x)], false, 1));
        }
    }

    #[test]
    fn r9947000_a_tokens_death_leaves_it_set() {
        assert_eq!(after(5, false, json!("core-t-rush")), (vec![], false, 0));
    }
}
