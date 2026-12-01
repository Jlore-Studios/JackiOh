//! M #78 Occidentless Mandate (SPEC §8.8 row 78, §6.3, R4154103, R59, R46, R11, R13, R940, R1424, R1176000, R1142, R767000).
//! `destroy_all` over every non-CN permanent of both sides (the Radiant face's: its opponent's), both
//! rows, face-down included, all marked at once and collected in one state check (R59), so every Death
//! fires once the board has gone (§6.3); Indestructible keeps its place (R46). A unit token ceases to
//! exist (R11); a card dormant under a Stack is not on the field (R13); a Unit immune to Spells is spared
//! (B5 E35, MD-B1, R940). "non-CN" lacks a tribal tag, and a card in Chinese has it (R1424, R1176000).
//! Kept for replays (R767000): `script_v0_6_6h` exiled (`exile_all`: ignores Indestructible, no Death);
//! `script_v0_6_5b` also added a random CN card per caster's permanent exiled, counted with the exile's
//! scope (R1142, C+ #12.6).

use jackioh_engine::effects::add_random_from_catalog;
use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-078";

fn non_cn_permanents(side: &str) -> BoardScope {
    json_as(json!({ "side": side, "rows": ["units", "backrow"], "notTags": ["CN"] }))
}

fn mandate(side: &'static str) -> Script {
    Script {
        cry: Some(hook(move |_ctx| vec![destroy_all(non_cn_permanents(side))])),
        ..Script::default()
    }
}

fn mandate_v0_6_6h(side: &'static str) -> Script {
    Script {
        cry: Some(hook(move |_ctx| vec![exile_all(non_cn_permanents(side))])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: mandate("any"),
        radiant: mandate("enemy"),
    }
}

/// R767000: v0.6.5b through v0.6.6h exiled where it now destroys; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_6_6h() -> CardScripts {
    CardScripts {
        base: mandate_v0_6_6h("any"),
        radiant: mandate_v0_6_6h("enemy"),
    }
}

/// R767000: v0.6.5b and before exiled both sides and added a random CN card per caster's permanent
/// exiled; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_6_5b() -> CardScripts {
    CardScripts {
        base: mandate_v0_6_5b(false),
        radiant: mandate_v0_6_5b(true),
    }
}

