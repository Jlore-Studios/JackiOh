//! Splicing Matrix (S++ #37): its launch summons copies of its Starship (R6216005), launched, each holding
//! a copy of every piece its Starship holds. `script_before_6216` summoned fresh Splicing Matrices instead
//! (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-037";

fn matrix() -> Script {
    Script {
        triggers: vec![when_launched("splicing-matrix", |ctx, _event| {
            vec![summon_starship_copies(SummonStarshipCopiesArgs {
                count: param(ctx, "matrices"),
            })]
        })],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: matrix(),
        radiant: matrix(),
    }
}

fn matrix_before_6216(radiant: bool) -> Script {
    Script {
        triggers: vec![when_launched("splicing-matrix", move |ctx, _event| {
            (0..param(ctx, "matrices"))
                .map(|_| summon(json_as(json!({ "defId": ID, "radiant": radiant }))))
                .collect()
        })],
        ..Script::default()
    }
}

/// R767000: before #6216, its launch summoned fresh Splicing Matrices (Radiant: Radiant ones).
pub fn script_before_6216() -> CardScripts {
    CardScripts {
        base: matrix_before_6216(false),
        radiant: matrix_before_6216(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_before_6216};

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
    fn b50_its_faces_are_2_2_and_4_4_tradable_starship_piece() {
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

    /// The Starships on p1's field, launched or not, but `ship`.
    fn others(s: &Scenario, ship: &str) -> Vec<CardInstance> {
        let side = &s.state().players.p1;
        side.units
            .iter()
            .flatten()
            .flatten()
            .chain(side.backrow.iter().flatten())
            .filter(|card| card.starship.is_some() && card.id != ship)
            .cloned()
            .collect()
    }

    fn pieces(card: &CardInstance) -> Vec<(String, Option<bool>)> {
        starship_pieces_of(card)
            .into_iter()
            .map(|record| (record.def_id.clone(), record.radiant))
            .collect()
    }

    /// R6216005: launched, its Starship summons copies of itself (Radiant: two), each launched, awake, holding
    /// the same pieces and named the same, and none fires its own launch, so none copies again.
    #[test]
    fn r6216005_launched_its_starship_summons_copies_of_itself_launched_that_copy_no_further() {
        for (radiant, count) in [(false, 1), (true, 2)] {
            let (mut s, ship) = built_starship(
                "splicing-matrix-copies",
                json!([{ "def": AP_ROUNDS, "lane": 1 }, { "def": ID, "lane": 2, "radiant": radiant }]),
                json!({}),
                json!({}),
            );
            launch_starship(&mut s, &ship);
            let original = s.card(&ship).clone();
            assert!(is_launched_starship(&original));
            let copies = others(&s, &ship);
            assert_eq!(copies.len(), count, "radiant {radiant}");
            for copy in &copies {
                assert!(is_launched_starship(copy), "radiant {radiant}: launched");
                assert!(!is_dormant_starship(copy), "radiant {radiant}: awake");
                assert_eq!(pieces(copy), pieces(&original), "radiant {radiant}: the same pieces");
                assert_eq!(
                    copy.starship.as_ref().and_then(|memory| memory.name.clone()),
                    original.starship.as_ref().and_then(|memory| memory.name.clone()),
                );
                assert_eq!(
                    hull_def_of(s.state(), &copy.def_id),
                    hull_def_of(s.state(), &original.def_id)
                );
                assert_eq!(s.stats(&copy.id).attack, s.stats(&ship).attack, "radiant {radiant}");
                assert_eq!(s.stats(&copy.id).health, s.stats(&ship).health, "radiant {radiant}");
            }
            let launches = s
                .events()
                .iter()
                .filter(|event| matches!(event, GameEvent::StarshipLaunched { .. }))
                .count();
            assert_eq!(launches, 1, "radiant {radiant}: only the original launched");
            assert!(matrices(&s).is_empty(), "radiant {radiant}: no fresh Splicing Matrix");
        }
    }

    /// R767000: the script kept before #6216 summoned one fresh base Splicing Matrix, Radiant two Radiant ones.
    #[test]
    fn r767000_the_script_kept_before_issue_6216_summons_fresh_splicing_matrices() {
        crate::under_kept(ID, script_before_6216(), || {
            for (radiant, count, size) in [(false, 1, 2), (true, 2, 4)] {
                let (mut s, ship) = fused("splicing-matrix-launch", radiant);
                launch_starship(&mut s, &ship);
                let made = matrices(&s);
                assert_eq!(made.len(), count);
                for matrix in &made {
                    assert_eq!(matrix.radiant, radiant);
                    assert_ne!(matrix.id, ship, "a fresh Splicing Matrix, not the Starship");
                    s.expect_stats(matrix.id.as_str(), json!({ "attack": size, "health": size }));
                }
                let launched = launched_starship_of(s.state(), P1).map(|launched| launched.id.clone());
                assert_eq!(launched, Some(ship), "the Starship stays");
            }
        });
    }

    #[test]
    fn b50_the_fusion_alone_summons_nothing() {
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
    fn b50_played_it_summons_nothing() {
        let mut s = holding();
        s.play(ID, json!({ "zone": 1 }));
        assert_eq!(matrices(&s).len(), 1, "only itself");
    }

    #[test]
    fn b50_a_matrix_on_the_field_adds_nothing_to_another_starships_launch() {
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
    fn b50_tradable_it_trades_from_hand_into_the_deck() {
        let mut s = holding();
        let held = s.hand(P1).len();
        s.trade(ID);
        s.expect_in_zone(ID, "library");
        assert_eq!(s.hand(P1).len(), held, "a card is drawn in its place");
    }
}
