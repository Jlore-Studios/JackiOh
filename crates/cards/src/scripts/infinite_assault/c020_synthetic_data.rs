//! SPEC §8.13 IA #20 Synthetic Data (R4577000).
//! M #77's fill (its hand's room as it resolves, R4) from the set-named pool (R1846001; this card and the
//! tokens left out, R387, §5.1), each Temporary (R637); Radiant adds carry `costMod` −`discount` (never
//! below (0), R65).

use jackioh_engine::effects::add_random_from_catalog;
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-020";

const SET: &str = "Infinite Assault";

fn synthetic_data(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let room = room_in(ctx.state, ctx.controller, OffFieldZone::Hand);
            if room == 0 {
                return vec![];
            }
            let mut args = json!({ "query": { "set": SET }, "count": room, "temporary": true });
            if radiant {
                args["costMod"] = json!(-param(&*ctx, "discount"));
            }
            vec![add_random_from_catalog(json_as(args))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: synthetic_data(false),
        radiant: synthetic_data(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::catalog::def_of;
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const KEPT: &str = "stand-in (0) Spell";

    fn filled(radiant: bool) -> (Scenario, Vec<CardInstance>) {
        let mut s = scenario(json!({
            "seed": "synthetic-data",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, KEPT, KEPT] },
        }));
        s.play(ID, json!({}));
        let added = s.hand(P1).into_iter().filter(|card| card.def_id != KEPT).collect();
        (s, added)
    }

    fn expect_filled(radiant: bool) {
        let (s, added) = filled(radiant);
        assert_eq!(s.hand(P1).len(), HAND_CAP as usize, "the hand is full");
        assert_eq!(added.len(), HAND_CAP as usize - 2);
        for card in nonempty(added, "the added cards") {
            let def = def_of(Some(s.state()), &card.def_id);
            assert_eq!(def.set, SetName::InfiniteAssault, "{}", def.id);
            assert!(!def.is_token(), "{}", def.id);
            assert_eq!(card.granted_keywords, vec![Keyword::TEMPORARY]);
            assert_eq!(card.cost_mod, if radiant { -1 } else { 0 });
        }
    }

    mod base {
        use super::*;

        #[test]
        fn fills_the_hand_with_temporary_infinite_assault_cards() {
            expect_filled(false);
        }

        #[test]
        fn r637_they_leave_the_hand_at_the_end_of_the_turn() {
            let (mut s, added) = filled(false);
            s.end_turn();
            for card in nonempty(added, "the added cards") {
                assert_eq!(s.card(&card.id).zone.z(), ZoneName::Graveyard);
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn fills_the_hand_with_temporary_cards_that_cost_1_less() {
            expect_filled(true);
        }
    }
}
