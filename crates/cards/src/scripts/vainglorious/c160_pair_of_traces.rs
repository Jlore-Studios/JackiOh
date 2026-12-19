//! SPEC §8.16 VG #160 Pair of Traces (R7778003, R380).
//! {traces} random cards of the Traces pool (`query::traces`, VG #155 to #159) added to hand; the Radiant
//! face's are Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-160";

fn pair(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": crate::query::traces(),
                "count": param(&*ctx, "traces"),
                "radiant": radiant,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: pair(false),
        radiant: pair(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn cast(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        s.play(ID, json!({}));
        s
    }

    #[test]
    fn r7778003_it_adds_two_traces_radiant_on_the_radiant_face() {
        for radiant in [false, true] {
            let s = cast(radiant);
            let added: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id != FILLER).collect();
            assert_eq!(added.len(), 2, "radiant {radiant}");
            for card in nonempty(added.clone(), "the Traces added") {
                assert!(card_def(&card.def_id).tags.contains(&Tag::Trace), "{}", card.def_id);
                assert_eq!(card.radiant, radiant);
            }
        }
    }
}
