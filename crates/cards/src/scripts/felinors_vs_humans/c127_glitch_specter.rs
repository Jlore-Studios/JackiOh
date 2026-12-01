//! SPEC §8.14 FvH #127 Plagiarized: Glitch Specter (R2195003, R4577000, R4586001).
//! A copy of IA #32 (§8.13) as of the set's founding (FV4), not a re-export; no change. `conditional_keywords`
//! over `face_down_count`: a face-down card of its controller's, one set by Cloaked included and a Revealed one
//! not, lends it Evasive (R4586001).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-127";

fn specter() -> Script {
    Script {
        conditional_keywords: Some(read_hook(|args| {
            if face_down_count(args.state, args.self_.controller) > 0 {
                vec![Keyword::Evasive]
            } else {
                vec![]
            }
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: specter(),
        // Same condition: the Radiant face's Lifesteal is catalog data.
        radiant: specter(),
    }
}

// FvH #127 — SPEC §8.14 row 127; IA #32's tests (§8.13 row 32, R4586001), on this card.
#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const STOCKPILE: &str = "core-005"; // Stockpile

    fn played(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, STOCKPILE, crate::CLOAKED_UNIT],
                "library": crate::filler(4),
            },
            "p2": { "hand": [STOCKPILE], "library": crate::filler(4) },
        }));
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn evasive(s: &Scenario) -> bool {
        let specter = s.unit(P1, 1).expect("the Specter");
        unit_has(s.state(), &specter, KeywordKind::Evasive)
    }

    mod base {
        use super::*;

        #[test]
        fn r4586001_without_a_face_down_card_it_is_no_evasive() {
            let s = played(false, "specter-bare");
            assert!(!evasive(&s));
        }

        #[test]
        fn r4586001_with_a_face_down_card_it_is_evasive() {
            let mut s = played(false, "specter-hidden");
            crate::set_cloaked(&mut s, P1, crate::CLOAKED_UNIT, 2);
            assert!(evasive(&s));
        }

        #[test]
        fn r4586001_a_revealed_card_is_no_face_down_card() {
            let mut s = played(false, "specter-revealed");
            let set = crate::set_cloaked(&mut s, P1, crate::CLOAKED_UNIT, 2);
            assert!(evasive(&s));
            s.activate(&set, json!({ "ability": jackioh_engine::alt_play::CLOAKED_REVEAL }));
            assert!(!evasive(&s), "revealed, it is face-up");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4586001_the_condition_holds_on_the_radiant_face_too() {
            let mut s = played(true, "specter-radiant");
            assert!(!evasive(&s));
            crate::set_cloaked(&mut s, P1, crate::CLOAKED_UNIT, 2);
            assert!(evasive(&s));
        }
    }
}
