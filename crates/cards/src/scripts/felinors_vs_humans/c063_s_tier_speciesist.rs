//! FvH #63 S-Tier Speciesist (SPEC §8.14 row 63; R1839000, R59, R4353021, R4751000, R1).
//! Core #2's Radiant sweep over both rows: `destroy_all` of every card with no Human tag in the unit row
//! and backrow, both sides on base (its own non-Humans too), the enemy's alone on Radiant. A Field
//! Spell, a Trap and a face-down card carry no Human tag, so they go. `notTags` reads a face-down card's
//! printed tags, so since #6168 a `destroy` of each face-down card those tags call Human follows the sweep,
//! on the same sides: a face-down Human card goes too and its surviving tells nothing. A card the catalog
//! cannot resolve is passed by. Hands and decks are untouched, a Dormant card is not reached (R1839000),
//! every mark collected at one state check (R59). `script_before_6168` keeps games from before #6168,
//! which spared a face-down Human card (R767000). Before #9280 the list's
//! "Overload 2" was folded into the Cry (FV2, R4353021, R4751000): `next_turn_mana` of −`mana` on its
//! controller's next refresh, paid whenever the Cry runs, never on a summon (R1).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-063";

fn s_tier(side: &'static str, face_down_too: bool, overload: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = vec![destroy_all(json_as(json!({
                "side": side,
                "rows": ["units", "backrow"],
                "notTags": ["Human"],
            })))];
            if face_down_too {
                let seats = if side == "enemy" {
                    vec![ctx.controller.opponent()]
                } else {
                    vec![ctx.controller, ctx.controller.opponent()]
                };
                for seat in seats {
                    for card in face_down_cards(&*ctx.state, seat) {
                        // A redacted placeholder has no definition to read tags from.
                        if find_def(Some(&*ctx.state), &card.def_id).is_none()
                            || !tags_of(&*ctx.state, &card).contains(&Tag::Human)
                        {
                            continue;
                        }
                        effects.push(destroy(json_as(
                            json!({ "target": { "of": "instance", "instanceId": card.id } }),
                        )));
                    }
                }
            }
            if overload {
                effects.push(next_turn_mana(json_as(json!({ "amount": -param(ctx, "mana") }))));
            }
            effects
        })),
        ..Script::default()
    }
}

fn faces(face_down_too: bool, overload: bool) -> CardScripts {
    CardScripts {
        base: s_tier("any", face_down_too, overload),
        radiant: s_tier("enemy", face_down_too, overload),
    }
}

pub fn script() -> CardScripts {
    faces(true, false)
}

pub fn script_before_9280() -> CardScripts {
    faces(true, true)
}

/// R767000: KEPT_SCRIPTS folds replays from before #6168 (a face-down Human card spared) under it.
pub fn script_before_6168() -> CardScripts {
    faces(false, true)
}

