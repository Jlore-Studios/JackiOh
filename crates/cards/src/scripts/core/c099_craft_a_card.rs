//! #99 Craft a Card (SPEC §8.5, §6.3 Fuse and Discover, §10.6, §8, R77, R275, R380, R4, R23, R60, R86, R102, R113).
//! THE CHAIN (§10.6): each Discover is a `PendingChoice` whose `resume` names the next step in the
//! card's own `resume` table (`prompts::hook_for`): no callback or closure in state (§9.3). The picks
//! ride in `data`; `resume_self` merges it onward. FUSE (R77, `subsystems/fuse.rs`): cost 0 is on the
//! instance (`CRAFTED_CARD_COST`), not the def.
//! OVERLOAD: from #8341 to #9280 `overload` was paid as `next_turn_mana` when the Cry opens the chain, as VG #207
//! pays it (R5382004); `script_before_9280` keeps it (R767000).

use jackioh_engine::play_choices::overload_waived_on;

use jackioh_engine::effects::{chosen_options, discover_from_catalog, fuse_cards};
use jackioh_engine::prelude::*;

pub const ID: &str = "core-099";

const FIRST: &str = "first";
const SECOND: &str = "second";
const THIRD: &str = "third";

const PICKS: &str = "picks";

/// §6.3 Discover: 1 of 3 Units. A plain `type` filter drops tokens (§5.1); each Discover is an
/// independent draw over the same pool, so a Unit can be offered twice (R60).
fn discover_unit(step: &'static str, picks: &[String]) -> Effect {
    discover_from_catalog(json_as(json!({
        "step": step,
        "query": { "type": "Unit" },
        "prompt": "Discover a Unit",
        "data": { PICKS: picks },
    })))
}

fn picks_of(ctx: &EffectContext<'_>) -> Vec<String> {
    let Some(Value::Array(stored)) = ctx.data.get(PICKS) else {
        return vec![];
    };
    stored
        .iter()
        .filter_map(|entry| entry.as_str().map(str::to_string))
        .collect()
}

fn with_answer(ctx: &EffectContext<'_>) -> Vec<String> {
    let picked = chosen_options(ctx).into_iter().next();
    let mut picks = picks_of(ctx);
    match picked {
        None => picks,
        Some(picked) => {
            picks.push(picked);
            picks
        }
    }
}

/// R77: no target on the field, and a fresh non-Radiant hand card with `costOverride` 0. Fewer than
/// `FUSE_MIN_INGREDIENTS` is not a fusion, so a chain that lost an answer fizzles (§8 Conventions).
fn craft(picks: &[String]) -> Vec<Effect> {
    if picks.len() < subsystems::FUSE_MIN_INGREDIENTS {
        return vec![];
    }
    // No target: R77 takes the ingredients' shared type ("Unit"), "your hand" is the caster's (§8.5).
    // `fuse_cards` takes catalog ids, so no state is mutated here; each pick is an ingredient in no
    // pile (R86) and R102 composes the result.
    vec![fuse_cards(json_as(json!({ "defIds": picks, "toHand": "self" })))]
}

fn craft_a_card(discovers: i32, overload: bool) -> Script {
    let open_second: Hook = hook(|ctx| vec![discover_unit(SECOND, &with_answer(ctx))]);
    let open_third: Hook = hook(|ctx| vec![discover_unit(THIRD, &with_answer(ctx))]);
    let fuse_them: Hook = hook(|ctx| craft(&with_answer(ctx)));

    let mut resume: IndexMap<&'static str, Hook> = IndexMap::new();
    resume.insert(FIRST, open_second);
    resume.insert(SECOND, if discovers == 3 { open_third } else { fuse_them.clone() });
    if discovers == 3 {
        resume.insert(THIRD, fuse_them);
    }

    Script {
        cry: Some(hook(move |ctx| {
            // Paid before the chain opens: the first Discover pauses the cast (R113).
            let mut effects = Vec::new();
            if overload && !ctx.self_.as_ref().is_some_and(overload_waived_on) {
                effects.push(next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "overload") }))));
            }
            effects.push(discover_unit(FIRST, &[]));
            effects
        })),
        resume,
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: craft_a_card(2, false),
        radiant: craft_a_card(3, false),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: craft_a_card(2, true),
        radiant: craft_a_card(3, true),
    }
}

pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: craft_a_card(2, false),
        radiant: craft_a_card(3, false),
    }
}

// #99 — SPEC §8.5, §6.3, §10.5, §10.6, R4, R23, R60, R65, R77, R86, R102, R113; BUILD M4-T4 row 99.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use jackioh_engine::play_choices::NO_OVERLOAD_KEY;

    const CRAFT: &str = "core-099"; // Craft a Card: a Spell, Mythic
    /// #53 Reno: the spare card that keeps §2.5's auto-end off the assertions.
    const SPARE: &str = "core-053";
    const TIMMY: &str = "core-011";
    /// TG #50 Legacy: Glowy Jelly Bean: makes a hand card Radiant and, unlike #26 since #6510, Buffs nothing.
    const GLOWY: &str = "traininggrounds-050";

    fn events_of(s: &Scenario, kind: &str) -> Vec<Value> {
        s.events()
            .iter()
            .map(js)
            .filter(|event| event["type"] == kind)
            .collect()
    }

    fn open(s: &Scenario) -> Value {
        js(must(s.state().pending.as_ref(), "an open prompt"))
    }

    fn first_key(pending: &Value) -> Value {
        must(pending["options"].as_array().and_then(|options| options.first()), "the first option")["key"].clone()
    }

    #[derive(Default)]
    struct CraftOpts {
        radiant_face: bool,
        seed: Option<String>,
        p1: Option<Value>,
    }

    fn craft_scenario(opts: CraftOpts) -> Scenario {
        let extra = opts.p1.unwrap_or_else(|| json!({}));
        let mut p1 = json!({ "mana": 8 });
        if let Some(fields) = extra.as_object() {
            for (key, value) in fields {
                p1[key.as_str()] = value.clone();
            }
        }
        let mut hand = vec![json!({ "def": CRAFT, "radiant": opts.radiant_face }), json!(SPARE)];
        hand.extend(extra["hand"].as_array().cloned().unwrap_or_default());
        p1["hand"] = json!(hand);
        scenario(json!({
            "seed": opts.seed.unwrap_or_else(|| "craft".to_string()),
            "p1": p1,
        }))
    }

    fn craft(opts: CraftOpts) -> (Scenario, Vec<String>) {
        let expected = if opts.radiant_face { 3 } else { 2 };
        let mut s = craft_scenario(opts);
        s.play(CRAFT, json!({}));
        let mut picks = Vec::new();
        for step in 0..expected {
            let pending = open(&s);
            let pick = must(s.prompt_modes().into_iter().next(), &format!("an option on Discover {}", step + 1));
            picks.push(pick);
            s.answer(first_key(&pending));
        }
        (s, picks)
    }

    /// Runs with #99 as it was from #8341 to #9280: `overload` declared, and paid by its Cry.
    fn overloading<T>(run: impl FnOnce() -> T) -> T {
        let declared = |def: &mut CardDef| {
            def.params = Some(vec![json_as(json!({
                "key": "overload", "base": 2, "radiant": 2, "better": "down", "step": 1, "min": 1,
            }))]);
        };
        crate::under_kept_as(CRAFT, script_before_9280(), declared, run)
    }

    /// The one transient definition a #99 resolution writes (§10.1, R77).
    fn fused_def_of(state: &GameState) -> CardDef {
        let defs: Vec<&CardDef> = state.transient_defs.values().collect();
        assert_eq!(
            defs.len(),
            1,
            "R77: a #99 resolution fuses its Discovered Units once, into one transient definition in \
             `state.transientDefs`",
        );
        must(defs.first().map(|def| (*def).clone()), "the fused definition")
    }

    fn face_sums(picks: &[String], key: &str) -> (i64, i64) {
        picks
            .iter()
            .map(|id| js(&crate::card_def(id))[key].clone())
            .fold((0, 0), |(attack, health), face| {
                (
                    attack + face["attack"].as_i64().unwrap_or(0),
                    health + face["health"].as_i64().unwrap_or(0),
                )
            })
    }

    fn keyword_kinds(keywords: &Value) -> Vec<String> {
        keywords
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|keyword| keyword["kind"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    fn rng_for(s: &Scenario) -> Rng {
        Rng::new(&s.state().seed, s.state().rng_cursor)
    }

    fn effective(s: &Scenario, card: &CardInstance) -> i32 {
        effective_cost(s.state(), card, Default::default())
    }

    fn unit_ids() -> Vec<String> {
        crate::query::query(&json_as(json!({ "type": "Unit" })))
            .iter()
            .map(|def| def.id.clone())
            .collect()
    }

    mod n99_craft_a_card_the_discover_chain {
        use super::*;

        #[test]
        fn s8_5_is_a_5_cost_mythic_spell_uncastable_on_4_mana() {
            crate::register_all();
            let def = js(&crate::card_def(CRAFT));
            assert_eq!(def["type"], "Spell");
            assert_eq!(def["cost"], 5);
            assert_eq!(def["rarity"], "Mythic");

            let mut s = scenario(json!({ "p1": { "hand": [CRAFT], "mana": 4 } }));
            s.expect_refused_with(|s| s.play(CRAFT, json!({})), "costs 5, more than your mana");
        }

        #[test]
        fn s6_3_discover_the_first_prompt_offers_3_distinct_non_token_units_to_the_caster_only() {
            let mut s = craft_scenario(CraftOpts::default());
            s.play(CRAFT, json!({}));

            let pending = open(&s);
            assert_eq!(pending["kind"], "discover");
            assert_eq!(pending["playerId"], "p1");
            assert_eq!(pending["min"], 1);
            assert_eq!(pending["max"], 1);
            assert_eq!(pending["options"].as_array().map(Vec::len), Some(3));

            let ids = s.prompt_modes();
            assert_eq!(ids.iter().collect::<IndexSet<_>>().len(), 3); // drawn without replacement (§6.3)
            let units = unit_ids();
            for id in &ids {
                assert!(units.contains(id));
                assert_eq!(js(&crate::card_def(id))["type"], "Unit");
                assert!(!crate::card_def(id).token);
            }

            // §10.8: the opponent is told a prompt is open and only how many options (R2739000).
            let as_seen_by_p2 = js(&s.view(PlayerId::P2))["pending"].clone();
            assert_eq!(as_seen_by_p2, json!({ "forYou": false, "pendingFor": "p1", "optionCount": 3 }));
        }

        #[test]
        fn r113_answering_the_first_discover_opens_the_second_the_sequence_resumes_through_state_work() {
            let mut s = craft_scenario(CraftOpts::default());
            s.play(CRAFT, json!({}));

            let first = open(&s);
            let first_pick = must(s.prompt_modes().into_iter().next(), "an option on the first Discover");
            s.answer(first_key(&first));

            let second = open(&s);
            assert_ne!(second["id"], first["id"]);
            assert_eq!(second["kind"], "discover");
            assert_eq!(second["options"].as_array().map(Vec::len), Some(3));
            assert_eq!(events_of(&s, "promptOpened").len(), 2);

            let units = unit_ids();
            for id in s.prompt_modes() {
                assert!(units.contains(&id));
            }

            s.answer(first_key(&second));
            assert_no_prompt(&s);
            s.expect_in_zone(CRAFT, "graveyard");
            assert!(!first_pick.is_empty());
        }

        #[test]
        fn r60_the_second_discover_can_offer_the_card_the_first_one_gave_over_the_seeds() {
            crate::register_all();
            let mut offered_again = false;
            let mut n = 0;
            while n < SEED_SEARCH_BOUND && !offered_again {
                let mut s = craft_scenario(CraftOpts { seed: Some(format!("craft-repeat-{n}")), ..CraftOpts::default() });
                s.play(CRAFT, json!({}));
                let first = open(&s);
                let picked = must(s.prompt_modes().into_iter().next(), "an option");
                s.answer(first_key(&first));
                offered_again = s.prompt_modes().contains(&picked);
                n += 1;
            }
            assert!(offered_again);
        }

        #[test]
        fn s8_5_radiant_opens_three_discovers_each_resuming_into_the_next_r113() {
            let mut s = craft_scenario(CraftOpts { radiant_face: true, ..CraftOpts::default() });
            s.play(CRAFT, json!({}));

            for _ in 0..3 {
                let pending = open(&s);
                assert_eq!(pending["kind"], "discover");
                assert_eq!(pending["options"].as_array().map(Vec::len), Some(3));
                s.answer(first_key(&pending));
            }
            assert_no_prompt(&s);
            assert_eq!(events_of(&s, "promptOpened").len(), 3);
            s.expect_in_zone(CRAFT, "graveyard");
        }

        #[test]
        fn s10_5_step_4_the_spell_counts_as_played_before_it_asks_anything() {
            let mut s = craft_scenario(CraftOpts::default());
            s.play(CRAFT, json!({}));
            assert_eq!(s.state().counters.played, 1);
            assert_eq!(s.state().players.p1.turn_log.cards_played, 1);
            s.expect_mana(P1, 3); // 8 − 5
        }
    }

    mod n99_craft_a_card_the_fused_result_r77_r102 {
        use super::*;

        #[test]
        fn r77_puts_a_fresh_card_in_your_hand_with_costoverride_0_and_nothing_on_the_field() {
            crate::register_all();
            let (s, _) = craft(CraftOpts::default());
            let fused = fused_def_of(s.state());

            let crafted: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id == fused.id).collect();
            assert_eq!(crafted.len(), 1);
            let card = must(crafted.first().cloned(), "the crafted card");
            assert_eq!(card.cost_override, Some(subsystems::CRAFTED_CARD_COST));
            assert_eq!(effective(&s, &card), 0);
            assert!(!card.radiant);
            assert!(s.unit(P1, 1).is_none());
            assert_eq!(events_of(&s, "fused").len(), 1);
        }

        #[test]
        fn r102_sums_the_stats_unions_the_tags_dedupes_the_keywords_and_fuses_both_faces() {
            crate::register_all();
            let (s, picks) = craft(CraftOpts::default());
            let fused = js(&fused_def_of(s.state()));
            let ingredients: Vec<Value> = picks.iter().map(|id| js(&crate::card_def(id))).collect();

            for key in ["base", "radiant"] {
                let face = &fused[key];
                let faces: Vec<&Value> = ingredients.iter().map(|def| &def[key]).collect();
                assert_eq!(face["attack"], json!(faces.iter().map(|one| one["attack"].as_i64().unwrap_or(0)).sum::<i64>()));
                assert_eq!(face["health"], json!(faces.iter().map(|one| one["health"].as_i64().unwrap_or(0)).sum::<i64>()));
                // One entry per distinct keyword, so Armor 1 and Armor 2 both survive (§10.4).
                let kinds = keyword_kinds(&face["keywords"]);
                assert_eq!(kinds.iter().collect::<IndexSet<_>>().len(), kinds.len());
                for one in &faces {
                    for kind in keyword_kinds(&one["keywords"]) {
                        assert!(kinds.contains(&kind));
                    }
                }
            }

            assert_eq!(fused["type"], "Unit"); // no target on the field, so the ingredients' shared type
            let names: Vec<&str> = ingredients.iter().map(|def| def["name"].as_str().unwrap_or_default()).collect();
            assert_eq!(fused["name"], json!(names.join(" + ")));
            assert_eq!(fused["token"], false);
            let mut tags: Vec<String> = fused["tags"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|tag| tag.as_str().unwrap_or_default().to_string())
                .collect();
            tags.sort();
            let mut union: Vec<String> = ingredients
                .iter()
                .flat_map(|def| def["tags"].as_array().cloned().unwrap_or_default())
                .map(|tag| tag.as_str().unwrap_or_default().to_string())
                .collect::<IndexSet<_>>()
                .into_iter()
                .collect();
            union.sort();
            assert_eq!(tags, union);
            let sum: i32 = picks.iter().map(|id| query_cost(&crate::card_def(id))).sum();
            assert_eq!(fused["cost"], json!(sum.min(FUSE_COST_CAP)));
        }

        #[test]
        fn r77_both_forms_are_fused_so_making_the_hand_card_radiant_switches_to_the_fused_radiant_form() {
            crate::register_all();
            let (mut s, picks) = craft(CraftOpts::default());
            let fused = fused_def_of(s.state());
            let card = must(
                s.hand(P1).into_iter().find(|entry| entry.def_id == fused.id),
                "the crafted card in hand",
            );

            let (base_attack, base_health) = face_sums(&picks, "base");
            s.expect_stats(&card, json!({ "attack": base_attack, "maxHealth": base_health }));
            // §5.2 is a flag on the instance, so the same card read as Radiant reads the fused radiant face.
            s.card_mut(&card).radiant = true;
            let (radiant_attack, radiant_health) = face_sums(&picks, "radiant");
            s.expect_stats(&card, json!({ "attack": radiant_attack, "maxHealth": radiant_health }));
        }

        #[test]
        fn r77_the_crafted_card_is_playable_and_it_is_the_fused_card_that_lands() {
            crate::register_all();
            let seed = seed_where("craft-playable", |seed| {
                std::panic::catch_unwind(|| {
                    let (mut s, _) = craft(CraftOpts { seed: Some(seed.to_string()), ..CraftOpts::default() });
                    let fused = fused_def_of(s.state());
                    let card = must(
                        s.hand(P1).into_iter().find(|entry| entry.def_id == fused.id),
                        "the crafted card in hand",
                    );
                    s.play(&card, json!({}));
                    s.unit(P1, 1).is_some_and(|landed| landed.def_id == fused.id)
                })
                .unwrap_or(false)
            });
            let (mut s, _) = craft(CraftOpts { seed: Some(seed), ..CraftOpts::default() });
            let fused = fused_def_of(s.state());
            let card = must(
                s.hand(P1).into_iter().find(|entry| entry.def_id == fused.id),
                "the crafted card in hand",
            );

            s.play(&card, json!({}));
            let landed = must(s.unit(P1, 1), "the crafted Unit on the field");
            assert_eq!(landed.def_id, fused.id);
            s.expect_mana(P1, 3); // 8 − 5, then 0
        }

        #[test]
        fn r102_and_r86_the_ingredients_cease_to_exist_no_graveyard_no_death_trigger_no_destroyed() {
            crate::register_all();
            let (s, _) = craft(CraftOpts::default());
            fused_def_of(s.state());
            assert_eq!(
                def_ids(&s.pile(P1, "graveyard")),
                vec![CRAFT.to_string()],
            );
            assert_eq!(s.state().counters.destroyed, 0);
            assert!(events_of(&s, "destroyed").is_empty());
            assert_eq!(
                events_of(&s, "enteredGraveyard").iter().map(|event| event["defId"].clone()).collect::<Vec<_>>(),
                vec![json!(CRAFT)],
            );
        }

        #[test]
        fn s8_5_r77_radiant_fuses_all_three_picks_into_one_card_both_faces_summed_over_the_three() {
            crate::register_all();
            let (mut s, picks) = craft(CraftOpts {
                radiant_face: true,
                p1: Some(json!({ "hand": [GLOWY], "library": [TIMMY], "mana": 8 })),
                ..CraftOpts::default()
            });
            assert_eq!(picks.len(), 3);
            let fused_def = fused_def_of(s.state());
            let fused = js(&fused_def);
            let ingredients: Vec<Value> = picks.iter().map(|id| js(&crate::card_def(id))).collect();

            let names: Vec<&str> = ingredients.iter().map(|def| def["name"].as_str().unwrap_or_default()).collect();
            assert_eq!(fused["name"], json!(names.join(" + ")));
            for key in ["base", "radiant"] {
                let (attack, health) = face_sums(&picks, key);
                assert_eq!(fused[key]["attack"], json!(attack), "the fused {key} attack");
                assert_eq!(fused[key]["health"], json!(health), "the fused {key} health");
                let kinds = keyword_kinds(&fused[key]["keywords"]);
                for def in &ingredients {
                    for kind in keyword_kinds(&def[key]["keywords"]) {
                        assert!(kinds.contains(&kind));
                    }
                }
            }

            let crafted: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id == fused_def.id).collect();
            assert_eq!(crafted.len(), 1);
            let card = must(crafted.first().cloned(), "the crafted card");
            assert!(!card.radiant);
            assert_eq!(effective(&s, &card), 0);
            let (base_attack, base_health) = face_sums(&picks, "base");
            s.expect_stats(&card, json!({ "attack": base_attack, "maxHealth": base_health }));

            s.play(GLOWY, json!({ "targets": [{ "pick": "instance", "instanceId": card.id }] }));
            assert!(s.card(&card).radiant);
            let (radiant_attack, radiant_health) = face_sums(&picks, "radiant");
            s.expect_stats(&card, json!({ "attack": radiant_attack, "maxHealth": radiant_health }));
        }

        #[test]
        fn r4_the_crafted_card_goes_through_s2_4_s_pipeline_and_takes_the_slot_n99_vacated() {
            crate::register_all();
            // §2.4's cap is HAND_CAP; #99 leaves the hand at step 4, so a full hand has one slot free.
            let filler = vec![json!(SPARE); (HAND_CAP - 2) as usize];
            let (s, _) = craft(CraftOpts { p1: Some(json!({ "hand": filler, "mana": 8 })), ..CraftOpts::default() });
            let fused = fused_def_of(s.state());
            assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
            assert_eq!(s.hand(P1).iter().filter(|card| card.def_id == fused.id).count(), 1);
            assert!(events_of(&s, "burned").is_empty());
        }

        #[test]
        fn r767000_before_9280_overload_2_took_two_mana_off_its_casters_next_turn_on_both_faces() {
            crate::register_all();
            let next_turn_loses = |radiant_face: bool| {
                let (mut s, _) = craft(CraftOpts { radiant_face, ..CraftOpts::default() });
                crate::next_turn_of(&mut s, P1);
                let p1 = &s.state().players.p1;
                p1.mana.max - p1.mana.current
            };
            for radiant_face in [false, true] {
                overloading(|| assert_eq!(next_turn_loses(radiant_face), 2, "radiant {radiant_face}"));
                assert_eq!(next_turn_loses(radiant_face), 0, "none since #9280, radiant {radiant_face}");
            }
        }

        #[test]
        fn r5382004_added_with_no_overload_it_pays_none() {
            // Under the script that has an Overload to waive.
            overloading(|| {
                let mut s = craft_scenario(CraftOpts::default());
                let craft =
                    s.hand(P1).into_iter().find(|card| card.def_id == CRAFT).map(|card| card.id).unwrap_or_default();
                s.card_mut(&craft).memory.insert(NO_OVERLOAD_KEY.to_string(), json!(true));
                s.play(&craft, json!({}));
                for _ in 0..2 {
                    let pending = open(&s);
                    s.answer(first_key(&pending));
                }
                crate::next_turn_of(&mut s, P1);
                let p1 = &s.state().players.p1;
                assert_eq!(p1.mana.current, p1.mana.max);
            });
        }

        #[test]
        fn r767000_before_balance_vi_it_had_no_overload() {
            crate::under_kept(CRAFT, script_before_balance_vi(), || {
                let (mut s, _) = craft(CraftOpts::default());
                crate::next_turn_of(&mut s, P1);
                let p1 = &s.state().players.p1;
                assert_eq!(p1.mana.current, p1.mana.max);
            });
        }

        #[test]
        fn the_base_face_draws_nothing_after_the_fusion() {
            crate::register_all();
            let (s, _) = craft(CraftOpts { p1: Some(json!({ "library": [TIMMY, TIMMY], "mana": 8 })), ..CraftOpts::default() });
            fused_def_of(s.state());
            assert!(events_of(&s, "drawn").is_empty());
            assert_eq!(s.pile(P1, "library").len(), 2);
        }
    }

    mod n99_craft_a_card_the_radiant_face_draws_nothing_patch_v0_2_7 {
        use super::*;

        #[test]
        fn the_radiant_face_draws_nothing_after_the_fusion_and_the_library_is_untouched() {
            crate::register_all();
            let (s, _) = craft(CraftOpts {
                radiant_face: true,
                p1: Some(json!({ "library": [TIMMY, MENACE], "mana": 8 })),
                ..CraftOpts::default()
            });
            let fused = fused_def_of(s.state());

            assert!(events_of(&s, "drawn").is_empty());
            assert_eq!(
                def_ids(&s.hand(P1)),
                vec![SPARE.to_string(), fused.id.clone()],
            );
            assert_eq!(
                def_ids(&s.pile(P1, "library")),
                vec![TIMMY.to_string(), MENACE.to_string()],
            );
        }

        #[test]
        fn r4_with_the_hand_full_the_crafted_card_still_lands_and_nothing_burns() {
            crate::register_all();
            let filler = vec![json!(SPARE); (HAND_CAP - 2) as usize];
            let (s, _) = craft(CraftOpts {
                radiant_face: true,
                p1: Some(json!({ "hand": filler, "library": [TIMMY], "mana": 8 })),
                ..CraftOpts::default()
            });
            let fused = fused_def_of(s.state());

            assert_eq!(s.hand(P1).len(), HAND_CAP as usize);
            assert_eq!(s.hand(P1).iter().filter(|card| card.def_id == fused.id).count(), 1);
            assert!(events_of(&s, "burned").is_empty());
        }

        #[test]
        fn s2_4_an_empty_library_costs_the_radiant_face_nothing_no_draw_so_no_fatigue() {
            crate::register_all();
            let (mut s, _) = craft(CraftOpts {
                radiant_face: true,
                p1: Some(json!({ "health": 20, "mana": 8 })),
                ..CraftOpts::default()
            });
            fused_def_of(s.state());
            s.expect_health(P1, 20);
        }
    }

    // R102's "the whole verb does nothing" is unreachable from a #99 play, so it is asserted on `subsystems::fuse`.

    mod fuse_does_nothing_at_all_r102_r23 {
        use super::*;

        fn untouched(s: &Scenario, ingredients: &[CardInstance]) {
            assert!(s.state().transient_defs.is_empty());
            for card in ingredients {
                assert_eq!(s.card(card).def_id, card.def_id);
            }
        }

        fn fuse_args(literal: Value) -> subsystems::FuseArgs {
            json_as(literal)
        }

        #[test]
        fn r102_with_fewer_than_two_ingredients_nothing_is_built_and_nothing_changes() {
            let mut s = scenario(json!({ "p1": { "field": [TIMMY], "hand": [SPARE] } }));
            let timmy = must(s.unit(P1, 1), "the #11 on the field");
            let mut rng = rng_for(&s);
            let mut events: Vec<GameEvent> = Vec::new();
            {
                let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
                assert!(
                    subsystems::fuse::fuse(&mut sink, fuse_args(json!({ "ingredients": [], "toHand": "p1" }))).is_none()
                );
                assert!(
                    subsystems::fuse::fuse(&mut sink, fuse_args(json!({ "ingredients": [js(&timmy)], "toHand": "p1" })))
                        .is_none()
                );
            }
            assert_eq!(subsystems::FUSE_MIN_INGREDIENTS, 2);
            assert!(events.is_empty());
            untouched(&s, &[timmy]);
        }

        #[test]
        fn r23_with_an_immutable_target_the_fusion_is_refused_and_the_target_keeps_its_identity() {
            crate::register_all();
            // A radiant #19 is Taunt + Immutable (§8.1), and R23 blocks Fuse-onto.
            let mut s = scenario(json!({
                "p1": { "field": [card_spec(MENACE, true), TIMMY], "hand": [SPARE] },
            }));
            let immutable = must(s.unit(P1, 1), "the radiant #19");
            let timmy = must(s.unit(P1, 2), "the #11");
            let kinds: Vec<String> = s
                .stats(&immutable)
                .keywords
                .iter()
                .map(|keyword| js(keyword)["kind"].as_str().unwrap_or_default().to_string())
                .collect();
            assert!(kinds.contains(&"Immutable".to_string()));
            let mut rng = rng_for(&s);
            let mut events: Vec<GameEvent> = Vec::new();
            {
                let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
                assert!(
                    subsystems::fuse::fuse(
                        &mut sink,
                        fuse_args(json!({ "ingredients": [js(&timmy)], "target": js(&immutable) })),
                    )
                    .is_none()
                );
            }
            assert!(events.is_empty());
            untouched(&s, &[immutable, timmy]);
        }

        #[test]
        fn r102_with_a_target_that_is_not_on_the_field_refused() {
            let mut s = scenario(json!({ "p1": { "field": [TIMMY], "hand": [SPARE, MENACE] } }));
            let timmy = must(s.unit(P1, 1), "the #11");
            let in_hand = must(s.hand(P1).into_iter().find(|card| card.def_id == MENACE), "the #19 in hand");
            let mut rng = rng_for(&s);
            let mut events: Vec<GameEvent> = Vec::new();
            {
                let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
                assert!(
                    subsystems::fuse::fuse(
                        &mut sink,
                        fuse_args(json!({ "ingredients": [js(&timmy)], "target": js(&in_hand) })),
                    )
                    .is_none()
                );
            }
            assert!(events.is_empty());
            untouched(&s, &[timmy, in_hand]);
        }

        #[test]
        fn r102_with_neither_a_target_nor_a_destination_hand_refused() {
            let mut s = scenario(json!({ "p1": { "field": [TIMMY, MENACE], "hand": [SPARE] } }));
            let timmy = must(s.unit(P1, 1), "the #11");
            let menace = must(s.unit(P1, 2), "the #19");
            let mut rng = rng_for(&s);
            let mut events: Vec<GameEvent> = Vec::new();
            {
                let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
                assert!(
                    subsystems::fuse::fuse(&mut sink, fuse_args(json!({ "ingredients": [js(&timmy), js(&menace)] })))
                        .is_none()
                );
            }
            assert!(events.is_empty());
            untouched(&s, &[timmy, menace]);
        }

        #[test]
        fn r102_an_ingredient_s_own_cost_hook_is_dropped_so_r77_s_cap_wins_n100_s_case() {
            crate::register_all();
            // #100's printed cost is a hook (R55); R102 drops an ingredient `cost` hook, so R77's cap wins.
            let mut s = scenario(json!({ "p1": { "field": ["core-100", TIMMY], "hand": [SPARE] } }));
            let empty = must(s.unit(P1, 1), "the #100 on the field");
            let timmy = must(s.unit(P1, 2), "the #11");
            assert!(printed_cost(s.state(), &empty) > FUSE_COST_CAP);

            let mut rng = rng_for(&s);
            let mut events: Vec<GameEvent> = Vec::new();
            let result: CardInstance = {
                let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
                must(
                    subsystems::fuse::fuse(
                        &mut sink,
                        fuse_args(json!({ "ingredients": [js(&empty)], "target": js(&timmy) })),
                    ),
                    "the fused card",
                )
                .clone()
            };
            let fused = js(&fused_def_of(s.state()));
            assert_eq!(fused["cost"], json!(FUSE_COST_CAP));
            assert_eq!(printed_cost(s.state(), s.card(&result)), FUSE_COST_CAP);
        }
    }
}
