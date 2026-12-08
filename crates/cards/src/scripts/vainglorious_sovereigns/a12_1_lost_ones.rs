//! SPEC §8.16 VS #A12.1 Lost Ones, an Artifact (R6063406, R6063204, R60, R387, R1420).
//! Start of game (R6063204): `cards` (10, Radiant 20) random catalog cards, Radiant on both faces, put into its
//! seat's exile (`exile_random_from_catalog`, R6063406): drawn as any "random card" is, from the shipped
//! non-token pool (R1420), repeats allowed (R60), never this artifact (R387). They are put there, never exiled:
//! no `exiled` event and no exile count, as no card left a zone.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-a12-1";

fn lost_ones() -> Script {
    Script {
        start_of_game: Some(hook(|ctx| {
            vec![exile_random_from_catalog(ExileRandomFromCatalogArgs {
                query: CatalogQueryArgs::default(),
                count: param(&*ctx, "cards"),
                player: None,
                radiant: Some(true),
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: lost_ones(),
        radiant: lost_ones(),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;

    fn begun(radiant: bool) -> Scenario {
        crate::begun_with_artifacts("lost-ones", &[(ID, radiant)], &[])
    }

    /// Its seat's exile: every card Radiant, a shipped non-token card, and none counted as exiled.
    fn expect_lost(s: &Scenario, count: usize) {
        let exile = s.pile(P1, "exile");
        assert_eq!(exile.len(), count);
        for card in &exile {
            assert!(card.radiant, "{} is Radiant", card.def_id);
            let def = crate::card_def(&card.def_id);
            assert!(!def.token, "{} is no token", card.def_id);
            assert_ne!(def.type_, CardType::Artifact);
            assert_eq!(card.owner, P1);
        }
        assert!(s.pile(P2, "exile").is_empty(), "the opponent's exile is empty");
        assert_eq!(s.count("exiled"), 0, "put there, not exiled");
    }


    mod base {
        use super::*;

        #[test]
        fn r6063406_its_exile_starts_with_10_random_radiant_cards() {
            expect_lost(&begun(false), 10);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063406_its_exile_starts_with_20_random_radiant_cards() {
            expect_lost(&begun(true), 20);
        }
    }
}
