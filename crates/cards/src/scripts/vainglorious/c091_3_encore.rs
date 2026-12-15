//! SPEC §8.16 VG #91.3 Encore (R5865453, R5865010).
//! Coronation's assistant for #54 Viola, whose Mighty discards its controller's hand: Cast on Discard
//! (`StaticFlags.cast_on_discard`, R5865010), so the discard casts it, and "draw {draw}" is that many draws
//! (§2.4); played from a hand it draws too, as Evil Engine does (R5865651).

use jackioh_engine::effects::draw;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-091-3";

pub fn script() -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            cast_on_discard: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(|ctx| vec![draw(json_as(json!({ "count": param(&*ctx, "draw") })))])),
        ..Script::default()
    };
    // Same script: the Radiant face's three draws are its declared `draw`.
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    /// VG #1 Cataclysm Black, Radiant: discards its caster's hand.
    const DUMP: &str = "vainglorious-001";

    fn discarded(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": DUMP, "radiant": true }, { "def": super::ID, "radiant": radiant }],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        s.play(DUMP, json!({}));
        s
    }

    mod base {
        use super::*;

        #[test]
        fn r5865453_r5865010_discarded_it_is_cast_and_draws_two() {
            let s = discarded(false);
            assert_eq!(s.hand(P1).len(), 2);
        }

        #[test]
        fn r5865453_played_from_the_hand_it_draws_two() {
            let mut s = scenario(json!({
                "p1": { "hand": [super::super::ID], "library": filler(6) },
                "p2": { "hand": [FILLER], "library": filler(6) },
            }));
            s.play(super::super::ID, json!({}));
            assert_eq!(s.hand(P1).len(), 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865453_discarded_it_draws_three() {
            assert_eq!(discarded(true).hand(P1).len(), 3);
        }
    }
}
