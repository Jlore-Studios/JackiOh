//! SPEC §8.14 FvH #31 Desperate Plea (R5235000, R1748003, R1748000).
//! "Float reduces cost" is the engine's hand trigger (`float_reduces_cost`, R1563000), a `costMod` of minus
//! the Float. The (0) is a `cost` hook (R65), in every zone: 0 while its owner's hero has exactly 1 health,
//! Armor not counted, else the printed (9) of the version the game folds under; the Float's `costMod` comes
//! on top, floored at 0. Then, in text order, a `heal` of its hero and `fill_board_random` from the
//! non-token Legendary Units of the sets that ship (R380), one per empty unit zone (R64); no zone, nothing
//! (R129).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-031";

/// A printed price (R1748003).
const FREE: i32 = 0;
const LAST_HEALTH: i32 = 1;

fn face(radiant: bool) -> Script {
    Script {
        cost: Some(cost_hook(|CostArgs { state, instance }| {
            if hero_of(state, instance.owner).health == LAST_HEALTH {
                FREE
            } else {
                // The printed cost of the version the game folds under (R767000).
                query_cost(def_of(Some(state), ID))
            }
        })),
        hand_triggers: vec![float_reduces_cost("felinorsvshumans-031-float-hand")],
        cry: Some(hook(move |ctx| {
            vec![
                heal(json_as(json!({ "target": { "of": "selfHero" }, "amount": param(&*ctx, "heal") }))),
                fill_board_random(json_as(json!({
                    "query": { "type": "Unit", "rarity": "Legendary" },
                    "radiant": radiant,
                }))),
            ]
        })),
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
    use super::ID;
    use crate::testing::*;

    const VANILLA: &str = "stand-in (1) 4/4";
    const PRINTED: i32 = 9;

    fn price(s: &Scenario, card: &CardInstance) -> i32 {
        effective_cost(s.state(), s.card(card), CostOptions::default())
    }

    /// p1 holds the Plea at `health`, one more in the deck and a Unit in lane 2.
    fn plea(seed: &str, radiant: bool, health: i32, armor: i32) -> Scenario {
        weapon_board(
            seed,
            json!({
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "library": [{ "def": ID, "radiant": radiant }, FILLER, FILLER],
                "field": [{ "def": VANILLA, "lane": 2 }],
                "health": health,
                "armor": armor,
                "mana": 0,
            }),
            json!({ "hand": [FILLER] }),
        )
    }

    fn held(s: &Scenario) -> CardInstance {
        must(s.hand(P1).into_iter().find(|card| card.def_id == ID), "the Plea in hand")
    }

    fn in_deck(s: &Scenario) -> CardInstance {
        must(s.pile(P1, "library").into_iter().find(|card| card.def_id == ID), "the Plea in the deck")
    }

    /// Each Unit the fill put beside lane 2's VANILLA is a non-token Legendary on `radiant`; no unit zone is
    /// left empty.
    fn expect_filled(s: &Scenario, radiant: bool) {
        let filled: Vec<CardInstance> = units_on_field_of(s.state(), P1)
            .into_iter()
            .filter(|unit| unit.def_id != VANILLA)
            .cloned()
            .collect();
        // R3546000: a GIGA the fill draws (FvH #37 Old Grum, S+ #106 Spectre) fills the zone beside its own.
        let filled_at = |lane| {
            let slot = ZoneSlot {
                player: P1,
                row: Row::Units,
                lane,
            };
            occupant_at(s.state(), slot).is_some()
        };
        assert!((1..=UNIT_ZONES).all(filled_at), "every unit zone is filled");
        for unit in nonempty(filled, "the Units the fill summoned") {
            let def = crate::card_def(&unit.def_id);
            assert_eq!(def.rarity, Rarity::Legendary, "{}", def.id);
            assert_eq!(def.type_, CardType::Unit, "{}", def.id);
            assert!(!def.token, "{}", def.id);
            assert_eq!(unit.radiant, radiant, "{}", def.id);
        }
        assert_eq!(s.unit_at(P1, 2).def_id, VANILLA);
    }

    #[test]
    fn r1563000_a_float_lowers_its_cost_in_hand_never_in_the_deck() {
        crate::stinkyscape_family::drone_float_two_less(ID, PRINTED);
    }

    #[test]
    fn r1563000_the_opponents_float_lowers_nothing() {
        crate::stinkyscape_family::drone_float_opponent(ID, PRINTED);
    }

    #[test]
    fn r65_it_costs_0_while_your_hero_has_exactly_1_health_in_every_zone() {
        let s = plea("fvh031-one", false, 1, 0);
        assert_eq!(price(&s, &held(&s)), 0);
        assert_eq!(printed_cost(s.state(), &in_deck(&s)), 0);
        for health in [2, 30] {
            let s = plea("fvh031-more", false, health, 0);
            assert_eq!(price(&s, &held(&s)), PRINTED, "at {health}");
            assert_eq!(printed_cost(s.state(), &in_deck(&s)), PRINTED, "at {health}");
        }
    }

    #[test]
    fn r65_armor_does_not_count_toward_the_1_health() {
        let s = plea("fvh031-armor", false, 1, 5);
        assert_eq!(price(&s, &held(&s)), 0);
    }

    #[test]
    fn r65_r1563000_a_floats_cost_mod_on_its_0_floors_at_0_and_moves_the_9_on_both_faces() {
        for radiant in [false, true] {
            let mut s = plea("fvh031-floor", radiant, 1, 0);
            let card = held(&s);
            s.card_mut(&card).cost_mod = -2;
            assert_eq!(price(&s, &card), 0, "radiant {radiant}: (0) less 2 floors at 0");
            let mut s = plea("fvh031-floor-more", radiant, 30, 0);
            let card = held(&s);
            s.card_mut(&card).cost_mod = -2;
            assert_eq!(
                price(&s, &card),
                PRINTED - 2,
                "radiant {radiant}: on top of the printed (9)"
            );
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r64_at_1_health_it_is_played_for_0_heals_30_and_fills_the_board_with_legendary_units() {
            let mut s = plea("fvh031-play", false, 1, 0);
            s.play(ID, json!({}));
            s.expect_health(P1, 1 + 30);
            expect_filled(&s, false);
        }

        #[test]
        fn r1748000_the_heal_moves_with_a_buff() {
            let mut s = plea("fvh031-buff", false, 1, 0);
            let card = held(&s);
            let heal = crate::upgrade_number(&mut s, card.id.as_str(), "heal");
            s.play(ID, json!({}));
            s.expect_health(P1, 1 + heal);
        }

        #[test]
        fn r129_with_no_empty_unit_zone_it_only_heals() {
            let mut s = weapon_board(
                "fvh031-full",
                json!({ "hand": [ID, FILLER], "field": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA], "health": 1, "mana": 0 }),
                json!({ "hand": [FILLER] }),
            );
            s.play(ID, json!({}));
            s.expect_health(P1, 31);
            for lane in 1..=UNIT_ZONES {
                assert_eq!(s.unit_at(P1, lane).def_id, VANILLA);
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r64_it_heals_60_and_fills_the_board_with_radiant_legendary_units() {
            let mut s = plea("fvh031-radiant", true, 1, 0);
            s.play(ID, json!({}));
            s.expect_health(P1, 1 + 60);
            expect_filled(&s, true);
        }
    }
}
