//! IA #30 Smoke and Mirrors (SPEC §8.13 row 30) (R4577000, R7239000).
//! Plain face-down Figments on both faces (§7, `c025_1_figment::set_figments`), then the draw; with no
//! open backrow zone a set fizzles and the draw still happens (R4586000, R61).

use jackioh_engine::prelude::*;

use crate::scripts::infinite_assault::c025_1_figment::set_figments;

pub const ID: &str = "infiniteassault-030";

/// R767000: the numbers a face had before the catalog declared them (R7239000).
fn mirrors(figments: i32, cards: i32) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = set_figments(param_or(&*ctx, "figments", figments), false);
            effects.push(draw(json_as(json!({ "count": param_or(&*ctx, "draw", cards) }))));
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: mirrors(2, 1),
        radiant: mirrors(3, 2),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const FIGMENT: &str = "infiniteassault-025-1";

    fn cast(radiant: bool, seed: &str) -> (Scenario, usize) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant), STOCKPILE], "library": crate::filler(6) },
            "p2": { "hand": [STOCKPILE], "library": crate::filler(6) },
        }));
        let before = s.hand(P1).len();
        s.play(ID, json!({}));
        (s, before)
    }

    fn figments(s: &Scenario) -> Vec<CardInstance> {
        s.state().players[P1]
            .backrow
            .iter()
            .filter_map(|slot| slot.clone())
            .filter(|card| card.def_id == FIGMENT)
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r4586000_two_figments_and_a_card() {
            let (s, before) = cast(false, "mirrors-base");
            assert_eq!(figments(&s).len(), 2);
            assert_eq!(s.hand(P1).len(), before, "played one, drew one");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4586000_three_figments_and_two_cards() {
            let (s, before) = cast(true, "mirrors-radiant");
            assert_eq!(figments(&s).len(), 3);
            assert_eq!(s.hand(P1).len(), before + 1, "played one, drew two");
        }
    }

    #[test]
    fn r7239000_a_buffed_radiant_cast_sets_four_figments_and_draws_three() {
        let mut s = scenario(json!({
            "seed": "mirrors-buffed",
            "p1": { "hand": [card_spec(ID, true), STOCKPILE], "library": crate::filler(6) },
            "p2": { "hand": [STOCKPILE], "library": crate::filler(6) },
        }));
        step_param(s.card_mut(ID), "figments", 1);
        step_param(s.card_mut(ID), "draw", 1);
        let before = s.hand(P1).len();
        s.play(ID, json!({}));
        assert_eq!(figments(&s).len(), 4);
        assert_eq!(s.hand(P1).len(), before + 2, "played one, drew three");
    }
}
