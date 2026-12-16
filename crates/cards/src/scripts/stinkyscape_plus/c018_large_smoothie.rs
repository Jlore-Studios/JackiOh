//! SPEC §8.12 S+ #18 Large Smoothie (R1420; R3558003, R3566001, R4440006, R7600000).
//! #17 Smoothie's script with three Fruits (`c017_smoothie::overloading_smoothie`) (SP5: the Radiant list's
//! "Radiant X, Radiant X, & Radiant X" means X, Y and Z): as it is added to a hand, three random Fruit
//! Spells of the pool's simplest level (R5560000), the Smoothies left out (R3566001), are drawn and it
//! gains their text (R4440006), no fusion, at its own price; played, it does each Fruit's effect in turn,
//! each asking its own targets (R77), and plays no Fruit; the Radiant face's go in Radiant (R469).
//! `script_v0_6_11d` fused them; `history::large_smoothie_before_5560` drew the whole pool, built there
//! so this script's code lines stay Simple (R767000). R6216002: it Overloads by its declared `mana`
//! (`overloading_smoothie`); `script_before_6216` none (R767000).

use jackioh_engine::prelude::*;

use super::c017_smoothie::{overloading_smoothie, simplest_smoothie, smoothie_v0_6_11d};

pub const ID: &str = "stinkyscapeplus-018";

pub(crate) const FRUITS: i32 = 3;

pub fn script() -> CardScripts {
    CardScripts {
        base: overloading_smoothie(FRUITS, false),
        radiant: overloading_smoothie(FRUITS, true),
    }
}

/// R767000: before issue #6216 it had no Overload (R6216002); `KEPT_SCRIPTS` keeps it.
pub fn script_before_6216() -> CardScripts {
    CardScripts {
        base: simplest_smoothie(FRUITS, false),
        radiant: simplest_smoothie(FRUITS, true),
    }
}

/// R767000: through v0.6.11d its Fruits were fused into it.
pub fn script_v0_6_11d() -> CardScripts {
    CardScripts {
        base: smoothie_v0_6_11d(FRUITS, false),
        radiant: smoothie_v0_6_11d(FRUITS, true),
    }
}

// S+ #18 Large Smoothie — SPEC §8.12 row 18 (R3558003, R3566001, R4440006).
#[cfg(test)]
mod tests {
    use crate::testing::*;
    use jackioh_engine::subsystems::fuse::fused_ingredients;

    use super::ID;
    use crate::scripts::stinkyscape_plus::c017_smoothie::tests::{
        all_simplest, assert_fruits, fruits_in, gained_text, handed, kept_draws_past_the_simplest_level,
        names_its_fruits_once_played,
    };

    /// R5560000: since issue #5560 the three Fruits are of the pool's simplest level, from the one narrowed
    /// pool, as #17's two.
    #[test]
    fn r5560000_its_picks_are_of_the_simplest_level() {
        all_simplest(ID, false);
    }

    /// R5560000: the Radiant face's Fruits are of the simplest level too.
    #[test]
    fn r5560000_radiant_picks_are_of_the_simplest_level() {
        all_simplest(ID, true);
    }

    /// R767000, R5560000: the script kept before issue #5560, built in `history.rs`, draws every Fruit Spell.
    #[test]
    fn r5560000_the_script_kept_before_issue_5560_draws_past_the_simplest_level() {
        kept_draws_past_the_simplest_level(ID, crate::history::large_smoothie_before_5560());
    }

    #[test]
    fn r3566001_r4440006_added_to_a_hand_it_stays_itself_gains_three_fruits_text_and_keeps_its_price() {
        for n in 0..8 {
            let (s, card) = handed(&format!("r3566001-large-{n}"), ID, false);
            let fruits = fruits_in(&s, &card, ID);
            assert_fruits(&s, &fruits, 3);
            assert_eq!(def_of(Some(s.state()), &card.def_id).name, "Large Smoothie");
            assert_eq!(effective_cost(s.state(), &card, Default::default()), 4);
        }
    }

    #[test]
    fn r3566001_r4440006_radiant_its_three_fruits_go_in_radiant() {
        let (s, card) = handed("r3566001-large-radiant", ID, true);
        assert!(card.radiant);
        let fruits = fruits_in(&s, &card, ID);
        assert_fruits(&s, &fruits, 3);
        let text = gained_text(&s, &card);
        for fruit in &fruits {
            assert!(text.contains(&crate::card_def(fruit).radiant.text), "{fruit}");
        }
    }

    #[test]
    fn r7600000_played_its_cardplayed_names_its_three_fruits() {
        names_its_fruits_once_played(ID, 3, false);
        names_its_fruits_once_played(ID, 3, true);
    }

    #[test]
    fn r6216002_it_overloads_2_filled_or_not_and_the_kept_script_none() {
        crate::scripts::stinkyscape_plus::c017_smoothie::tests::overloads(ID, 2, super::script_before_6216());
    }

    #[test]
    fn r767000_the_script_kept_for_v0_6_11d_fuses_its_three_fruits_into_it() {
        crate::under_kept(ID, super::script_v0_6_11d(), || {
            let (s, card) = handed("r767000-large-kept", ID, false);
            assert_ne!(card.def_id, ID, "a fusion");
            let ingredients = fused_ingredients(s.state(), &card.def_id).expect("a filled Large Smoothie");
            assert_eq!(ingredients.len(), 4, "{ingredients:?}");
        });
    }
}
