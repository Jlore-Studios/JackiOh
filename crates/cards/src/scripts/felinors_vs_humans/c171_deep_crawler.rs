//! SPEC §8.14 FvH #171 Plagiarized: Deep Crawler, a frozen copy of IA #185 (R2195003, R4577000, FV4; §8.13).
//! A copy, not a re-export, so later IA patches do not move it. Rulings R4592000, R4592002, R4592005, R5700002.

use jackioh_engine::effects::{
    DiscoverFromLibraryArgs, add_to_hand, discover_from_library,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-171";

const STEPS: [&str; 3] = ["deep-crawler", "deep-crawler-again", "deep-crawler-third"];
const DISCOVER_COUNT: i32 = 3;

fn discover(step: &str) -> Effect {
    discover_from_library(DiscoverFromLibraryArgs {
        step: step.into(),
        count: Some(DISCOVER_COUNT),
        player: Some(PlayerSpec::Enemy),
        prompt: Some("Discover a card from your opponent's deck".into()),
        ..Default::default()
    })
}

fn deep_crawler(times: usize) -> Script {
    let mut resume = IndexMap::new();
    for at in 0..times {
        resume.insert(
            STEPS[at],
            hook(move |ctx| {
                let Some(Selection::Instance { instance_id }) = ctx.targets.first() else {
                    return vec![];
                };
                let mut effects = vec![add_to_hand(json_as(json!({ "copyOf": instance_id })))];
                if at + 1 < times {
                    effects.push(discover(STEPS[at + 1]));
                }
                effects
            }),
        );
    }
    Script {
        start_of_turn: Some(hook(|_ctx| vec![discover(STEPS[0])])),
        resume,
        secret_option_counts: true,
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: deep_crawler(1),
        radiant: deep_crawler(3),
    }
}

pub fn script_before_5700() -> CardScripts {
    CardScripts {
        base: deep_crawler(1),
        radiant: deep_crawler(2),
    }
}

// IA #185's tests, on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const TARGET1: &str = "core-001";
    const TARGET2: &str = "core-008";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "active": "p2",
            "p1": {
                "field": [{ "def": ID, "radiant": radiant, "lane": 1 }],
                "mana": 10,
            },
            "p2": {
                "library": [TARGET1, TARGET2],
                "mana": 10,
            },
        }))
    }

    fn first_option(s: &Scenario) -> String {
        let pending = must(s.state().pending.clone(), "pending prompt");
        match &pending.options[0].selection {
            Selection::Instance { instance_id } => instance_id.clone(),
            _ => panic!("expected instance selection"),
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r4592005_discovers_from_opponents_deck_at_start_of_turn() {
            let mut s = board(false);
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 5, "health": 7 }));
            s.end_turn(); // p1 turn starts -> discover prompt opens
            assert!(s.state().pending.is_some());
            let pick = first_option(&s);
            s.answer(json!(pick));
            assert!(s.state().pending.is_none());
            assert_eq!(s.hand(P1).len(), 1);
            assert_eq!(s.state().players[P2].library.len(), 2);
        }
    }

    mod radiant {
        use super::*;

        fn discovers(s: &mut Scenario) -> usize {
            s.end_turn();
            let mut answered = 0;
            while s.state().pending.is_some() {
                let pick = first_option(s);
                s.answer(json!(pick));
                answered += 1;
            }
            answered
        }

        #[test]
        fn r5700002_is_10_14_and_discovers_three_times_at_start_of_turn() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": { "field": [{ "def": ID, "radiant": true, "lane": 1 }], "mana": 10 },
                "p2": { "library": [TARGET1, TARGET2, TARGET1, TARGET2], "mana": 10 },
            }));
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 10, "health": 14 }));
            assert_eq!(discovers(&mut s), 3);
            assert_eq!(s.hand(P1).len(), 3);
            assert_eq!(s.state().players[P2].library.len(), 4);
        }

        #[test]
        fn r5700002_r767000_the_kept_script_discovers_twice() {
            crate::under_kept(ID, super::super::script_before_5700(), || {
                let mut s = board(true);
                assert_eq!(discovers(&mut s), 2);
                assert_eq!(s.hand(P1).len(), 2);
            });
            let mut s = board(false);
            assert_eq!(discovers(&mut s), 1);
        }
    }
}
