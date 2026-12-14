//! FvH #112.4 Starpiece Module (SPEC §8.14 row 112.4; R1852000, R1852001, R5262001, R5700001).
//! A fusion that keeps Jilliax drops a module's printed piece (R1852001), so #112 grants it after the
//! fusion; the fused card then dies into its owner's Dormant Starship (R1852000).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-112-4";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;
    use crate::scripts::felinors_vs_humans::c112_jilliax_deluxe::tests::fused_with;

    /// FvH #112.2 Durability Module, the other module fused in.
    const DURABILITY: &str = "felinorsvshumans-112-2";

    fn is_a_piece(radiant: bool) {
        let s = scenario(json!({ "p1": { "hand": ["core-005"], "field": [{ "def": ID, "radiant": radiant }] } }));
        assert!(has_keyword(&s.stats(ID).keywords, KeywordKind::StarshipPiece), "radiant {radiant}");
    }

    /// R1852001, R1852000: fused into FvH #112 Jilliax Deluxe beside Durability Module, the fused card is a
    /// Starship Piece, and dying it fuses into its owner's Dormant Starship.
    fn fused_it_makes_the_fused_card_a_piece(radiant: bool) {
        let mut s = fused_with(&format!("starpiece-fused-{radiant}"), radiant, 1, ID, DURABILITY);
        let fused = s.unit_at(P1, 1);
        assert!(
            has_keyword(&s.stats(&fused).keywords, KeywordKind::StarshipPiece),
            "radiant {radiant}"
        );
        s.play(HIT_JOB, pick::targets(pick::instance(&fused)));
        s.expect_in_zone(&fused, "graveyard");
        assert_eq!(
            s.last_count(GameEventType::StarshipFused),
            1,
            "radiant {radiant}: into the Starship"
        );
    }

    #[test]
    fn r1852000_fused_into_jilliax_the_base_face_makes_it_a_piece_that_dies_into_the_starship() {
        fused_it_makes_the_fused_card_a_piece(false);
    }

    #[test]
    fn r1852000_fused_into_jilliax_the_radiant_face_makes_it_a_piece_that_dies_into_the_starship() {
        fused_it_makes_the_fused_card_a_piece(true);
    }

    #[test]
    fn its_card_declares_no_numbers() {
        crate::register_all();
        assert!(card_def(ID).params.is_none());
    }

    #[test]
    fn r1852000_the_base_face_is_a_starship_piece() {
        is_a_piece(false);
    }

    #[test]
    fn r1852000_the_radiant_face_is_a_starship_piece() {
        is_a_piece(true);
    }
}
