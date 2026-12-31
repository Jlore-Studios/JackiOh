//! C+ #30 Felinor Fuser (SPEC §8.7 row 30, §6.3, R77, R102, R179, R9157001, R352, R380, R387, R405, R65, R177, R767000, R1080, R113).
//! Two chained Discovers, the shape #98 Heroic Power's Stitching makes them (R352). Each offers three
//! different non-token Felinor-tagged Units of every set (R380, R405) at or under the face's printed
//! cost (R65), never Felinor Fuser itself (R387). They are fused together with this unit on the
//! field (R77, R102, R179, R9157001); fused Cries never run. Radiant ingredients lend their Radiant face to both forms (§6.3, R77).

use jackioh_engine::effects::{chosen_options, discover_from_catalog, fuse_cards};
use jackioh_engine::prelude::*;

pub const ID: &str = "classicplus-030";

const PICKS: usize = 2;

/// The printed cost limit: (2) base, (3) Radiant.
const MAX_COST: i32 = 2;
const MAX_COST_RADIANT: i32 = 3;

const PICKED: &str = "picked";

const PICKS_KEY: &str = "picks";

#[derive(Clone, Copy)]
struct Offer {
    max_cost: Option<i32>,
    prompt: &'static str,
}

/// R405, R380: `query` leaves tokens out (§5.1).
fn felinor_units(max_cost: Option<i32>) -> Value {
    let mut query = json!({ "tags": ["Felinor"], "type": "Unit" });
    if let Some(max) = max_cost {
        query["costRange"] = json!({ "max": max });
    }
    query
}

fn picks_so_far(ctx: &EffectContext<'_>) -> Vec<String> {
    match ctx.data.get(PICKS_KEY).and_then(Value::as_array) {
        Some(stored) => stored.iter().filter_map(|pick| pick.as_str().map(str::to_string)).collect(),
        None => Vec::new(),
    }
}

fn discover(ctx: &EffectContext<'_>, radiant: bool, offer: Offer, picks: &[String]) -> Effect {
    let mut args = json!({
        "step": PICKED,
        "query": felinor_units(offer.max_cost.map(|max| param_or(ctx, "costLimit", max))),
        "prompt": offer.prompt,
        "radiant": radiant,
        "data": {},
    });
    args["data"][PICKS_KEY] = json!(picks);
    discover_from_catalog(json_as(args))
}

fn felinor_fuser(radiant: bool, offer: Offer, together: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| vec![discover(ctx, radiant, offer, &[])])),
        resume: IndexMap::from([(
            PICKED,
            hook(move |ctx| {
                let picked = chosen_options(ctx).into_iter().next();
                // A Discover is answered with one of its options (§10.6); an answer naming none adds nothing.
                let Some(picked) = picked else {
                    return vec![];
                };
                let mut picks = picks_so_far(ctx);
                picks.push(picked);
                if picks.len() < PICKS {
                    return vec![discover(ctx, radiant, offer, &picks)];
                }
                // R9157001: fused together with this one, while it still stands on the field (R77).
                let Some(self_) = ctx.self_.as_ref() else {
                    return vec![];
                };
                let mut args = json!({ "defIds": picks, "targetInstanceId": self_.id });
                if together {
                    args["together"] = json!(true);
                }
                if radiant {
                    args["radiantIngredients"] = json!(true);
                }
                vec![fuse_cards(json_as(args))]
            }),
        )]),
        ..Script::default()
    }
}

