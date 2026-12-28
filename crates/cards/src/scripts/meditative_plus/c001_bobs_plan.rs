//! Meditative+ #1 Bob's Plan (SPEC §8.9 row 1, R5720000, R1185000, R1563003, R2521008, R640, R380, R387, R673, R5355001).
//! THE DISCOVER (R5720000): three of the Wincon pool (non-token cards of shipped sets, R380; never this
//! card, R387), drawn by the match rng at the cast, nothing added before the pick. The pick gets one R673
//! Glitch roll (`glitch_or_not`, no draw while no System card was played); a Glitch is added alone.
//! THE COMPANION: the card `WINCON_PLANS` names for the pick, added after it; Aestheticize the Game
//! Discovers one of three (R1563003); Alteran Reach's is Star Chart (R2521008); Glimpse's is Infinite
//! Reserves (R3569006); Singularity's is Stasis Field and Coda Aeterna's Garage Sale (R5720000). Every non-token Wincon card has one; a card
//! the table lacks is still added alone, as a defence. The Radiant face adds both Radiant (R5355001). A
//! full hand burns what does not fit, in that order (§2.4). Quickdraw is a static flag (R640).
//! Kept (R767000): `script_kept_5720` (the random pick, with the table before Singularity's companion),
//! `script_v0_5_11` (Alteran Reach with no plan) and `script_v0_4_0f` (Spa Day M #20's only plan).
//! R5677000: S++ #39 Coda Aeterna joins its Wincon pool since the Stinkyscape++ set shipped. R1178002: its six M+ #1.k
//! helpers are AI generated tokens. R279: its text names no card, so `refs` is empty and the AI phrase meets the token clause.
//! R60: the offer replays from the seed.

use jackioh_engine::prelude::*;

pub const ID: &str = "meditativeplus-001";

/// R1185000, R1563003: each Wincon card's plans (MP5 D3). One plan is added; several are Discovered.
pub const WINCON_PLANS: &[(&str, &[&str])] = &[
    // M #8 Reach the Summit: levels and mana, M+ #1.1 Base Camp.
    ("meditative-008", &["meditativeplus-001-1"]),
    // S #148 Alteran Reach: the starscape map, M+ #1.5 Star Chart (R2521008).
    ("stinkyscape-148", &["meditativeplus-001-5"]),
    // M #20 Aestheticize the Game: the hero's health, M+ #1.2 Spa Day; the graveyard, M+ #1.3 Garage
    // Sale; the Units' totals, M+ #1.4 Leg Day.
    (
        "meditative-020",
        &[
            "meditativeplus-001-2",
            "meditativeplus-001-3",
            "meditativeplus-001-4",
        ],
    ),
    // S+ #79 A Glimpse into the Endless Sea: no fatigue from the exiled deck, Core #75 Infinite
    // Reserves (R3569006).
    ("stinkyscapeplus-079", &["core-075"]),
    // FvH #196 Plagiarized: Singularity: holding the field until it wins, M+ #1.6 Stasis Field (R5720000).
    ("felinorsvshumans-196", &["meditativeplus-001-6"]),
    // S++ #39 Coda Aeterna: an empty hand, deck and board when it dies, M+ #1.3 Garage Sale empties the
    // hand (R5720000).
    ("stinkyscapeplusplus-039", &["meditativeplus-001-3"]),
];

/// A table of Wincon cards and their plans, as `WINCON_PLANS`.
type Plans = &'static [(&'static str, &'static [&'static str])];

/// R767000: `WINCON_PLANS` through v0.5.11, before Alteran Reach had its Star Chart (R2521008).
const WINCON_PLANS_V0_5_11: Plans = &[
    ("meditative-008", &["meditativeplus-001-1"]),
    (
        "meditative-020",
        &[
            "meditativeplus-001-2",
            "meditativeplus-001-3",
            "meditativeplus-001-4",
        ],
    ),
];

