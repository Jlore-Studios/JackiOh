//! Stinkyscape #109 xxFreshJack (SPEC §8.10 row 109; §6.3, §10.6, E12, R1, R70, R101, R366, R387, R452, R453,
//! R767000, R1841003, R2657002, R3538001, R3538005, R5558000, R5559000, R1846000, R1846001, R5691002,
//! R2777000, R4082000, R9533000, R9533001). Tribute is the play validator's, read off `staticFlags.tribute`;
//! until #9280 it was lowered 1 per Float of its owner while it waited in hand, never in the deck, never
//! below 0 (`float_lowers_tribute`). Cry: the pool is the 10 cards, tokens included, with the highest adjusted
//! win rates of the last two major lines, each as it stood then (`top_win_rate_ids`). Base casts one at random
//! (`cast_random`): free, a play for every rule, every choice random. Radiant Discovers one of three and casts
//! it Radiant with its caster's choices (`cast_new`).

use jackioh_engine::effects::{CastRandomArgs, CastRandomQuery, cast_random};
use jackioh_engine::prelude::*;

use crate::top_win_rates::top_win_rate_ids;

pub const ID: &str = "stinkyscape-109";

/// The resume step the Radiant Discover's answer comes back to (§10.6).
const PICKED: &str = "picked";

const PROMPT: &str = "xxFreshJack: Discover a Radiant card to cast";
/// Through #9533, when the card printed BUSTED.
const PROMPT_BEFORE_9533: &str = "xxFreshJack: Discover a Radiant BUSTED card to cast";

/// R9533000: the ten of the game's own version (R9533001).
fn top_ten() -> CatalogQueryArgs {
    named_alone(&top_win_rate_ids(catalog_version()))
}

/// The pool of exactly `ids`: a card's id names its past versions too (R3538002), so they are left out.
fn named_alone(ids: &[String]) -> CatalogQueryArgs {
    let others: Vec<String> = ids
        .iter()
        .filter(|id| split_past_id(id).is_none())
        .flat_map(|id| past_ids_of(id))
        .collect();
    json_as(json!({ "defId": ids, "excludeDefId": others, "past": "also" }))
}

/// R5559000: a card of any set, current or past, that is S tier of record and Busted; the kept script's.
/// Typed, as `busted_anywhere_tier_only` is: a query spelled `"tier"` would have each refresh of the record
/// claim this card (`reads_win_rate_record`), which reads it only in old games.
fn busted_anywhere() -> CatalogQueryArgs {
    CatalogQueryArgs {
        complexity: Some(OneOrMany::One(Complexity::Busted)),
        ..busted_anywhere_tier_only()
    }
}

/// R3538005: the pool as it stood with S tier alone; the kept script's.
fn busted_anywhere_tier_only() -> CatalogQueryArgs {
    CatalogQueryArgs {
        tier: Some(OneOrMany::One(CardTier::S)),
        every_set: Some(true),
        past: Some(PastPool::Also),
        ..CatalogQueryArgs::default()
    }
}

/// "Tribute 2" (R101, R366: printed, declared nowhere), as before issue #5691.
const TRIBUTE: i32 = 2;
const TRIBUTE_BEFORE_9280: i32 = 3;
const TRIBUTE_V0_6_9G: i32 = 1;

/// `base`'s faces played for `tribute` Units; `float`: whether the Float line is printed (R1841003).
fn tributed_on(mut scripts: CardScripts, tribute: i32, float: bool) -> CardScripts {
    for face in [&mut scripts.base, &mut scripts.radiant] {
        face.static_flags = Some(StaticFlags {
            tribute: Some(tribute),
            ..StaticFlags::default()
        });
        if float {
            face.hand_triggers = vec![float_lowers_tribute("stinkyscape-109-float-hand")];
        }
    }
    scripts
}

pub fn script() -> CardScripts {
    tributed_on(casting_from(top_ten, PROMPT), TRIBUTE, false)
}

/// R767000: before #9533, the S tier and Busted pool.
pub fn script_before_9533() -> CardScripts {
    tributed_on(casting_from(busted_anywhere, PROMPT_BEFORE_9533), TRIBUTE, false)
}

