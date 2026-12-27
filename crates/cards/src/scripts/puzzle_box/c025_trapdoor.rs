//! SPEC §8.17 PB #25 Trapdoor (R9689002, R8363002).
//! Its Death reads the lane it died in, as #6 Domino's, and marks the Unit in the enemy's zone of that lane, on
//! the Radiant face with the Units beside it: all fall in the next check (R59).

use jackioh_engine::config::UNIT_ZONES;
use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-025";

/// How far to either side of its lane each face reaches.
const BASE_REACH: i32 = 0;
const RADIANT_REACH: i32 = 1;

fn trapdoor(reach: i32) -> Script {
    Script {
        death: Some(hook(move |ctx| {
            let Some(at) = ctx.self_.as_ref().and_then(|me| slot_of(&*ctx.state, me)) else {
                return vec![];
            };
            let enemy = opponent_of(ctx.controller);
            (1.max(at.lane - reach)..=UNIT_ZONES.min(at.lane + reach))
                .filter_map(|lane| card_at(&*ctx.state, ZoneSlot { player: enemy, row: Row::Units, lane }))
                .map(|unit| {
                    destroy(json_as(json!({ "target": { "of": "instance", "instanceId": unit.id } })))
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: trapdoor(BASE_REACH),
        radiant: trapdoor(RADIANT_REACH),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// The door in lane 2 falls to the wall in lane 5.
    fn sprung(radiant: bool) -> Scenario {
        let wall = |lane: i32| json!({ "def": "stand-in (1) 9/9", "lane": lane });
        let mut s = scenario(json!({
            "p1": {
                "field": [{ "def": ID, "radiant": radiant, "lane": 2 }],
                "hand": [FILLER], "library": filler(2),
            },
            "p2": { "field": [wall(1), wall(2), wall(3), wall(5)], "library": filler(2) },
        }));
        let door = s.unit_at(P1, 2);
        s.attack(&door, s.unit_at(P2, 5));
        assert!(s.unit(P1, 2).is_none());
        s
    }

    #[test]
    fn r9689002_base_takes_the_unit_across() {
        let s = sprung(false);
        assert!(s.unit(P2, 2).is_none());
        assert!([1, 3, 5].iter().all(|lane| s.unit(P2, *lane).is_some()));
    }

    #[test]
    fn radiant_takes_its_neighbors_too() {
        let s = sprung(true);
        assert!([1, 2, 3].iter().all(|lane| s.unit(P2, *lane).is_none()));
        assert!(s.unit(P2, 5).is_some());
    }
}
