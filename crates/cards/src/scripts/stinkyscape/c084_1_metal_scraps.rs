//! SPEC §8.10 Stinkyscape 84.1 Metal Scraps (§6.2, §2.6, R70, R58, R2250000, R1840002).
//! Cast on draw (`StaticFlags.cast_on_draw`, M #30.1's shape): cast at no cost, counted as played
//! (R70), its owner then drawing again under R58's chain cap. A token in no deck at setup; only S #84
//! shuffles it in. `gain_resources` of one random Resource into its caster's hand, a full hand burning
//! it; a Spell token, it then goes to the graveyard.

use jackioh_engine::effects::gain_resources;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-084-1";

/// One Resource.
const RESOURCES: i32 = 1;

fn face(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            cast_on_draw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |_ctx| {
            vec![gain_resources(json_as(
                json!({ "count": RESOURCES, "radiant": radiant }),
            ))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{card_def, filler, scenario};

    const P1: PlayerId = PlayerId::P1;
    const FILLER: &str = "core-005";

    fn scraps_on_top(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [FILLER], "library": [{ "def": ID, "radiant": radiant }, FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }))
    }

    #[test]
    fn r58_drawn_it_is_cast_gains_and_draws_again() {
        let mut s = scraps_on_top(false);
        s.start_turn();
        let in_hand = crate::resources_in_hand(&s, P1);
        assert_eq!(in_hand.len(), 1, "one Resource gained");
        assert!(card_def(&in_hand[0].def_id).resource.is_some());
        assert!(!in_hand[0].radiant);
        s.expect_in_zone(ID, "graveyard");
        assert!(
            s.hand(P1).iter().all(|card| card.def_id != ID),
            "never in the hand"
        );
        assert_eq!(
            s.hand(P1).len(),
            3,
            "the draw repeated: a Stockpile beside the first, and the Resource (R2250000)"
        );
        assert_eq!(
            s.state().players[P1].mana.current,
            s.state().players[P1].mana.max,
            "cast free"
        );
    }

    /// R2179002: a cast on draw counts as no play, so no play count moves.
    #[test]
    fn r2179002_the_cast_on_draw_counts_as_no_play() {
        let mut s = scraps_on_top(false);
        s.start_turn();
        s.expect_in_zone(ID, "graveyard");
        assert_eq!(s.state().players[P1].turn_log.cards_played, 0);
    }

    #[test]
    fn radiant_a_radiant_resource() {
        let mut s = scraps_on_top(true);
        s.start_turn();
        let in_hand = crate::resources_in_hand(&s, P1);
        assert_eq!(in_hand.len(), 1);
        assert!(in_hand[0].radiant);
    }
}
