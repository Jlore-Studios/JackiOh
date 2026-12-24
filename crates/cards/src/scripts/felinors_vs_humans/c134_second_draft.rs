//! SPEC §8.14 FvH #134 Plagiarized: Second Draft (R2195003, R4577000, R800, R4589007, §2.4, R5235001,
//! R7239000).
//! A copy of IA #108 as of the set's founding (FV4), not a re-export; its declared `extra` is its own. `n` is
//! the controller's hand count as the Spell resolves (it has left the hand), or 0 under a discard guard
//! (`discard_guarded`, R800, R4589007); then `discard_hand` and a draw of `n + extra` (§2.4).

use jackioh_engine::draw::discard_guarded;
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-134";

const EXTRA: i32 = 1;
const RADIANT_EXTRA: i32 = 2;

fn draft(extra: i32) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let view: &EffectContext = ctx;
            let held = if discard_guarded(view.state, view.controller) {
                0
            } else {
                zone_count(view.state, view.controller, OffFieldZone::Hand)
            };
            vec![
                discard_hand(json_as(json!({}))),
                draw(json_as(json!({ "count": held + param_or(view, "extra", extra) }))),
            ]
        })),
        preview: Some(crate::live_counts::hand_discarded("Draw that many cards")),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: draft(EXTRA),
        radiant: draft(RADIANT_EXTRA),
    }
}

// FvH #134 — SPEC §8.14 row 134; IA #108's tests (SPEC §8.13 row 108, R4589007), on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const FILLER: &str = "stand-in (0) Spell";

    fn drafted(radiant: bool, held: usize) -> Scenario {
        let mut hand: Vec<Value> = vec![json!(card_spec(ID, radiant))];
        hand.extend((0..held).map(|_| json!(FILLER)));
        let mut s = scenario(json!({
            "p1": { "hand": hand, "library": crate::filler(8) },
            "p2": { "library": crate::filler(3) },
        }));
        s.play(ID, json!({}));
        s
    }

    mod base {
        use super::*;

        #[test]
        fn r4589007_draws_one_more_than_discarded() {
            let s = drafted(false, 3);
            assert_eq!(s.hand(P1).len(), 4, "three discarded, four drawn");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4589007_radiant_draws_two_more_than_discarded() {
            let s = drafted(true, 3);
            assert_eq!(s.hand(P1).len(), 5, "three discarded, five drawn");
        }
    }

    #[test]
    fn r7239000_a_buffed_radiant_draft_draws_three_more() {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, true), FILLER, FILLER, FILLER], "library": crate::filler(8) },
            "p2": { "library": crate::filler(3) },
        }));
        step_param(s.card_mut(ID), "extra", 1);
        s.play(ID, json!({}));
        assert_eq!(s.hand(P1).len(), 6, "three discarded, six drawn");
    }
}