/// Both faces' limits and prompts, and whether the picks are fused together with this (R9157001).
fn fuser_scripts([base, radiant]: [(Option<i32>, &'static str); 2], together: bool) -> CardScripts {
    let face = |radiant, (max_cost, prompt)| felinor_fuser(radiant, Offer { max_cost, prompt }, together);
    CardScripts {
        base: face(false, base),
        radiant: face(true, radiant),
    }
}

const OFFERS: [(Option<i32>, &str); 2] = [
    (Some(MAX_COST), "Discover a cheap Felinor Unit"),
    (Some(MAX_COST_RADIANT), "Discover a cheap Radiant Felinor Unit"),
];

pub fn script() -> CardScripts {
    fuser_scripts(OFFERS, true)
}

/// R767000: before issue #9157 the picks were fused into it (R9157001); `KEPT_SCRIPTS` keeps it.
pub fn script_before_9157() -> CardScripts {
    fuser_scripts(OFFERS, false)
}

/// R767000: kept for replays through v0.5.2, whose Discovers offered a Felinor Unit of any cost.
pub fn script_v0_5_2() -> CardScripts {
    let any = [
        (None, "Discover a Felinor Unit"),
        (None, "Discover a Radiant Felinor Unit"),
    ];
    fuser_scripts(any, false)
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const FUSER: &str = "classicplus-030";
    /// R405: the non-token Felinor-tagged Units of every set, Felinor Fuser aside (Meditative's, §8.8).
    /// Training Grounds' snapshots #44 and #51 are listed, though a Discover never offers them beside
    /// their Core card (R2204001). Vainglorious' three join since it shipped (R8144000), Vainglorious+'s two since it did (R9663000).
    const FELINOR_UNITS: [&str; 41] = [
        "core-012",
        "core-043",
        "core-086",
        "classic-047",
        "classicplus-046",
        "meditative-025",
        "meditative-030",
        "meditative-067",
        "meditative-087",
        "meditative-093",
        "meditative-094",
        "meditative-102",
        "stinkyscape-087",
        "traininggrounds-017",
        "traininggrounds-022",
        "traininggrounds-023",
        "traininggrounds-033",
        "traininggrounds-044",
        "traininggrounds-051",
        "stinkyscapeplus-004",
        "felinorsvshumans-044",
        "felinorsvshumans-062",
        "felinorsvshumans-065",
        "felinorsvshumans-069",
        "felinorsvshumans-070",
        "felinorsvshumans-071",
        "felinorsvshumans-081",
        "felinorsvshumans-083",
        "felinorsvshumans-084",
        "felinorsvshumans-088",
        "felinorsvshumans-089",
        "felinorsvshumans-094",
        "felinorsvshumans-096",
        "felinorsvshumans-097",
        "felinorsvshumans-098",
        "felinorsvshumans-105",
        "vainglorious-033",
        "vainglorious-052",
        "vainglorious-083",
        "vaingloriousplus-009",
        "vaingloriousplus-018",
    ];
    /// The six of `FELINOR_UNITS` that cost (4), which the faces' cost limits leave out.
    const COSTING_4: [&str; 6] = [
        "core-043",
        "meditative-094",
        "traininggrounds-051",
        "felinorsvshumans-070",
        "felinorsvshumans-089",
        "vainglorious-033",
    ];
    /// #11 Tempo Timmy: a non-Felinor on the enemy side, which #43 Big Felinor's Cry would destroy.
    const TIMMY: &str = "core-011";

    fn open(s: &Scenario) -> PendingChoice {
        match &s.state().pending {
            Some(pending) => pending.clone(),
            None => panic!("no prompt is open"),
        }
    }

    fn is_felinor_unit(id: &str) -> bool {
        FELINOR_UNITS.contains(&id)
    }

    /// #2179: one of `FELINOR_UNITS` a face's Discover may offer, costing (3) or less.
    fn cheap_enough(id: &str) -> bool {
        is_felinor_unit(id) && !COSTING_4.contains(&id)
    }

    fn fused(radiant: bool, seed: Option<&str>) -> (Scenario, Vec<String>) {
        let mut options = json!({
            "p1": { "hand": [card_spec(FUSER, radiant), FILLER] },
            "p2": { "hand": [FILLER], "field": [TIMMY] },
        });
        if let Some(seed) = seed {
            options["seed"] = json!(seed);
        }
        let mut s = scenario(options);
        s.play(FUSER, json!({ "zone": 2 }));
        let mut picks: Vec<String> = Vec::new();
        for _step in 0..2 {
            let pick = s.prompt_modes().first().cloned().unwrap_or_default();
            picks.push(pick.clone());
            s.answer(json!(pick));
        }
        (s, picks)
    }

    fn stands_at(radiant: bool, size: i32) {
        let mut s = scenario(json!({ "p1": { "field": [card_spec(FUSER, radiant)] } }));
        let fuser = s.unit(P1, 1).expect("the Fuser in lane 1");
        s.expect_stats(&fuser, json!({ "attack": size, "health": size, "maxHealth": size }));
    }

    mod c_n30_felinor_fuser {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn s8_7_it_is_3_3() {
                stands_at(false, 3);
            }

            #[test]
            fn r65_its_discovers_never_offer_a_felinor_that_costs_more_than_2_across_seeds() {
                crate::register_all();
                let mut seen: IndexSet<String> = IndexSet::new();
                for n in 0..30 {
                    let mut s = scenario(json!({ "seed": format!("fuser-cheap-{n}"), "p1": { "hand": [FUSER, FILLER] } }));
                    s.play(FUSER, json!({}));
                    for id in s.prompt_modes() {
                        assert!(cheap_enough(&id), "{id}");
                        assert!(query_cost(&crate::card_def(&id)) <= 2, "{id}");
                        seen.insert(id);
                    }
                }
                // Across the seeds the pool's (1) and (2) Cost Felinors all come up.
                assert!(seen.len() >= 8, "{seen:?}");
            }

            #[test]
            fn r405_r387_each_discover_offers_3_different_non_token_felinor_units_of_any_set_never_the_fuser() {
                let mut s = scenario(json!({ "p1": { "hand": [FUSER, FILLER] } }));
                s.play(FUSER, json!({}));
                let first = open(&s);
                assert_eq!(first.kind, PromptKind::Discover);
                assert_eq!(first.player_id, P1);
                let ids = prompt_modes_of(&first);
                assert_eq!(ids.len(), 3);
                assert_eq!(ids.iter().cloned().collect::<IndexSet<String>>().len(), 3);
                for id in &ids {
                    assert!(cheap_enough(id));
                }
                s.answer(json!(ids.first().cloned().unwrap_or_default()));
                let second = s.prompt_modes();
                assert_eq!(second.len(), 3);
                for id in &second {
                    assert!(cheap_enough(id));
                }
            }

            #[test]
            fn r352_the_first_answer_is_carried_in_the_second_prompt_and_the_second_answer_fuses_both() {
                crate::register_all();
                let (s, picks) = fused(false, None);
                assert_no_prompt(&s);
                let fuser = s.unit(P1, 2).expect("the Fuser left its zone");
                let mut want = picks.clone();
                want.push(FUSER.to_string());
                assert_eq!(fused_id_parts(Some(s.state()), &fuser.def_id), Some(want));
            }

            #[test]
            fn r77_it_keeps_its_instance_zone_damage_and_position_stats_sum_keywords_union_and_texts_join() {
                let mut s = scenario(json!({ "p1": { "hand": [FUSER, FILLER] }, "p2": { "hand": [FILLER] } }));
                let card = s.card(FUSER).clone();
                s.play(FUSER, json!({ "zone": 2 }));
                // R2657000: a pick with Can't Defend would take the fusion out of Defense Position at
                // the state check, so the test takes the first offer without it.
                let no_cant_defend = |s: &Scenario| -> String {
                    s.prompt_modes()
                        .into_iter()
                        .find(|id| !has_keyword(&def_of(Some(s.state()), id).base.keywords, KeywordKind::CantDefend))
                        .unwrap_or_default()
                };
                let mut picks: Vec<String> = Vec::new();
                picks.push(no_cant_defend(&s));
                s.answer(json!(picks[0]));
                // Between the two Discovers the Fuser stands hurt and in defense, which the Fuse keeps.
                {
                    let live = find_instance_mut(s.state_mut(), &card.id).expect("the Fuser is in the state");
                    live.damage = 1;
                    live.position = Some(Position::Def);
                }
                picks.push(no_cant_defend(&s));
                s.answer(json!(picks[1]));
                let kept = s.unit(P1, 2).expect("the Fuser left its zone");
                assert_eq!(kept.id, card.id);
                assert_eq!(kept.damage, 1);
                assert_eq!(kept.position, Some(Position::Def));
                let fused_def = def_of(Some(s.state()), &kept.def_id).clone();
                let mut ids = picks.clone();
                ids.push(FUSER.to_string());
                let ingredients: Vec<CardDef> = ids.iter().map(|id| def_of(Some(s.state()), id).clone()).collect();
                let attack: i32 = ingredients.iter().map(|entry| entry.base.attack.unwrap_or(0)).sum();
                let health: i32 = ingredients.iter().map(|entry| entry.base.health.unwrap_or(0)).sum();
                // R77: the fused definition prints the sums; the kept instance keeps its 1 damage.
                assert_eq!(fused_def.base.attack, Some(attack));
                assert_eq!(fused_def.base.health, Some(health));
                let stats = s.stats(&kept);
                assert_eq!(stats.max_health - stats.health, 1);
                assert_eq!(fused_def.type_, CardType::Unit);
                let kinds: Vec<KeywordKind> = fused_def.base.keywords.iter().map(|keyword| keyword.kind()).collect();
                for entry in &ingredients {
                    let first_line = entry.base.text.split('\n').next().unwrap_or("");
                    assert!(fused_def.base.text.contains(first_line));
                    for keyword in &entry.base.keywords {
                        assert!(kinds.contains(&keyword.kind()));
                    }
                }
                // R77: min(sum of printed costs, 5): the Fuser's 3 and two Felinors reach the cap.
                assert_eq!(js(&fused_def.cost), json!(jackioh_engine::config::FUSE_COST_CAP));
            }

            #[test]
            fn r9157001_it_and_both_picks_become_one_fused_felinor_token() {
                crate::register_all();
                let (s, _) = fused(false, None);
                let fuser = s.unit(P1, 2).expect("the Fuser left its zone");
                let def = def_of(Some(s.state()), &fuser.def_id);
                assert_eq!(def.name, "Fused Felinor");
                assert!(def.token && def.is_token());
                assert!(def.tags.contains(&Tag::Felinor));
                assert_eq!(identity_of(&fuser.def_id), fuser.def_id);
            }

            #[test]
            fn r77_the_fused_in_cries_never_run_the_fuser_is_on_the_field_already() {
                crate::register_all();
                // A seed whose first Discover offers #12 Duplicating Felinors, whose Cry would summon a copy.
                const DUPLICATING: &str = "core-012";
                let mut found: Option<Scenario> = None;
                let mut at = 0;
                while at < 60 && found.is_none() {
                    let mut tried = scenario(json!({
                        "seed": format!("fuser-cries-{at}"),
                        "p1": { "hand": [FUSER, FILLER] },
                        "p2": { "hand": [FILLER], "field": [TIMMY] },
                    }));
                    tried.play(FUSER, json!({ "zone": 2 }));
                    if tried.prompt_modes().iter().any(|id| id == DUPLICATING) {
                        found = Some(tried);
                    }
                    at += 1;
                }
                let mut s = found.expect("no seed offers Duplicating Felinors first");
                s.answer(json!(DUPLICATING));
                let pick = s.prompt_modes().first().cloned().unwrap_or_default();
                s.answer(json!(pick));
                let fused_id = s.unit(P1, 2).map(|unit| unit.def_id).unwrap_or_default();
                let parts = fused_id_parts(Some(s.state()), &fused_id).unwrap_or_default();
                assert!(parts.iter().any(|id| id == DUPLICATING));
                s.expect_in_zone(TIMMY, "field");
                let summoned = s.events().iter().filter(|event| matches!(event, GameEvent::Summoned { .. })).count();
                assert_eq!(summoned, 1);
            }

            #[test]
            fn r177_the_options_reach_only_the_chooser() {
                let mut s = scenario(json!({ "p1": { "hand": [FUSER, FILLER] }, "p2": { "hand": [FILLER] } }));
                s.play(FUSER, json!({}));
                // R2739000: a Discover of catalog cards shows the other seat how many, never which.
                assert_eq!(js(&s.view(P2).pending), json!({ "forYou": false, "pendingFor": "p1", "optionCount": 3 }));
                for option in s.prompt_modes() {
                    assert!(!serde_json::to_string(&s.view(P2)).unwrap().contains(&option));
                }
                s.answer(json!(s.prompt_modes().first().cloned().unwrap_or_default()));
                let count = open(&s).options.len();
                assert_eq!(js(&s.view(P2).pending), json!({ "forYou": false, "pendingFor": "p1", "optionCount": count }));
            }

            #[test]
            fn r113_paused_between_the_prompts_the_state_survives_json_and_the_answer_replays_to_the_same_hash() {
                let mut s = scenario(json!({ "p1": { "hand": [FUSER, FILLER] }, "p2": { "hand": [FILLER] } }));
                s.play(FUSER, json!({}));
                s.answer(json!(s.prompt_modes().first().cloned().unwrap_or_default()));
                let pending = open(&s);
                let thawed: GameState = serde_json::from_str(&serde_json::to_string(s.state()).unwrap()).unwrap();
                assert_eq!(hash_state(&thawed), hash_state(s.state()));
                let action: Action = json_as(json!({
                    "type": "answer",
                    "choiceId": pending.id,
                    "selection": [pending.options.get(1).map(|option| js(&option.selection))],
                    "playerId": "p1",
                    "nonce": "fuser-roundtrip",
                }));
                let live = reduce(s.state(), &action);
                let again = reduce(&thawed, &action);
                assert!(live.error.is_none());
                assert_eq!(hash_state(&again.state), hash_state(&live.state));
                assert_eq!(again.events, live.events);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn s8_7_it_is_6_6() {
                stands_at(true, 6);
            }

            #[test]
            fn r77_discovers_radiant_felinor_units_each_goes_in_on_its_radiant_face_and_the_6_6_sums_the_radiant_faces() {
                crate::register_all();
                let (s, picks) = fused(true, None);
                let kept = s.unit(P1, 2).expect("the Fuser left its zone");
                assert!(kept.radiant);
                let mut want: Vec<Value> = picks.iter().map(|id| json!({ "defId": id, "radiant": true })).collect();
                want.push(json!({ "defId": FUSER }));
                assert_eq!(js(&fused_id_specs(Some(s.state()), &kept.def_id)), Value::Array(want));
                let mut ids = picks.clone();
                ids.push(FUSER.to_string());
                let faces: Vec<CardFace> = ids.iter().map(|id| def_of(Some(s.state()), id).radiant.clone()).collect();
                let attack: i32 = faces.iter().map(|face| face.attack.unwrap_or(0)).sum();
                let health: i32 = faces.iter().map(|face| face.health.unwrap_or(0)).sum();
                // R77: the Radiant form prints the sums too.
                let fused_face = def_of(Some(s.state()), &kept.def_id).radiant.clone();
                assert_eq!(fused_face.attack, Some(attack));
                assert_eq!(fused_face.health, Some(health));
            }

            #[test]
            fn r387_r65_the_radiant_discovers_never_offer_the_fuser_nor_a_felinor_costing_more_than_3() {
                crate::register_all();
                for n in 0..20 {
                    let mut s = scenario(json!({
                        "seed": format!("fuser-radiant-cheap-{n}"),
                        "p1": { "hand": [card_spec(FUSER, true), FILLER] },
                    }));
                    s.play(FUSER, json!({}));
                    for id in s.prompt_modes() {
                        assert!(cheap_enough(&id), "{id}");
                        assert!(query_cost(&crate::card_def(&id)) <= 3, "{id}");
                    }
                }
            }
        }

        /// R767000: the script kept for v0.5.2 replays, whose Discovers had no cost limit.
        mod v0_5_2 {
            use super::*;

            #[test]
            fn r767000_a_game_on_v0_5_2_may_offer_a_felinor_that_costs_4() {
                crate::under_kept(FUSER, crate::scripts::classic_plus::c030_felinor_fuser::script_v0_5_2(), || {
                    let mut costly = false;
                    for n in 0..30 {
                        let mut s = scenario(json!({ "seed": format!("fuser-kept-{n}"), "p1": { "hand": [FUSER, FILLER] } }));
                        s.play(FUSER, json!({}));
                        let ids = s.prompt_modes();
                        assert!(ids.iter().all(|id| is_felinor_unit(id)));
                        costly |= ids.iter().any(|id| COSTING_4.contains(&id.as_str()));
                    }
                    assert!(costly, "no seed offered a (4) Cost Felinor");
                });
            }
        }
    }
}
