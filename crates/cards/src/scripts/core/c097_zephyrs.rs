//! #97 Zephrys (SPEC §8.5, §10.7's scorer bullet, §6.3 Discover and Exile, §8, R29, R1446).
//! `subsystems/scorer.rs` owns every weight and filter (§10.7); this card asks it for three `defId`s
//! (§5.1), passing `{ radiant }` so the radiant face ranks radiant faces (§5.2). Tokens and #97 are
//! out already (R29, B2.6, R387). The exile is the second effect: `apply_resumable` parks it on
//! `state.work` until the answer (§10.6); §10.5 step 7's "or exile" bumps R55's counter.

use jackioh_engine::effects::{add_to_hand, chosen_options, discover_from_catalog, exile};
use jackioh_engine::prelude::*;

pub const ID: &str = "core-097";

const PICKED: &str = "picked";

/// R29: the Discover shows the top 3, said explicitly.
const OFFERED: i32 = 3;

fn zephyrs(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            let mut discover: DiscoverFromCatalogArgs = json_as(json!({
                "step": PICKED,
                "count": OFFERED,
                "prompt": if radiant { "Discover a perfect Radiant card" } else { "Discover the perfect card" },
            }));
            // R29: the scorer's top three for the state as the Discover meets it. A function, so the
            // ranking is not redone when the hook is rebuilt to resume "exile this" (§10.7's dry run
            // plays every candidate).
            discover.query_fn = Some(Arc::new(move |at| {
                let ids: Vec<String> = subsystems::top_three(
                    at.state,
                    at.controller,
                    &subsystems::ScorerOptions {
                        radiant: Some(radiant),
                    },
                )
                .iter()
                .map(|scored| scored.def.id.clone())
                .collect();
                json_as::<CatalogQueryArgs>(json!({ "defId": ids }))
            }));
            vec![
                discover_from_catalog(discover),
                exile(json_as(json!({ "target": { "of": "self" } }))),
            ]
        })),
        resume: IndexMap::from([(
            PICKED,
            hook(move |ctx| {
                let Some(picked) = chosen_options(ctx).into_iter().next() else {
                    return vec![];
                };
                vec![add_to_hand(json_as(json!({ "defId": picked, "radiant": radiant })))]
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: zephyrs(false),
        radiant: zephyrs(true),
    }
}

// R29, R1446. §10.7's dry run reads only what its player may read (R222). The pool is the real
// catalog's; Core's top three are stable as Core comes first in the catalog order.
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;

    const ZEPHYRS: &str = "core-097";
    const CHARGER: &str = "core-045";
    const BOARD: &str = "core-011";
    /// #19: a second hand card, so no play empties the hand (R82).
    const MENACE_FILLER: &str = "core-019";

    use crate::js;

    fn open(state: &GameState) -> Value {
        match &state.pending {
            Some(pending) => js(pending),
            None => panic!("#97 opened no prompt"),
        }
    }

    fn sorted(ids: &[String]) -> Vec<String> {
        let mut out = ids.to_vec();
        out.sort();
        out
    }

    fn options(radiant: Option<bool>) -> subsystems::ScorerOptions {
        subsystems::ScorerOptions { radiant }
    }

    fn priority_of(scored: &subsystems::Scored) -> Value {
        js(&scored.priority)
    }

    /// The state #97 resolves in: #97 gone from hand, cost paid, no prompt open, so the scorer's dry run plays.
    fn resolving(setup: &Value) -> GameState {
        let mut options = setup.clone();
        if let Some(hand) = options["p1"]["hand"].as_array_mut() {
            hand.retain(|card| card.as_str() != Some(ZEPHYRS));
        }
        let mut s = scenario(options);
        s.state_mut().players.p1.mana.current -= query_cost(&crate::card_def(ZEPHYRS));
        s.state().clone()
    }

    fn core_top_three(ranked: &[subsystems::Scored]) -> Vec<String> {
        ranked
            .iter()
            .filter(|scored| scored.def.set == SetName::Core)
            .take(3)
            .map(|scored| scored.def.id.clone())
            .collect()
    }

    fn is_token(def: &CardDef) -> bool {
        def.token || def.tags.contains(&Tag::Token)
    }

    mod n97_zephyrs_base {
        use super::*;

        #[test]
        fn r29_offers_exactly_the_scorer_s_top_3_and_nothing_else() {
            crate::register_all();
            let setup = json!({ "seed": "zephyrs-top3", "p1": { "hand": [ZEPHYRS] } });
            let mut s = scenario(setup.clone());
            s.play(ZEPHYRS, json!({}));

            let pending = open(s.state());
            assert_eq!(pending["kind"], "discover");
            assert_eq!(pending["playerId"], "p1");
            assert_eq!(pending["min"], 1);
            assert_eq!(pending["max"], 1);
            assert_eq!(pending["options"].as_array().map(Vec::len), Some(3));

            let top: Vec<String> = subsystems::top_three(&resolving(&setup), P1, &options(None))
                .iter()
                .map(|scored| scored.def.id.clone())
                .collect();
            assert_eq!(sorted(&s.prompt_modes()), sorted(&top));
        }

        #[test]
        fn r29_never_offers_zephyrs_itself_and_never_offers_a_token_s5_1() {
            let mut s = scenario(json!({ "seed": "zephyrs-self", "p1": { "hand": [ZEPHYRS] } }));
            s.play(ZEPHYRS, json!({}));

            let ids = s.prompt_modes();
            assert!(!ids.contains(&ZEPHYRS.to_string()));
            for id in &ids {
                let candidates = subsystems::candidate_defs();
                let def = candidates.iter().find(|candidate| &candidate.id == id);
                assert!(def.is_some());
                let def = def.expect("a candidate");
                assert!(!is_token(def));
                assert!(SHIPPED_SETS.contains(&def.set));
            }
        }

        #[test]
        fn s10_7_the_ranking_is_deterministic_the_same_board_offers_the_same_3_under_any_seed() {
            crate::register_all();
            let board = |seed: &str| -> Value {
                json!({
                    "seed": seed,
                    "p1": { "hand": [ZEPHYRS], "field": [BOARD] },
                    "p2": { "field": [BOARD], "health": 20 },
                })
            };
            let mut a = scenario(board("zephyrs-a"));
            let mut b = scenario(board("zephyrs-b"));
            a.play(ZEPHYRS, json!({}));
            b.play(ZEPHYRS, json!({}));

            assert_eq!(sorted(&a.prompt_modes()), sorted(&b.prompt_modes()));
        }

        #[test]
        fn s10_7_lethal_available_max_a_lethal_enabling_card_ranks_first_when_lethal_exists() {
            crate::register_all();
            // p1's 3/3 swings for 3; #45 adds 4 with Charge, so 3 + 4 ≥ p2's 7 health is lethal this turn.
            let setup = json!({
                "seed": "zephyrs-lethal",
                "p1": { "hand": [ZEPHYRS], "field": [BOARD] },
                "p2": { "health": 7 },
            });
            let mut s = scenario(setup.clone());
            s.play(ZEPHYRS, json!({}));

            let ranked = subsystems::rank(s.state(), P1, &options(None));
            assert_eq!(ranked.first().map(priority_of), Some(json!("lethal")));
            // Core's top card is #45 as lethal (R1446 lets other sets' lethal cards rank beside it).
            assert_eq!(core_top_three(&ranked).first().map(String::as_str), Some(CHARGER));
            let charger = ranked.iter().find(|scored| scored.def.id == CHARGER);
            assert_eq!(charger.map(priority_of), Some(json!("lethal")));
            let top = subsystems::top_three(&resolving(&setup), P1, &options(None));
            assert_eq!(top.first().map(priority_of), Some(json!("lethal")));
            let top: Vec<String> = top.iter().map(|scored| scored.def.id.clone()).collect();
            assert_eq!(sorted(&s.prompt_modes()), sorted(&top));
        }

        #[test]
        fn s8_5_the_pick_goes_to_the_caster_s_hand_not_radiant_on_the_base_face() {
            let mut s = scenario(json!({ "seed": "zephyrs-hand", "p1": { "hand": [ZEPHYRS] } }));
            s.play(ZEPHYRS, json!({}));
            let picked = s.prompt_modes().into_iter().next().unwrap_or_default();
            s.answer(json!(picked));

            assert!(s.state().pending.is_none());
            let held: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id == picked).collect();
            assert_eq!(held.len(), 1);
            assert!(!held[0].radiant);
            s.expect_events(json!(["cardPlayed", "promptOpened", "addedToHand"]));
        }

        #[test]
        fn s8_5_exile_this_the_spell_reaches_the_exile_pile_not_the_graveyard() {
            let mut s = scenario(json!({ "seed": "zephyrs-exile", "p1": { "hand": [ZEPHYRS] } }));
            s.play(ZEPHYRS, json!({}));
            let first = s.prompt_modes().into_iter().next().unwrap_or_default();
            s.answer(json!(first));

            s.expect_in_zone(ZEPHYRS, "exile");
            assert!(!s.pile(P1, "graveyard").iter().any(|card| card.def_id == ZEPHYRS));
            assert!(s.events().iter().any(|event| js(event)["type"] == "exiled"));
            assert!(s.state().counters.exiled >= 1);
        }

        #[test]
        fn s8_5_costs_1_it_is_castable_with_1_mana_and_not_with_none() {
            let mut broke = scenario(json!({ "seed": "zephyrs-free", "p1": { "hand": [ZEPHYRS], "mana": 0 } }));
            broke.expect_refused(|s| s.play(ZEPHYRS, json!({})));
            let mut s = scenario(json!({ "seed": "zephyrs-free", "p1": { "hand": [ZEPHYRS], "mana": 1 } }));
            s.play(ZEPHYRS, json!({}));
            s.expect_mana(P1, 0);
        }
    }

    mod n97_zephyrs_radiant {
        use super::*;

        #[test]
        fn s8_5_a_perfect_radiant_card_the_pick_arrives_radiant() {
            let mut s = scenario(json!({ "seed": "zephyrs-radiant", "p1": { "hand": [ZEPHYRS] } }));
            s.card_mut(ZEPHYRS).radiant = true;
            s.play(ZEPHYRS, json!({}));

            let picked = s.prompt_modes().into_iter().next().unwrap_or_default();
            s.answer(json!(picked));

            let held: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id == picked).collect();
            assert_eq!(held.len(), 1);
            assert!(held[0].radiant);
            s.expect_events(json!(["cardPlayed", "promptOpened", "addedToHand"]));
        }

        #[test]
        fn s5_2_the_radiant_face_ranks_the_radiant_faces_so_the_top_3_is_the_radiant_top_3() {
            crate::register_all();
            let setup = json!({
                "seed": "zephyrs-radiant-rank",
                "p1": { "hand": [ZEPHYRS], "field": [BOARD] },
                "p2": { "field": [BOARD], "health": 20 },
            });
            let mut s = scenario(setup.clone());
            s.card_mut(ZEPHYRS).radiant = true;
            s.play(ZEPHYRS, json!({}));

            let top: Vec<String> = subsystems::top_three(&resolving(&setup), P1, &options(Some(true)))
                .iter()
                .map(|scored| scored.def.id.clone())
                .collect();
            assert_eq!(sorted(&s.prompt_modes()), sorted(&top));
        }

        #[test]
        fn s8_5_exile_this_is_kept_the_radiant_cell_restates_only_which_card_is_discovered() {
            let mut s = scenario(json!({ "seed": "zephyrs-radiant-exile", "p1": { "hand": [ZEPHYRS] } }));
            s.card_mut(ZEPHYRS).radiant = true;
            s.play(ZEPHYRS, json!({}));
            let first = s.prompt_modes().into_iter().next().unwrap_or_default();
            s.answer(json!(first));

            s.expect_in_zone(ZEPHYRS, "exile");
        }
    }


    /// Core cards that heal their own hero (#19 and #93 allowed too, for a looser scorer).
    const HEALERS: &[&str] = &[
        "core-005", "core-024", "core-047", "core-053", "core-056", "core-074", "core-095", "core-019", "core-093",
    ];

    /// Core cards that remove a whole enemy board by text (#87, #16, #55 allowed too; Lava Golem's
    /// Tribute 3 may take enemy units, R101, so it is paid with the 7/7s).
    const CLEARERS: &[&str] = &["core-017", "core-043", "core-088", "core-100", "core-087", "core-016", "core-055"];

    /// Core cards that deal 3 or more to the enemy hero from the 3 mana left after #97.
    const LETHAL_AT_3: &[&str] = &["core-024", "core-035", "core-044", "core-045", "core-068", "core-074"];

    fn outside(offered: &[String], allowed: &[&str]) -> Vec<String> {
        offered
            .iter()
            .filter(|id| !allowed.contains(&id.as_str()))
            .cloned()
            .collect()
    }

    /// Plays #97 and checks its offer: the top three, each ranked at one of `priorities` (§10.7, R1446).
    fn offers_rank_at(setup: &Value, priorities: &[&str]) {
        let top = subsystems::top_three(&resolving(setup), P1, &options(None));
        for scored in &top {
            let priority = priority_of(scored);
            assert!(
                priorities.contains(&priority.as_str().unwrap_or_default()),
                "{} is offered at {priority}",
                scored.def.id
            );
        }
        let top: Vec<String> = top.iter().map(|scored| scored.def.id.clone()).collect();
        let mut s = scenario(setup.clone());
        s.play(ZEPHYRS, json!({}));
        assert_eq!(sorted(&s.prompt_modes()), sorted(&top));
        let distinct: IndexSet<&String> = top.iter().collect();
        assert_eq!(distinct.len(), OFFERED as usize);
    }

    mod n97_zephyrs_s10_7_s_dry_run_reads_what_a_card_s_text_does {
        use super::*;

        #[test]
        fn s10_7_hero_below_10_and_card_heals_high_at_5_health_the_three_best_core_cards_heal() {
            crate::register_all();
            // Nothing is lethal and no enemy board, so the heal criterion is the highest that applies.
            let setup = json!({
                "seed": "r5-zephyrs-heal",
                "p1": { "hand": [ZEPHYRS, MENACE_FILLER], "health": 5 },
            });
            let core = core_top_three(&subsystems::rank(&resolving(&setup), P1, &options(None)));
            assert_eq!(core.len(), 3);
            assert_eq!(outside(&core, HEALERS), Vec::<String>::new(), "Core cards that do not heal");
            offers_rank_at(&setup, &["lethal", "clear", "heal"]);
        }

        #[test]
        fn s10_7_can_clear_the_enemy_board_high_facing_three_7_7s_the_three_best_core_cards_clear_the_board() {
            crate::register_all();
            // Three #25 7/7s (Armor 7): no Core unit answers one alone; the (4) clearers are affordable.
            let setup = json!({
                "seed": "r5-zephyrs-clear",
                "p1": { "hand": [ZEPHYRS, MENACE_FILLER], "mana": 5 },
                "p2": { "field": ["core-025", "core-025", "core-025"] },
            });
            let core = core_top_three(&subsystems::rank(&resolving(&setup), P1, &options(None)));
            assert_eq!(core.len(), 3);
            assert_eq!(outside(&core, CLEARERS), Vec::<String>::new(), "Core cards that do not clear the board");
            offers_rank_at(&setup, &["lethal", "clear"]);
        }

        /// R2511001: a Legacy card is its own card, so the offer is the ranking's top three as it
        /// stands: Core #43 and TG #51 Legacy score alike and neither passes the other over.
        #[test]
        fn r2511001_the_offer_is_the_ranking_s_top_three_a_core_card_and_its_legacy_card_both() {
            crate::register_all();
            let setup = json!({
                "seed": "r5-zephyrs-clear",
                "p1": { "hand": [ZEPHYRS, MENACE_FILLER], "mana": 5 },
                "p2": { "field": ["core-025", "core-025", "core-025"] },
            });
            let state = resolving(&setup);
            let ranked = subsystems::rank(&state, P1, &options(None));
            let first: Vec<String> = ranked
                .iter()
                .take(OFFERED as usize)
                .map(|scored| scored.def.id.clone())
                .collect();
            let top: Vec<String> = subsystems::top_three(&state, P1, &options(None))
                .iter()
                .map(|scored| scored.def.id.clone())
                .collect();
            assert_eq!(top, first);
            let score = |id: &str| {
                ranked
                    .iter()
                    .find(|scored| scored.def.id == id)
                    .map(priority_of)
            };
            assert_eq!(score("traininggrounds-051"), score("core-043"));
            assert_eq!(score("core-043"), Some(json!("clear")));
        }

        #[test]
        fn s10_7_lethal_available_max_with_the_enemy_hero_at_3_the_three_best_core_cards_deal_the_last_3() {
            crate::register_all();
            // p1 has 3 mana and p2 no board, so any card putting 3 damage on the hero is lethal.
            let setup = json!({
                "seed": "r5-zephyrs-lethal",
                "p1": { "hand": [ZEPHYRS, MENACE_FILLER] },
                "p2": { "health": 3 },
            });
            let core = core_top_three(&subsystems::rank(&resolving(&setup), P1, &options(None)));
            assert_eq!(core.len(), 3);
            assert_eq!(outside(&core, LETHAL_AT_3), Vec::<String>::new(), "Core cards that are not lethal");
            offers_rank_at(&setup, &["lethal"]);
        }
    }

    const VANILLA: &str = "core-008";
    const LIBRARY: [&str; 6] = [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA];
    const SEVEN_SEVEN: &str = "core-025";
    const D_FENDER: &str = "core-001";

    fn must_have<T>(value: Option<T>, what: &str) -> T {
        value.unwrap_or_else(|| panic!("setup: {what} is missing"))
    }

    fn offered_defs(g: &Scenario) -> Vec<String> {
        sorted(&g.prompt_modes())
    }

    fn scored_on(g: &Scenario, def_id: &str) -> subsystems::Scored {
        must_have(
            subsystems::rank(g.state(), P1, &options(None))
                .into_iter()
                .find(|entry| entry.def.id == def_id),
            &format!("{def_id}'s score"),
        )
    }

    mod n97_zephyrs_r222_the_dry_run_reads_only_what_its_player_may_read {
        use super::*;

        #[test]
        fn r222_the_cards_n97_offers_do_not_depend_on_which_face_down_trap_the_opponent_holds_s9_1_s10_8_r33() {
            crate::register_all();
            // Two games p1 cannot tell apart: p2's trap is a My Pawn in one, a Sheepish in the other.
            // Played on the real state, the Sheepish turns the Cries' targets into Sheep: the offers name the trap.
            let offers_with = |trap: &str| -> Vec<String> {
                let mut g = scenario(json!({
                    "seed": "zephyrs-hidden-trap",
                    "p1": { "hand": [ZEPHYRS, VANILLA], "library": LIBRARY },
                    "p2": {
                        "hand": [VANILLA],
                        "field": [{ "def": SEVEN_SEVEN, "lane": 3 }],
                        "backrow": [{ "def": trap, "lane": 2, "faceUp": false }],
                        "library": LIBRARY,
                    },
                }));
                g.play(ZEPHYRS, json!({}));
                offered_defs(&g)
            };

            assert_eq!(offers_with("core-041"), offers_with("core-096"));
        }

        #[test]
        fn r222_the_cards_n97_offers_do_not_depend_on_the_order_of_the_viewer_s_own_library_s3_s9_1() {
            crate::register_all();
            // p1 at 5 health makes a heal the priority; two #27 Jelly Beans on top make the dry run's
            // draw cast them and p1 lose 10.
            let offers_with = |library: &[&str]| -> Vec<String> {
                let mut g = scenario(json!({
                    "seed": "zephyrs-library-order",
                    "p1": { "hand": [ZEPHYRS, VANILLA], "library": library, "health": 5 },
                    "p2": { "hand": [VANILLA], "library": LIBRARY },
                }));
                g.play(ZEPHYRS, json!({}));
                offered_defs(&g)
            };

            let beans_below = offers_with(&[VANILLA, VANILLA, "core-027", "core-027", VANILLA, VANILLA]);
            let beans_on_top = offers_with(&["core-027", "core-027", VANILLA, VANILLA, VANILLA, VANILLA]);
            assert_eq!(beans_on_top, beans_below);
        }
    }

    mod n97_zephyrs_s10_7_lethal_available_and_can_clear_the_enemy_board_as_the_board_has_them {
        use super::*;

        #[test]
        fn s10_7_a_charge_unit_s_swing_is_read_through_the_viewer_s_auras_both_ways_s10_4_layer_5() {
            crate::register_all();
            // #45's printed 4/3 swings for 5 under #14 Jlockeed's Weapons and 2 under #65.1 Spikey Pillow;
            // the scorer reads the printed 4 both times.
            let under_weapons = scenario(json!({
                "seed": "zephyrs-weapons",
                "p1": { "hand": [ZEPHYRS, VANILLA], "backrow": ["core-014"], "library": LIBRARY },
                "p2": { "hand": [VANILLA], "health": 5, "library": LIBRARY },
            }));
            let under_pillow = scenario(json!({
                "seed": "zephyrs-pillow",
                "p1": { "hand": [ZEPHYRS, VANILLA], "field": [{ "def": "core-065-1", "lane": 1 }], "library": LIBRARY },
                "p2": { "hand": [VANILLA], "health": 4, "library": LIBRARY },
            }));

            assert_eq!(priority_of(&scored_on(&under_weapons, "core-045")), json!("lethal"));
            assert_ne!(priority_of(&scored_on(&under_pillow, "core-045")), json!("lethal"));

            let ranked = subsystems::rank(under_weapons.state(), P1, &options(None));
            assert!(core_top_three(&ranked).contains(&"core-045".to_string()));
        }

        #[test]
        fn s10_7_the_dry_run_reaches_the_lone_enemy_unit_however_many_permanents_the_viewer_has() {
            crate::register_all();
            // #34 exiles one permanent; with nine of p1's own ahead among the targets, the dry run's
            // eight plays never aim at p2's unit.
            let g = scenario(json!({
                "seed": "zephyrs-crowded",
                "p1": {
                    "hand": [ZEPHYRS, VANILLA],
                    "field": [D_FENDER, D_FENDER, D_FENDER, D_FENDER, D_FENDER],
                    "backrow": ["core-006", "core-006", "core-006", "core-006"],
                    "library": LIBRARY,
                },
                "p2": { "hand": [VANILLA], "field": [{ "def": SEVEN_SEVEN, "lane": 5 }], "library": LIBRARY },
            }));

            assert_eq!(priority_of(&scored_on(&g, "core-034")), json!("clear"));
        }

        #[test]
        fn s10_7_the_dry_run_sees_a_radiant_n55_lava_golem_clear_the_enemy_board_by_tributing_the_enemy_s_units_s8_n55_r101() {
            crate::register_all();
            // Lava Golem paid with p2's three 7/7s: the Radiant face leaves p2 no board.
            let g = scenario(json!({
                "seed": "zephyrs-golem",
                "p1": { "hand": [ZEPHYRS, VANILLA], "field": [D_FENDER, D_FENDER, D_FENDER], "library": LIBRARY },
                "p2": { "hand": [VANILLA], "field": [SEVEN_SEVEN, SEVEN_SEVEN, SEVEN_SEVEN], "library": LIBRARY },
            }));

            let radiant_golem = subsystems::rank(g.state(), P1, &options(Some(true)))
                .into_iter()
                .find(|entry| entry.def.id == "core-055");
            assert_eq!(radiant_golem.as_ref().map(priority_of), Some(json!("clear")));
        }

        #[test]
        fn r360_the_dry_run_sees_the_base_lava_golem_clear_nothing_paid_with_the_enemy_s_units_it_is_summoned_for_them() {
            let g = scenario(json!({
                "seed": "zephyrs-golem",
                "p1": { "hand": [ZEPHYRS, VANILLA], "field": [D_FENDER, D_FENDER, D_FENDER], "library": LIBRARY },
                "p2": { "hand": [VANILLA], "field": [SEVEN_SEVEN, SEVEN_SEVEN, SEVEN_SEVEN], "library": LIBRARY },
            }));

            assert_ne!(priority_of(&scored_on(&g, "core-055")), json!("clear"));
        }
    }

    mod n97_zephyrs_r1446_every_set_that_ships {
        use super::*;

        #[test]
        fn r1446_the_pool_is_every_non_token_card_of_every_set_that_ships_zealotism_included() {
            crate::register_all();
            let mut pool: Vec<String> = subsystems::candidate_defs().iter().map(|def| def.id.clone()).collect();
            pool.sort();
            let mut expected: Vec<String> = crate::CATALOG
                .values()
                .filter(|def| !is_token(def) && !jackioh_engine::catalog::made_by_a_rule(def) && SHIPPED_SETS.contains(&def.set) && def.id != ZEPHYRS)
                .map(|def| def.id.clone())
                .collect();
            expected.sort();
            assert_eq!(pool, expected);
            assert!(pool.contains(&"classicplus-027".to_string()));
            assert!(!pool.contains(&ZEPHYRS.to_string()));
            for set in SHIPPED_SETS {
                assert!(
                    subsystems::candidate_defs().iter().any(|def| def.set == set),
                    "{set} is in the pool"
                );
            }
        }

        #[test]
        fn r1446_every_candidate_scores_on_both_faces_without_a_panic() {
            crate::register_all();
            let _preview = preview_every_set();
            let plain = json!({
                "seed": "zephyrs-every-candidate",
                "p1": { "hand": [ZEPHYRS, VANILLA], "library": LIBRARY },
                "p2": { "hand": [VANILLA], "library": LIBRARY },
            });
            let pressed = json!({
                "seed": "zephyrs-every-candidate-pressed",
                "p1": { "hand": [ZEPHYRS, VANILLA], "health": 5, "library": LIBRARY },
                "p2": { "hand": [VANILLA], "health": 3, "field": [SEVEN_SEVEN], "library": LIBRARY },
            });
            let candidates = subsystems::candidate_defs().len();
            for setup in [&plain, &pressed] {
                let state = resolving(setup);
                for radiant in [false, true] {
                    assert_eq!(subsystems::rank(&state, P1, &options(Some(radiant))).len(), candidates);
                }
            }
        }
    }
}
