//! IA #32 Glitch Specter (SPEC §8.13 row 32) (R4577000).
//! Lifesteal is catalog data. The conditional Evasive reads the board as the layers do: any face-down card
//! of its controller's lends it, one its Cloaked set included, a Revealed one not (R4586001).

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-032";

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
        radiant: specter(),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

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

    mod base {
        use super::*;

        #[test]
        fn the_base_face_has_no_lifesteal() {
            let s = played(false, "specter-no-lifesteal");
            let specter = s.unit(P1, 1).expect("the Specter");
            assert!(!unit_has(s.state(), &specter, KeywordKind::Lifesteal));
        }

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
        fn the_radiant_face_has_lifesteal_from_the_catalog() {
            let s = played(true, "specter-lifesteal");
            let specter = s.unit(P1, 1).expect("the Specter");
            assert!(unit_has(s.state(), &specter, KeywordKind::Lifesteal));
        }

        #[test]
        fn r4586001_the_condition_holds_on_the_radiant_face_too() {
            let mut s = played(true, "specter-radiant");
            assert!(!evasive(&s));
            crate::set_cloaked(&mut s, P1, crate::CLOAKED_UNIT, 2);
            assert!(evasive(&s));
        }
    }
}