/// R767000: `WINCON_PLANS` through #5720, before Singularity had its Stasis Field (R5720000).
const WINCON_PLANS_KEPT_5720: Plans = &[
    ("meditative-008", &["meditativeplus-001-1"]),
    ("stinkyscape-148", &["meditativeplus-001-5"]),
    (
        "meditative-020",
        &[
            "meditativeplus-001-2",
            "meditativeplus-001-3",
            "meditativeplus-001-4",
        ],
    ),
    ("stinkyscapeplus-079", &["core-075"]),
];

/// The step a Discovered plan's answer re-enters.
const PLAN: &str = "plan";
/// R5720000: the step the Wincon Discover's answer re-enters.
const WINCON: &str = "wincon";

fn plans_in(table: Plans, def_id: &str) -> &'static [&'static str] {
    table
        .iter()
        .find(|(wincon, _)| *wincon == def_id)
        .map_or(&[], |(_, plans)| *plans)
}

pub fn plans_of(def_id: &str) -> &'static [&'static str] {
    plans_in(WINCON_PLANS, def_id)
}

/// The Wincon card, from the pool by the match rng (R380, R60, R673, R3563000).
fn picked_wincon(ctx: &mut EffectContext<'_>) -> Option<String> {
    let pool = crate::query::pool(ID, &json_as(json!({ "tags": ["Wincon"] })));
    pick_generated_unique(
        &mut *ctx.sink.rng,
        &pool,
        Some(&*ctx.sink.state),
        &mut ctx.draw_tally,
    )
    .map(|def| def.id.clone())
}

/// The plan step: a Discovered plan's answer, added (R1563003).
fn add_plan(radiant: bool) -> Hook {
    hook(move |ctx| {
        chosen_options(ctx)
            .into_iter()
            .take(1)
            .map(|plan| add_to_hand(json_as(json!({ "defId": plan, "radiant": radiant }))))
            .collect()
    })
}

/// `picked` and then its companion from `table`: none, one, or a Discover of several (R1185000, R1563003).
fn with_companion(table: Plans, picked: &str, radiant: bool) -> Vec<Effect> {
    let mut out = vec![add_to_hand(json_as(json!({ "defId": picked, "radiant": radiant })))];
    match plans_in(table, picked) {
        [] => {}
        [plan] => out.push(add_to_hand(json_as(json!({ "defId": plan, "radiant": radiant })))),
        plans => out.push(discover_from_catalog(json_as(json!({
            "step": PLAN,
            "query": { "defId": plans, "withTokens": true },
            "count": plans.len(),
            "prompt": if radiant { "Discover a Radiant plan" } else { "Discover a plan" },
            "radiant": radiant,
        })))),
    }
    out
}

/// R5720000: Discover a Wincon card; its answer is Glitch-rolled (R673), then added with its companion.
fn bobs_plan(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            quickdraw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |_| {
            vec![discover_from_catalog(json_as(json!({
                "step": WINCON,
                "query": { "tags": ["Wincon"] },
                "count": DISCOVER_OPTIONS,
                "prompt": if radiant { "Discover a Radiant Wincon" } else { "Discover a Wincon" },
                "radiant": radiant,
            })))]
        })),
        resume: IndexMap::from([
            (
                WINCON,
                hook(move |ctx| {
                    let Some(chosen) = chosen_options(ctx).into_iter().next() else {
                        return vec![];
                    };
                    let Some(def) = find_def(Some(&*ctx.sink.state), &chosen) else {
                        return vec![];
                    };
                    let picked = glitch_or_not(&mut *ctx.sink.rng, def, &*ctx.sink.state).id.clone();
                    if picked == GLITCH_DEF_ID {
                        return vec![add_to_hand(json_as(json!({ "defId": picked, "radiant": radiant })))];
                    }
                    with_companion(WINCON_PLANS, &picked, radiant)
                }),
            ),
            (PLAN, add_plan(radiant)),
        ]),
        ..Script::default()
    }
}

/// R767000: the random pick through #5720; `table`: the plans that version ran.
fn bobs_plan_random_pick(radiant: bool, table: Plans) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            quickdraw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            let Some(picked) = picked_wincon(ctx) else {
                return vec![];
            };
            with_companion(table, &picked, radiant)
        })),
        resume: IndexMap::from([(PLAN, add_plan(radiant))]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: bobs_plan(false),
        radiant: bobs_plan(true),
    }
}

