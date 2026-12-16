//! SPEC §8.16 VG #97.1 MOUSE (R5865100, R7758000, R5238002, R7782006; §6.3, R382).
//! Plays on either side (`plays_on_either_side`, R5238002). Death: a random Fruit (`tags: ["Fruit"]`) added to
//! its controller's opponent's hand at (0) (Radiant: Radiant).

use jackioh_engine::effects::add_random_from_catalog;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-097-1";

/// "It costs (0)".
const FRUIT_COST: i32 = 0;

fn face(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags { plays_on_either_side: Some(true), ..StaticFlags::default() }),
        death: Some(hook(move |_ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": { "tags": ["Fruit"] },
                "player": "enemy",
                "radiant": radiant,
                "costOverride": FRUIT_COST,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const KILL: &str = "core-016"; // Hit Job: the removal

    /// p1 plays the MOUSE onto `side`'s lane 1, then destroys it.
    fn dies_on(radiant: bool, on_the_other_side: bool) -> Scenario {
        let _preview = preview_sets(&[SetName::Vainglorious]);
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, KILL], "mana": 10, "library": filler(4) },
            "p2": { "library": filler(4) },
        }));
        let zone = if on_the_other_side { json!({ "zone": 1, "player": "p2" }) } else { json!({ "zone": 1 }) };
        s.play(ID, zone);
        let seat = if on_the_other_side { P2 } else { P1 };
        let mouse = s.unit_at(seat, 1);
        assert_eq!(mouse.controller, seat);
        s.play(KILL, pick::targets(pick::instance(&mouse)));
        s
    }

    fn fruit_of(s: &Scenario, seat: PlayerId) -> Vec<CardInstance> {
        s.hand(seat).into_iter().filter(|card| card_def(&card.def_id).tags.contains(&Tag::Fruit)).collect()
    }

    fn gives_its_controllers_opponent_a_free_fruit(radiant: bool) {
        for (other_side, getter) in [(false, P2), (true, P1)] {
            let s = dies_on(radiant, other_side);
            let fruit = fruit_of(&s, getter);
            assert_eq!(fruit.len(), 1, "on the other side: {other_side}");
            assert_eq!(fruit[0].radiant, radiant);
            assert_eq!(jackioh_engine::mana::effective_cost(s.state(), &fruit[0], Default::default()), 0);
        }
    }

    mod base {
        use super::*;

        /// R7782006: its Death gives its controller's opponent a Fruit at (0), on either side.
        #[test]
        fn r7782006_death_gives_its_controllers_opponent_a_fruit_at_0() {
            gives_its_controllers_opponent_a_free_fruit(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7782006_death_gives_a_radiant_fruit() {
            gives_its_controllers_opponent_a_free_fruit(true);
        }
    }
}
