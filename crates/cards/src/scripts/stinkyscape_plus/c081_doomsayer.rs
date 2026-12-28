//! SPEC §8.12 S+ #81 Doomsayer (R1420, R3535000, R3569007).
//! At its controller's turn start the board is exiled whole, Dormant included and this Unit with it
//! (`exileBoard`, R3539002: no Death, no graveyard); then one card is drawn from the Terminus pool, every
//! shipped Terminus card, tokens included (R3552001, R380, R382), through the generator, so never this card
//! (R387) and R673's Glitch odds apply. Radiant adds it Radiant. It is added even if the exile left nothing.
//! It costs its declared `setCost`, (0) (R9981000); `script_before_9981` (R767000) keeps its printed cost.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-081";

/// `priced`: the card added costs `setCost` (R9981000), else its printed cost.
fn doomsayer(radiant: bool, priced: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |ctx| {
            vec![
                exile_board(json_as(json!({}))),
                add_random_from_catalog(json_as(json!({
                    "query": crate::query::terminus_cards(),
                    "costOverride": priced.then(|| param(&*ctx, "setCost")),
                    "radiant": radiant,
                }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: doomsayer(false, true),
        radiant: doomsayer(true, true),
    }
}

/// R767000: before #9981 (R9981000), the Terminus card at its printed cost.
pub fn script_before_9981() -> CardScripts {
    CardScripts {
        base: doomsayer(false, false),
        radiant: doomsayer(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const UNIT: &str = "stand-in (1) 2/3";

    fn game(seed: &str, radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "field": [card_spec(ID, radiant), UNIT, UNIT],
                "library": filler(10),
            },
            "p2": { "field": [UNIT], "library": filler(10) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn pool() -> Vec<String> {
        crate::register_all();
        crate::query::query(&crate::query::terminus_cards())
            .into_iter()
            .map(|def| def.id.clone())
            .collect()
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1)
            .into_iter()
            .filter(|card| card.def_id != "core-005")
            .collect()
    }

    /// R767000: a replay from before #9981 adds the card at its printed cost.
    #[test]
    fn r9981000_the_kept_script_leaves_the_cards_cost_alone() {
        for radiant in [false, true] {
            crate::under_kept(ID, script_before_9981(), || {
                let mut s = game("doomsayer-kept", radiant);
                next_turn_of(&mut s, P1);
                let made = added(&s);
                assert_eq!(made.len(), 1);
                assert_eq!((made[0].cost_override, made[0].radiant), (None, radiant));
                assert!((1..=5).all(|lane| s.unit(P1, lane).is_none()));
            });
        }
    }

    #[test]
    fn r9981000_the_terminus_card_costs_0_on_both_faces() {
        for radiant in [false, true] {
            for n in 0..6 {
                let mut s = game(&format!("doomsayer-cost-{n}"), radiant);
                next_turn_of(&mut s, P1);
                let made = added(&s);
                assert_eq!(made.len(), 1);
                assert_eq!(cost_now(s.state(), &made[0]), 0, "{}", made[0].def_id);
            }
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r3569007_doomsayer_exiles_its_side_and_adds_a_terminus_card() {
            let pool = pool();
            for n in 0..6 {
                let mut s = game(&format!("doomsayer-base-{n}"), false);
                let theirs = s.unit_at(P2, 1).id;
                next_turn_of(&mut s, P1);
                // The whole of p1's board went to exile, Doomsayer with it, and the enemy's stayed.
                assert!((1..=5).all(|lane| s.unit(P1, lane).is_none()), "seed {n}");
                assert_eq!(s.pile(P1, "exile").len(), 3, "seed {n}");
                assert!(s.pile(P1, "graveyard").is_empty(), "exiled, not destroyed");
                assert_eq!(s.unit_at(P2, 1).id, theirs);
                let made = added(&s);
                assert_eq!(made.len(), 1, "seed {n}: {made:?}");
                assert!(
                    pool.contains(&made[0].def_id),
                    "{} is no Terminus card",
                    made[0].def_id
                );
                assert!(!made[0].radiant);
            }
        }

        #[test]
        fn r3569007_it_acts_at_its_controllers_turn_start_only() {
            let mut s = game("doomsayer-turns", false);
            s.end_turn();
            assert!(
                s.unit(P1, 1).is_some(),
                "the opponent's turn starting leaves it be"
            );
            assert!(added(&s).is_empty());
        }

        #[test]
        fn r3539002_a_dormant_card_on_its_side_is_exiled_with_the_board() {
            crate::register_all();
            for radiant in [false, true] {
                let mut s = scenario(json!({
                    "seed": "doomsayer-dormant",
                    "p1": {
                        "field": [card_spec(ID, radiant), { "def": UNIT, "slumber": {} }],
                        "library": filler(10),
                    },
                    "p2": { "field": [UNIT], "library": filler(10) },
                }));
                for player in [P1, P2] {
                    s.state_mut().players[player].auto_end_turn = Some(false);
                }
                let dormant = s.unit_at(P1, 2);
                assert!(dormant.slumber.is_some(), "setup: the second Unit is Dormant");
                next_turn_of(&mut s, P1);
                // Dormant is no shelter: it goes to exile with the rest of the board, not to the graveyard.
                s.expect_in_zone(&dormant, "exile");
                assert!(s.unit(P1, 2).is_none(), "radiant {radiant}");
                assert!(s.pile(P1, "graveyard").is_empty(), "radiant {radiant}");
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3569007_radiant_doomsayer_adds_a_radiant_one() {
            let pool = pool();
            for n in 0..6 {
                let mut s = game(&format!("doomsayer-radiant-{n}"), true);
                let stats = s.stats(s.unit_at(P1, 1).id.as_str());
                assert_eq!((stats.attack, stats.health), (0, 14));
                next_turn_of(&mut s, P1);
                assert!((1..=5).all(|lane| s.unit(P1, lane).is_none()), "seed {n}");
                let made = added(&s);
                assert_eq!(made.len(), 1, "seed {n}: {made:?}");
                assert!(pool.contains(&made[0].def_id));
                assert!(made[0].radiant, "seed {n}: {} is Radiant", made[0].def_id);
            }
        }

        #[test]
        fn radiant_doomsayer_exiles_only_its_own_side() {
            crate::register_all();
            let mut s = game("doomsayer-radiant-sides", true);
            let theirs = s.unit_at(P2, 1).id;
            next_turn_of(&mut s, P1);
            assert!((1..=5).all(|lane| s.unit(P1, lane).is_none()));
            // The enemy's Unit stays where it stood, and nothing of theirs went to exile.
            assert_eq!(s.unit_at(P2, 1).id, theirs);
            assert!(s.pile(P2, "exile").is_empty());
        }
    }
}
