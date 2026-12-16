//! SPEC §8.16 VS #O7 Regenerating Deck, an Artifact (R6063400, R6063401, R6063200).
//! Unobtainable (docs/vainglorious-sovereigns-set.md VS3): its rule is its seat's handicap flag, which the run sets
//! when the encounter carries it (the library keeps the cards it started with and nothing changes or takes one), so
//! its script answers nothing and it has no Radiant face (R6063401). It lies in its seat's artifact zone for the rail
//! to show (R6063207).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-o7";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;

    #[test]
    fn r6063401_both_faces_print_the_rule() {
        let def = crate::card_def(ID);
        assert_eq!(def.base.text, def.radiant.text);
        assert!(def.base.text.contains("started with"), "{}", def.base.text);
    }

    mod base {
        use super::*;

        #[test]
        fn r6063401_answers_nothing() {
            crate::expect_artifact_answers_nothing(ID, false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063401_answers_nothing() {
            crate::expect_artifact_answers_nothing(ID, true);
        }
    }
}
