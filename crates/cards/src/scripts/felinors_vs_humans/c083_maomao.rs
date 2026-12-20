//! SPEC §8.14 FvH #83 Maomao (R1, R4, R1179003, R3540003, R5235000, R5239007, R767000, R7203002, R7203003).
//! `damage_also_toxic` (R5239007, R7203002): each hit deals its damage, then adds what it dealt to a
//! surviving target's Toxic; `script_before_7203` keeps the conversion (R3540003). Cry (R1):
//! `add_random_from_catalog` of one card of the Potion pool (R1179003: non-token Potions of the sets that
//! ship, so FvH #85 and #86 join only once the set ships, R5235000), Radiant on Radiant; a full hand burns
//! it (R4). R8341007: since Stinkyscape++ Balance Changes VI the pool takes the Potion tokens too
//! (`withTokens`); `script_before_balance_vi` keeps the token-free pool (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-083";

const POTIONS_ADDED: i32 = 1;

fn maomao(radiant: bool, converts: bool, with_tokens: bool) -> Script {
    Script {
        static_flags: Some(if converts {
            StaticFlags {
                damage_is_toxic: Some(true),
                ..StaticFlags::default()
            }
        } else {
            StaticFlags {
                damage_also_toxic: Some(true),
                ..StaticFlags::default()
            }
        }),
        cry: Some(hook(move |_ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": { "tags": ["Potion"], "withTokens": with_tokens },
                "count": POTIONS_ADDED,
                "radiant": radiant,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: maomao(false, false, true),
        radiant: maomao(true, false, true),
    }
}

/// R767000: before Stinkyscape++ Balance Changes VI, the non-token Potions only (R1179003).
pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: maomao(false, false, false),
        radiant: maomao(true, false, false),
    }
}

/// R767000: the conversion (R3540003).
pub fn script_before_7203() -> CardScripts {
    CardScripts {
        base: maomao(false, true, false),
        radiant: maomao(true, true, false),
    }
}

// FvH #83 Maomao — SPEC §8.14 row 83 (R1, R1179003, R3540003).
#[cfg(test)]
mod tests {
    use super::{ID, script_before_7203, script_before_balance_vi};
    use crate::testing::*;
    use jackioh_engine::query::toxic_on;

    const TARGET: &str = "stand-in (1) 0/30";
    const ARMORED: &str = "stand-in (1) 0/30 Armor 1";
    const ARMOR: i32 = 1;

    const ATTACK: i32 = 2;
    const RADIANT_ATTACK: i32 = 4;

    fn added(radiant: bool) -> Vec<CardInstance> {
        added_at("fvh083-cry", radiant)
    }

    fn added_at(seed: &str, radiant: bool) -> Vec<CardInstance> {
        let mut s = weapon_board(
            seed,
            json!({ "hand": [card_spec(ID, radiant)], "mana": 10 }),
            json!({}),
        );
        s.play(ID, json!({}));
        s.hand(P1)
    }

    fn adds_a_potion(radiant: bool) {
        let added = added(radiant);
        assert_eq!(added.len(), 1);
        for card in nonempty(added, "the Potion added") {
            let def = def_of(None, &card.def_id);
            assert!(def.tags.contains(&Tag::Potion), "{} is no Potion", card.def_id);
            assert_eq!(card.radiant, radiant);
        }
    }

    /// R7203002: the hit lands whole, then adds as much Toxic.
    fn its_damage_also_applies_toxic(radiant: bool, attack: i32) {
        let mut s = weapon_board(
            "fvh083-toxic",
            json!({ "field": [card_spec(ID, radiant)] }),
            json!({ "field": [TARGET] }),
        );
        let target = s.unit_at(P2, 1).id;
        s.attack(ID, target.as_str());
        assert_eq!(toxic_on(s.card(target.as_str())), attack);
        s.expect_stats(target.as_str(), json!({ "health": 30 - attack }));
    }

    /// R7203002: the Toxic is what Armor let through.
    fn its_toxic_lands_after_armor(radiant: bool, attack: i32) {
        let mut s = weapon_board(
            "fvh083-armor",
            json!({ "field": [card_spec(ID, radiant)] }),
            json!({ "field": [ARMORED] }),
        );
        let target = s.unit_at(P2, 1).id;
        s.attack(ID, target.as_str());
        assert_eq!(toxic_on(s.card(target.as_str())), attack - ARMOR);
        s.expect_stats(target.as_str(), json!({ "health": 30 - (attack - ARMOR) }));
    }

    mod base {
        use super::*;

        #[test]
        fn r1179003_its_cry_adds_a_random_potion_to_your_hand() {
            adds_a_potion(false);
        }

        /// Whether the Cry, over `seeds` seeds, ever adds a Potion token (R8341007).
        fn adds_a_token(seeds: u32) -> bool {
            (0..seeds).any(|n| {
                added_at(&format!("fvh083-tokens-{n}"), false)
                    .iter()
                    .any(|card| def_of(None, &card.def_id).token)
            })
        }

        #[test]
        fn r8341007_its_pool_takes_the_potion_tokens_and_before_balance_vi_never_did() {
            crate::register_all();
            assert!(adds_a_token(60));
            crate::under_kept(ID, script_before_balance_vi(), || assert!(!adds_a_token(60)));
        }

        #[test]
        fn r767000_the_kept_script_still_converts() {
            let flags = script_before_7203().base.static_flags.expect("its flags");
            assert_eq!(flags.damage_is_toxic, Some(true));
            assert_eq!(flags.damage_also_toxic, None);
        }

        #[test]
        fn r7203002_the_damage_it_deals_also_applies_toxic() {
            its_damage_also_applies_toxic(false, ATTACK);
        }

        #[test]
        fn r7203002_its_toxic_is_what_got_past_armor() {
            its_toxic_lands_after_armor(false, ATTACK);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1179003_its_cry_adds_a_random_radiant_potion_to_your_hand() {
            adds_a_potion(true);
        }

        #[test]
        fn r7203002_the_damage_it_deals_also_applies_toxic() {
            its_damage_also_applies_toxic(true, RADIANT_ATTACK);
        }

        #[test]
        fn r7203002_its_toxic_is_what_got_past_armor() {
            its_toxic_lands_after_armor(true, RADIANT_ATTACK);
        }
    }
}
