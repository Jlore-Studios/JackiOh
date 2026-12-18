//! SPEC §7, §8.12 S+ #T-warhero-token-tag Warhero Token Tag (R3548002, R3565000, R8190005, R8190008).
//! A hidden token (R8190008) a Warhero Token reaching a hand may become (R8190005). It is a Warhero Token
//! for its worth (R3548002): the engine pays it in Credits through the Resource's rules. When played it also
//! adds S #109 xxFreshJack to your hand, base on both faces, its Tribute set to 0 (R3565000's hand price).

use jackioh_engine::play_choices::TRIBUTE_SET_KEY;
use jackioh_engine::prelude::*;

use crate::scripts::stinkyscape_plus::t_warhero_token::{RADIANT_WORTH_LABEL, WORTH_LABEL, worth_preview};

pub const ID: &str = "stinkyscapeplus-t-warhero-token-tag";

/// S #109 xxFreshJack.
const FRESH_JACK: &str = "stinkyscape-109";

fn fresh_jack() -> Effect {
    let mut memory: IndexMap<String, Value> = IndexMap::new();
    memory.insert(TRIBUTE_SET_KEY.to_string(), json!(0));
    add_to_hand(AddToHandArgs {
        def_id: Some(FRESH_JACK.to_string()),
        memory: Some(memory),
        ..AddToHandArgs::default()
    })
}

/// The Warhero Token's own preview of the worth it pays (R3572002).
fn tag(label: &'static str, multiplier: i32) -> Script {
    Script {
        cry: Some(hook(|_ctx| vec![fresh_jack()])),
        preview: Some(worth_preview(label, multiplier)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: tag(WORTH_LABEL, 1),
        radiant: tag(RADIANT_WORTH_LABEL, WARHERO_RADIANT_MULTIPLIER),
    }
}

// S+ #T-warhero-token-tag Warhero Token Tag — SPEC §8.12 (R8190005).
#[cfg(test)]
mod tests {
    use super::{FRESH_JACK, ID};
    use crate::testing::*;
    use jackioh_engine::effects::add_to_hand::{AddToHandArgs, add_to_hand as add_card};

    const WARHERO: &str = "stinkyscapeplus-t-warhero-token";
    const FILLER: &str = "stand-in (0) Spell";

    fn played(radiant: bool, worth: i32) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER] },
            "p2": { "hand": [FILLER] },
        }));
        s.state_mut().warhero_worth = Some(worth);
        s.play(ID, json!({}));
        s
    }

    /// One effect run for p1, as the engine runs a hook's.
    fn run_for_p1(s: &mut Scenario, effect: Effect) {
        let state = s.state_mut();
        let mut events = Vec::new();
        let mut rng = Rng::new(&state.seed, state.rng_cursor);
        {
            let mut sink = EngineSink::new(&mut *state, &mut events, &mut rng);
            let mut ctx = make_context(&mut sink, None, HookOptions { controller: Some(P1), ..Default::default() });
            apply_effects(&[effect], &mut ctx);
        }
        state.rng_cursor = rng.cursor();
    }

    fn fresh_jacks(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1).into_iter().filter(|card| card.def_id == FRESH_JACK).collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r8190005_pays_the_warhero_worth_and_adds_a_base_xxfreshjack_at_tribute_0() {
            let s = played(false, 7);
            assert_eq!(s.state().players[P1].market_credits, Some(7), "the worth in Credits");
            let jacks = fresh_jacks(&s);
            assert_eq!(jacks.len(), 1);
            assert!(!jacks[0].radiant, "base");
            assert_eq!(tribute_cost_of(s.state(), &jacks[0]), 0, "Tribute 0");
        }

        #[test]
        fn r8190005_a_warhero_token_added_to_a_hand_becomes_a_tag_at_1_in_100_and_a_drawn_one_never() {
            // Added by an effect: some seed lands a Tag.
            let add = |seed: &str| {
                let mut s = scenario(json!({ "seed": seed, "p1": { "hand": [FILLER] }, "p2": { "hand": [FILLER] } }));
                run_for_p1(&mut s, add_card(AddToHandArgs { def_id: Some(WARHERO.to_string()), ..AddToHandArgs::default() }));
                def_ids(&s.hand(P1))
            };
            let seed = seed_where("r8190005-tag", |seed| add(seed).contains(&ID.to_string()));
            assert!(!add(&seed).contains(&WARHERO.to_string()), "replaced, not added beside");
            // Drawn from the library: never.
            for n in 0..300 {
                let mut s = scenario(json!({
                    "seed": format!("r8190005-drawn-{n}"),
                    "p1": { "hand": [FILLER], "library": [WARHERO] },
                    "p2": { "hand": [FILLER] },
                }));
                run_for_p1(&mut s, jackioh_engine::effects::draw::draw(jackioh_engine::effects::draw::DrawArgs { count: 1, player: None }));
                assert!(def_ids(&s.hand(P1)).contains(&WARHERO.to_string()), "drawn as it is");
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r8190005_pays_twice_the_worth_and_the_xxfreshjack_is_still_base() {
            let s = played(true, 7);
            assert_eq!(s.state().players[P1].market_credits, Some(14));
            let jacks = fresh_jacks(&s);
            assert_eq!(jacks.len(), 1);
            assert!(!jacks[0].radiant);
        }
    }
}
