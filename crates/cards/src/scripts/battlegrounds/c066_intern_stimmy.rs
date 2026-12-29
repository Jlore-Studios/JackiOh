//! SPEC §8.18 BG #66 Intern Stimmy (R9249052, R9249053, R9254001, R9947000, R129).
//! Core #71 with no deck to Recruit from: as BG #11's, any Unit printed at that Cost, awake, on its base face.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{field_trap, has_open_lane, mine_died, tavern_tier};

pub const ID: &str = "battlegrounds-066";

fn send(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    if !mine_died(ctx, event) || !has_open_lane(ctx) {
        return Vec::new();
    }
    let cost = tavern_tier(ctx);
    (0..param(&*ctx, "units"))
        .map(|_| summon_random(json_as(json!({ "query": { "type": "Unit", "cost": cost } }))))
        .collect()
}

pub fn script() -> CardScripts {
    let base = field_trap("intern-stimmy", GameEventType::Destroyed, send);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    /// The Costs of the Units p1 has once two of its own have died beside `more` walls.
    fn sent(tier: i32, radiant: bool, more: usize) -> Vec<i32> {
        let mine = [vec![PREY; 2], vec![WALL; more]].concat();
        let mut s = staged_at(tier, ID, radiant, &mine, &["stand-in (1) 9/90", "stand-in (1) 9/90"]);
        let second = s.unit_at(P1, 2).clone();
        strike(&mut s, 1, 1);
        let killer = s.unit_at(P2, 2);
        s.attack(killer, second);
        assert_no_prompt(&s);
        assert_eq!(springs(&s), 1);
        let units = units_of(&s, P1).into_iter();
        let sent = units.filter(|unit| !unit.def_id.starts_with("stand-in") && unit.slumber.is_none());
        sent.map(|unit| query_cost(&crate::card_def(&unit.def_id))).collect()
    }

    #[test]
    fn r9947000_the_units_cost_is_the_tavern_tier() {
        assert_eq!(sent(1, false, 0), [1]);
        assert_eq!(sent(6, false, 0), [6]);
    }

    #[test]
    fn r9947000_radiant_sends_2_and_no_more_than_fit() {
        assert_eq!(sent(2, true, 0), [2, 2]);
        assert_eq!(sent(5, true, 3), [5]);
    }

    #[test]
    fn an_enemy_death_leaves_it_set() {
        let mut s = staged_at(1, ID, false, &["stand-in (1) 5/40"], &["stand-in (1) 1/1", WALL]);
        strike(&mut s, 1, 1);
        assert_eq!((units_of(&s, P1).len(), springs(&s)), (1, 0));
    }
}
