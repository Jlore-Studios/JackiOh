//! #28 Knockoff Temu Glowy Jelly Bean (SPEC §8.2).
//! One pooled uniform draw across library, hand and field (R60), the Stack's top card only (§3.2, R13);
//! the Radiant face changes only the count (§8), the flag swapping in place (§5.2, R74).

use jackioh_engine::prelude::*;

pub const ID: &str = "core-028";

/// The pool's canonical order (hand, library top down, lane order), so the draw rests on (seed, cursor)
/// alone and replays exactly (§9.3).
const ZONES: [&str; 3] = ["hand", "library", "field"];

/// Both faces: the count is the declared `cards` (R386).
fn knockoff_temu() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            vec![set_radiant_random(json_as(json!({ "zones": ZONES, "count": param(&*ctx, "cards") })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = knockoff_temu();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;

    const SEED: &str = "core-028";

    const SHREDDER: &str = "stand-in (3) 6/8 R12/16";

    /// Never the graveyard.
    fn pool_cards(state: &GameState) -> Vec<CardInstance> {
        let side = &state.players.p1;
        let mut cards: Vec<CardInstance> = Vec::new();
        cards.extend(side.hand.iter().cloned());
        cards.extend(side.library.iter().cloned());
        cards.extend(side.units.iter().flatten().filter_map(|pile| pile.first().cloned()));
        cards.extend(side.backrow.iter().flatten().cloned());
        cards
    }

    fn radiant_in_pool(state: &GameState) -> Vec<String> {
        pool_cards(state)
            .into_iter()
            .filter(|card| card.radiant)
            .map(|card| card.id)
            .collect()
    }

    fn knockoff(mut side: Value) -> Scenario {
        side["mana"] = json!(2);
        scenario(json!({ "seed": SEED, "p1": side }))
    }


    mod n28_knockoff_temu_glowy_jelly_bean_base {
        use super::*;

        #[test]
        fn r60_flags_2_different_non_radiant_cards_drawn_from_library_hand_and_field_as_one_pool() {
            crate::register_all();
            let mut s = knockoff(json!({
                "hand": ["core-028", "core-005", "core-016"],
                "library": ["core-010", "core-013"],
                "field": ["core-025"],
            }));

            s.play("core-028", json!({}));

            let flagged = radiant_in_pool(s.state());
            assert_eq!(flagged.len(), 2);
            assert_eq!(flagged.iter().collect::<IndexSet<_>>().len(), 2);
            assert!(s.state().pending.is_none());
            s.expect_in_zone("core-028", "graveyard");
        }

        #[test]
        fn r22_a_field_unit_swaps_its_base_stats_in_place_and_keeps_the_damage_it_has_taken() {
            crate::register_all();
            // The pool is the field unit alone: #28 is `resolving` and the library empty, so no coin flip.
            let mut s = knockoff(json!({ "hand": ["core-028"], "library": [], "field": [{ "def": SHREDDER, "damage": 2 }] }));
            let unit_id = s.unit(P1, 1).map(|card| card.id.clone()).unwrap_or_default();
            s.expect_stats(&unit_id, json!({ "attack": 6, "maxHealth": 8, "health": 6 }));

            s.play("core-028", json!({}));

            // The stand-in is 6/8 → 12/16. R22: the base layer swaps and the 2 damage stays; a flag is no entry to
            // the field, so no Cry re-fires.
            assert!(s.card(&unit_id).radiant);
            s.expect_stats(&unit_id, json!({ "attack": 12, "maxHealth": 16, "health": 14 }));
            assert_eq!(s.card(&unit_id).damage, 2);
            assert_eq!(
                s.last_events()
                    .iter()
                    .filter(|event| matches!(event, GameEvent::Summoned { .. }))
                    .count(),
                0
            );
        }

        #[test]
        fn r60_does_nothing_at_all_when_every_card_in_the_union_is_already_radiant() {
            crate::register_all();
            let mut s = knockoff(json!({
                "hand": ["core-028", { "def": "core-005", "radiant": true }],
                "library": [{ "def": "core-010", "radiant": true }],
                "field": [{ "def": "core-025", "radiant": true }],
            }));
            let mut stays: Vec<String> = pool_cards(s.state())
                .into_iter()
                .filter(|card| card.def_id != "core-028")
                .map(|card| card.id)
                .collect();
            stays.sort();

            s.play("core-028", json!({}));

            let mut flagged = radiant_in_pool(s.state());
            flagged.sort();
            assert_eq!(flagged, stays);
            // Nothing changed. R177: the picks R60 could not make are cued on the union's hidden cards, never on
            // the public 7/7, so the other seat cannot count how many were Radiant already.
            let cued: Vec<String> = s
                .last_events()
                .iter()
                .filter_map(|event| match event {
                    GameEvent::RadiantSet { instance_id, .. } => Some(instance_id.clone()),
                    _ => None,
                })
                .collect();
            let p1 = &s.state().players.p1;
            let hidden: Vec<String> = p1.hand.iter().chain(p1.library.iter()).map(|card| card.id.clone()).collect();
            assert!(!cued.is_empty());
            for id in &cued {
                assert!(hidden.contains(id));
            }
        }
    }

    /// R4453000: the pick passes a field Unit Immune to Spells by (§6.1), as R4322000's passes a Dormant
    /// card, so the draw lands where it changes something.
    mod r4453000_an_immune_field_unit_is_out_of_the_pool {
        use super::*;

        /// Its lane-1 Unit Immune to Spells.
        fn warded(seed: &str, mut side: Value) -> (Scenario, String) {
            side["mana"] = json!(2);
            let mut s = scenario(json!({ "seed": seed, "p1": side }));
            let id = s.unit(P1, 1).map(|card| card.id).expect("the field Unit");
            s.card_mut(id.as_str()).granted_keywords.push(Keyword::ImmuneToSpells);
            (s, id)
        }

        #[test]
        fn r4453000_never_draws_an_immune_field_unit() {
            crate::register_all();
            for n in 0..16 {
                let (mut s, field) = warded(
                    &format!("core-028-immune-{n}"),
                    json!({
                        "hand": ["core-028", "core-005", "core-016"],
                        "library": ["core-010", "core-013"],
                        "field": ["core-025"],
                    }),
                );
                s.play("core-028", json!({}));
                assert!(!s.card(field.as_str()).radiant, "seed {n}");
                assert_eq!(radiant_in_pool(s.state()).len(), 2, "seed {n}");
            }
        }

        #[test]
        fn r4453000_with_only_immune_field_units_it_draws_hand_and_library() {
            crate::register_all();
            let (mut s, field) = warded(
                "core-028-immune-only",
                json!({ "hand": ["core-028", "core-005"], "library": ["core-010"], "field": ["core-025"] }),
            );
            s.play("core-028", json!({}));
            assert!(!s.card(field.as_str()).radiant);
            assert!(s.card("core-005").radiant);
            assert!(s.card("core-010").radiant);
        }
    }

    mod n28_knockoff_temu_glowy_jelly_bean_radiant {
        use super::*;

        #[test]
        fn flags_4_different_cards_across_the_same_three_zones() {
            crate::register_all();
            let mut s = knockoff(json!({
                "hand": [{ "def": "core-028", "radiant": true }, "core-005", "core-016", "core-010"],
                "library": ["core-013", "core-043", "core-047"],
                "field": ["core-025"],
            }));

            s.play("core-028", json!({}));

            let flagged = radiant_in_pool(s.state());
            assert_eq!(flagged.len(), 4);
            assert_eq!(flagged.iter().collect::<IndexSet<_>>().len(), 4);
        }
    }

    #[test]
    fn r386_an_upgrade_flags_3_cards_and_a_degrade_1() {
        for (upgrade, cards) in [(true, 3), (false, 1)] {
            crate::register_all();
            let mut s = knockoff(json!({
                "hand": ["core-028", "core-005", "core-016", "core-010"],
                "library": ["core-013", "core-043", "core-047"],
                "field": ["core-025"],
            }));
            let moved = if upgrade {
                crate::upgrade_number(&mut s, "core-028", "cards")
            } else {
                crate::degrade_number(&mut s, "core-028", "cards")
            };
            assert_eq!(moved, cards);
            s.play("core-028", json!({}));
            assert_eq!(radiant_in_pool(s.state()).len(), cards as usize);
        }
    }
}
