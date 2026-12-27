//! SPEC §8.16 VG #107 Professor's Pet (R5865100, R7758000, R7782007, R9652001; §6.3, E39, R767000).
//! Disciple of #106 Lyra (`disciple_cry`). Then the declared `books` of `helpful_books` shuffled into its controller's
//! deck, each enchanted Cast on draw (E39).

use jackioh_engine::effects::shuffle_random_from_catalog;
use jackioh_engine::prelude::*;

use crate::disciples::disciple_cry;
use crate::query::helpful_books;

pub const ID: &str = "vainglorious-107";

const LYRA: &str = "vainglorious-106";

/// Also `before_9652`'s, without a Mighty Lyra.
pub(crate) fn shuffle_books(count: i32) -> Effect {
    shuffle_random_from_catalog(ShuffleRandomFromCatalogArgs {
        query: helpful_books(),
        count,
        player: None,
        radiant: None,
        enchantments: Some(vec![Enchantment::CastOnDraw]),
    })
}

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(disciple_cry(LYRA, radiant, |ctx, _| vec![shuffle_books(param(&*ctx, "books"))])),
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
    use crate::query::{helpful_books, pool_ids};
    use crate::testing::*;

    use super::{ID, LYRA};

    const BOOKS: usize = 3;
    const RADIANT_BOOKS: usize = 6;

    fn adds_lyra_and_shuffles_books(radiant: bool, books: usize) {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": filler(2) },
            "p2": { "library": filler(2) },
        }));
        s.play(ID, json!({}));
        let hand = s.hand(P1);
        assert_eq!(def_ids(&hand), vec![LYRA.to_string()]);
        assert_eq!(hand[0].radiant, radiant);
        let helpful = pool_ids(&helpful_books());
        let shuffled: Vec<CardInstance> =
            s.pile(P1, "library").into_iter().filter(|card| helpful.contains(&card.def_id)).collect();
        assert_eq!(shuffled.len(), books);
        for book in nonempty(shuffled, "a Book shuffled in") {
            assert!(jackioh_engine::draw::casts_on_draw(s.state(), &book), "{} casts on draw", book.def_id);
        }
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
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7782007_adds_a_radiant_lyra_and_shuffles_6_books() {
            adds_lyra_and_shuffles_books(true, RADIANT_BOOKS);
        }
    }
}
