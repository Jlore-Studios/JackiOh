//! SPEC §8.12 S+ #89 Animosity (R1420, R3535000, R3569007, R1, R5888009, R5482008).
//! Its Cry: one card from the Terminus pool, every shipped Terminus card, tokens included (R3552001, R380),
//! through the generator, so never this card (R387) and R673's Glitch odds apply; Radiant adds it Radiant.
//! The rest is E8's: `StaticFlags.starts_at_bottom` sinks it below every other card of its owner's deck
//! after the opening shuffle, several such cards shuffled among themselves (R3558006); `cast_from_deck_when`
//! casts it from the deck, wherever it lies, at the first settled check where its owner's exile holds at
//! least `card` cards (R3558007), its Cry resolving as a cast's and the card ending in the graveyard; a cast
//! and no play (R3920001). Since #5888 it is a Quickdraw card (`StaticFlags.quickdraw` beside the catalog's
//! tag, R640) and no longer starts at the bottom: `script_before_5888` keeps `startsAtBottom` (R767000).
//! Since #10343 the same check casts it from the hand (`StaticFlags.deck_cast_from_hand`, R10343007).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-089";

fn animosity(radiant: bool, at_bottom: bool, from_hand: bool) -> Script {
    Script {
        static_flags: Some(if at_bottom {
            json_as(json!({ "startsAtBottom": true }))
        } else if from_hand {
            json_as(json!({ "quickdraw": true, "deckCastFromHand": true }))
        } else {
            json_as(json!({ "quickdraw": true }))
        }),
        cast_from_deck_when: Some(read_hook(|args| {
            // R3569007: "When your exile has {card} cards": at least that many.
            zone_count(args.state, args.self_.owner, OffFieldZone::Exile) >= param(&args, "card")
        })),
        cry: Some(hook(move |_ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": crate::query::terminus_cards(),
                "radiant": radiant,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: animosity(false, false, true),
        radiant: animosity(true, false, true),
    }
}

/// R767000: before #10343 it was cast from the deck alone.
pub fn script_before_10343() -> CardScripts {
    CardScripts {
        base: animosity(false, false, false),
        radiant: animosity(true, false, false),
    }
}

/// R767000: before #5888 it always started at the bottom of its owner's deck (R3558006).
pub fn script_before_5888() -> CardScripts {
    CardScripts {
        base: animosity(false, true, false),
        radiant: animosity(true, true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn game(seed: &str, radiant: bool) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant)], "library": filler(10), "mana": 5 },
            "p2": { "library": filler(10) },
        }))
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
            .filter(|card| card.def_id != FILLER)
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r3569007_animosity_adds_a_random_terminus_card() {
            let pool = pool();
            let mut seen: Vec<String> = Vec::new();
            for n in 0..12 {
                let mut s = game(&format!("animosity-base-{n}"), false);
                s.play(ID, json!({}));
                let made = added(&s);
                assert_eq!(made.len(), 1, "seed {n}: {made:?}");
                assert!(
                    pool.contains(&made[0].def_id),
                    "{} is no Terminus card",
                    made[0].def_id
                );
                assert_ne!(made[0].def_id, ID, "never itself (R387)");
                assert!(!made[0].radiant);
                if !seen.contains(&made[0].def_id) {
                    seen.push(made[0].def_id.clone());
                }
            }
            assert!(seen.len() > 1, "a random pick: only {seen:?}");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3569007_radiant_animosity_adds_a_radiant_terminus_card() {
            let pool = pool();
            for n in 0..6 {
                let mut s = game(&format!("animosity-radiant-{n}"), true);
                s.play(ID, json!({}));
                let made = added(&s);
                assert_eq!(made.len(), 1, "seed {n}: {made:?}");
                assert!(pool.contains(&made[0].def_id));
                assert_ne!(made[0].def_id, ID);
                assert!(made[0].radiant, "seed {n}");
            }
        }
    }

    /// p1's deck holds Animosity (`radiant` its face) beneath two fillers, with `exiled` cards in their
    /// exile; p1 ends the turn, whose settled check casts it from the deck once that is at least `card`.
    fn deck_board(seed: &str, radiant: bool, exiled: usize) -> Scenario {
        deck_board_beside(seed, radiant, exiled, json!([]))
    }

    fn deck_board_beside(seed: &str, radiant: bool, exiled: usize, backrow: Value) -> Scenario {
        crate::register_all();
        let exile: Vec<&str> = std::iter::repeat_n(FILLER, exiled).collect();
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [FILLER],
                "library": [FILLER, FILLER, card_spec(ID, radiant), FILLER],
                "exile": exile,
                "backrow": backrow,
            },
            "p2": idle(),
        }));
        s.end_turn();
        s
    }

    /// p1's hand holds it, with `exiled` cards in their exile as their turn begins.
    fn hand_board(radiant: bool, exiled: usize) -> Scenario {
        crate::register_all();
        let mut s = scenario(json!({
            "seed": "animosity-hand",
            "p1": { "hand": [card_spec(ID, radiant)], "library": filler(4), "exile": filler(exiled), "mana": 0 },
            "p2": { "library": filler(4) },
        }));
        s.end_turn();
        s
    }

    #[test]
    fn r10343007_the_seventh_exiled_card_casts_it_from_the_hand_for_free() {
        let holds = |s: &Scenario| s.hand(P1).iter().any(|card| card.def_id == ID);
        let pool = pool();
        for radiant in [false, true] {
            assert!(holds(&hand_board(radiant, 6)), "radiant {radiant}: six exiled cast nothing");
            let s = hand_board(radiant, 7);
            assert!(!holds(&s) && s.pile(P1, "graveyard").iter().any(|card| card.def_id == ID));
            let made = added(&s);
            assert_eq!(made.len(), 1, "{made:?}");
            assert!(pool.contains(&made[0].def_id) && made[0].radiant == radiant);
            crate::under_kept(ID, script_before_10343(), || {
                assert!(holds(&hand_board(radiant, 7)), "R767000: from the deck alone");
            });
        }
    }

    fn in_library(s: &Scenario) -> bool {
        s.pile(P1, "library").iter().any(|card| card.def_id == ID)
    }

    mod from_the_deck {
        use super::*;

        #[test]
        fn r5482008_r3569007_the_seventh_exiled_card_casts_it_from_deep_in_the_deck() {
            let pool = pool();
            let six = deck_board("animosity-deck-six", false, 6);
            assert!(in_library(&six), "six exiled cast nothing");
            let s = deck_board("animosity-deck", false, 7);
            assert!(!in_library(&s), "the seventh casts it");
            assert!(s.pile(P1, "graveyard").iter().any(|card| card.def_id == ID));
            let made = added(&s);
            assert_eq!(made.len(), 1, "{made:?}");
            assert!(pool.contains(&made[0].def_id));
            assert!(!made[0].radiant);
        }

        #[test]
        fn r3569007_more_than_seven_exiled_cast_it_too() {
            let s = deck_board("animosity-deck-eight", false, 8);
            assert!(!in_library(&s), "at least seven");
            assert_eq!(added(&s).len(), 1);
        }

        #[test]
        fn r3569007_none_exiled_cast_nothing() {
            let s = deck_board("animosity-deck-none", false, 0);
            assert!(in_library(&s));
            assert!(added(&s).is_empty());
        }

        #[test]
        fn r3569007_the_opponents_exile_counts_nothing() {
            crate::register_all();
            for radiant in [false, true] {
                let exile: Vec<&str> = std::iter::repeat_n(FILLER, 8).collect();
                let mut s = scenario(json!({
                    "seed": format!("animosity-deck-enemy-exile-{radiant}"),
                    "p1": {
                        "hand": [FILLER],
                        "library": [FILLER, FILLER, card_spec(ID, radiant), FILLER],
                    },
                    "p2": { "hand": [FILLER], "library": filler(4), "exile": exile },
                }));
                s.end_turn();
                assert!(in_library(&s), "radiant {radiant}: p2's eight exiled cards cast nothing");
                assert!(added(&s).is_empty(), "radiant {radiant}");
            }
        }

        #[test]
        fn r3569007_radiant_cast_from_the_deck_adds_a_radiant_terminus_card() {
            let s = deck_board("animosity-deck-radiant", true, 7);
            assert!(!in_library(&s));
            let made = added(&s);
            assert_eq!(made.len(), 1, "{made:?}");
            assert!(made[0].radiant);
        }

        /// R3920001: a cast from the deck is no play, so Core #33 Unstable Clone Machine shuffles no copy of
        /// it into the deck to cast again (handicapped fuzz seed 4517).
        #[test]
        fn r3920001_a_clone_machine_copies_no_cast_from_the_deck() {
            let s = deck_board_beside(
                "animosity-deck-clone",
                false,
                7,
                json!([{ "def": "core-033", "lane": 1 }]),
            );
            assert!(!in_library(&s), "no copy shuffled in");
            assert!(s.pile(P1, "graveyard").iter().any(|card| card.def_id == ID));
        }

        /// R767000: the script kept from before #5888 sank it to the bottom.
        #[test]
        fn r3558006_the_kept_script_starts_on_the_bottom_of_its_owners_deck() {
            let kept = script_before_5888();
            for face in [&kept.base, &kept.radiant] {
                assert_eq!(face.flags().starts_at_bottom, Some(true));
                assert_eq!(face.flags().quickdraw, None);
            }
            crate::under_kept(ID, kept, opening_libraries_end_with_it);
        }

        /// #5888: Quickdraw (R640) and no longer sunk to the bottom.
        #[test]
        fn r640_it_is_quickdraw_and_starts_in_the_opening_hand() {
            for face in [&script().base, &script().radiant] {
                assert_eq!(face.flags().quickdraw, Some(true));
                assert_eq!(face.flags().starts_at_bottom, None);
            }
            assert!(crate::card_def(ID).tags.contains(&Tag::Quickdraw));
            for n in 0..6 {
                let state = opening(n);
                assert!(state.players.p1.hand.iter().any(|card| card.def_id == ID), "seed {n}: in hand");
            }
        }

        const OTHERS: [&str; 24] = [
            "core-002", "core-005", "core-006", "core-008", "core-011", "core-012", "core-013", "core-015",
            "core-016", "core-019", "core-020", "core-025", "core-026", "core-032", "core-036", "core-043",
            "core-044", "core-053", "core-055", "core-001", "core-003", "core-004", "core-009", "core-010",
        ];

        /// The opening state of a game whose decks hold it at place `n` among `OTHERS`.
        fn opening(n: usize) -> GameState {
            crate::register_all();
            let mut deck: Vec<String> = OTHERS.iter().map(|id| id.to_string()).collect();
            deck.insert(n, ID.to_string());
            let created = create_game(&CreateGameOptions {
                seed: format!("animosity-bottom-{n}"),
                decks: (deck.clone(), deck),
                ..CreateGameOptions::default()
            });
            begin_game(&created).state
        }

        fn opening_libraries_end_with_it() {
            for n in 0..6 {
                let state = opening(n);
                let last = state.players.p1.library.last().map(|card| card.def_id.as_str());
                assert_eq!(last, Some(ID), "seed {n}: it lies at the bottom");
            }
        }
    }
}
