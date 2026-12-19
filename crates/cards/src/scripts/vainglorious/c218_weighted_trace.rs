//! SPEC §8.16 VG #218 Weighted Trace (R7778003, R7767002, R380).
//! A random card of the Traces pool (`query::traces`) added to hand at a set cost of (0) (`costOverride`),
//! which the Trace passes to every card it becomes (R7767002); the Radiant face's is Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-218";

/// "It always costs (0)."
const ALWAYS_COSTS: i32 = 0;

fn weighted(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": crate::query::traces(),
                "count": 1,
                "radiant": radiant,
                "costOverride": ALWAYS_COSTS,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: weighted(false),
        radiant: weighted(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    #[test]
    fn r7767002_its_trace_and_each_card_it_becomes_cost_0() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": 10 },
                "p2": idle(),
            }));
            s.play(ID, json!({}));
            let trace = s.hand(P1).into_iter().find(|card| card.def_id != FILLER).expect("the Trace");
            assert!(card_def(&trace.def_id).tags.contains(&Tag::Trace), "radiant {radiant}");
            assert_eq!((trace.radiant, trace.cost_override), (radiant, Some(0)));
            s.end_turn();
            let became = s.hand(P1).into_iter().find(|card| card.def_id != FILLER).expect("the card it became");
            assert!(trace_of(&became).is_some());
            assert_eq!(cost_now(s.state(), &became), 0, "radiant {radiant}: {}", became.def_id);
        }
    }
}