/// R767000, R5720000: Bob's Plan before #5720, one random Wincon card and the plans of the day; `KEPT_SCRIPTS`.
pub fn script_kept_5720() -> CardScripts {
    CardScripts {
        base: bobs_plan_random_pick(false, WINCON_PLANS_KEPT_5720),
        radiant: bobs_plan_random_pick(true, WINCON_PLANS_KEPT_5720),
    }
}

/// R767000: Bob's Plan through v0.5.11, Alteran Reach with no Star Chart (R2521008); `KEPT_SCRIPTS`.
pub fn script_v0_5_11() -> CardScripts {
    CardScripts {
        base: bobs_plan_random_pick(false, WINCON_PLANS_V0_5_11),
        radiant: bobs_plan_random_pick(true, WINCON_PLANS_V0_5_11),
    }
}

/// R767000: Bob's Plan through v0.4.0f, whose plan for M #20 was Spa Day alone.
fn bobs_plan_v0_4_0f(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            quickdraw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            let Some(picked) = picked_wincon(ctx) else {
                return vec![];
            };
            let mut out = vec![add_to_hand(json_as(
                json!({ "defId": picked, "radiant": radiant }),
            ))];
            if let Some(plan) = plans_of(&picked).first() {
                out.push(add_to_hand(json_as(json!({ "defId": plan, "radiant": radiant }))));
            }
            out
        })),
        ..Script::default()
    }
}