pub fn script_before_9280() -> CardScripts {
    tributed_on(casting_from(busted_anywhere, PROMPT_BEFORE_9533), TRIBUTE_BEFORE_9280, true)
}

/// R767000: before #5691.
pub fn script_before_5691() -> CardScripts {
    tributed_on(casting_from(busted_anywhere, PROMPT_BEFORE_9533), TRIBUTE, true)
}

/// R767000, R5559000: v0.6.9o through v0.7.2c, before #5559, Tribute 2 with the Float line on the
/// tier-only pool.
pub fn script_before_5559() -> CardScripts {
    tributed_on(script_v0_6_6h(), TRIBUTE, true)
}

/// R767000: v0.6.6h-v0.6.9n had Tribute 1 and no Float line.
pub fn script_v0_6_9n() -> CardScripts {
    tributed_on(script_v0_6_6h(), TRIBUTE_V0_6_9G, false)
}

/// R767000: through v0.6.6h, no Tribute and the tier-only pool.
pub fn script_v0_6_6h() -> CardScripts {
    casting_from(busted_anywhere_tier_only, PROMPT_BEFORE_9533)
}

/// Both faces' Cry on `pool`, read as it runs, so a fold reads its own version's.
fn casting_from(pool: fn() -> CatalogQueryArgs, prompt: &'static str) -> CardScripts {
    CardScripts {
        base: Script {
            cry: Some(hook(move |_ctx| {
                vec![cast_random(CastRandomArgs {
                    query: CastRandomQuery::Fixed(Box::new(pool())),
                    count: None,
                    radiant: None,
                    target_enemies: None,
                    afterward: None,
                })]
            })),
            ..Script::default()
        },
        radiant: Script {
            cry: Some(hook(move |_ctx| {
                vec![discover_from_catalog(DiscoverFromCatalogArgs {
                    step: PICKED.to_string(),
                    query: Some(pool()),
                    prompt: Some(prompt.to_string()),
                    radiant: Some(true),
                    ..DiscoverFromCatalogArgs::default()
                })]
            })),
            resume: IndexMap::from([(
                PICKED,
                hook(|ctx| {
                    let Some(picked) = chosen_options(ctx).into_iter().next() else {
                        return vec![];
                    };
                    vec![cast_new(json_as(json!({ "def": picked, "radiant": true })))]
                }),
            )]),
            ..Script::default()
        },
    }
}