// FvH #63 S-Tier Speciesist — SPEC §8.14 row 63.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const HUMAN: &str = "core-008";
    const OTHER: &str = "stand-in (1) 3/3";
    const FIELD_SPELL: &str = "stand-in (1) Field Spell";
    const TRAP: &str = "stand-in (1) Trap";

    fn as_printed_before_9280(def: &mut CardDef) {
        def.cost = CardCost::Fixed(4);
        def.params.get_or_insert_default().push(json_as(json!({
            "key": "mana", "base": 2, "radiant": 2, "better": "down", "step": 1, "min": 1, "read": "cry",
        })));
    }

    fn before_9280<T>(run: impl FnOnce() -> T) -> T {
        crate::under_kept_as(ID, super::script_before_9280(), as_printed_before_9280, run)
    }

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": [OTHER, HUMAN],
                "backrow": [FIELD_SPELL],
            },
            "p2": { "hand": [FILLER], "field": [OTHER, HUMAN], "backrow": [TRAP] },
        }))
    }

    /// Jackiestan Auctioneer, a Human Field Trap.
    const HUMAN_TRAP: &str = "classic-038";

    /// A face-down Human Field Trap in each backrow.
    fn hidden_humans(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "backrow": [HUMAN_TRAP] },
            "p2": { "hand": [FILLER], "backrow": [HUMAN_TRAP] },
        }))
    }

    /// Each side's face-down Human Field Trap's id, checked face-down first.
    fn hidden_ids(s: &Scenario) -> [String; 2] {
        [P1, P2].map(|player| {
            let card = must(s.backrow(player, 1), "a face-down Human Field Trap");
            assert!(is_face_down(s.state(), &card), "it starts face-down");
            card.id
        })
    }

    fn sides(s: &Scenario) -> [(String, String, String); 2] {
        [P1, P2].map(|player| {
            (
                s.unit_at(player, 1).id,
                s.unit_at(player, 2).id,
                must(s.backrow(player, 1), "a backrow card").id,
            )
        })
    }

    /// R1: summoned, it runs no Cry, so it destroys nothing and pays no Overload.
    fn a_summoned_one_pays_no_overload(radiant: bool) {
        let mut s = board(radiant);
        let [(mine, _, my_spell), (theirs, _, their_trap)] = sides(&s);
        run_as(
            &mut s,
            summon(json_as(json!({ "defId": ID, "radiant": radiant, "lane": 3 }))),
            P1,
        );
        assert_eq!(s.unit_at(P1, 3).def_id, ID, "radiant {radiant}: summoned");
        assert_eq!(s.state().players.p1.mana.next_turn_mod, 0, "radiant {radiant}");
        for kept in [&mine, &my_spell, &theirs, &their_trap] {
            s.expect_in_zone(kept.as_str(), "field");
        }
    }

    #[test]
    fn r1_a_summoned_one_pays_no_overload() {
        for radiant in [false, true] {
            a_summoned_one_pays_no_overload(radiant);
            before_9280(|| a_summoned_one_pays_no_overload(radiant));
        }
    }

    #[test]
    fn issue_9280_neither_face_overloads() {
        for radiant in [false, true] {
            let mut s = board(radiant);
            s.play(ID, json!({}));
            assert_eq!(s.state().players.p1.mana.next_turn_mod, 0, "radiant {radiant}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn destroys_every_non_human_card_on_both_sides_and_spares_the_humans() {
            let mut s = board(false);
            let [(mine, my_human, my_spell), (theirs, their_human, their_trap)] = sides(&s);
            s.play(ID, json!({}));
            for gone in [&mine, &my_spell, &theirs, &their_trap] {
                s.expect_in_zone(gone.as_str(), "graveyard");
            }
            for kept in [&my_human, &their_human] {
                s.expect_in_zone(kept.as_str(), "field");
            }
            s.expect_in_zone(ID, "field");
        }

        #[test]
        fn a_face_down_human_field_trap_on_either_side_is_destroyed() {
            let mut s = hidden_humans(false);
            let [mine, theirs] = hidden_ids(&s);
            s.play(ID, json!({}));
            for gone in [&mine, &theirs] {
                s.expect_in_zone(gone.as_str(), "graveyard");
            }
        }

        #[test]
        fn hands_and_decks_are_untouched() {
            let mut s = scenario(json!({
                "p1": { "hand": [ID, OTHER, FILLER], "library": [OTHER] },
                "p2": { "hand": [OTHER, FILLER], "library": [OTHER] },
            }));
            s.play(ID, json!({}));
            for player in [P1, P2] {
                assert!(s.hand(player).iter().any(|card| card.def_id == OTHER));
                assert_eq!(s.pile(player, "library").len(), 1);
            }
        }

        #[test]
        fn its_cry_overloads_2_on_the_next_refresh_before_9280() {
            before_9280(|| {
                let mut s = board(false);
                s.play(ID, json!({}));
                assert_eq!(s.state().players.p1.mana.next_turn_mod, -2);
                assert_eq!(s.state().players.p2.mana.next_turn_mod, 0);
            });
        }

        #[test]
        fn the_overload_before_9280_is_paid_with_nothing_to_destroy() {
            before_9280(|| {
                let mut s = scenario(json!({
                    "p1": { "hand": [ID, FILLER], "field": [HUMAN] },
                    "p2": { "hand": [FILLER] },
                }));
                s.play(ID, json!({}));
                assert_eq!(s.state().players.p1.mana.next_turn_mod, -2);
            });
        }

        #[test]
        fn the_overload_before_9280_tunes() {
            before_9280(|| {
                let mut s = board(false);
                set_param(s.card_mut(ID), "mana", 1);
                s.play(ID, json!({}));
                assert_eq!(s.state().players.p1.mana.next_turn_mod, -1);
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn destroys_every_enemy_non_human_card_and_spares_your_own() {
            let mut s = board(true);
            let [(mine, my_human, my_spell), (theirs, their_human, their_trap)] = sides(&s);
            s.play(ID, json!({}));
            for gone in [&theirs, &their_trap] {
                s.expect_in_zone(gone.as_str(), "graveyard");
            }
            for kept in [&mine, &my_human, &my_spell, &their_human] {
                s.expect_in_zone(kept.as_str(), "field");
            }
        }

        #[test]
        fn a_face_down_human_field_trap_of_the_enemy_is_destroyed_and_your_own_stays() {
            let mut s = hidden_humans(true);
            let [mine, theirs] = hidden_ids(&s);
            s.play(ID, json!({}));
            s.expect_in_zone(theirs.as_str(), "graveyard");
            s.expect_in_zone(mine.as_str(), "field");
        }

        #[test]
        fn its_cry_overloads_2_on_the_next_refresh_before_9280() {
            before_9280(|| {
                let mut s = board(true);
                s.play(ID, json!({}));
                assert_eq!(s.state().players.p1.mana.next_turn_mod, -2);
            });
        }
    }

    mod before_6168 {
        use super::super::script_before_6168;
        use super::*;

        /// R767000: a game from before #6168 spared a face-down Human card.
        #[test]
        fn r767000_the_kept_script_spares_a_face_down_human_card() {
            crate::under_kept_as(ID, script_before_6168(), as_printed_before_9280, || {
                let mut s = hidden_humans(false);
                let [mine, theirs] = hidden_ids(&s);
                s.play(ID, json!({}));
                for kept in [&mine, &theirs] {
                    s.expect_in_zone(kept.as_str(), "field");
                }
            });
        }
    }
}