pub fn script_v0_4_0f() -> CardScripts {
    CardScripts {
        base: bobs_plan_v0_4_0f(false),
        radiant: bobs_plan_v0_4_0f(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SUMMIT: &str = "meditative-008";
    const AESTHETICIZE: &str = "meditative-020";
    const BASE_CAMP: &str = "meditativeplus-001-1";
    const SPA_DAY: &str = "meditativeplus-001-2";
    const GARAGE_SALE: &str = "meditativeplus-001-3";
    const LEG_DAY: &str = "meditativeplus-001-4";
    const ALTERAN_REACH: &str = "stinkyscape-148";
    const STAR_CHART: &str = "meditativeplus-001-5";
    /// S+ #79 A Glimpse into the Endless Sea (plan: Core #75 Infinite Reserves, R3569006).
    const GLIMPSE: &str = "stinkyscapeplus-079";
    const INFINITE_RESERVES: &str = "core-075";
    /// FvH #196 Plagiarized: Singularity (companion: M+ #1.6 Stasis Field, R5720000).
    const SINGULARITY: &str = "felinorsvshumans-196";
    const STASIS_FIELD: &str = "meditativeplus-001-6";
    /// S++ #39 Coda Aeterna (companion: M+ #1.3 Garage Sale, R5720000), since Stinkyscape++ ships (R5677000).
    const CODA_AETERNA: &str = "stinkyscapeplusplus-039";
    /// Each Wincon card with one companion, and that companion.
    const SINGLE: [(&str, &str); 5] = [
        (SUMMIT, BASE_CAMP),
        (ALTERAN_REACH, STAR_CHART),
        (GLIMPSE, INFINITE_RESERVES),
        (SINGULARITY, STASIS_FIELD),
        (CODA_AETERNA, GARAGE_SALE),
    ];

    fn casting(seed: &str, radiant: bool, hand_extra: usize) -> Scenario {
        crate::register_all();
        let mut hand = vec![json!(card_spec(ID, radiant))];
        hand.extend(std::iter::repeat_n(json!(FILLER), hand_extra));
        scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "library": [FILLER, FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER] },
        }))
    }

    fn added(s: &Scenario) -> Vec<CardInstance> {
        s.hand(P1)
            .into_iter()
            .filter(|card| card.def_id != FILLER)
            .collect()
    }

    /// R5720000: a cast Bob's Plan whose Discover offers `wincon`, searched over the seeds.
    fn casting_offering(wincon: &str, radiant: bool, hand_extra: usize) -> Scenario {
        for n in 0..SEED_SEARCH_BOUND {
            let mut s = casting(&format!("bobs-plan-offering-{n}"), radiant, hand_extra);
            s.play(ID, json!({}));
            if s.prompt_modes().iter().any(|offered| offered == wincon) {
                return s;
            }
        }
        panic!("no seed offers {wincon}");
    }

    /// R767000: an uncast Bob's Plan whose random pick (the kept scripts) lands on `wincon`.
    fn casting_for(wincon: &str, radiant: bool, hand_extra: usize) -> Scenario {
        for n in 0..SEED_SEARCH_BOUND {
            let seed = format!("bobs-plan-for-{n}");
            let mut s = casting(&seed, radiant, hand_extra);
            s.play(ID, json!({}));
            if s.hand(P1)
                .iter()
                .chain(s.pile(P1, "graveyard").iter())
                .any(|card| card.def_id == wincon)
            {
                return casting(&seed, radiant, hand_extra);
            }
        }
        panic!("no seed picks {wincon}");
    }

    fn non_token_wincon_cards() -> Vec<String> {
        crate::CATALOG
            .values()
            .filter(|def| def.tags.contains(&Tag::Wincon) && !def.token)
            .map(|def| def.id.clone())
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r640_it_is_quickdraw() {
            assert_eq!(script().base.flags().quickdraw, Some(true));
        }

        /// R5720000 (rule 15): a Wincon card that ships without a companion fails here.
        #[test]
        fn r5720000_every_non_token_wincon_card_has_a_companion() {
            let wincons = non_token_wincon_cards();
            assert!(wincons.len() >= 6, "{wincons:?}");
            for wincon in wincons {
                let plans = plans_of(&wincon);
                assert!(!plans.is_empty(), "{wincon} is a Wincon card with no companion in WINCON_PLANS");
                for plan in plans {
                    assert!(crate::CATALOG.contains_key(*plan), "{wincon}'s companion {plan} is not in the catalog");
                }
            }
        }

        #[test]
        fn r5720000_the_plan_table_pairs_each_wincon_card_with_its_companion() {
            for (wincon, plan) in SINGLE {
                assert_eq!(plans_of(wincon), &[plan], "{wincon}");
            }
            assert_eq!(plans_of(AESTHETICIZE), &[SPA_DAY, GARAGE_SALE, LEG_DAY]);
            assert_eq!(WINCON_PLANS.len(), 6);
        }

        #[test]
        fn r5720000_three_wincon_cards_are_offered_and_nothing_is_added_before_the_pick() {
            let wincons = non_token_wincon_cards();
            for n in 0..8 {
                let mut s = casting(&format!("bobs-plan-offer-{n}"), false, 1);
                s.play(ID, json!({}));
                let offered = s.prompt_modes();
                assert_eq!(offered.len(), DISCOVER_OPTIONS as usize, "seed {n}");
                let mut distinct = offered.clone();
                distinct.sort();
                distinct.dedup();
                assert_eq!(distinct.len(), offered.len(), "seed {n}: {offered:?}");
                assert!(offered.iter().all(|id| wincons.contains(id)), "seed {n}: {offered:?}");
                assert!(added(&s).is_empty(), "seed {n}: nothing before the pick");
            }
        }

        #[test]
        fn r5720000_the_chosen_card_and_its_companion_are_added_in_order() {
            for (wincon, plan) in SINGLE {
                let mut s = casting_offering(wincon, false, 1);
                s.answer(pick::mode(wincon));
                assert!(s.state().pending.is_none(), "{wincon}: one companion, no second prompt");
                let cards = added(&s);
                assert_eq!(def_ids(&cards), vec![wincon, plan]);
                assert!(cards.iter().all(|card| !card.radiant), "the base face adds them base");
            }
        }

        #[test]
        fn r2521008_alteran_reach_comes_with_a_star_chart_and_no_second_prompt() {
            let mut s = casting_offering(ALTERAN_REACH, false, 1);
            s.answer(pick::mode(ALTERAN_REACH));
            assert_no_prompt(&s);
            assert_eq!(def_ids(&added(&s)), vec![ALTERAN_REACH, STAR_CHART]);
        }

        #[test]
        fn r3569006_a_glimpse_into_the_endless_sea_comes_with_infinite_reserves() {
            let mut s = casting_offering(GLIMPSE, false, 1);
            s.answer(pick::mode(GLIMPSE));
            assert!(s.state().pending.is_none(), "one plan: no Discover");
            assert_eq!(def_ids(&added(&s)), vec![GLIMPSE, INFINITE_RESERVES]);
        }

        #[test]
        fn r1563003_aestheticize_the_game_still_discovers_one_of_its_three_helpers() {
            for plan in [SPA_DAY, GARAGE_SALE, LEG_DAY] {
                let mut s = casting_offering(AESTHETICIZE, false, 1);
                s.answer(pick::mode(AESTHETICIZE));
                let mut offered = s.prompt_modes();
                offered.sort();
                assert_eq!(offered, vec![SPA_DAY, GARAGE_SALE, LEG_DAY]);
                assert_eq!(def_ids(&added(&s)), vec![AESTHETICIZE], "the helper waits for the answer");
                s.answer(pick::mode(plan));
                assert_eq!(def_ids(&added(&s)), vec![AESTHETICIZE, plan]);
                assert!(added(&s).iter().all(|card| !card.radiant));
            }
        }

        #[test]
        fn r60_the_offer_replays_from_the_seed() {
            let offer = |seed: &str| {
                let mut s = casting(seed, false, 1);
                s.play(ID, json!({}));
                s.prompt_modes()
            };
            for n in 0..8 {
                let seed = format!("bobs-plan-replay-{n}");
                assert_eq!(offer(&seed), offer(&seed));
            }
        }

        #[test]
        fn r5720000_a_glitch_is_added_alone() {
            let mut s = casting_offering(SUMMIT, false, 1);
            s.state_mut().system_plays = Some(GLITCH_ODDS_DENOMINATOR / GLITCH_ODDS_PER_SYSTEM_PLAY);
            s.answer(pick::mode(SUMMIT));
            assert_no_prompt(&s);
            assert_eq!(def_ids(&added(&s)), vec![GLITCH_DEF_ID], "no companion with a Glitch");
        }

        #[test]
        fn r3569006_the_card_joins_the_pool_once_its_set_ships() {
            crate::register_all();
            // R1420: Stinkyscape+ ships, so its Wincon card is in the pool.
            assert!(set_ships(SetName::StinkyscapePlus));
            let pool = crate::query::pool(ID, &json_as(json!({ "tags": ["Wincon"] })));
            assert!(pool.iter().any(|def| def.id == GLIMPSE), "{} ids", pool.len());
        }

        /// R5720000, R279: the text names no card, so `refs` is empty; the companions are the Engine cell's.
        #[test]
        fn r5720000_the_text_names_no_card() {
            let def = &crate::CATALOG[ID];
            assert_eq!(def.base.text, "Discover a Wincon. Add its companion to your hand.");
            assert_eq!(
                def.radiant.text,
                "Discover a Radiant Wincon. Add its Radiant companion to your hand."
            );
            assert!(def.refs.is_none());
        }

        #[test]
        fn r1185000_a_full_hand_burns_the_companion_then_the_card() {
            let mut s = casting_offering(SUMMIT, false, 9);
            s.answer(pick::mode(SUMMIT));
            assert_eq!(def_ids(&added(&s)), vec![SUMMIT], "the Wincon card fits, its companion burns");
            assert!(s.pile(P1, "graveyard").iter().any(|card| card.def_id == BASE_CAMP));
            let mut s = casting_offering(SUMMIT, false, 10);
            s.answer(pick::mode(SUMMIT));
            assert!(added(&s).is_empty());
            let burned = def_ids(&s.pile(P1, "graveyard"));
            assert_eq!(burned.len(), 3, "the card, its companion and Bob's Plan itself: {burned:?}");
            let mut s = casting_offering(AESTHETICIZE, false, 9);
            s.answer(pick::mode(AESTHETICIZE));
            s.answer(pick::mode(LEG_DAY));
            assert_eq!(def_ids(&added(&s)), vec![AESTHETICIZE]);
            assert!(s.pile(P1, "graveyard").iter().any(|card| card.def_id == LEG_DAY));
        }

        #[test]
        fn r1185000_a_wincon_card_the_plan_table_does_not_name_is_added_alone() {
            crate::register_all();
            let face = json!({ "keywords": [], "text": "fx-wincon" });
            let wincon: CardDef = json_as(json!({
                "id": "fx-wincon", "index": "fx-wincon", "name": "fx-wincon", "set": "Core",
                "type": "Spell", "tags": ["Wincon"], "rarity": "Common", "token": false, "cost": 0,
                "base": face, "radiant": face,
            }));
            // Every Wincon card out, so fx-wincon is the pool's one card and the Discover's one offer.
            let catalog: CardDefs = registered_catalog()
                .iter()
                .filter(|(_, def)| !def.tags.contains(&Tag::Wincon))
                .map(|(id, def)| (id.clone(), def.clone()))
                .chain([(wincon.id.clone(), wincon)])
                .collect();
            register_catalog(catalog);
            let mut scripts = registered_scripts();
            scripts.insert(
                "fx-wincon".to_string(),
                CardScripts {
                    base: Script::default(),
                    radiant: Script::default(),
                },
            );
            register_scripts(scripts);
            let mut s = scenario(json!({
                "p1": { "hand": [ID, FILLER], "library": [FILLER, FILLER] },
                "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
            }));
            s.play(ID, json!({}));
            assert_eq!(s.prompt_modes(), vec!["fx-wincon"]);
            s.answer(pick::mode("fx-wincon"));
            assert_no_prompt(&s);
            assert_eq!(def_ids(&added(&s)), vec!["fx-wincon"]);
            clear_overrides();
        }

        /// R767000, R5720000: the script kept for #5720 picks one Wincon card at random, with no prompt,
        /// and its table has no companion for Singularity.
        #[test]
        fn r767000_the_script_kept_for_5720_picks_one_wincon_card_at_random() {
            assert!(plans_in(WINCON_PLANS_KEPT_5720, SINGULARITY).is_empty());
            assert!(plans_in(WINCON_PLANS_KEPT_5720, CODA_AETERNA).is_empty());
            crate::under_kept(ID, script_kept_5720(), || {
                let mut s = casting_for(SINGULARITY, false, 1);
                s.play(ID, json!({}));
                assert_no_prompt(&s);
                assert_eq!(def_ids(&added(&s)), vec![SINGULARITY]);
                let mut s = casting_for(SUMMIT, false, 1);
                s.play(ID, json!({}));
                assert_no_prompt(&s);
                assert_eq!(def_ids(&added(&s)), vec![SUMMIT, BASE_CAMP]);
            });
        }

        /// R767000: the script kept for v0.5.11 and before adds Alteran Reach alone.
        #[test]
        fn r767000_the_script_kept_for_v0_5_11_adds_alteran_reach_with_no_star_chart() {
            assert!(plans_in(WINCON_PLANS_V0_5_11, ALTERAN_REACH).is_empty());
            crate::under_kept(ID, script_v0_5_11(), || {
                let mut s = casting_for(ALTERAN_REACH, false, 1);
                s.play(ID, json!({}));
                assert_no_prompt(&s);
                assert_eq!(def_ids(&added(&s)), vec![ALTERAN_REACH]);
            });
        }

        /// R767000: the script kept for v0.4.0f and before is Quickdraw, adds Spa Day alone for M #20.
        #[test]
        fn r767000_the_script_kept_for_v0_4_0f_is_quickdraw_and_adds_spa_day_alone_with_aestheticize_the_game() {
            assert_eq!(script_v0_4_0f().base.flags().quickdraw, Some(true));
            assert_eq!(script_v0_4_0f().radiant.flags().quickdraw, Some(true));
            crate::under_kept(ID, script_v0_4_0f(), || {
                let mut s = casting_for(AESTHETICIZE, false, 1);
                s.play(ID, json!({}));
                assert!(s.state().pending.is_none(), "no Discover");
                let cards = added(&s);
                assert_eq!(def_ids(&cards), vec![AESTHETICIZE, SPA_DAY]);
                assert!(cards.iter().all(|card| !card.radiant), "the base face adds them base");
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r640_the_radiant_face_is_quickdraw() {
            assert_eq!(script().radiant.flags().quickdraw, Some(true));
        }

        #[test]
        fn r5720000_the_chosen_card_and_its_companion_are_both_radiant() {
            for (wincon, plan) in SINGLE {
                let mut s = casting_offering(wincon, true, 1);
                s.answer(pick::mode(wincon));
                let cards = added(&s);
                assert_eq!(def_ids(&cards), vec![wincon, plan]);
                assert!(cards.iter().all(|card| card.radiant), "{wincon}");
            }
        }

        #[test]
        fn r1563003_radiant_aestheticize_the_game_discovers_its_plans_radiant() {
            for plan in [SPA_DAY, GARAGE_SALE, LEG_DAY] {
                let mut s = casting_offering(AESTHETICIZE, true, 1);
                s.answer(pick::mode(AESTHETICIZE));
                let mut offered = s.prompt_modes();
                offered.sort();
                assert_eq!(offered, vec![SPA_DAY, GARAGE_SALE, LEG_DAY]);
                assert_eq!(
                    def_ids(&added(&s)),
                    vec![AESTHETICIZE],
                    "the plan waits for the answer"
                );
                s.answer(pick::mode(plan));
                let cards = added(&s);
                assert_eq!(def_ids(&cards), vec![AESTHETICIZE, plan]);
                assert!(cards.iter().all(|card| card.radiant));
            }
        }

        #[test]
        fn r1563003_a_radiant_aestheticize_the_game_discovers_a_radiant_helper() {
            let mut s = casting_offering(AESTHETICIZE, true, 1);
            s.answer(pick::mode(AESTHETICIZE));
            s.answer(pick::mode(GARAGE_SALE));
            let cards = added(&s);
            assert_eq!(def_ids(&cards), vec![AESTHETICIZE, GARAGE_SALE]);
            assert!(cards.iter().all(|card| card.radiant));
        }

        #[test]
        fn r3569006_a_radiant_glimpse_comes_with_a_radiant_infinite_reserves() {
            let mut s = casting_offering(GLIMPSE, true, 1);
            s.answer(pick::mode(GLIMPSE));
            assert!(s.state().pending.is_none(), "one plan: no Discover");
            let cards = added(&s);
            assert_eq!(def_ids(&cards), vec![GLIMPSE, INFINITE_RESERVES]);
            assert!(cards.iter().all(|card| card.radiant));
        }

        #[test]
        fn r5720000_a_radiant_glitch_is_added_alone() {
            let mut s = casting_offering(SINGULARITY, true, 1);
            s.state_mut().system_plays = Some(GLITCH_ODDS_DENOMINATOR / GLITCH_ODDS_PER_SYSTEM_PLAY);
            s.answer(pick::mode(SINGULARITY));
            assert_eq!(def_ids(&added(&s)), vec![GLITCH_DEF_ID]);
        }

        /// R767000: the Radiant face of the script kept for #5720 adds both Radiant.
        #[test]
        fn r767000_the_radiant_script_kept_for_5720_adds_both_radiant() {
            crate::under_kept(ID, script_kept_5720(), || {
                let mut s = casting_for(ALTERAN_REACH, true, 1);
                s.play(ID, json!({}));
                assert_no_prompt(&s);
                let cards = added(&s);
                assert_eq!(def_ids(&cards), vec![ALTERAN_REACH, STAR_CHART]);
                assert!(cards.iter().all(|card| card.radiant));
            });
        }

        /// R767000: the Radiant face of the script kept for v0.4.0f adds both Radiant.
        #[test]
        fn r767000_the_radiant_script_kept_for_v0_4_0f_adds_both_radiant() {
            crate::under_kept(ID, script_v0_4_0f(), || {
                let mut s = casting_for(AESTHETICIZE, true, 1);
                s.play(ID, json!({}));
                assert!(s.state().pending.is_none(), "no Discover");
                let cards = added(&s);
                assert_eq!(def_ids(&cards), vec![AESTHETICIZE, SPA_DAY]);
                assert!(cards.iter().all(|card| card.radiant));
            });
        }
    }
}