/// R767000: through v0.5.13g, the code-line BUSTED pool; the release re-tags its `KEPT_SCRIPTS` row.
pub fn script_v0_5_13g() -> CardScripts {
    CardScripts {
        base: Script {
            cry: Some(hook(|_ctx| {
                vec![cast_random(CastRandomArgs {
                    query: CastRandomQuery::Fixed(Box::new(json_as(json!({
                        "busted": true,
                        "everySet": true,
                    })))),
                    count: None,
                    radiant: None,
                    target_enemies: None,
                    afterward: None,
                })]
            })),
            ..Script::default()
        },
        radiant: Script {
            cry: Some(hook(|_ctx| {
                vec![discover_from_catalog(json_as(json!({
                    "step": PICKED,
                    "query": { "busted": true, "everySet": true },
                    "prompt": "xxFreshJack: Discover a Radiant BUSTED card to cast",
                    "radiant": true,
                })))]
            })),
            resume: IndexMap::from([(
                PICKED,
                hook(|ctx| {
                    let Some(picked) = chosen_options(ctx).into_iter().next() else {
                        return vec![];
                    };
                    vec![cast_new(json_as(json!({ "def": picked, "radiant": true })))]
                }),
            )]),
            ..Script::default()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::catalog::is_busted;
    use jackioh_engine::play_choices::tribute_cost_of;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 1/1";
    const SECOND: &str = "stand-in (1) 2/2";
    const BODIES: [&str; 2] = [BODY, SECOND];

    fn board(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": [{ "def": BODY, "lane": 2 }, { "def": SECOND, "lane": 3 }],
                "library": filler(8),
            },
            "p2": { "hand": [FILLER], "library": filler(8) },
        }));
        s.state_mut().players.p1.auto_end_turn = Some(false);
        s
    }

    fn cast_since(s: &Scenario, from: usize) -> Vec<(String, bool, i32)> {
        s.events()[from..]
            .iter()
            .filter_map(|event| match event {
                GameEvent::CardPlayed {
                    player: P1,
                    instance_id,
                    def_id,
                    cost_paid,
                    ..
                } if def_id != ID => Some((def_id.clone(), s.card(instance_id.as_str()).radiant, *cost_paid)),
                _ => None,
            })
            .collect()
    }

    fn discovered(s: &Scenario) -> Vec<String> {
        let pending = s.state().pending.clone().expect("the Discover");
        assert_eq!(pending.kind, PromptKind::Discover);
        assert_eq!(pending.player_id, P1);
        let options = s.prompt_modes();
        assert_eq!(options.len(), pending.options.len(), "a card option each");
        options
    }

    /// R9533000: exactly the ten, tokens and past versions among them, unshifted by the pool probe.
    #[test]
    fn r9533000_the_pool_is_exactly_the_ten() {
        crate::register_all();
        let mut ten = top_win_rate_ids(crate::CATALOG_VERSION);
        let mut pool: Vec<String> =
            with_pool_shift(0, || query(&top_ten()).iter().map(|def| def.id.clone()).collect());
        ten.sort();
        pool.sort();
        assert_eq!(pool, ten);
        assert!(!pool.iter().any(|id| past_card_of(id) == ID), "never itself");
        assert!(pool.iter().any(|id| crate::card_def(past_card_of(id)).token), "tokens included");
    }

    /// R9533000: a current card named does not bring its past versions along.
    #[test]
    fn r9533000_a_card_named_is_itself_alone_and_a_past_version_named_is_that_one() {
        crate::register_all();
        let past = past_ids_of(ID).first().cloned().expect("a past xxFreshJack");
        for named in [ID.to_string(), past] {
            let pool: Vec<String> = with_pool_shift(0, || {
                query(&named_alone(std::slice::from_ref(&named))).iter().map(|def| def.id.clone()).collect()
            });
            assert_eq!(pool, vec![named]);
        }
    }

    #[test]
    fn r9533000_base_casts_one_of_the_ten_free_at_random() {
        crate::register_all();
        let ten = top_win_rate_ids(crate::CATALOG_VERSION);
        let run = |seed: &str| {
            let mut s = board(false, seed);
            let from = s.events().len();
            s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
            assert!(s.state().pending.is_none(), "a random cast asks nothing (R452)");
            cast_since(&s, from).into_iter().next().expect("a cast")
        };
        let mut seen: Vec<String> = Vec::new();
        for n in 0..12 {
            let seed = format!("xxfreshjack-ten-{n}");
            let (def_id, radiant, paid) = run(&seed);
            assert!(ten.contains(&def_id), "{def_id}");
            assert_eq!((radiant, paid), (false, 0), "{def_id}: free, and a play (R70)");
            assert_eq!(run(&seed).0, def_id, "the seed decides");
            seen.push(def_id);
        }
        assert!(seen.iter().any(|def_id| *def_id != seen[0]), "{seen:?}");
    }

    #[test]
    fn r9533000_radiant_discovers_three_of_the_ten_and_casts_the_pick_radiant() {
        crate::register_all();
        let ten = top_win_rate_ids(crate::CATALOG_VERSION);
        let mut s = board(true, "xxfreshjack-ten-radiant");
        s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
        let options = discovered(&s);
        assert_eq!(options.len(), DISCOVER_OPTIONS as usize);
        assert!(options.iter().all(|def_id| ten.contains(def_id)), "{options:?}");
        let from = s.events().len();
        s.answer(json!(options[0].clone()));
        while let Some(prompt) = s.state().pending.clone() {
            s.answer(json!(prompt.options[0].key));
        }
        let cast = cast_since(&s, from);
        assert_eq!(cast.first(), Some(&(options[0].clone(), true, 0)), "{cast:?}");
    }

    /// Runs under the catalog of the last version before issue #9533 but one: its records, lists and scripts.
    fn before_9533<T>(run: impl FnOnce() -> T) -> T {
        crate::register_all();
        let shipped = crate::shipped_catalog("v0.10.0k").expect("v0.10.0k is carried");
        jackioh_engine::catalog::with_shipped(Some(shipped), run)
    }

    /// R9533001: a game of a version before the table folds on the S tier and Busted pool.
    #[test]
    fn r9533001_a_fold_before_issue_9533_casts_from_the_old_pool() {
        before_9533(|| {
            let mut s = board(false, "xxfreshjack-fold-9533");
            let from = s.events().len();
            s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
            let cast = cast_since(&s, from);
            assert_eq!(cast.len(), 1, "{cast:?}");
            assert_eq!(past_card_of(&cast[0].0), YATES, "{cast:?}");
            let mut s = board(true, "xxfreshjack-fold-9533-radiant");
            s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
            let prompt = s.state().pending.clone().expect("the Discover").prompt;
            assert_eq!(prompt, PROMPT_BEFORE_9533);
        });
    }

    #[test]
    fn r3538005_base_casts_an_s_tier_card_or_past_version_never_itself() {
        before_9533(|| {
        crate::register_all();
        let run = || {
            let mut s = board(false, "xxfreshjack");
            let from = s.events().len();
            s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
            assert!(s.state().pending.is_none(), "a random cast asks nothing (R452)");
            cast_since(&s, from)
        };
        let cast = run();
        assert_eq!(cast.len(), 1, "{cast:?}");
        let (def_id, radiant, paid) = &cast[0];
        assert_eq!(tier_of_record(def_id), Some(CardTier::S), "{def_id}");
        assert_ne!(past_card_of(def_id), ID, "{def_id}");
        assert!(!radiant);
        assert_eq!(*paid, 0, "free, and a play (R70)");
        assert_eq!(run(), cast);
        });
    }

    #[test]
    fn r3538005_the_pool_holds_past_versions_of_s_tier_cards() {
        crate::register_all();
        let pool = query(&busted_anywhere());
        assert!(!pool.is_empty());
        assert!(
            pool.iter().all(|def| tier_of_record(&def.id) == Some(CardTier::S)),
            "every pick is S tier of record"
        );
        assert!(pool.iter().all(|def| past_card_of(&def.id) != ID));
        assert!(
            pool.iter().any(|def| split_past_id(&def.id).is_some()),
            "past versions play too"
        );
    }

    #[test]
    fn r3538005_radiant_discovers_one_and_casts_the_past_version_picked() {
        before_9533(|| {
        crate::register_all();
        // The first option is a past version under the found seed, proving a past version plays when
        // picked. Searched, so a pool rotation still finds one.
        let (mut s, options) = (0..100)
            .find_map(|n| {
                let mut s = board(true, &format!("xxfreshjack-radiant-past-{n}"));
                s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
                let options = discovered(&s);
                split_past_id(&options[0]).is_some().then_some((s, options))
            })
            .expect("a seed whose first option is a past version");
        assert_eq!(options.len(), DISCOVER_OPTIONS as usize);
        assert!(
            options.iter().all(|def_id| tier_of_record(def_id) == Some(CardTier::S)
                && past_card_of(def_id) != ID),
            "{options:?}"
        );
        assert!(
            split_past_id(&options[0]).is_some(),
            "the pick is a past version: {options:?}"
        );
        let me = s.unit(P1, 1).expect("xxFreshJack").id;
        let stats = s.stats(me.as_str());
        assert_eq!((stats.attack, stats.health), (12, 22));
        let from = s.events().len();
        s.answer(json!(discovered(&s)[0].clone()));
        while let Some(prompt) = s.state().pending.clone() {
            s.answer(json!(prompt.options[0].key));
        }
        let cast = cast_since(&s, from);
        assert_eq!(cast.first(), Some(&(options[0].clone(), true, 0)), "{cast:?}");
        });
    }

    #[test]
    fn r101_both_faces_need_tribute_2() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(8) },
                "p2": { "hand": [FILLER], "library": filler(8) },
            }));
            s.expect_refused_with(|s| s.play(ID, json!({ "zone": 1 })), "Tribute");
            let mut s = board(radiant, "xxfreshjack-tribute");
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE);
            s.expect_refused(|s| s.play(ID, json!({ "zone": 1, "tributes": [BODY] })));
            let bodies = [2, 3].map(|lane| s.unit(P1, lane).expect("a body").id);
            let from = s.events().len();
            s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
            let events = &s.events()[from..];
            let cast = events
                .iter()
                .position(|event| matches!(event, GameEvent::CardPlayed { def_id, .. } if def_id != ID))
                .unwrap_or(events.len());
            for body in &bodies {
                let paid = events
                    .iter()
                    .position(|event| matches!(event, GameEvent::Destroyed { instance_id, .. } if instance_id == body));
                assert!(paid.is_some_and(|at| at < cast), "radiant {radiant}: the Tribute took {body} first");
            }
        }
    }

    /// One copy in hand and one in the deck, two bodies on the field, and the ids of the copies.
    fn floating(radiant: bool) -> (Scenario, String, String) {
        let s = scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": [{ "def": BODY, "lane": 2 }, { "def": SECOND, "lane": 3 }],
                "library": [FILLER, FILLER, FILLER, FILLER, card_spec(ID, radiant)],
                "mana": 2,
            },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER, FILLER] },
        }));
        let in_hand = s.hand(P1).into_iter().find(|card| card.def_id == ID).expect("in hand").id;
        let in_deck = s
            .pile(P1, "library")
            .into_iter()
            .find(|card| card.def_id == ID)
            .expect("in the deck")
            .id;
        (s, in_hand, in_deck)
    }

    fn tribute_of(s: &Scenario, id: &str) -> i32 {
        tribute_cost_of(s.state(), s.card(id))
    }

    /// R1841003, R2657002: before #9280 each Float of its owner lowered its Tribute by 1 in hand, never in the
    /// deck.
    #[test]
    fn r1841003_in_the_kept_script_each_float_lowers_its_tribute_by_1_in_hand_never_in_the_deck() {
        crate::under_kept(ID, script_before_9280(), || {
            for radiant in [false, true] {
                let (mut s, in_hand, in_deck) = floating(radiant);
                s.end_turn();
                assert_eq!(
                    (tribute_of(&s, &in_hand), tribute_of(&s, &in_deck)),
                    (TRIBUTE_BEFORE_9280 - 1, TRIBUTE_BEFORE_9280),
                    "radiant {radiant}"
                );
                next_turn_of(&mut s, P1);
                assert_eq!(tribute_of(&s, &in_hand), TRIBUTE_BEFORE_9280 - 1, "radiant {radiant}");
                let bodies = [2, 3].map(|lane| s.unit(P1, lane).expect("a body").id);
                let from = s.events().len();
                s.play(&in_hand, json!({ "zone": 1, "tributes": bodies.clone() }));
                for body in &bodies {
                    assert!(
                        s.events()[from..].iter().any(
                            |event| matches!(event, GameEvent::Destroyed { instance_id, .. } if instance_id == body)
                        ),
                        "radiant {radiant}: two units paid the lowered Tribute"
                    );
                }
            }
        });
    }

    /// R1841003: since #9280 it prints no Float line, so a Float lowers nothing.
    #[test]
    fn r1841003_no_float_lowers_its_tribute() {
        crate::register_all();
        for radiant in [false, true] {
            let (mut s, in_hand, _) = floating(radiant);
            s.end_turn();
            assert_eq!(tribute_of(&s, &in_hand), TRIBUTE, "radiant {radiant}");
        }
    }

    #[test]
    fn r5691002_the_script_kept_before_issue_5691_needs_tribute_2() {
        crate::under_kept(ID, script_before_5691(), || {
            let s = board(false, "xxfreshjack-fold-5691");
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE);
        });
    }

    /// R767000, R5559000: a replay of v0.6.9o to v0.7.2c folds under Tribute 2 with the Float line, as
    /// those versions played it, not under v0.6.6h's no-Tribute script.
    #[test]
    fn r5559000_a_fold_between_v0_6_9o_and_v0_7_2c_needs_tribute_2_and_the_float_line() {
        crate::register_all();
        for version in ["v0.6.9o", "v0.7.0", "v0.7.2c"] {
            let kept = crate::history::past_scripts(&format!("{ID}@{version}")).expect("a kept script");
            for face in [&kept.base, &kept.radiant] {
                let tribute = face.static_flags.as_ref().and_then(|flags| flags.tribute);
                assert_eq!(tribute, Some(TRIBUTE), "{version}");
                assert!(!face.hand_triggers.is_empty(), "{version}: the Float line");
            }
        }
        crate::under_kept(ID, script_before_5559(), || {
            let s = board(false, "xxfreshjack-fold-5559");
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE);
        });
    }

    /// R767000: v0.6.6h-v0.6.9n: one unit paid it and a Float lowered nothing.
    #[test]
    fn r767000_the_script_kept_for_v0_6_9n_needs_tribute_1_and_no_float_lowers_it() {
        let kept = script_v0_6_9n();
        assert!(kept.base.hand_triggers.is_empty() && kept.radiant.hand_triggers.is_empty(), "no Float");
        crate::under_kept(ID, kept, || {
            let mut s = board(false, "xxfreshjack-fold-9g");
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE_V0_6_9G);
            let body = s.unit(P1, 2).expect("the body").id;
            let from = s.events().len();
            s.play(ID, json!({ "zone": 1, "tributes": [BODY] }));
            assert!(
                s.events()[from..]
                    .iter()
                    .any(|event| matches!(event, GameEvent::Destroyed { instance_id, .. } if *instance_id == body)),
                "one unit paid it"
            );
        });
    }

    /// R767000: v0.6.6h and before play it with no Tribute, under the kept script.
    #[test]
    fn issue_4154_the_kept_v0_6_6h_script_asks_no_tribute() {
        crate::under_kept(ID, script_v0_6_6h(), || {
            let mut s = board(false, "xxfreshjack-fold-6e");
            s.play(ID, json!({ "zone": 1 }));
            s.expect_in_zone(ID, "field");
            assert!(s.unit(P1, 2).is_some(), "no unit paid for it");
        });
    }

    /// (800, 1000) is S tier and (550, 1000) A tier of record, as M+ #95 Jc Backed's tests read them.
    fn table(cards: Vec<(&str, i32, i32)>) -> WinRateTable {
        WinRateTable {
            patch: "v9".to_string(),
            source: WinRateSource::Provisional,
            cards: cards
                .into_iter()
                .map(|(id, wins, games)| WinRateRow {
                    id: id.to_string(),
                    wins,
                    games,
                })
                .collect(),
        }
    }

    const VANILLA: &str = "core-008"; // Mr. Vanilla: the crafted current card

    /// The pool's ids, unshifted, so an exact pool reads the same under the pool probe.
    fn xxfreshjack_pool_ids() -> Vec<String> {
        with_pool_shift(0, || query(&busted_anywhere()).iter().map(|def| def.id.clone()).collect())
    }

    #[test]
    fn r5559000_an_s_tier_card_of_101_lines_casts_and_of_100_does_not() {
        crate::under_kept(ID, script_before_9533(), || {
        crate::register_all();
        register_win_rates(table(vec![(VANILLA, 800, 1000)]));
        register_past_defs(vec![]);
        register_code_lines(vec![(VANILLA, 101)]);
        assert_eq!(xxfreshjack_pool_ids(), vec![VANILLA.to_string()]);
        let mut s = board(false, "xxfreshjack-101");
        let from = s.events().len();
        s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
        assert!(s.state().pending.is_none(), "a random cast asks nothing (R452)");
        assert_eq!(
            cast_since(&s, from),
            vec![(VANILLA.to_string(), false, 0)],
            "101 lines is Busted: free, and a play (R70)"
        );
        clear_overrides();

        crate::register_all();
        register_win_rates(table(vec![(VANILLA, 800, 1000)]));
        register_past_defs(vec![]);
        register_code_lines(vec![(VANILLA, 100)]);
        assert!(xxfreshjack_pool_ids().is_empty(), "100 lines is Standard: S tier alone casts nothing");
        let mut s = board(false, "xxfreshjack-100");
        let from = s.events().len();
        s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
        assert_no_prompt(&s);
        assert!(cast_since(&s, from).is_empty(), "an empty pool casts nothing");
        clear_overrides();
        });
    }

    #[test]
    fn r5559000_an_a_tier_card_of_101_lines_casts_nothing() {
        crate::under_kept(ID, script_before_9533(), || {
        crate::register_all();
        register_win_rates(table(vec![(VANILLA, 550, 1000)]));
        register_past_defs(vec![]);
        register_code_lines(vec![(VANILLA, 101)]);
        assert!(xxfreshjack_pool_ids().is_empty(), "A tier is not S tier, at any line count");
        let mut s = board(false, "xxfreshjack-a-tier");
        let from = s.events().len();
        s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
        assert_no_prompt(&s);
        assert!(cast_since(&s, from).is_empty(), "an empty pool casts nothing");
        let mut s = board(true, "xxfreshjack-a-tier-radiant");
        s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
        assert!(s.state().pending.is_none(), "an empty pool opens no Discover");
        clear_overrides();
        });
    }

    /// A crafted past version of Mr Vanilla, judged by its own version "v9" on both counts.
    fn crafted_past() -> String {
        let mut def = crate::card_def(VANILLA).clone();
        def.id = "core-008@v9".to_string();
        let id = def.id.clone();
        register_past_defs(vec![def]);
        id
    }

    fn shipped_v9(busted: bool) {
        let (busted_list, complicated_list) = if busted {
            (vec![VANILLA], vec![])
        } else {
            (vec![], vec![VANILLA])
        };
        register_shipped(vec![
            ShippedCatalog::new("v9", crate::CATALOG.clone(), IndexMap::new()).with_card_lists(
                CardLists {
                    busted: busted_list,
                    complicated: complicated_list,
                    involved: None,
                    standard: None,
                    simple: None,
                },
            ),
        ]);
    }

    #[test]
    fn r5559000_a_past_version_s_tier_and_busted_in_its_own_version_casts() {
        crate::under_kept(ID, script_before_9533(), || {
        crate::register_all();
        let past = crafted_past();
        register_win_rates(table(vec![(past.as_str(), 800, 1000)]));
        register_code_lines(vec![(VANILLA, 7)]);
        shipped_v9(true);
        assert_eq!(xxfreshjack_pool_ids(), vec![past.clone()]);
        let mut s = board(false, "xxfreshjack-past-in");
        let from = s.events().len();
        s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
        assert!(s.state().pending.is_none(), "a random cast asks nothing (R452)");
        assert_eq!(cast_since(&s, from), vec![(past.clone(), false, 0)]);
        let mut s = board(true, "xxfreshjack-past-in-radiant");
        s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
        assert_eq!(discovered(&s), vec![past.clone()], "the Discover offers only what the pool holds");
        let from = s.events().len();
        s.answer(json!(past.clone()));
        while let Some(prompt) = s.state().pending.clone() {
            s.answer(json!(prompt.options[0].key));
        }
        assert_eq!(cast_since(&s, from), vec![(past, true, 0)], "cast Radiant (E12, R453)");
        clear_overrides();
        });
    }

    #[test]
    fn r5559000_a_past_version_busted_today_but_not_in_its_own_list_does_not_cast() {
        crate::under_kept(ID, script_before_9533(), || {
        crate::register_all();
        let past = crafted_past();
        register_win_rates(table(vec![(past.as_str(), 800, 1000)]));
        register_code_lines(vec![(VANILLA, 124)]);
        shipped_v9(false);
        assert!(
            xxfreshjack_pool_ids().is_empty(),
            "124 lines today is Busted, but its own version lists it complicated-only"
        );
        let mut s = board(false, "xxfreshjack-past-out");
        let from = s.events().len();
        s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
        assert_no_prompt(&s);
        assert!(cast_since(&s, from).is_empty(), "an empty pool casts nothing");
        let mut s = board(true, "xxfreshjack-past-out-radiant");
        s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
        assert!(s.state().pending.is_none(), "an empty pool opens no Discover");
        clear_overrides();
        });
    }

    const YATES: &str = "stinkyscapeplus-004";
    const YATES_VERSIONS: [&str; 3] = [
        "stinkyscapeplus-004@v0.6.5b",
        "stinkyscapeplus-004@v0.6.6h",
        "stinkyscapeplus-004@v0.6.7k",
    ];

    #[test]
    fn r5559000_before_issue_9533_the_real_pool_is_the_three_past_profe_yates() {
        let pool = before_9533(xxfreshjack_pool_ids);
        assert_eq!(
            pool,
            YATES_VERSIONS.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "past versions only: no card of v0.10.0k is both S tier and Busted"
        );
        assert!(
            !pool.iter().any(|id| id.starts_with("stinkyscapeplus-120@")),
            "Crawler's v0.6.5b run was complicated-only in its own version's list"
        );
    }

    #[test]
    fn r5559000_the_pool_grows_as_the_record_moves() {
        crate::register_all();
        let both = |id: &str| {
            tier_of_record(id) == Some(CardTier::S) && complexity_of(id) == Some(Complexity::Busted)
        };
        let (past, mut current): (Vec<String>, Vec<String>) = xxfreshjack_pool_ids()
            .into_iter()
            .partition(|id| split_past_id(id).is_some());
        for id in YATES_VERSIONS {
            assert!(past.iter().any(|held| held == id), "{id} is not in {past:?}");
        }
        assert!(past.iter().all(|id| both(id)), "{past:?}");
        let mut expected: Vec<String> = crate::CATALOG.keys().filter(|id| both(id)).cloned().collect();
        expected.sort();
        current.sort();
        assert_eq!(current, expected, "each current card that is both S tier and Busted, and no other");
    }

    #[test]
    fn r5559000_base_casts_a_past_yates_and_radiant_offers_all_three() {
        before_9533(|| {
        crate::register_all();
        for seed in ["xxfreshjack-yates-1", "xxfreshjack-yates-2"] {
            let mut s = board(false, seed);
            let from = s.events().len();
            s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
            assert!(s.state().pending.is_none(), "a random cast asks nothing (R452)");
            let cast = cast_since(&s, from);
            assert_eq!(cast.len(), 1, "{cast:?}");
            assert_eq!(past_card_of(&cast[0].0), YATES, "{cast:?}");
            assert!(!cast[0].1, "the base face casts non-Radiant");
            assert_eq!(cast[0].2, 0, "free, and a play (R70)");
        }
        let mut options = {
            let mut s = board(true, "xxfreshjack-yates-radiant");
            s.play(ID, json!({ "zone": 1, "tributes": BODIES }));
            discovered(&s)
        };
        options.sort();
        assert_eq!(
            options,
            YATES_VERSIONS.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "the Discover offers only cards that meet both conditions"
        );
        });
    }

    #[test]
    fn r3538005_a_fold_of_v0_5_13f_runs_the_kept_script_on_its_code_line_list() {
        crate::register_all();
        // R3631001: v0.5.13f is named v0.5.12af since the retcon.
        let v0_5_13f = crate::shipped_catalog("v0.5.12af").expect("v0.5.12af is carried");
        jackioh_engine::catalog::with_shipped(Some(v0_5_13f), || {
            let mut s = board(false, "xxfreshjack-fold");
            let from = s.events().len();
            s.play(ID, json!({ "zone": 1 }));
            assert!(s.state().pending.is_none(), "a random cast asks nothing (R452)");
            let cast = cast_since(&s, from);
            assert_eq!(cast.len(), 1, "{cast:?}");
            let (def_id, radiant, paid) = &cast[0];
            assert!(is_busted(def_id) && def_id != ID, "{def_id}");
            assert!(!radiant);
            assert_eq!(*paid, 0, "free, and a play (R70)");
        });
    }
}
