//! SPEC §8.16 VG #107 Professor's Pet (R5865100, R7758000, R7760010, R7760011, R7782007; §6.3, R70, R453,
//! E39).
//! Disciple of #106 Lyra. Cry: while its controller has a Mighty Lyra (`heroic_mighty`), a Cast of C+ #40
//! Appropriations (Radiant: Radiant) choosing Culture with X 4 (`CastHow`'s `modes` and `x`). Else Lyra through
//! `addWherever` (Radiant: Radiant) and 3 (Radiant 6) `helpful_books` shuffled into its controller's deck,
//! each enchanted Cast on draw (E39).

use jackioh_engine::effects::shuffle_random_from_catalog;
use jackioh_engine::prelude::*;

use crate::query::helpful_books;

pub const ID: &str = "vainglorious-107";

const LYRA: &str = "vainglorious-106";
const APPROPRIATIONS: &str = "classicplus-040";
const CULTURE: &str = "Culture";
/// "At a cost of (4)": Appropriations' X.
const CULTURE_X: i32 = 4;
const BOOKS: i32 = 3;
const RADIANT_BOOKS: i32 = 6;

fn cry(ctx: &mut EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    if heroic_mighty(ctx.state, ctx.controller, LYRA) {
        return vec![cast_new(CastNewArgs {
            def: CastNewDef::Def(CastDef { def_id: APPROPRIATIONS.to_string(), radiant: Some(radiant) }),
            radiant: None,
            how: CastHow { modes: Some(vec![CULTURE.to_string()]), x: Some(CULTURE_X), ..CastHow::default() },
        })];
    }
    vec![
        add_wherever(AddWhereverArgs { def_id: LYRA.to_string(), radiant: radiant.then_some(true) }),
        shuffle_random_from_catalog(ShuffleRandomFromCatalogArgs {
            query: helpful_books(),
            count: if radiant { RADIANT_BOOKS } else { BOOKS },
            player: None,
            radiant: None,
            enchantments: Some(vec![Enchantment::CastOnDraw]),
        }),
    ]
}

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| cry(ctx, radiant))),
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
    use crate::mark_mighty;
    use crate::query::{helpful_books, pool_ids};
    use crate::testing::*;

    use super::{APPROPRIATIONS, BOOKS, ID, LYRA, RADIANT_BOOKS};

    fn board(radiant: bool, hand: Vec<Value>) -> Scenario {
        let mut cards = vec![json!({ "def": ID, "radiant": radiant })];
        cards.extend(hand);
        scenario(json!({
            "p1": { "hand": cards, "mana": 10, "library": filler(2) },
            "p2": { "library": filler(2) },
        }))
    }

    fn adds_lyra_and_shuffles_books(radiant: bool, books: i32) {
        let mut s = board(radiant, vec![]);
        s.play(ID, json!({}));
        let hand = s.hand(P1);
        assert_eq!(def_ids(&hand), vec![LYRA.to_string()]);
        assert_eq!(hand[0].radiant, radiant);
        let helpful = pool_ids(&helpful_books());
        let shuffled: Vec<CardInstance> =
            s.pile(P1, "library").into_iter().filter(|card| helpful.contains(&card.def_id)).collect();
        assert_eq!(shuffled.len(), books as usize);
        for book in nonempty(shuffled, "a Book shuffled in") {
            assert!(jackioh_engine::draw::casts_on_draw(s.state(), &book), "{} casts on draw", book.def_id);
        }
    }

    fn mighty_casts_appropriations_as_culture_at_4(radiant: bool) {
        let mut s = board(radiant, vec![json!({ "def": LYRA })]);
        mark_mighty(&mut s, P1, LYRA);
        s.play(ID, json!({}));
        // A cast asks its caster its X and its mode (R453, R70) unless the cast names them.
        assert!(s.state().pending.is_none(), "no mode or X asked");
        let resolved: Vec<Value> = s
            .events_of("cardResolved")
            .iter()
            .map(js)
            .filter(|event| event["defId"] == APPROPRIATIONS)
            .collect();
        assert_eq!(resolved.len(), 1, "Appropriations was cast");
        assert_eq!(resolved[0]["radiant"] == true, radiant);
        assert_eq!(def_ids(&s.hand(P1)), vec![LYRA.to_string()], "no Lyra added");
    }

    /// Culture's roll (R5700000: 8X%, Radiant 20X%) over this many fresh decks of this many cards.
    const SEEDS: usize = 50;
    const DECK: usize = 20;

    /// A Mighty Lyra's Pet over `SEEDS` seeds: how many of p1's `DECK` library cards turned Radiant, and how
    /// many stayed. Only Culture reaches the deck with Radiance (Military and Healthcare reach the field and
    /// the hand, Education shuffles Books in), so the share reads Culture's chance and with it X.
    fn culture_share(radiant: bool) -> (usize, usize) {
        let (mut turned, mut stayed) = (0, 0);
        for n in 0..SEEDS {
            let mut s = scenario(json!({
                "seed": format!("pet-culture-{n}"),
                "p1": {
                    "hand": [{ "def": ID, "radiant": radiant }, { "def": LYRA }],
                    "mana": 10,
                    "library": filler(DECK),
                },
                "p2": { "library": filler(2) },
            }));
            mark_mighty(&mut s, P1, LYRA);
            s.play(ID, json!({}));
            let library = s.pile(P1, "library");
            assert_eq!(library.len(), DECK, "no Books shuffled in: not Education");
            let hits = library.iter().filter(|card| card.radiant).count();
            turned += hits;
            stayed += library.len() - hits;
        }
        (turned, stayed)
    }

    #[test]
    fn r7782007_the_helpful_books_harm_no_caster() {
        let helpful = pool_ids(&helpful_books());
        let ids = nonempty(helpful, "a helpful Book");
        assert!(!ids.contains(&"classic-029".to_string()) && !ids.contains(&"classicplus-072".to_string()));
        for id in ids {
            let def = card_def(&id);
            assert!(def.tags.contains(&Tag::Book) && def.deals_damage != Some(true), "{id}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r7782007_adds_lyra_and_shuffles_3_cast_on_draw_books() {
            adds_lyra_and_shuffles_books(false, BOOKS);
        }

        #[test]
        fn r7782007_mighty_casts_appropriations_as_culture_at_4() {
            mighty_casts_appropriations_as_culture_at_4(false);
        }

        /// Base Culture at X 4 is 32% a card: X 3 would be 24%, X 5 40%.
        #[test]
        fn r7782007_mighty_culture_at_x_4_turns_about_32_percent_of_the_deck() {
            let (turned, stayed) = culture_share(false);
            let total = turned + stayed;
            assert!(turned * 100 >= 27 * total && turned * 100 <= 37 * total, "{turned} of {total}");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7782007_adds_a_radiant_lyra_and_shuffles_6_books() {
            adds_lyra_and_shuffles_books(true, RADIANT_BOOKS);
        }

        #[test]
        fn r7782007_mighty_casts_a_radiant_appropriations_as_culture_at_4() {
            mighty_casts_appropriations_as_culture_at_4(true);
        }

        /// Radiant Culture at X 4 is 80% a card: X 3 would be 60%, X 5 every card.
        #[test]
        fn r7782007_mighty_radiant_culture_at_x_4_turns_about_80_percent_of_the_deck() {
            let (turned, stayed) = culture_share(true);
            let total = turned + stayed;
            assert!(stayed > 0, "X 5 would turn every card");
            assert!(turned * 100 >= 72 * total && turned * 100 <= 88 * total, "{turned} of {total}");
        }
    }
}
