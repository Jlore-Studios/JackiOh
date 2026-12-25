//! IA #31 Unreliable Narrator (SPEC §8.13 row 31) (R4577000).
//! The Cry offers the enemy library's top three in library order, or those there are (R4586005). The
//! picks go to the bottom in pick order (an answer's picks are a set, taken in the order offered, R221),
//! the rest keep theirs; the other seat is offered nothing (R81).
//! No rng and no event (R177). The counts are the card's words, not declared numbers (R1748003 needs none).

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-031";

const NARRATOR: &str = "narrator";

const LOOK: i32 = 3;
const BOTTOM: i32 = 1;
const RADIANT_BOTTOM: i32 = 2;

fn narrator(bottom: i32) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let bottom = param_or(&*ctx, "cards", bottom);
            vec![choose_pick(json_as(json!({
                "step": NARRATOR,
                "from": [{ "zone": "library", "player": "enemy", "top": param_or(&*ctx, "look", LOOK).max(bottom) }],
                "min": bottom,
                "max": bottom,
                "prompt": "Unreliable Narrator: put cards on the bottom of your opponent's deck",
            })))]
        })),
        resume: IndexMap::from([(
            NARRATOR,
            hook(|_| vec![put_on_library_bottom(json_as(json!({})))]),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: narrator(BOTTOM),
        radiant: narrator(RADIANT_BOTTOM),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, NARRATOR};

    const TOP_A: &str = "core-001";
    const TOP_B: &str = "core-008";
    const TOP_C: &str = "core-010";
    const REST: &str = "core-020";

    fn told(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [card_spec(ID, radiant), STOCKPILE],
                "library": [STOCKPILE, STOCKPILE, STOCKPILE],
            },
            "p2": {
                "hand": [STOCKPILE],
                "library": [TOP_A, TOP_B, TOP_C, REST, STOCKPILE, STOCKPILE],
            },
        }));
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn offered(s: &Scenario) -> Vec<String> {
        s.state().pending.clone().expect("the look's pick").options
            .iter()
            .filter_map(|option| match &option.selection {
                Selection::Instance { instance_id } => Some(instance_id.clone()),
                _ => None,
            })
            .collect()
    }

    fn library_defs(s: &Scenario) -> Vec<String> {
        s.state().players[PlayerId::P2].library.iter().map(|card| card.def_id.clone()).collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r4586005_the_top_three_are_offered_in_library_order() {
            let s = told(false, "narrator-look");
            let options = offered(&s);
            assert_eq!(options.len(), 3);
            assert_eq!(s.state().pending.clone().expect("pick").resume.step, NARRATOR);
            let defs: Vec<String> = options
                .iter()
                .map(|id| find_instance(s.state(), id).expect("offered").def_id.clone())
                .collect();
            assert_eq!(
                defs.iter().map(String::as_str).collect::<Vec<_>>(),
                vec![TOP_A, TOP_B, TOP_C]
            );
        }

        #[test]
        fn r4586005_the_pick_goes_to_the_bottom_and_the_rest_keep_their_order() {
            let mut s = told(false, "narrator-pick");
            let options = offered(&s);
            s.answer(json!(options[1].clone()));
            let defs = library_defs(&s);
            assert_eq!(
                defs.iter().map(String::as_str).collect::<Vec<_>>(),
                vec![TOP_A, TOP_C, REST, STOCKPILE, STOCKPILE, TOP_B]
            );
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4586005_two_picks_go_to_the_bottom_in_pick_order() {
            let mut s = told(true, "narrator-radiant");
            let options = offered(&s);
            s.answer(json!([options[2].clone(), options[0].clone()]));
            let defs = library_defs(&s);
            // R221: picks go in offer order, whatever the answer's: A reaches the bottom first, C below it.
            assert_eq!(
                defs.iter().map(String::as_str).collect::<Vec<_>>(),
                vec![TOP_B, REST, STOCKPILE, STOCKPILE, TOP_A, TOP_C]
            );
        }
    }
}
