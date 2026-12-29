//! SPEC §8.18 BG #66 Intern Stimmy (R9249052, R9249053, R9254001, R9947000, R9964002).
//! Core #71 with no deck to Recruit from: it sends IA #78.1, stronger with the tavern.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{field_trap, has_open_lane, mine_died, times_tier};

pub const ID: &str = "battlegrounds-066";

const WORKER: &str = "infiniteassault-078-1";

fn send(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    if !mine_died(ctx, event) || !has_open_lane(ctx) {
        return Vec::new();
    }
    let more = times_tier(ctx);
    let printed = crate::card_def(WORKER).base;
    let stats = AttackHealth {
        attack: printed.attack.unwrap_or(0) + more,
        health: printed.health.unwrap_or(0) + more,
    };
    vec![summon(SummonArgs {
        def_id: Some(WORKER.into()),
        stats_override: Some(stats),
        ..SummonArgs::default()
    })]
}

pub fn script() -> CardScripts {
    let base = field_trap("intern-stimmy", GameEventType::Destroyed, send);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::{ID, WORKER};
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    /// The Workers p1 has once two of its own have died.
    fn sent(tier: i32, radiant: bool) -> Vec<(i32, i32)> {
        let foe = "stand-in (1) 9/90";
        let mut s = staged_at(tier, ID, radiant, &[PREY, PREY], &[foe, foe]);
        let second = s.unit_at(P1, 2).clone();
        strike(&mut s, 1, 1);
        let killer = s.unit_at(P2, 2);
        s.attack(killer, second);
        assert_no_prompt(&s);
        assert_eq!(springs(&s), 1);
        assert!(board(&s, P1).iter().all(|(def, ..)| def == WORKER));
        stats(&s, P1)
    }

    #[test]
    fn r9964002_r9947000_the_first_death_sends_one_worker_that_grows_with_the_tavern() {
        assert_eq!(sent(1, false), [(2, 3)]);
        assert_eq!(sent(6, false), [(7, 8)]);
    }

    #[test]
    fn r9964002_radiant_grows_twice_as_much() {
        assert_eq!(sent(1, true), [(3, 4)]);
        assert_eq!(sent(6, true), [(13, 14)]);
    }

    #[test]
    fn an_enemy_death_leaves_it_set() {
        let mut s = staged_at(1, ID, false, &["stand-in (1) 5/40"], &["stand-in (1) 1/1", WALL]);
        strike(&mut s, 1, 1);
        assert_eq!((units_of(&s, P1).len(), springs(&s)), (1, 0));
    }
}