fn mandate_v0_6_5b(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let scope = non_cn_permanents("any");
            // R1142: counted before the exile, by the controller as it stands now (MD-B1, R940: an immune card is in neither).
            let yours = cards_in_scope_aimed(&*ctx, &scope, TargetAim::Harm)
                .iter()
                .filter(|card| card.controller == ctx.controller)
                .count() as i32;
            let mut effects = vec![exile_all(scope)];
            if yours > 0 {
                let mut add = json!({ "query": { "tags": ["CN"] }, "count": yours });
                if radiant {
                    add["radiant"] = json!(true);
                    add["costMod"] = json!(-param(&*ctx, "discount"));
                }
                effects.push(add_random_from_catalog(json_as(add)));
            }
            effects
        })),
        ..Script::default()
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_v0_6_5b, script_v0_6_6h};
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const VANILLA: &str = "core-008"; // Mr. Vanilla: Human
    const WALL: &str = "classic-041"; // State of the Game: Indestructible
    const SHEEPISH: &str = "core-041"; // Sheepish: a Trap, set face-down
    const BAT: &str = "classicplus-004"; // Juhan Biggest Bat: a CN Unit.
    const TATCHES: &str = "meditative-087"; // Tatches the Totem: CN among its five tribes
    const RUSH_TOKEN: &str = "core-t-rush";
    const BIG_FELINOR: &str = "core-043";
    const FIENDER: &str = "core-092"; // Felinor Fiender: Stack: played onto a pile, the cards beneath it are dormant
    const TOP_LOSER: &str = "classicplus-019-1"; // Top Loser: Radiant: Immune to Spells.
    const FILLER: &str = "core-016";

    fn decreed(seed: &str, radiant: bool, mine: Value, theirs: Value) -> Scenario {
        crate::scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": [FILLER, FILLER], "field": mine },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER], "field": theirs },
        }))
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        crate::hand_and_summoned_tatches(s, P1).into_iter().skip(1).collect()
    }

    fn on_field(s: &Scenario, player: PlayerId) -> Vec<String> {
        let mut out = Vec::new();
        for lane in 1..=5 {
            // Under the kept script a Tatches the Cry added summons itself after the exile; counted among the cards added.
            if let Some(unit) = s.unit(player, lane).filter(|unit| unit.def_id != TATCHES) {
                out.push(unit.def_id);
            }
            if let Some(card) = s.backrow(player, lane) {
                out.push(card.def_id);
            }
        }
        out
    }

    /// R767000: `run` under the kept v0.6.5b script, with the `discount` declared then (2, tuned on the Radiant face).
    fn kept<T>(run: impl FnOnce() -> T) -> T {
        crate::under_kept_as(
            ID,
            script_v0_6_5b(),
            |def| {
                def.params = serde_json::from_value(json!([
                    { "key": "discount", "base": 2, "radiant": 2, "better": "up", "step": 1, "min": 1, "tunedOn": "radiant" }
                ]))
                .expect("the v0.6.5b params");
            },
            run,
        )
    }

    mod m78_occidentless_mandate {
        use super::*;

        mod base {
            use super::*;

            /// R4154103: every non-CN permanent of both sides is destroyed, face-down too; an Indestructible one stands.
            #[test]
            fn r4154103_destroys_every_non_cn_permanent_face_down_too_and_an_indestructible_one_stands() {
                let mut s = decreed(
                    "mandate-sweep",
                    false,
                    json!([VANILLA, BAT]),
                    json!([WALL, { "def": SHEEPISH, "row": "backrow" }]),
                );
                let wall = s.unit(P2, 1).expect("the wall");
                let trap = s.backrow(P2, 1).expect("the trap");
                let vanilla = s.unit(P1, 1).expect("p1's Vanilla");
                s.play(ID, json!({}));
                assert_eq!(on_field(&s, P1), vec![BAT.to_string()]);
                assert_eq!(on_field(&s, P2), vec![WALL.to_string()]);
                s.expect_in_zone(&wall, "field");
                s.expect_in_zone(&trap, "graveyard");
                s.expect_in_zone(&vanilla, "graveyard");
                assert!(s.events().iter().any(|event| event.event_type() == GameEventType::Destroyed));
                assert!(s.pile(P1, "exile").is_empty() && s.pile(P2, "exile").is_empty(), "nothing exiled");
            }

            #[test]
            fn it_adds_no_card_to_your_hand() {
                let mut s = decreed("mandate-no-cards", false, json!([VANILLA, VANILLA, RUSH_TOKEN]), json!([VANILLA]));
                let hand = s.hand(P1).len();
                let cursor = s.state().rng_cursor;
                s.play(ID, json!({}));
                assert!(on_field(&s, P1).is_empty());
                assert!(on_field(&s, P2).is_empty());
                assert_eq!(s.hand(P1).len(), hand - 1, "only the Mandate left the hand");
                assert!(added(&s).is_empty());
                assert_eq!(s.state().rng_cursor, cursor);
            }

            #[test]
            fn r1176000_spares_a_translated_permanent() {
                // A Chinese Vanilla is CN (R1176000), so spared on either side; p1's English one is destroyed.
                let mut s = decreed("mandate-translated", false, json!([VANILLA, VANILLA]), json!([VANILLA]));
                let translated = s.unit(P1, 1).expect("p1's Vanilla").id;
                let enemy = s.unit(P2, 1).expect("p2's Vanilla").id;
                let english = s.unit(P1, 2).expect("p1's other Vanilla");
                s.card_mut(&translated).chinese = Some(true);
                s.card_mut(&enemy).chinese = Some(true);
                s.play(ID, json!({}));
                assert_eq!(s.unit(P1, 1).expect("the translated Vanilla stands").id, translated);
                assert_eq!(s.unit(P2, 1).expect("the enemy's translated Vanilla stands").id, enemy);
                s.expect_in_zone(&english, "graveyard");
            }

            #[test]
            fn r940_a_unit_immune_to_spells_is_spared() {
                let mut s = decreed(
                    "mandate-immune",
                    false,
                    json!([{ "def": TOP_LOSER, "radiant": true }, VANILLA]),
                    json!([]),
                );
                let immune = s.unit(P1, 1).expect("the immune unit");
                s.play(ID, json!({}));
                assert_eq!(s.unit(P1, 1).map(|unit| unit.id), Some(immune.id));
                assert!(s.unit(P1, 2).is_none(), "the Vanilla is destroyed");
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn r4154103_radiant_destroys_every_enemy_non_cn_permanent_and_spares_yours() {
                let mut s = decreed(
                    "mandate-radiant",
                    true,
                    json!([VANILLA, { "def": SHEEPISH, "row": "backrow" }]),
                    json!([WALL, BAT, { "def": SHEEPISH, "row": "backrow" }]),
                );
                let wall = s.unit(P2, 1).expect("the wall");
                let trap = s.backrow(P2, 1).expect("their trap");
                let hand = s.hand(P1).len();
                s.play(ID, json!({}));
                assert_eq!(on_field(&s, P1), vec![VANILLA.to_string(), SHEEPISH.to_string()]);
                assert_eq!(on_field(&s, P2), vec![WALL.to_string(), BAT.to_string()]);
                s.expect_in_zone(&wall, "field");
                s.expect_in_zone(&trap, "graveyard");
                assert_eq!(s.hand(P1).len(), hand - 1);
                assert!(added(&s).is_empty());
            }
        }

        mod kept_for_v0_6_6h {
            use super::*;

            #[test]
            fn r767000_v0_6_6h_exiles_every_non_cn_permanent_face_down_and_indestructible_too() {
                crate::under_kept(ID, script_v0_6_6h(), || {
                    let mut s = decreed(
                        "mandate-sweep",
                        false,
                        json!([VANILLA, BAT]),
                        json!([WALL, { "def": SHEEPISH, "row": "backrow" }]),
                    );
                    let wall = s.unit(P2, 1).expect("the wall");
                    let trap = s.backrow(P2, 1).expect("the trap");
                    s.play(ID, json!({}));
                    assert_eq!(on_field(&s, P1), vec![BAT.to_string()]);
                    assert!(on_field(&s, P2).is_empty());
                    s.expect_in_zone(&wall, "exile");
                    s.expect_in_zone(&trap, "exile");
                    assert!(!s.events().iter().any(|event| event.event_type() == GameEventType::Destroyed));
                });
            }

            #[test]
            fn r767000_v0_6_6h_it_adds_no_card_to_your_hand() {
                crate::under_kept(ID, script_v0_6_6h(), || {
                    let mut s = decreed("mandate-no-cards", false, json!([VANILLA, VANILLA, RUSH_TOKEN]), json!([VANILLA]));
                    let hand = s.hand(P1).len();
                    let cursor = s.state().rng_cursor;
                    s.play(ID, json!({}));
                    assert!(on_field(&s, P1).is_empty());
                    assert!(on_field(&s, P2).is_empty());
                    assert_eq!(s.hand(P1).len(), hand - 1, "only the Mandate left the hand");
                    assert!(added(&s).is_empty());
                    assert_eq!(s.state().rng_cursor, cursor);
                });
            }

            #[test]
            fn r767000_v0_6_6h_spares_a_translated_permanent() {
                crate::under_kept(ID, script_v0_6_6h(), || {
                    // A Chinese Vanilla is CN (R1176000), so spared on either side; p1's English one is exiled.
                    let mut s = decreed("mandate-translated", false, json!([VANILLA, VANILLA]), json!([VANILLA]));
                    let translated = s.unit(P1, 1).expect("p1's Vanilla").id;
                    let enemy = s.unit(P2, 1).expect("p2's Vanilla").id;
                    let english = s.unit(P1, 2).expect("p1's other Vanilla");
                    s.card_mut(&translated).chinese = Some(true);
                    s.card_mut(&enemy).chinese = Some(true);
                    s.play(ID, json!({}));
                    assert_eq!(s.unit(P1, 1).expect("the translated Vanilla stands").id, translated);
                    assert_eq!(s.unit(P2, 1).expect("the enemy's translated Vanilla stands").id, enemy);
                    s.expect_in_zone(&english, "exile");
                });
            }

            #[test]
            fn r767000_v0_6_6h_a_dormant_stack_card_is_spared() {
                crate::under_kept(ID, script_v0_6_6h(), || {
                    let mut s = decreed(
                        "mandate-stack",
                        false,
                        json!([BIG_FELINOR, { "def": FIENDER, "stack": true }]),
                        json!([]),
                    );
                    let fiender = s.unit(P1, 1).expect("the top of the pile");
                    assert_eq!(fiender.def_id, FIENDER);
                    s.play(ID, json!({}));
                    s.expect_in_zone(&fiender, "exile");
                    // The dormant Big Felinor was not on the field (R13): it resumes.
                    assert_eq!(s.unit(P1, 1).map(|unit| unit.def_id), Some(BIG_FELINOR.to_string()));
                });
            }

            #[test]
            fn r767000_v0_6_6h_a_unit_immune_to_spells_is_spared() {
                crate::under_kept(ID, script_v0_6_6h(), || {
                    let mut s = decreed(
                        "mandate-immune",
                        false,
                        json!([{ "def": TOP_LOSER, "radiant": true }, VANILLA]),
                        json!([]),
                    );
                    let immune = s.unit(P1, 1).expect("the immune unit");
                    s.play(ID, json!({}));
                    assert_eq!(s.unit(P1, 1).map(|unit| unit.id), Some(immune.id));
                    assert!(s.unit(P1, 2).is_none(), "the Vanilla is exiled");
                });
            }

            #[test]
            fn r767000_v0_6_6h_radiant_exiles_every_enemy_non_cn_permanent_and_spares_yours() {
                crate::under_kept(ID, script_v0_6_6h(), || {
                    let mut s = decreed(
                        "mandate-radiant",
                        true,
                        json!([VANILLA, { "def": SHEEPISH, "row": "backrow" }]),
                        json!([WALL, BAT, { "def": SHEEPISH, "row": "backrow" }]),
                    );
                    let wall = s.unit(P2, 1).expect("the wall");
                    let trap = s.backrow(P2, 1).expect("their trap");
                    let hand = s.hand(P1).len();
                    s.play(ID, json!({}));
                    assert_eq!(on_field(&s, P1), vec![VANILLA.to_string(), SHEEPISH.to_string()]);
                    assert_eq!(on_field(&s, P2), vec![BAT.to_string()]);
                    s.expect_in_zone(&wall, "exile");
                    s.expect_in_zone(&trap, "exile");
                    assert_eq!(s.hand(P1).len(), hand - 1);
                    assert!(added(&s).is_empty());
                });
            }
        }

        /// R767000: through v0.6.5b both faces exiled both sides and added a random CN card per caster's permanent exiled.
        mod kept_for_v0_6_5b {
            use super::*;

            #[test]
            fn r767000_r1142_one_cn_card_per_permanent_of_yours() {
                kept(|| {
                    let mut s = decreed(
                        "mandate-count",
                        false,
                        json!([VANILLA, VANILLA, BAT]),
                        json!([VANILLA, WALL, { "def": SHEEPISH, "row": "backrow" }]),
                    );
                    s.play(ID, json!({}));
                    let added = added(&s);
                    assert_eq!(added.len(), 2);
                    for card in &added {
                        let def = crate::card_def(&card.def_id);
                        assert!(def.tags.contains(&Tag::Cn), "{}", card.def_id);
                        assert!(!def.token);
                        assert_ne!(card.def_id, ID);
                        assert!(!card.radiant);
                        assert_eq!(card.cost_mod, 0);
                    }
                });
            }

            #[test]
            fn r767000_r1142_never_itself_though_its_set_ships() {
                kept(|| {
                    for n in 0..6 {
                        let mut s =
                            decreed(&format!("mandate-pool-{n}"), false, json!([VANILLA, VANILLA, VANILLA]), json!([]));
                        s.play(ID, json!({}));
                        let added = added(&s);
                        assert_eq!(added.len(), 3);
                        assert!(added.iter().all(|card| card.def_id != ID));
                    }
                });
            }

            #[test]
            fn r767000_r1142_a_unit_token_counts() {
                kept(|| {
                    let mut s = decreed("mandate-token", false, json!([RUSH_TOKEN]), json!([]));
                    let token = s.unit(P1, 1).expect("the token");
                    s.play(ID, json!({}));
                    s.expect_in_zone(&token, "gone");
                    assert_eq!(added(&s).len(), 1);
                });
            }

            #[test]
            fn r767000_r1142_a_dormant_stack_card_is_spared_and_uncounted() {
                kept(|| {
                    let mut s = decreed(
                        "mandate-stack",
                        false,
                        json!([BIG_FELINOR, { "def": FIENDER, "stack": true }]),
                        json!([]),
                    );
                    s.play(ID, json!({}));
                    assert_eq!(added(&s).len(), 1);
                });
            }

            #[test]
            fn r767000_r1142_counts_by_controller() {
                kept(|| {
                    let mut s = decreed("mandate-control", false, json!([VANILLA]), json!([VANILLA]));
                    // p1's Unit is p2's card that p1 controls (a steal, R12); p2's is p1's card p2 controls.
                    let stolen = s.unit(P1, 1).expect("p1's unit").id;
                    let lent = s.unit(P2, 1).expect("p2's unit").id;
                    find_instance_mut(s.state_mut(), &stolen).expect("the stolen unit").owner = P2;
                    find_instance_mut(s.state_mut(), &lent).expect("the lent unit").owner = P1;
                    s.play(ID, json!({}));
                    assert_eq!(added(&s).len(), 1);
                });
            }

            #[test]
            fn r767000_r1142_a_unit_immune_to_spells_is_neither_exiled_nor_counted() {
                kept(|| {
                    let mut s = decreed(
                        "mandate-immune",
                        false,
                        json!([{ "def": TOP_LOSER, "radiant": true }, VANILLA]),
                        json!([]),
                    );
                    let immune = s.unit(P1, 1).expect("the immune unit");
                    s.play(ID, json!({}));
                    assert_eq!(s.unit(P1, 1).map(|unit| unit.id), Some(immune.id));
                    assert_eq!(added(&s).len(), 1);
                });
            }

            #[test]
            fn r767000_r1176000_a_translated_permanent_is_not_counted() {
                kept(|| {
                    let mut s = decreed("mandate-translated", false, json!([VANILLA, VANILLA]), json!([VANILLA]));
                    let translated = s.unit(P1, 1).expect("p1's Vanilla").id;
                    s.card_mut(&translated).chinese = Some(true);
                    s.play(ID, json!({}));
                    assert_eq!(added(&s).len(), 1, "one card for the one English Vanilla of p1's");
                });
            }

            #[test]
            fn r767000_s2_4_the_hand_cap_burns_the_overflow() {
                kept(|| {
                    let mut s = decreed("mandate-burn", false, json!([VANILLA, VANILLA, VANILLA]), json!([]));
                    for _ in 0..8 {
                        let filler = new_instance(s.state_mut(), FILLER, P1, Zone::Hand { player: P1 });
                        s.state_mut().players[P1].hand.push(filler);
                    }
                    s.play(ID, json!({}));
                    assert_eq!(s.hand(P1).len() as i32, HAND_CAP);
                    let burned = s.events().iter().filter(|event| event.event_type() == GameEventType::Burned).count();
                    assert_eq!(burned, 2);
                });
            }

            #[test]
            fn r767000_radiant_discounted_radiant_cn_cards_and_both_sides_exiled() {
                kept(|| {
                    let mut s = decreed("mandate-radiant", true, json!([VANILLA, VANILLA]), json!([VANILLA]));
                    s.play(ID, json!({}));
                    assert!(on_field(&s, P1).is_empty());
                    assert!(on_field(&s, P2).is_empty());
                    let added = added(&s);
                    assert_eq!(added.len(), 2);
                    for card in &added {
                        assert!(card.radiant);
                        assert_eq!(card.cost_mod, -2);
                        assert!(crate::card_def(&card.def_id).tags.contains(&Tag::Cn));
                    }
                });
            }
        }
    }
}
