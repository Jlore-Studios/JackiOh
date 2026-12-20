//! Meditative+ #15 Book of Potions (SPEC §8.9 row 15, R380, R1179003).
//! As M+ #14 Potion Pouch, Radiant on both faces: `add_random_from_catalog { query: { tags: [Potion] },
//! count, radiant: true }`; the count is read via `param` (R386). R8341007: since Stinkyscape++ Balance
//! Changes VI the pool takes the Potion tokens too (`withTokens`); `script_before_balance_vi` keeps the
//! token-free pool (R767000).

use jackioh_engine::effects::add_random_from_catalog;
use jackioh_engine::prelude::*;

pub const ID: &str = "meditativeplus-015";

fn book(with_tokens: bool) -> CardScripts {
    let base = Script {
        cry: Some(hook(move |ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": { "tags": ["Potion"], "withTokens": with_tokens },
                "count": param(&*ctx, "cards"),
                "radiant": true,
            })))]
        })),
        ..Script::default()
    };

    // Same script: the Radiant face differs only in its declared count.
    let radiant = base.clone();

    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    book(true)
}

/// R767000: before Stinkyscape++ Balance Changes VI, the non-token Potions only (R1179003).
pub fn script_before_balance_vi() -> CardScripts {
    book(false)
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const BOOK: &str = "meditativeplus-015";
    /// The Potion pool of shipped sets (R1179003): M+ #11 to #13, FvH #85, #86 and, since Vainglorious
    /// ships (R8144000), VG #74, #75 and #77; since Stinkyscape++ Balance Changes VI the Potion tokens too,
    /// VG #78.1 to #78.3 (R8341007).
    const POTIONS: [&str; 11] = [
        "meditativeplus-011",
        "meditativeplus-012",
        "meditativeplus-013",
        "felinorsvshumans-085",
        "felinorsvshumans-086",
        "vainglorious-074",
        "vainglorious-075",
        "vainglorious-077",
        "vainglorious-078-1",
        "vainglorious-078-2",
        "vainglorious-078-3",
    ];
    const POTION_TOKENS: [&str; 3] = ["vainglorious-078-1", "vainglorious-078-2", "vainglorious-078-3"];

    fn added(s: &Scenario) -> Vec<String> {
        s.hand(P1).into_iter().filter(|card| card.def_id != FILLER).map(|card| card.def_id).collect()
    }

    fn booked(seed: &str, radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(BOOK, radiant), FILLER] },
            "p2": { "hand": [FILLER] },
        }));
        s.play(BOOK, json!({}));
        s
    }

    mod base {
        use super::*;

    #[test]
    fn r1179003_adds_1_random_radiant_potion_card() {
        crate::register_all();
        let s = booked("m+015-one", false);
        let added = added(&s);
        assert_eq!(added.len(), 1);
        assert!(POTIONS.contains(&added[0].as_str()), "{} is no Potion card", added[0]);
        let card = s.hand(P1).into_iter().find(|card| card.def_id != FILLER).expect("the added potion");
        assert!(card.radiant, "the added potion is Radiant");
    }

    #[test]
    fn r8341007_its_picks_take_the_potion_tokens_and_before_balance_vi_never_did() {
        crate::register_all();
        let picks = |seeds: u32| -> Vec<String> {
            (0..seeds).flat_map(|n| added(&booked(&format!("m+015-tokens-{n}"), false))).collect()
        };
        let now = picks(60);
        assert!(now.iter().any(|def| POTION_TOKENS.contains(&def.as_str())), "{now:?}");
        crate::under_kept(BOOK, super::super::script_before_balance_vi(), || {
            let before = picks(60);
            assert!(before.iter().all(|def| !POTION_TOKENS.contains(&def.as_str())), "{before:?}");
        });
    }

    #[test]
    fn r386_cards_reads_through_param() {
        let mut s = scenario(json!({
            "seed": "m+015-param",
            "p1": { "hand": [BOOK, FILLER] },
            "p2": { "hand": [FILLER] },
        }));
        step_param(s.card_mut(BOOK), "cards", 1);
        s.play(BOOK, json!({}));
        assert_eq!(added(&s).len(), 2);
    }
    }

    mod radiant {
        use super::*;

    #[test]
    fn radiant_adds_2() {
        crate::register_all();
        let s = booked("m+015-radiant", true);
        let added = added(&s);
        assert_eq!(added.len(), 2);
        for def in &added {
            assert!(POTIONS.contains(&def.as_str()), "{def} is no Potion card");
        }
        for card in s.hand(P1) {
            if card.def_id != FILLER {
                assert!(card.radiant, "the added potion is Radiant");
            }
        }
    }
    }
}
