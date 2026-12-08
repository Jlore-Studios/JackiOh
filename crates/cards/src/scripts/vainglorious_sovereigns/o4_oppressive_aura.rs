//! SPEC §8.16 VS #O4 Oppressive Aura, an Artifact (R6063400, R6063401, R6063200).
//! A Boss Aura (docs/vainglorious-sovereigns-set.md VS2), Unobtainable: its rule is its seat's handicap, which the
//! run sets from the encounter's aura (a mana curve of 2, 3, 4, 5, 6, then 7, a 5-card opening hand and 2 draws a
//! turn), so its script answers nothing and it has no Radiant face (R6063401). It lies in its seat's artifact zone
//! for the rail to show (R6063207).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-o4";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;

    #[test]
    fn r6063401_both_faces_print_the_aura() {
        let def = crate::card_def(ID);
        assert_eq!(def.base.text, def.radiant.text);
        assert!(def.base.text.contains("2, 3, 4, 5, 6, then 7"), "{}", def.base.text);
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
