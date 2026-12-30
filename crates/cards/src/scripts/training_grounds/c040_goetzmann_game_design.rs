//! SPEC §8.11 TG #40 Goetzmann Game Design (R1420, R2194000; §2.4, §5.1, R74, R97, R215, R380, R386, R387,
//! R640, R766, R767000, R4154210, R9534003).
//! Core #59 add_random_from_catalog from shipped sets (R380, R1420), past versions with the current cards
//! (R3538002, R9534003), excluding own def and its past (§5.1, R387), hidden
//! from opponent (R97, §2.4). Radiant is Radiant (R74). Quickdraw flag (R640). The declared `discount` (R386)
//! is the add's `costMod` rider (R766: a price it has in that hand, never below (0), which a full hand's
//! burn takes with it, R215; R4154210); `history.rs` keeps the pool with no past, and `script_v0_6_6h` is kept for replays through v0.6.6h, when the card
//! cost what it printed (R767000).

use jackioh_engine::effects::add_random_from_catalog;
use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-040";

/// `discounted`: whether the card added costs the declared `discount` less. `past`: whether the pool holds
/// the cards' past versions.
pub(crate) fn design(radiant: bool, discounted: bool, past: bool) -> Script {
    Script {
        // R640: Quickdraw, the tag's rule, is this flag.
        static_flags: Some(StaticFlags {
            quickdraw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            let mut args = json!({ "query": { "excludeDefId": ID }, "count": 1 });
            if past {
                args["query"]["past"] = json!("also");
            }
            if radiant {
                args["radiant"] = json!(true);
            }
            if discounted {
                args["costMod"] = json!(-param(&*ctx, "discount"));
            }
            vec![add_random_from_catalog(json_as(args))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: design(false, true, true),
        radiant: design(true, true, true),
    }
}

/// R767000: kept for replays through v0.6.6h, whose card cost what it printed; `KEPT_SCRIPTS` folds them
/// under it.
pub fn script_v0_6_6h() -> CardScripts {
    CardScripts {
        base: design(false, false, false),
        radiant: design(true, false, false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const DESIGN: &str = "traininggrounds-040";
    const TOXOPID: &str = crate::scripts::stinkyscape_plus::c121_toxopid::ID;
    const CRAWLER: &str = "stinkyscapeplus-120";

    fn board(seed: &str, radiant: bool) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(DESIGN, radiant)], "library": filler(4) },
            "p2": { "hand": filler(1), "library": filler(4) },
        }))
    }

    /// The one card the play added to p1's hand. S+ #121 Toxopid may bring its Crawler after it, by its own rule
    /// as it enters a hand, which its older versions lack.
    fn added(s: &mut Scenario) -> CardInstance {
        let before: Vec<String> = s.hand(P1).iter().map(|card| card.id.clone()).collect();
        s.play(DESIGN, json!({}));
        let new: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| !before.contains(&card.id)).collect();
        let names: Vec<&str> = new.iter().map(|card| card.def_id.as_str()).collect();
        let brought = names.len() == 2 && past_card_of(names[0]) == TOXOPID && names[1] == CRAWLER;
        assert!(names.len() == 1 || brought, "one card added: {names:?}");
        new[0].clone()
    }

    mod base {
        use super::*;

        #[test]
        fn one_random_non_token_card_of_a_shipped_set_into_your_hand() {
            for seed in ["tg40-a", "tg40-b", "tg40-c", "tg40-d", "tg40-e"] {
                let mut s = board(seed, false);
                let card = added(&mut s);
                let def = catalog::def_of(None, past_card_of(&card.def_id));
                assert!(!def.token, "{seed}: {}", def.id);
                assert!(set_ships(def.set), "{seed}: {} of a held set", def.id);
                assert!(!card.radiant);
            }
        }

        #[test]
        fn never_itself() {
            for seed in ["tg40-f", "tg40-g", "tg40-h", "tg40-i", "tg40-j"] {
                let mut s = board(seed, false);
                assert_ne!(added(&mut s).def_id, DESIGN, "{seed}");
            }
        }

        #[test]
        fn hidden_from_the_opponent() {
            let mut s = board("tg40-hidden", false);
            let card = added(&mut s);
            let seen = serde_json::to_string(&s.view(P2)).unwrap();
            assert!(!seen.contains(&card.id), "R97: the opponent's view never names it");
        }

        #[test]
        fn quickdraw_in_the_opening_hand() {
            crate::register_all();
            let others: Vec<String> = query(&CatalogQueryArgs::default())
                .iter()
                .map(|def| def.id.clone())
                .filter(|id| id != DESIGN)
                .take((DECK_SIZE - 1) as usize)
                .collect();
            let mut deck = others;
            deck.push(DESIGN.to_string());
            for seed in ["tg40-q1", "tg40-q2", "tg40-q3"] {
                let options: CreateGameOptions = json_as(json!({ "seed": seed, "decks": [deck, deck] }));
                let begun = begin_game(&create_game(&options)).state;
                assert!(begun.players.p1.hand.iter().any(|card| card.def_id == DESIGN), "{seed}");
                assert!(begun.players.p2.hand.iter().any(|card| card.def_id == DESIGN), "{seed}");
            }
        }
    }

    /// R4154210: the card added costs (1) less on either face: a `costMod` of -1, which R766's floor keeps
    /// at (0) or more.
    #[test]
    fn r4154210_the_card_added_costs_1_less() {
        for radiant in [false, true] {
            for seed in ["tg40-cost-a", "tg40-cost-b", "tg40-cost-c"] {
                let mut s = board(seed, radiant);
                let card = added(&mut s);
                assert_eq!(card.cost_mod, -1, "{seed}: {}", card.def_id);
            }
        }
    }

    /// Whether some seed's design, on this face, adds a past version, and some other a current card.
    fn adds_past_and_present(radiant: bool) -> (bool, bool) {
        let (mut past, mut present) = (false, false);
        for n in 0..60 {
            let mut s = board(&format!("tg40-past-{n}"), radiant);
            // The turn stays open: at its end some cards turn into others in the hand, at their own price.
            s.state_mut().players[P1].auto_end_turn = Some(false);
            let card = added(&mut s);
            assert_ne!(past_card_of(&card.def_id), DESIGN, "never itself, in any version");
            assert_eq!((card.radiant, card.cost_mod), (radiant, -1), "{}", card.def_id);
            if split_past_id(&card.def_id).is_some() {
                past = true;
            } else {
                present = true;
            }
        }
        (past, present)
    }

    #[test]
    fn r9534003_the_card_added_comes_from_the_past_or_the_present() {
        for radiant in [false, true] {
            assert_eq!(adds_past_and_present(radiant), (true, true), "radiant {radiant}");
        }
    }

    /// R767000: before #9534 it drew current cards alone.
    #[test]
    fn r9534003_the_script_kept_from_before_adds_no_past_version() {
        crate::under_kept(DESIGN, crate::history::goetzmann_game_design_before_9534(), || {
            assert_eq!(adds_past_and_present(false), (false, true));
        });
    }

    /// R767000: through v0.6.6h the card cost what it printed.
    #[test]
    fn r767000_the_script_kept_for_v0_6_6h_adds_the_card_at_its_price() {
        crate::under_kept(DESIGN, super::script_v0_6_6h(), || {
            let mut s = board("tg40-kept", false);
            assert_eq!(added(&mut s).cost_mod, 0);
        });
    }

    mod radiant {
        use super::*;

        #[test]
        fn the_card_is_radiant() {
            for seed in ["tg40-r1", "tg40-r2", "tg40-r3"] {
                let mut s = board(seed, true);
                let card = added(&mut s);
                assert!(card.radiant, "{seed}");
                assert_ne!(card.def_id, DESIGN);
            }
        }
    }
}
