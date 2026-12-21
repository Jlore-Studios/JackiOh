//! SPEC §8.14 FvH #127 Plagiarized: Glitch Specter (R2195003, R4577000, R4586001, R5235001).
//! A copy of IA #32 (§8.13) as of the set's founding (FV4), not a re-export; no change. `conditional_keywords`
//! over `face_down_count`: a face-down card of its controller's, one set by Cloaked included and a Revealed one
//! not, lends it Evasive (R4586001), and since issue #8566 First Strike too, and it is 4/1 (Radiant 8/2);
//! `script_before_balance_vg_ii` lends Evasive alone (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-127";

fn specter(first_strike: bool) -> Script {
    Script {
        conditional_keywords: Some(read_hook(move |args| {
            if face_down_count(args.state, args.self_.controller) == 0 {
                return vec![];
            }
            let mut lent = vec![Keyword::Evasive];
            if first_strike {
                lent.push(Keyword::FirstStrike);
            }
            lent
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: specter(true),
        // Same condition: the Radiant face's Lifesteal is catalog data.
        radiant: specter(true),
    }
}

/// R767000: through issue #8566 a face-down card lent Evasive alone.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: specter(false),
        radiant: specter(false),
    }
}

// FvH #127 — SPEC §8.14 row 127; IA #32's tests (§8.13 row 32, R4586001), on this card.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_before_balance_vg_ii};

    fn played(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [card_spec(ID, radiant), STOCKPILE, crate::CLOAKED_UNIT],
                "library": crate::filler(4),
            },
            "p2": idle(),
        }));
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn evasive(s: &Scenario) -> bool {
        let specter = s.unit(P1, 1).expect("the Specter");
        unit_has(s.state(), &specter, KeywordKind::Evasive)
    }

    fn first_strike(s: &Scenario) -> bool {
        let specter = s.unit(P1, 1).expect("the Specter");
        unit_has(s.state(), &specter, KeywordKind::FirstStrike)
    }

    #[test]
    fn with_a_face_down_card_it_has_first_strike_too_on_either_face() {
        for radiant in [false, true] {
            let mut s = played(radiant, "specter-first-strike");
            assert!(!first_strike(&s), "radiant {radiant}");
            crate::set_cloaked(&mut s, P1, crate::CLOAKED_UNIT, 2);
            assert!(first_strike(&s) && evasive(&s), "radiant {radiant}");
        }
    }

    #[test]
    fn r767000_kept_before_balance_vg_ii_it_has_no_first_strike() {
        crate::under_kept(ID, script_before_balance_vg_ii(), || {
            let mut s = played(false, "specter-kept");
            crate::set_cloaked(&mut s, P1, crate::CLOAKED_UNIT, 2);
            assert!(evasive(&s) && !first_strike(&s));
        });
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
