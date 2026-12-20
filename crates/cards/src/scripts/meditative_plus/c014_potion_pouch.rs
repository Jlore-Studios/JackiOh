//! Meditative+ #14 Potion Pouch (SPEC §8.9 row 14, R1178000, R380, R1179003, R3563000).
//! `add_random_from_catalog { query: { tags: [Potion] }, count }`: picks from the non-token Potion cards
//! of shipped sets (R380, R1179003), no repeat until the pool runs out (R3563000); a crafted potion is transient and in no pool.
//! Radiant adds them Radiant; count read via `param` (R386). R8341007: since Stinkyscape++ Balance Changes VI
//! the pool takes the Potion tokens too (`withTokens`), as a Fruit pool takes its Grapes (R382);
//! `script_before_balance_vi` keeps the token-free pool (R767000).

use jackioh_engine::effects::add_random_from_catalog;
use jackioh_engine::prelude::*;

pub const ID: &str = "meditativeplus-014";

fn pouch(radiant: bool, with_tokens: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": { "tags": ["Potion"], "withTokens": with_tokens },
                "count": param(&*ctx, "cards"),
                "radiant": radiant,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: pouch(false, true),
        radiant: pouch(true, true),
    }
}

/// R767000: before Stinkyscape++ Balance Changes VI, the non-token Potions only (R1179003).
pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: pouch(false, false),
        radiant: pouch(true, false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const POUCH: &str = "meditativeplus-014";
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
    /// R8341007: the three of them that are tokens.
    const POTION_TOKENS: [&str; 3] = ["vainglorious-078-1", "vainglorious-078-2", "vainglorious-078-3"];

    fn added(s: &Scenario) -> Vec<String> {
        s.hand(P1).into_iter().filter(|card| card.def_id != FILLER).map(|card| card.def_id).collect()
    }

    fn pouched(seed: &str, radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(POUCH, radiant), FILLER] },
            "p2": { "hand": [FILLER] },
        }));
        s.play(POUCH, json!({}));
        s
    }

    mod base {
        use super::*;

    #[test]
    fn r1179003_adds_2_random_potion_cards() {
        crate::register_all();
        let s = pouched("m+014-two", false);
        let added = added(&s);
        assert_eq!(added.len(), 2);
        for def in &added {
            assert!(POTIONS.contains(&def.as_str()), "{def} is no Potion card");
        }
        for card in s.hand(P1) {
            if card.def_id != FILLER {
                assert!(!card.radiant);
            }
        }
    }

    /// R3563000: one play's picks are different Potions while the pool of eleven lasts (R60's repeats no
    /// longer stand for generated cards): two picks are two Potions, a Pouch Buffed to eleven brings each once.
    #[test]
    fn r1179003_r3563000_the_picks_are_distinct_until_the_pool_runs_out() {
        crate::register_all();
        for n in 0..60 {
            let s = pouched(&format!("m+014-distinct-{n}"), false);
            let added = added(&s);
            assert_eq!(added.len(), 2, "seed {n}");
            assert_ne!(added[0], added[1], "seed {n}: {added:?}");
        }
        for n in 0..20 {
            let mut s = scenario(json!({
                "seed": format!("m+014-whole-{n}"),
                "p1": { "hand": [POUCH, FILLER] },
                "p2": { "hand": [FILLER] },
            }));
            for _ in 2..POTIONS.len() {
                step_param(s.card_mut(POUCH), "cards", 1);
            }
            s.play(POUCH, json!({}));
            // Eleven do not fit beside the Filler in a hand of ten: the last two burn (§2.4), each still a pick.
            let burned = s.last_events().iter().filter_map(|event| match event {
                GameEvent::Burned { def_id, owner, .. } if *owner == P1 => Some(def_id.clone()),
                _ => None,
            });
            let mut added: Vec<String> = added(&s).into_iter().chain(burned).collect();
            added.sort();
            let mut every = POTIONS.map(String::from).to_vec();
            every.sort();
            assert_eq!(added, every, "seed {n}");
        }
    }

    #[test]
    fn r8341007_once_the_set_ships_the_pool_is_the_eight_printed_potions_and_the_three_potion_tokens() {
        crate::register_all();
        // Re-pinned: with no preview the pool is the Potion cards of shipped sets, tokens included (R1179003,
        // R8341007), so the Pouch adds two of them rather than fizzling. Read as is, not as the pool probe
        // rotates it.
        let pool: Vec<String> = jackioh_engine::testkit::with_pool_shift(0, || {
            crate::query::query(&json_as(json!({ "tags": ["Potion"], "withTokens": true })))
        })
        .iter()
        .map(|def| def.id.clone())
        .collect();
        assert_eq!(pool, POTIONS.map(String::from).to_vec());
        let mut s = scenario(json!({
            "seed": "m+014-shipped",
            "p1": { "hand": [POUCH, FILLER] },
            "p2": { "hand": [FILLER] },
        }));
        s.play(POUCH, json!({}));
        let added = added(&s);
        assert_eq!(added.len(), 2);
        for def in &added {
            assert!(POTIONS.contains(&def.as_str()), "{def} is no Potion card");
        }
    }

    #[test]
    fn r8341007_its_picks_take_the_potion_tokens_and_before_balance_vi_never_did() {
        crate::register_all();
        let picks = |seeds: u32| -> Vec<String> {
            (0..seeds).flat_map(|n| added(&pouched(&format!("m+014-tokens-{n}"), false))).collect()
        };
        let now = picks(40);
        assert!(now.iter().any(|def| POTION_TOKENS.contains(&def.as_str())), "{now:?}");
        crate::under_kept(POUCH, super::super::script_before_balance_vi(), || {
            let before = picks(40);
            assert!(before.iter().all(|def| !POTION_TOKENS.contains(&def.as_str())), "{before:?}");
        });
    }

    #[test]
    fn r1179003_never_a_crafted_potion() {
        crate::register_all();
        // A crafted potion (M+ #16's, R1182000) is transient, in no pool: the Pouch adds only printed Potions.
        for k in 0..20 {
            let mut s = scenario(json!({
                "seed": format!("m+014-crafted:{k}"),
                "p1": { "hand": [POUCH, FILLER] },
                "p2": { "hand": [FILLER] },
            }));
            let mut crafted = crate::card_def(POTIONS[0]);
            crafted.id = "fx-crafted-potion".to_string();
            crafted.index = crafted.id.clone();
            s.state_mut().transient_defs.insert(crafted.id.clone(), crafted);
            s.play(POUCH, json!({}));
            let added = added(&s);
            assert_eq!(added.len(), 2);
            for def in &added {
                assert!(POTIONS.contains(&def.as_str()), "seed {k}: {def} is no printed Potion card");
            }
        }
    }

    #[test]
    fn s2_4_a_full_hand_burns_the_second() {
        crate::register_all();
        let mut hand = vec![json!(POUCH)];
        hand.extend((0..HAND_CAP - 1).map(|_| json!(FILLER)));
        let mut s = scenario(json!({
            "seed": "m+014-burn",
            "p1": { "hand": hand },
            "p2": { "hand": [FILLER] },
        }));
        s.play(POUCH, json!({}));
        assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
        let burned: Vec<CardInstance> =
            s.pile(P1, "graveyard").into_iter().filter(|card| POTIONS.contains(&card.def_id.as_str())).collect();
        assert_eq!(burned.len(), 1);
    }

    #[test]
    fn r386_cards_reads_through_param() {
        let mut s = scenario(json!({
            "seed": "m+014-param",
            "p1": { "hand": [POUCH, FILLER] },
            "p2": { "hand": [FILLER] },
        }));
        step_param(s.card_mut(POUCH), "cards", 1);
        s.play(POUCH, json!({}));
        assert_eq!(added(&s).len(), 3);
    }
    }

    mod radiant {
        use super::*;

    #[test]
    fn radiant_both_are_radiant() {
        crate::register_all();
        let s = pouched("m+014-radiant", true);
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
