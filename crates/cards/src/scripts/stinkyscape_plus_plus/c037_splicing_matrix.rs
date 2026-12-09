//! SPEC §8.15 S++ #37 Splicing Matrix (R1838000, R1852000, R64).
//! Its launch summons more.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-037";

fn matrix(radiant: bool) -> Script {
    Script {
        triggers: vec![when_launched("splicing-matrix", move |ctx, _event| {
            (0..param(ctx, "matrices"))
                .map(|_| summon(json_as(json!({ "defId": ID, "radiant": radiant }))))
                .collect()
        })],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: matrix(false),
        radiant: matrix(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{built_starship, filler, launch_starship, scenario};

    const FILLER: &str = "core-005";
    const AP_ROUNDS: &str = "stinkyscape-100"; // AP Rounds: a Starship Piece with Pierce, no text.

    fn matrices(s: &Scenario) -> Vec<CardInstance> {
        units_on_field_of(s.state(), P1)
            .into_iter()
            .filter(|unit| unit.def_id == ID)
            .cloned()
            .collect()
    }

    fn fused(seed: &str, radiant: bool) -> (Scenario, String) {
        built_starship(
            seed,
            json!([{ "def": ID, "lane": 1, "radiant": radiant }]),
            json!({}),
            json!({}),
        )
    }

    fn holding() -> Scenario {
        scenario(json!({
            "seed": "splicing-matrix",
            "p1": { "hand": [ID, FILLER], "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn keyword_names(s: &Scenario, id: &str) -> Vec<String> {
        let mut names: Vec<String> = s.stats(id).keywords.iter().map(keyword_key).collect();
        names.sort();
        names
    }

    #[test]
    fn its_faces_are_2_2_and_4_4_tradable_starship_piece() {
        for (radiant, size) in [(false, 2), (true, 4)] {
            let mut s = scenario(json!({
                "seed": "splicing-matrix-faces",
                "p1": {
                    "field": [{ "def": ID, "radiant": radiant }],
                    "hand": [FILLER],
                    "library": filler(4),
                },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            let matrix = s.unit_at(P1, 1).id;
            s.expect_stats(matrix.as_str(), json!({ "attack": size, "health": size }));
            assert_eq!(
                keyword_names(&s, &matrix),
                ["Starship Piece", "Tradable"],
                "radiant {radiant}"
            );
        }
    }

    #[test]
    fn launched_its_starship_summons_one_fresh_base_splicing_matrix() {
        let (mut s, ship) = fused("splicing-matrix-launch", false);
        launch_starship(&mut s, &ship);
        let made = matrices(&s);
        assert_eq!(made.len(), 1);
        assert!(!made[0].radiant, "the base face summons a base one");
        assert_ne!(made[0].id, ship, "a fresh Splicing Matrix, not the Starship");
        s.expect_stats(made[0].id.as_str(), json!({ "attack": 2, "health": 2 }));
        let launched = launched_starship_of(s.state(), P1).map(|launched| launched.id.clone());
        assert_eq!(launched, Some(ship), "the Starship stays");
    }

    #[test]
    fn radiant_launched_its_starship_summons_two_radiant_splicing_matrices() {
        let (mut s, ship) = fused("splicing-matrix-launch-radiant", true);
        launch_starship(&mut s, &ship);
        let made = matrices(&s);
        assert_eq!(made.len(), 2);
        for matrix in &made {
            assert!(matrix.radiant);
            assert_ne!(matrix.id, ship);
            s.expect_stats(matrix.id.as_str(), json!({ "attack": 4, "health": 4 }));
        }
    }

    #[test]
    fn the_fusion_alone_summons_nothing() {
        let (s, _) = fused("splicing-matrix-dormant", false);
        assert!(dormant_starship_of(s.state(), P1).is_some());
        assert!(matrices(&s).is_empty());
        assert!(
            !s.events()
                .iter()
                .any(|event| matches!(event, GameEvent::Summoned { def_id, .. } if def_id == ID))
        );
    }

    #[test]
    fn played_it_summons_nothing() {
        let mut s = holding();
        s.play(ID, json!({ "zone": 1 }));
        assert_eq!(matrices(&s).len(), 1, "only itself");
    }

    #[test]
    fn a_matrix_on_the_field_adds_nothing_to_another_starships_launch() {
        let (mut s, ship) = built_starship(
            "splicing-matrix-standing",
            json!([{ "def": AP_ROUNDS, "lane": 1 }]),
            json!({ "field": [{ "def": ID, "lane": 3 }] }),
            json!({}),
        );
        launch_starship(&mut s, &ship);
        assert_eq!(matrices(&s).len(), 1, "only the one standing there");
        assert!(
            !s.last_events()
                .iter()
                .any(|event| matches!(event, GameEvent::Summoned { def_id, .. } if def_id == ID))
        );
    }

    #[test]
    fn r1838000_tradable_it_trades_from_hand_into_the_deck() {
        let mut s = holding();
        let held = s.hand(P1).len();
        s.trade(ID);
        s.expect_in_zone(ID, "library");
        assert_eq!(s.hand(P1).len(), held, "a card is drawn in its place");
    }
}
