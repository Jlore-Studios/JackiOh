//! SPEC §8.18 BG #24 Z'Zoth (R9249052, R9249053, R9249020, R4154205).
//! S #70's second half at the start of combat, a skirmish's start of turn: its controller's Units, read once before
//! any Death runs, each run theirs where they stand, left to right, `times` rounds of it.

use jackioh_engine::prelude::*;
use jackioh_engine::skirmish::fighters_of;

pub const ID: &str = "battlegrounds-024";

pub fn script() -> CardScripts {
    let base = Script {
        start_of_turn: Some(hook(|ctx| {
            let units = fighters_of(ctx.state, ctx.controller);
            let ids: Vec<String> = units.into_iter().map(|unit| unit.id.clone()).collect();
            let death = |instance_id: &String| {
                trigger_death(TriggerDeathArgs {
                    instance_id: instance_id.clone(),
                })
            };
            (0..param(&*ctx, "times")).flat_map(|_| ids.iter().map(death).collect::<Vec<_>>()).collect()
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const DUMMY: &str = "battlegrounds-001"; // Plagiarized: Crash Test Dummy

    fn opened(radiant: bool) -> i32 {
        // The enemy's own Death stays quiet, unless the hits kill it.
        let sturdy = json!({ "def": DUMMY, "buffs": { "attack": 0, "health": 90 } });
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant), DUMMY, DUMMY], "library": crate::filler(6) },
            "p2": { "field": [sturdy, "stand-in (1) 0/90"], "library": crate::filler(6) },
        }));
        crate::next_turn_of(&mut s, P1);
        assert_eq!(units_of(&s, P1).len(), 3, "none of them dies of it");
        s.last_events_of("damage").len() as i32
    }

    #[test]
    fn base_sets_each_death_off_once() {
        assert_eq!(opened(false), 2);
    }

    #[test]
    fn radiant_sets_each_off_twice() {
        assert_eq!(opened(true), 4);
    }
}
