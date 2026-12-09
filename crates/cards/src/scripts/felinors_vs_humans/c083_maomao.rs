//! SPEC §8.14 FvH #83 Maomao (R1, R4, R1179003, R3540003, R5235000).
//! `damage_is_toxic` (Stinkyscape+ #153's shape, R3540003): each hit becomes that much Toxic on its
//! target after Armor and deals nothing, so it never kills in combat by itself. Cry (R1):
//! `add_random_from_catalog` of one card of the Potion pool (R1179003: non-token Potions of the sets that
//! ship, so FvH #85 and #86 join only once the set ships, R5235000), Radiant on Radiant; a full hand burns
//! it (R4).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-083";

const POTIONS_ADDED: i32 = 1;

fn maomao(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            damage_is_toxic: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |_ctx| {
            vec![add_random_from_catalog(json_as(json!({
                "query": { "tags": ["Potion"] },
                "count": POTIONS_ADDED,
                "radiant": radiant,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: maomao(false),
        radiant: maomao(true),
    }
}

// FvH #83 Maomao — SPEC §8.14 row 83 (R1, R1179003, R3540003).
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::query::toxic_on;
    use crate::testing::*;

    const TARGET: &str = "stand-in (1) 0/30";
    const ARMORED: &str = "stand-in (1) 0/30 Armor 1";
    const ARMOR: i32 = 1;

    const ATTACK: i32 = 2;
    const RADIANT_ATTACK: i32 = 4;

    fn added(radiant: bool) -> Vec<CardInstance> {
        let mut s = weapon_board(
            "fvh083-cry",
            json!({ "hand": [{ "def": ID, "radiant": radiant }], "mana": 10 }),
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
            assert!(!def.token);
            assert_eq!(card.radiant, radiant);
        }
    }

    fn its_damage_is_toxic(radiant: bool, attack: i32) {
        let mut s = weapon_board(
            "fvh083-toxic",
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            json!({ "field": [TARGET] }),
        );
        let target = s.unit_at(P2, 1).id;
        s.attack(ID, target.as_str());
        assert!(hits(s.last_events()).is_empty());
        assert_eq!(toxic_on(s.card(target.as_str())), attack);
        s.expect_stats(target.as_str(), json!({ "health": 30 }));
    }

    /// R3540003: the hit turns into Toxic after Armor takes its share.
    fn its_toxic_lands_after_armor(radiant: bool, attack: i32) {
        let mut s = weapon_board(
            "fvh083-armor",
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            json!({ "field": [ARMORED] }),
        );
        let target = s.unit_at(P2, 1).id;
        s.attack(ID, target.as_str());
        assert_eq!(toxic_on(s.card(target.as_str())), attack - ARMOR);
        s.expect_stats(target.as_str(), json!({ "health": 30 }));
    }

    mod base {
        use super::*;

        #[test]
        fn r1179003_its_cry_adds_a_random_potion_to_your_hand() {
            adds_a_potion(false);
        }

        #[test]
        fn r3540003_the_damage_it_deals_is_toxic() {
            its_damage_is_toxic(false, ATTACK);
        }

        #[test]
        fn r3540003_its_toxic_lands_after_armor() {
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
        fn r3540003_the_damage_it_deals_is_toxic() {
            its_damage_is_toxic(true, RADIANT_ATTACK);
        }

        #[test]
        fn r3540003_its_toxic_lands_after_armor() {
            its_toxic_lands_after_armor(true, RADIANT_ATTACK);
        }
    }
}
