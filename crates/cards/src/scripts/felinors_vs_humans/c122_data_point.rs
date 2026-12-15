//! SPEC §8.14 FvH #122 Plagiarized: Data Point (R2195003, R4577000, R4592000, R4592002, R4592005, R5235001,
//! R7239000).
//! A copy of IA #170 Data Point as of the set's founding (FV4), not a re-export; its declared `discovers` is
//! its own.

use jackioh_engine::effects::{
    DiscoverFromLibraryArgs, add_to_hand, discover_from_library,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-122";

const STEP_FIRST: &str = "data-point";
const STEP_SECOND: &str = "data-point-again";
const DISCOVER_COUNT: i32 = 3;

/// R7239000: the Discovers still to open after an answer, in the step's data only off the printed count.
const LEFT: &str = "left";
const DISCOVERS: i32 = 1;
const RADIANT_DISCOVERS: i32 = 2;

fn discover(step: &str, left: Option<i32>) -> Effect {
    discover_from_library(DiscoverFromLibraryArgs {
        step: step.into(),
        count: Some(DISCOVER_COUNT),
        player: Some(PlayerSpec::Enemy),
        prompt: Some("Discover a card from your opponent's deck".into()),
        data: left.map(|left| IndexMap::from([(LEFT.to_string(), json!(left))])),
        ..Default::default()
    })
}

/// The copy, then the next Discover while any is left, picked or not (`otherwise`: the count absent from the
/// data).
fn add_pick(ctx: &mut EffectContext<'_>, otherwise: i32) -> Vec<Effect> {
    let carried = ctx.data.get(LEFT).and_then(Value::as_i64);
    let left = carried.map_or(otherwise, |left| left as i32);
    let mut effects: Vec<Effect> = match ctx.targets.first() {
        Some(Selection::Instance { instance_id }) => vec![add_to_hand(json_as(json!({ "copyOf": instance_id })))],
        _ => return vec![],
    };
    if left > 0 {
        effects.push(discover(STEP_SECOND, (carried.is_some() || left > 1).then_some(left - 1)));
    }
    effects
}

fn data_point(printed: i32) -> Script {
    let mut resume: IndexMap<&'static str, Hook> = IndexMap::new();
    resume.insert(STEP_FIRST, hook(move |ctx| add_pick(ctx, printed - 1)));
    resume.insert(STEP_SECOND, hook(|ctx| add_pick(ctx, 0)));
    Script {
        cry: Some(hook(move |ctx| {
            let discovers = param_or(&*ctx, "discovers", printed);
            vec![discover(STEP_FIRST, (discovers != printed).then_some(discovers - 1))]
        })),
        resume,
        secret_option_counts: true,
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: data_point(DISCOVERS),
        radiant: data_point(RADIANT_DISCOVERS),
    }
}

// FvH #122 — SPEC §8.14 row 122; IA #170's tests (SPEC §8.13 row 170), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const TARGET1: &str = "core-016";
    const TARGET2: &str = "core-019";

    fn board(radiant: bool, opp_library: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10 },
            "p2": { "hand": [FILLER], "library": opp_library },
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
        fn r4592005_discover_adds_a_copy_and_original_stays() {
            let mut s = board(false, json!([TARGET1, TARGET2]));
            s.play(ID, json!({}));
            assert!(s.state().pending.is_some());
            let pick = first_option(&s);
            s.answer(json!(pick));
            assert!(s.state().pending.is_none());
            assert_eq!(s.hand(P1).len(), 1);
            assert_eq!(s.state().players[P2].library.len(), 2);
        }

        #[test]
        fn with_empty_deck_discover_fizzles() {
            let mut s = board(false, json!([]));
            s.play(ID, json!({}));
            assert!(s.state().pending.is_none());
            assert_eq!(s.hand(P1).len(), 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn discovers_two_cards_in_succession() {
            let mut s = board(true, json!([TARGET1, TARGET2]));
            s.play(ID, json!({}));
            assert!(s.state().pending.is_some());
            let pick1 = first_option(&s);
            s.answer(json!(pick1));
            // Second prompt opens
            assert!(s.state().pending.is_some());
            let pick2 = first_option(&s);
            s.answer(json!(pick2));
            assert!(s.state().pending.is_none());
            assert_eq!(s.hand(P1).len(), 2);
            assert_eq!(s.state().players[P2].library.len(), 2);
        }

        #[test]
        fn r7239000_a_buffed_data_point_discovers_three_cards() {
            let mut s = board(true, json!([TARGET1, TARGET2]));
            step_param(s.card_mut(ID), "discovers", 1);
            s.play(ID, json!({}));
            for _ in 0..3 {
                let pick = first_option(&s);
                s.answer(json!(pick));
            }
            assert!(s.state().pending.is_none());
            assert_eq!(s.hand(P1).len(), 3);
        }
    }
}
