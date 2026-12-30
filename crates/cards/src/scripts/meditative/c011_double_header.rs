//! Meditative #11 Double Header (SPEC §8.8 row 11, §10.5, R17, R70, R71, R77, R119, R213, R448, R826,
//! R2179002, R1748001, R2657003, R386, R46, R10343001). A trigger on its controller's `cardResolved` (step 7, as Core #33
//! Unstable Clone Machine's) for the card at the head of their plays this turn ("first" is the turn's log,
//! R213), played that once. The copy is a fresh card of the event's definition (R71), so a fused card copies
//! its transient definition (R77) and a card since ceased to exist (Core #41 Sheepish) still copies; it keeps the card's printed numbers (R8973000). A cast
//! is a play (R70), a cast on draw none (R2179002); a countered card never reached the log (R448). It does
//! not answer its own play (R119, R826).

use jackioh_engine::effects::add_to_hand;
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-011";

/// Whether `instance_id` is the first card `player` played this turn, and played that once (R826).
fn first_played(state: &GameState, player: PlayerId, instance_id: &str) -> bool {
    let played = played_ids_this_turn(state, player);
    played.first().is_some_and(|first| first == instance_id)
        && played.iter().filter(|id| *id == instance_id).count() == 1
}

/// `radiant`: the Radiant face's copy is Radiant; the base face's never is.
fn first_card_copied(radiant: bool) -> TriggerDef {
    TriggerDef::new(
        if radiant {
            "m11r-first-card-copied"
        } else {
            "m11-first-card-copied"
        },
        &[GameEventType::CardResolved],
        move |ctx, event| {
            let GameEvent::CardResolved {
                player,
                instance_id,
                def_id,
                ..
            } = event
            else {
                return vec![];
            };
            let Some(this) = ctx.self_.as_ref() else {
                return vec![];
            };
            if *player != ctx.controller || *instance_id == this.id {
                return vec![];
            }
            if !first_played(&*ctx.state, *player, instance_id) {
                return vec![];
            }
            vec![add_to_hand(json_as(json!({
                "defId": def_id,
                "costOverride": param(&*ctx, "setCost"),
                "radiant": radiant,
                "copiedStamp": copied_numbers(ctx.state, instance_id, def_id),
            })))]
        },
    )
}

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            triggers: vec![first_card_copied(false)],
            preview: Some(crate::live_counts::first_play()),
            ..Script::default()
        },
        radiant: Script {
            triggers: vec![first_card_copied(true)],
            preview: Some(crate::live_counts::first_play()),
            ..Script::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const SPARE: &str = "core-010"; // Rapid Replenish: never played, it keeps the turn open (R82)
    const JELLY: &str = "core-027";
    const SHEEP: &str = "core-t-sheep";
    const COUNTER: &str = "classic-017";
    const CRAFT: &str = "core-099";

    /// A side with mana to play and a stocked library, so no turn auto-ends (§2.5) or fatigues.
    fn side(extra: Value) -> Value {
        crate::merged(
            json!({ "mana": 10, "hand": [SPARE], "library": [VANILLA, VANILLA, VANILLA] }),
            extra,
        )
    }

    /// The hand cards Double Header added: a copy carries a cost override (R71's fresh card).
    fn copies(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        s.hand(player)
            .into_iter()
            .filter(|card| card.cost_override.is_some())
            .collect()
    }

    fn open(s: &Scenario) -> Value {
        crate::js(must(s.state().pending.as_ref(), "an open prompt"))
    }

    /// The prompt's first option key, the answer the tests give (as `c099_craft_a_card.rs` does).
    fn first_key(pending: &Value) -> Value {
        must(
            pending["options"].as_array().and_then(|options| options.first()),
            "a first option",
        )["key"]
            .clone()
    }

    mod base {
        use super::*;

        /// §6.1, R1748001, R10343001: both faces print Tradable, and Brittle in place of Indestructible, which would
        /// keep it from crumbling. Catalog data.
        #[test]
        fn r10343001_both_faces_print_tradable_and_brittle_and_not_indestructible() {
            let def = crate::card_def(ID);
            for (face, turns) in [(def.base, 3), (def.radiant, 5)] {
                assert!(face.keywords.contains(&Keyword::Tradable), "{}", face.text);
                assert!(face.keywords.contains(&Keyword::Brittle { n: turns }), "{}", face.text);
                assert!(!face.keywords.contains(&Keyword::Indestructible), "{}", face.text);
            }
        }

        #[test]
        fn r826_the_first_card_is_copied_at_zero_not_radiant() {
            let mut s = scenario(json!({
                "p1": side(json!({ "backrow": [ID], "hand": [STOCKPILE, SPARE] })),
                "p2": side(json!({})),
            }));
            s.play(STOCKPILE, json!({}));
            let copies = copies(&s, P1);
            assert_eq!(copies.len(), 1);
            assert_eq!(copies[0].def_id, STOCKPILE);
            assert_eq!(copies[0].cost_override, Some(0));
            assert!(!copies[0].radiant);
        }

        #[test]
        fn r826_the_second_card_adds_nothing() {
            let mut s = scenario(json!({
                "p1": side(json!({ "backrow": [ID], "hand": [STOCKPILE, VANILLA, SPARE] })),
                "p2": side(json!({})),
            }));
            s.play(STOCKPILE, json!({}));
            s.play(VANILLA, json!({}));
            let copies = copies(&s, P1);
            assert_eq!(copies.len(), 1);
            assert_eq!(copies[0].def_id, STOCKPILE);
        }

        #[test]
        fn r826_nothing_the_turn_it_lands() {
            let mut s = scenario(json!({
                "p1": side(json!({ "hand": [ID, STOCKPILE, SPARE] })),
                "p2": side(json!({})),
            }));
            s.play(ID, json!({ "zone": 1 }));
            s.play(STOCKPILE, json!({}));
            assert!(copies(&s, P1).is_empty());
        }

        #[test]
        fn r826_r2179002_a_cast_on_draw_card_is_no_play_so_the_first_card_played_after_it_is_copied() {
            let mut s = scenario(json!({
                "p1": side(json!({
                    "backrow": [ID],
                    "hand": [SPARE],
                    "health": 30,
                    "library": [JELLY, VANILLA, VANILLA],
                })),
                "p2": side(json!({})),
            }));
            let jelly = s.card(JELLY).id.clone();
            s.start_turn();
            s.expect_in_zone(&jelly, "graveyard");
            s.expect_health(P1, 23);
            assert!(copies(&s, P1).is_empty());
            s.play(VANILLA, json!({ "zone": 1 }));
            let copies = copies(&s, P1);
            assert_eq!(copies.len(), 1);
            assert_eq!(copies[0].def_id, VANILLA);
            assert_eq!(copies[0].cost_override, Some(0));
        }

        #[test]
        fn r826_a_countered_card_was_never_played_so_the_next_is_first() {
            let mut s = scenario(json!({
                "p1": side(json!({ "backrow": [ID], "hand": [STOCKPILE, VANILLA, SPARE] })),
                "p2": side(json!({
                    "backrow": [{ "def": COUNTER, "faceUp": false, "lane": 2 }],
                })),
            }));
            s.play(STOCKPILE, json!({}));
            s.expect_in_zone(STOCKPILE, "graveyard");
            assert!(copies(&s, P1).is_empty());
            s.play(VANILLA, json!({}));
            let copies = copies(&s, P1);
            assert_eq!(copies.len(), 1);
            assert_eq!(copies[0].def_id, VANILLA);
        }

        #[test]
        fn r826_sheepishs_victim_still_copies() {
            let mut s = scenario(json!({
                "p1": side(json!({ "backrow": [ID], "hand": [VANILLA, SPARE] })),
                "p2": side(json!({ "backrow": [{ "def": SHEEPISH, "lane": 1 }] })),
            }));
            s.play(VANILLA, json!({ "zone": 1 }));
            assert_eq!(s.unit(P1, 1).map(|unit| unit.def_id), Some(SHEEP.to_string()));
            let copies = copies(&s, P1);
            assert_eq!(copies.len(), 1);
            assert_eq!(copies[0].def_id, VANILLA);
            assert_eq!(copies[0].cost_override, Some(0));
        }

        #[test]
        fn r826_a_fused_card_copies_its_fused_definition() {
            // Craft a Card's Discovers fuse whatever their first options are; search for a seed whose
            // fused card plays out at once.
            let crafted = |seed: &str| {
                let mut s = scenario(json!({
                    "seed": seed,
                    "p1": side(json!({ "backrow": [ID], "hand": [CRAFT, SPARE] })),
                    "p2": side(json!({ "field": [VANILLA] })),
                }));
                s.play(CRAFT, json!({}));
                for _ in 0..2 {
                    let pending = open(&s);
                    s.answer(first_key(&pending));
                }
                let fused = must(
                    s.hand(P1).iter().find(|card| card.def_id.starts_with("t-")).cloned(),
                    "the fused card in hand",
                );
                s.end_turn();
                s.end_turn();
                s.play(&fused.id, json!({}));
                (s, fused)
            };
            let seed = seed_where("double-header-fuse", |seed| {
                std::panic::catch_unwind(|| crafted(seed).0.state().pending.is_none()).unwrap_or(false)
            });
            let (s, fused) = crafted(&seed);
            let fused_def = fused.def_id.clone();
            let copies: Vec<CardInstance> = copies(&s, P1)
                .into_iter()
                .filter(|card| card.def_id == fused_def)
                .collect();
            assert_eq!(copies.len(), 1);
            assert_eq!(copies[0].cost_override, Some(0));
        }

        #[test]
        fn r826_the_opponents_plays_copy_nothing() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": side(json!({ "backrow": [ID] })),
                "p2": side(json!({ "hand": [STOCKPILE, SPARE] })),
            }));
            s.play(STOCKPILE, json!({}));
            assert!(copies(&s, P1).is_empty());
            assert!(copies(&s, P2).is_empty());
        }

        #[test]
        fn r826_a_full_hand_burns_the_copy() {
            let mut hand = vec![json!(STOCKPILE)];
            hand.extend([SPARE; 8].iter().map(|id| json!(id)));
            let mut s = scenario(json!({
                "p1": side(json!({ "backrow": [ID], "hand": hand, "library": [VANILLA, VANILLA, VANILLA] })),
                "p2": side(json!({})),
            }));
            s.play(STOCKPILE, json!({}));
            let types: Vec<String> = s
                .events()
                .iter()
                .map(|event| {
                    crate::js(event)["type"].as_str().unwrap_or("?").to_string()
                })
                .collect();
            assert_eq!(s.hand(P1).len(), 10);
            assert!(copies(&s, P1).is_empty());
            assert!(
                s.events().iter().any(|event| matches!(event, GameEvent::Burned { .. })),
                "events: {types:?}"
            );
        }

        #[test]
        fn r386_set_cost_reads_through_param_a_nerf_makes_it_1() {
            let mut s = scenario(json!({
                "p1": side(json!({ "backrow": [ID], "hand": [STOCKPILE, SPARE] })),
                "p2": side(json!({})),
            }));
            assert_eq!(crate::degrade_number(&mut s, ID, "setCost"), 1);
            s.play(STOCKPILE, json!({}));
            let copies = copies(&s, P1);
            assert_eq!(copies.len(), 1);
            assert_eq!(copies[0].cost_override, Some(1));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r826_the_copy_is_radiant() {
            let mut s = scenario(json!({
                "p1": side(json!({
                    "backrow": [card_spec(ID, true)],
                    "hand": [STOCKPILE, SPARE],
                })),
                "p2": side(json!({})),
            }));
            s.play(STOCKPILE, json!({}));
            let copies = copies(&s, P1);
            assert_eq!(copies.len(), 1);
            assert_eq!(copies[0].def_id, STOCKPILE);
            assert_eq!(copies[0].cost_override, Some(0));
            assert!(copies[0].radiant);
        }
    }

    #[test]
    fn r8973000_the_copy_keeps_the_numbers_and_the_set_price_leaves_its_x_unset() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": side(json!({ "backrow": [card_spec(ID, radiant)], "hand": [crate::JOLT, SPARE] })),
                "p2": side(json!({})),
            }));
            let jolt = crate::numbered_jolt(&mut s, crate::JOLT);
            s.play(&jolt, pick::targets(pick::hero(P2)));
            let copies = copies(&s, P1);
            assert_eq!((copies.len(), copies[0].cost_override), (1, Some(0)));
            crate::expect_numbers(&copies[0], None);
        }
    }
}
