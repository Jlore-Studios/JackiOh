//! SPEC §8.18 BG #23 High Evolutionary (R9249052, R9249053, R9249020, R9253003).
//! S+ #3's Aura as one doubling at the start of combat, its own gains too, once a stay (`first_time`): a
//! combat has one start, a card game's start of turn would double them every turn.

use jackioh_engine::prelude::*;

use crate::battlegrounds_monsters::monsters_of;
use crate::first_time::{first_time, first_time_preview};

pub const ID: &str = "battlegrounds-023";

const DOUBLED: i32 = 2;
const TRIPLED: i32 = 3;

fn evolutionary(times: i32) -> Script {
    let more = move |gained: i32| (times - 1) * gained.max(0);
    Script {
        start_of_turn: Some(hook(move |ctx| {
            let gains = monsters_of(&*ctx.state, ctx.controller)
                .into_iter()
                .map(|unit| (&unit.id, more(unit.buffs.attack), more(unit.buffs.health)))
                .filter(|(_, attack, health)| (*attack, *health) != (0, 0))
                .map(|(id, attack, health)| {
                    let target = json!({ "of": "instance", "instanceId": id });
                    buff(json_as(json!({ "target": target, "attack": attack, "health": health })))
                })
                .collect();
            first_time(ctx, gains)
        })),
        preview: Some(first_time_preview("Start of combat")),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: evolutionary(DOUBLED),
        radiant: evolutionary(TRIPLED),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// The stats over their cards' of it, a Sheep and a Human, each given +3/+1, once the turn starts.
    fn gained(radiant: bool) -> Vec<(i32, i32)> {
        let given = |id: &str, radiant: bool| {
            json!({ "def": id, "radiant": radiant, "buffs": { "attack": 3, "health": 1 } })
        };
        let mut s = scenario(json!({
            "p1": {
                "field": [given(ID, radiant), given("core-t-sheep", false), given("traininggrounds-001", false)],
                "library": crate::filler(6),
            },
            "p2": { "library": crate::filler(6) },
        }));
        crate::next_turn_of(&mut s, P1);
        units_of(&s, P1).iter().map(|unit| (unit.buffs.attack, unit.buffs.health)).collect()
    }

    #[test]
    fn base_doubles_what_your_monsters_gained() {
        assert_eq!(gained(false), [(6, 2), (6, 2), (3, 1)]);
    }

    #[test]
    fn radiant_triples_it() {
        assert_eq!(gained(true), [(9, 3), (9, 3), (3, 1)]);
    }

    #[test]
    fn it_acts_once_a_stay_on_both_faces() {
        for (radiant, attack) in [(false, 6), (true, 9)] {
            let given = json!({ "def": ID, "radiant": radiant, "buffs": { "attack": 3, "health": 1 } });
            let mut s = scenario(json!({
                "p1": { "field": [given], "library": crate::filler(6) },
                "p2": { "library": crate::filler(6) },
            }));
            for _ in 0..3 {
                crate::next_turn_of(&mut s, P1);
                assert_eq!(units_of(&s, P1)[0].buffs.attack, attack);
            }
        }
    }
}
