//! SPEC §8.17 PB #24 Live Wire (R9689002, R4154205, R8363002, R3546001).
//! Its Death runs the next Unit's where it stands, one way along the row, so a run of wires ends.

use jackioh_engine::config::UNIT_ZONES;
use jackioh_engine::effects::{TriggerDeathArgs, trigger_death};
use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-024";

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|ctx| {
            let Some((me, at)) = ctx.self_.as_ref().and_then(|me| Some((me, slot_of(&*ctx.state, me)?))) else {
                return vec![];
            };
            let last = lanes_of(me).last().copied().unwrap_or(at.lane);
            // R1081000: one that died standing in the backrow had no lane neighbours.
            if at.row != Row::Units || last >= UNIT_ZONES {
                return vec![];
            }
            let Some(next) = occupant_at(&*ctx.state, ZoneSlot { lane: last + 1, ..at }) else {
                return vec![];
            };
            let id = next.id.clone();
            (0..param(&*ctx, "repeats"))
                .map(|_| trigger_death(TriggerDeathArgs { instance_id: id.clone() }))
                .collect()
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

    /// PB #5 Lever: its Death deals 2 to the enemy hero.
    const LEVER: &str = "puzzlebox-005";

    fn cut(field: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "field": field, "hand": [FILLER], "library": filler(2) },
            "p2": { "field": ["stand-in (1) 9/9"], "library": filler(2), "health": 20 },
        }));
        let first = s.unit_at(P1, 1);
        s.attack(&first, s.unit_at(P2, 1));
        s
    }

    #[test]
    fn r9689002_base_sets_off_the_death_on_its_right_and_that_unit_stands() {
        let mut s = cut(json!([ID, LEVER, LEVER]));
        s.expect_health(P2, 18);
        assert!(s.unit(P1, 2).is_some());
    }

    #[test]
    fn r9689002_a_run_of_wires_passes_it_along() {
        let mut s = cut(json!([ID, ID, LEVER]));
        s.expect_health(P2, 18);
        assert!(s.unit(P1, 2).is_some());
    }

    #[test]
    fn r9689002_nothing_on_its_right_and_nothing_happens() {
        let mut s = cut(json!([ID, { "def": LEVER, "lane": 3 }]));
        s.expect_health(P2, 20);
    }

    #[test]
    fn radiant_sets_it_off_twice() {
        let mut s = cut(json!([card_spec(ID, true), LEVER]));
        s.expect_health(P2, 16);
    }
}
