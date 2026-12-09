//! AI decks (SPEC §9.9 "Decks", R184; https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md B22, B23).
//!
//! B22: `build_ai_deck(rng, size, options)` deals exactly `size` distinct non-token ids of every set (R380), every
//! `include`d id and no banned one, and the same seed always deals the same deck. B23: over many
//! seeds the cost curve sits within AI_DECK.curveTolerance of `curve_targets`, units make up at least
//! AI_DECK.minUnitShare, and a Human-themed deck is at least AI_DECK.themeMinShare Human.
//!
//! Seeds are `create_rng("deck-test:<size>:<n>")`, n = 1..200, so a failing seed is reproducible.

use std::panic::catch_unwind;

use indexmap::{IndexMap, IndexSet};
use jackioh_ai::{
    AI_DECK, AiDeckOptions, CostBucket, SHADOW_BAN_IDS, build_ai_deck, cost_bucket, curve_targets,
};
use jackioh_engine::testkit::{
    AI_DIFFICULTY, CardDef, CardType, CatalogQueryArgs, CreateGameOptions, DECK_SIZE, Difficulty, MAX_MANA,
    PerPlayerOpt, Tag, Value, create_game, create_rng, def_of, json, json_as, query, query_cost,
    registered_catalog, validate_deck, with_pool_shift,
};

use super::support::{ai_pool, register_cards};

const SEEDS: usize = 200;
/// R380, R1705000: a human's deck and Medium's and Hard's, `DECK_SIZE` and five and ten past it.
const SIZES: [i32; 3] = [25, 30, 35];
const BUCKETS: [&str; 4] = ["0-1", "2", "3", "4+"];

fn options(literal: Value) -> AiDeckOptions {
    json_as(literal)
}

fn decks(size: i32, options: &AiDeckOptions, label: &str) -> Vec<Vec<String>> {
    register_cards();
    (0..SEEDS)
        .map(|i| {
            build_ai_deck(
                &mut create_rng(&format!("deck-test:{label}:{size}:{}", i + 1), 0),
                size,
                options,
            )
        })
        .collect()
}

fn defs_of(deck: &[String]) -> Vec<CardDef> {
    deck.iter().map(|id| def_of(None, id).clone()).collect()
}

fn bucket_name(bucket: CostBucket) -> String {
    serde_json::to_value(bucket)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn per_bucket(record: Value) -> IndexMap<String, f64> {
    BUCKETS
        .iter()
        .map(|name| (name.to_string(), record[*name].as_f64().unwrap_or(f64::NAN)))
        .collect()
}

fn targets_of(size: i32, mana_cap: i32) -> Value {
    serde_json::to_value(curve_targets(size, mana_cap)).expect("curve_targets serializes")
}

/// Mean share per bucket over a set of decks.
fn mean_shares(all: &[Vec<String>]) -> IndexMap<String, f64> {
    let mut sums: IndexMap<String, f64> = BUCKETS.iter().map(|name| (name.to_string(), 0.0)).collect();
    for deck in all {
        for def in defs_of(deck) {
            *sums.entry(bucket_name(cost_bucket(&def))).or_insert(0.0) += 1.0 / deck.len() as f64;
        }
    }
    for name in BUCKETS {
        if let Some(sum) = sums.get_mut(name) {
            *sum /= all.len() as f64;
        }
    }
    sums
}

fn mean_share_where(all: &[Vec<String>], test: impl Fn(&CardDef) -> bool) -> f64 {
    let total: f64 = all
        .iter()
        .map(|deck| defs_of(deck).iter().filter(|def| test(def)).count() as f64 / deck.len() as f64)
        .sum();
    total / all.len() as f64
}

fn is_shadow_banned(id: &str) -> bool {
    SHADOW_BAN_IDS.iter().any(|banned| banned == &id)
}

// B22

mod build_ai_deck_b22 {
    use super::*;

    fn deals_exactly(size: i32) {
        let pool: IndexSet<String> = ai_pool().into_iter().collect();
        for (at, deck) in decks(size, &AiDeckOptions::default(), "default")
            .iter()
            .enumerate()
        {
            assert_eq!(deck.len(), size as usize, "seed {}", at + 1);
            assert_eq!(
                deck.iter().collect::<IndexSet<_>>().len(),
                size as usize,
                "seed {}",
                at + 1
            );
            for id in deck {
                assert!(pool.contains(id), "seed {}: {id}", at + 1);
                assert!(!is_shadow_banned(id), "seed {}: {id} is shadow-banned", at + 1);
            }
        }
    }

    #[test]
    fn r380_r1705000_b22_deals_exactly_25_distinct_non_token_ids_of_every_set_with_no_banned_card_over_200_seeds()
     {
        assert_eq!(SIZES[0], DECK_SIZE);
        deals_exactly(SIZES[0]);
    }

    #[test]
    fn r380_r1705000_b22_deals_exactly_30_distinct_non_token_ids_of_every_set_with_no_banned_card_over_200_seeds()
     {
        assert_eq!(SIZES[1], AI_DIFFICULTY.medium.deck_size);
        deals_exactly(SIZES[1]);
    }

    #[test]
    fn r380_r1705000_b22_deals_exactly_35_distinct_non_token_ids_of_every_set_with_no_banned_card_over_200_seeds()
     {
        assert_eq!(SIZES[2], AI_DIFFICULTY.hard.deck_size);
        deals_exactly(SIZES[2]);
    }

    #[test]
    fn r380_b22_the_decks_reach_every_set_core_classic_classic_plus_meditative_meditative_plus_stinkyscape_training_grounds_and_stinkyscape_plus_alike()
     {
        // The AI's soft gate is empty (#1885, again since #3574, #5223 and #5678), so every set that ships
        // is dealt: Meditative+ too, as #1186's sweep banned none of it (#1187), Training Grounds (#2204),
        // Stinkyscape+ (R3574000), Felinors vs Humans (R5223002) and Stinkyscape++ (R5678002).
        let dealt: IndexSet<String> = decks(30, &options(json!({})), "sets")
            .iter()
            .flatten()
            .map(|id| def_of(None, id).set.to_string())
            .collect();
        let mut sets: Vec<String> = dealt.into_iter().collect();
        sets.sort();
        assert_eq!(
            sets,
            vec![
                "Classic",
                "Classic+",
                "Core",
                "Felinors vs Humans",
                "Meditative",
                "Meditative+",
                "Stinkyscape",
                "Stinkyscape+",
                "Stinkyscape++",
                "Training Grounds"
            ]
        );
    }

    #[test]
    fn r390_b22_boost_multiplies_its_ids_weights_so_they_are_dealt_far_more_often_without_it_the_deal_is_unchanged()
     {
        let ids: Vec<String> = ai_pool()
            .into_iter()
            .filter(|id| !is_shadow_banned(id))
            .skip(40)
            .take(20)
            .collect();
        let dealt_of = |all: &[Vec<String>]| -> usize {
            all.iter()
                .map(|deck| deck.iter().filter(|id| ids.contains(id)).count())
                .sum()
        };
        let plain = decks(20, &options(json!({})), "boost");
        let boosted = decks(20, &options(json!({ "boost": { "ids": ids, "by": 4 } })), "boost");
        assert!(dealt_of(&boosted) > 2 * dealt_of(&plain));
        assert_eq!(
            decks(20, &options(json!({ "boost": { "ids": ids, "by": 1 } })), "boost"),
            plain
        );
    }

    #[test]
    fn b22_the_same_seed_deals_the_same_deck_and_different_seeds_deal_different_decks() {
        register_cards();
        for size in SIZES {
            let one = build_ai_deck(
                &mut create_rng("deck-test-same", 0),
                size,
                &AiDeckOptions::default(),
            );
            let two = build_ai_deck(
                &mut create_rng("deck-test-same", 0),
                size,
                &AiDeckOptions::default(),
            );
            assert_eq!(two, one);
        }
        let distinct: IndexSet<String> = decks(20, &AiDeckOptions::default(), "default")
            .into_iter()
            .map(|mut deck| {
                deck.sort();
                deck.join(",")
            })
            .collect();
        assert!(distinct.len() > SEEDS / 2);
    }

    #[test]
    fn b22_every_include_id_is_dealt_over_200_seeds() {
        // Only unbanned ids may be forced in, so pick three the shadow ban leaves alone.
        let include: Vec<&str> = [
            "core-019", "core-044", "core-072", "core-008", "core-011", "core-020", "core-025",
        ]
        .into_iter()
        .filter(|id| !is_shadow_banned(id))
        .take(3)
        .collect();
        assert_eq!(include.len(), 3);
        for (at, deck) in decks(25, &options(json!({ "include": include })), "include")
            .iter()
            .enumerate()
        {
            for id in &include {
                assert!(deck.iter().any(|dealt| dealt == id), "seed {}", at + 1);
            }
            assert_eq!(deck.iter().collect::<IndexSet<_>>().len(), 25);
        }
    }

    #[test]
    fn b22_an_explicit_ban_list_is_honored_instead_of_the_default() {
        let banned: Vec<String> = ai_pool().into_iter().take(15).collect();
        for (at, deck) in decks(30, &options(json!({ "banned": banned })), "banned")
            .iter()
            .enumerate()
        {
            for id in &banned {
                assert!(!deck.contains(id), "seed {}", at + 1);
            }
            assert_eq!(deck.len(), 30);
        }
    }

    #[test]
    fn b22_banned_empty_lifts_the_ban_so_a_card_a_ban_would_keep_out_can_be_dealt() {
        let target = "core-087";
        let kept = decks(20, &options(json!({ "banned": [target] })), "lift-kept");
        assert!(kept.iter().all(|deck| !deck.iter().any(|id| id == target)));
        let lifted = build_ai_deck(
            &mut create_rng("deck-test-lift", 0),
            20,
            &options(json!({ "banned": [], "include": [target] })),
        );
        assert!(lifted.iter().any(|id| id == target));
        // And with no ban at all, every dealt card is still a non-token card.
        let pool: IndexSet<String> = ai_pool().into_iter().collect();
        for deck in decks(30, &options(json!({ "banned": [] })), "lift") {
            for id in &deck {
                assert!(pool.contains(id));
            }
        }
    }

    #[test]
    fn b22_throws_when_the_unbanned_pool_is_too_small_to_fill_the_deck() {
        let pool = ai_pool();
        let banned: Vec<String> = pool[..pool.len() - 10].to_vec();
        let built = catch_unwind(|| {
            build_ai_deck(
                &mut create_rng("deck-test-small", 0),
                20,
                &options(json!({ "banned": banned })),
            )
        });
        assert!(built.is_err());
    }

    #[test]
    fn b22_throws_for_a_deck_larger_than_the_whole_pool() {
        let size = ai_pool().len() as i32 + 1;
        let built = catch_unwind(|| {
            build_ai_deck(
                &mut create_rng("deck-test-huge", 0),
                size,
                &options(json!({ "banned": [] })),
            )
        });
        assert!(built.is_err());
    }

    #[test]
    fn r184_b22_every_dealt_deck_is_a_legal_deck_for_its_tiers_handicap() {
        register_cards();
        let catalog = registered_catalog();
        for difficulty in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            let h = AI_DIFFICULTY[difficulty];
            for n in 1..=20 {
                let deck = build_ai_deck(
                    &mut create_rng(&format!("deck-test-legal:{difficulty}:{n}"), 0),
                    h.deck_size,
                    &options(json!({ "manaCap": h.mana_cap })),
                );
                let checked = validate_deck(&deck, catalog, "p2", h.deck_size);
                assert!(checked.is_ok(), "{difficulty} {n}: {checked:?}");
            }
        }
        let human = build_ai_deck(
            &mut create_rng("deck-test-legal-human", 0),
            DECK_SIZE,
            &options(json!({ "banned": [] })),
        );
        let hard = build_ai_deck(
            &mut create_rng("deck-test-legal-hard", 0),
            AI_DIFFICULTY.hard.deck_size,
            &options(json!({ "manaCap": AI_DIFFICULTY.hard.mana_cap })),
        );
        create_game(&CreateGameOptions {
            seed: "deck-test-legal".to_string(),
            decks: (human, hard),
            handicaps: Some(PerPlayerOpt {
                p1: None,
                p2: Some(AI_DIFFICULTY.hard),
            }),
            ..CreateGameOptions::default()
        });
    }
}

// B23

mod the_curve_and_the_theme_b23 {
    use super::*;

    fn bucket_of(def_id: &str) -> String {
        bucket_name(cost_bucket(def_of(None, def_id)))
    }

    #[test]
    fn b23_cost_bucket_reads_query_cost_x_is_0_an_embiggen_card_is_its_base_price() {
        register_cards();
        assert_eq!(bucket_of("core-008"), "0-1"); // 1
        assert_eq!(bucket_of("core-020"), "2"); // 2
        assert_eq!(bucket_of("core-019"), "3"); // 3
        assert_eq!(bucket_of("core-025"), "4+"); // 4
        assert_eq!(bucket_of("core-029"), "4+"); // 6
        assert_eq!(bucket_of("core-024"), "0-1"); // X
        assert_eq!(bucket_of("core-084"), "2"); // { base: 2, embiggen: 4 }
        assert_eq!(bucket_of("core-021"), "0-1"); // 0
    }

    #[test]
    fn b23_curve_targets_are_whole_numbers_summing_to_the_deck_size_each_within_one_card_of_its_share() {
        let curve = per_bucket(serde_json::to_value(AI_DECK.curve).expect("AI_DECK.curve serializes"));
        for size in SIZES {
            for mana_cap in [MAX_MANA, 5, 7] {
                let targets = targets_of(size, mana_cap);
                let shift = AI_DECK.curve_shift_per_mana * f64::from((mana_cap - MAX_MANA).max(0));
                let shares: IndexMap<&str, f64> = [
                    ("0-1", curve["0-1"] - shift),
                    ("2", curve["2"]),
                    ("3", curve["3"]),
                    ("4+", curve["4+"] + shift),
                ]
                .into_iter()
                .collect();
                let mut sum = 0.0;
                for bucket in BUCKETS {
                    let target = &targets[bucket];
                    assert!(target.as_i64().is_some(), "{size}/{mana_cap} {bucket}");
                    let target = target.as_f64().unwrap_or(f64::NAN);
                    assert!(target >= 0.0);
                    assert!(
                        (target - shares[bucket] * f64::from(size)).abs() < 1.0,
                        "{size}/{mana_cap} {bucket}"
                    );
                    sum += target;
                }
                assert_eq!(sum, f64::from(size), "{size}/{mana_cap}");
            }
        }
    }

    #[test]
    fn b23_a_higher_mana_cap_moves_share_from_the_cheap_bucket_to_the_expensive_one() {
        let low = per_bucket(targets_of(30, MAX_MANA));
        let high = per_bucket(targets_of(30, 7));
        assert!(high["0-1"] < low["0-1"]);
        assert!(high["4+"] > low["4+"]);
    }

    fn curve_within_tolerance(size: i32, mana_cap: i32) {
        let all = decks(
            size,
            &options(json!({ "manaCap": mana_cap })),
            &format!("curve-{mana_cap}"),
        );
        let shares = mean_shares(&all);
        let targets = per_bucket(targets_of(size, mana_cap));
        for bucket in BUCKETS {
            let target = targets[bucket] / f64::from(size);
            assert!(
                (shares[bucket] - target).abs() <= AI_DECK.curve_tolerance,
                "{bucket}: mean {:.3} vs target {:.3}",
                shares[bucket],
                target
            );
        }
    }

    #[test]
    fn b23_size_20_mana_cap_4_each_buckets_mean_share_is_within_curve_tolerance_of_its_target() {
        curve_within_tolerance(20, MAX_MANA);
    }

    #[test]
    fn b23_size_20_mana_cap_5_each_buckets_mean_share_is_within_curve_tolerance_of_its_target() {
        curve_within_tolerance(20, 5);
    }

    #[test]
    fn b23_size_20_mana_cap_7_each_buckets_mean_share_is_within_curve_tolerance_of_its_target() {
        curve_within_tolerance(20, 7);
    }

    #[test]
    fn b23_size_25_mana_cap_4_each_buckets_mean_share_is_within_curve_tolerance_of_its_target() {
        curve_within_tolerance(25, MAX_MANA);
    }

    #[test]
    fn b23_size_25_mana_cap_5_each_buckets_mean_share_is_within_curve_tolerance_of_its_target() {
        curve_within_tolerance(25, 5);
    }

    #[test]
    fn b23_size_25_mana_cap_7_each_buckets_mean_share_is_within_curve_tolerance_of_its_target() {
        curve_within_tolerance(25, 7);
    }

    #[test]
    fn b23_size_30_mana_cap_4_each_buckets_mean_share_is_within_curve_tolerance_of_its_target() {
        curve_within_tolerance(30, MAX_MANA);
    }

    #[test]
    fn b23_size_30_mana_cap_5_each_buckets_mean_share_is_within_curve_tolerance_of_its_target() {
        curve_within_tolerance(30, 5);
    }

    #[test]
    fn b23_size_30_mana_cap_7_each_buckets_mean_share_is_within_curve_tolerance_of_its_target() {
        curve_within_tolerance(30, 7);
    }

    fn units_hold_their_share(size: i32) {
        let share = mean_share_where(&decks(size, &AiDeckOptions::default(), "default"), |def| {
            def.type_ == CardType::Unit
        });
        assert!(share >= AI_DECK.min_unit_share);
    }

    #[test]
    fn b23_size_20_units_make_up_at_least_min_unit_share_on_average() {
        units_hold_their_share(20);
    }

    #[test]
    fn b23_size_25_units_make_up_at_least_min_unit_share_on_average() {
        units_hold_their_share(25);
    }

    #[test]
    fn b23_size_30_units_make_up_at_least_min_unit_share_on_average() {
        units_hold_their_share(30);
    }

    fn is_human(def: &CardDef) -> bool {
        def.tags.contains(&Tag::Human)
    }

    #[test]
    fn b23_a_human_themed_deck_is_at_least_theme_min_share_human_well_above_the_pools_own_share() {
        register_cards();
        let pool = query(&CatalogQueryArgs::default());
        let pool_share = pool.iter().filter(|def| is_human(def)).count() as f64 / pool.len() as f64;
        for size in SIZES {
            let share = mean_share_where(
                &decks(size, &options(json!({ "theme": "Human" })), "human"),
                is_human,
            );
            assert!(share >= AI_DECK.theme_min_share, "size {size}");
            assert!(share > pool_share, "size {size}");
        }
    }

    #[test]
    fn b23_at_the_human_mana_cap_a_card_that_can_never_be_cast_is_rarely_dealt() {
        register_cards();
        let pool = query(&CatalogQueryArgs::default());
        let uncastable = |def: &CardDef| -> bool { query_cost(def) > MAX_MANA + AI_DECK.cost_slack };
        let pool_share = pool.iter().filter(|def| uncastable(def)).count() as f64 / pool.len() as f64;
        assert!(pool_share > 0.0);
        let dealt = mean_share_where(
            &decks(20, &options(json!({ "manaCap": MAX_MANA })), "uncastable"),
            uncastable,
        );
        assert!(dealt < pool_share);
    }

    #[test]
    fn b23_a_theme_whose_every_card_is_banned_cannot_lean_the_deck_which_is_still_dealt_whole() {
        register_cards();
        let humans: Vec<String> = query(&json_as::<CatalogQueryArgs>(json!({ "tags": ["Human"] })))
            .iter()
            .map(|def| def.id.clone())
            .collect();
        assert!(humans.len() as f64 >= AI_DECK.min_theme_size as f64);
        for n in 1..=20 {
            let deck = build_ai_deck(
                &mut create_rng(&format!("deck-test-banned-theme:{n}"), 0),
                20,
                &options(json!({ "theme": "Human", "banned": humans })),
            );
            assert_eq!(deck.len(), 20);
            assert_eq!(deck.iter().collect::<IndexSet<_>>().len(), 20);
            for id in &deck {
                assert!(!humans.contains(id), "seed {n}: {id}");
            }
        }
    }

    #[test]
    fn b23_theme_null_rolls_no_theme_so_the_human_share_stays_below_a_themed_decks() {
        let themed = mean_share_where(
            &decks(20, &options(json!({ "theme": "Human" })), "themed"),
            is_human,
        );
        // `theme: null` (no theme), told apart from an absent theme (roll one): `Some(None)`.
        let no_theme = AiDeckOptions {
            theme: Some(None),
            ..AiDeckOptions::default()
        };
        let plain = mean_share_where(&decks(20, &no_theme, "plain"), is_human);
        assert!(plain < themed);
    }
}

// R1370: a deck that leans on a set

mod r1370_a_deck_that_leans_on_a_set {
    use super::*;
    use jackioh_ai::{AI_DECK_GATED_SETS, build_ai_deck_traced, ungated_lean};
    use jackioh_engine::testkit::{SHIPPED_SETS, SetName, newest_shipped_set};

    /// The gate a literal's deck is dealt under (R1390): its `gatedSets`, else the AI's own soft gate.
    fn gate_of(literal: &Value) -> Vec<SetName> {
        match literal.get("gatedSets") {
            Some(listed) => json_as(listed.clone()),
            None => AI_DECK_GATED_SETS.to_vec(),
        }
    }

    /// ceil(size × share), as the deck builder rounds every floor.
    fn floor_of(size: i32, share: f64) -> usize {
        (f64::from(size) * share).ceil() as usize
    }

    fn of_set(deck: &[String], set: SetName) -> usize {
        defs_of(deck).iter().filter(|def| def.set == set).count()
    }

    fn units_in(deck: &[String]) -> usize {
        defs_of(deck)
            .iter()
            .filter(|def| def.type_ == CardType::Unit)
            .count()
    }

    fn tagged_in(deck: &[String], tag: &str) -> usize {
        defs_of(deck)
            .iter()
            .filter(|def| def.tags.iter().any(|t| t.as_str() == tag))
            .count()
    }

    /// The tags a theme may be (at least `minThemeSize` cards of the pool `banned` and the gate `gated`
    /// leave), each with how many cards the pool holds of it, a Core card and its Legacy card counted
    /// apart since a deck holds both (R2511001); never Quickdraw (R817000) or Legacy (R2511001).
    fn themes(banned: &[String], gated: &[SetName]) -> Vec<(String, usize)> {
        register_cards();
        let pool: Vec<CardDef> = query(&CatalogQueryArgs::default())
            .into_iter()
            .filter(|def| !banned.contains(&def.id) && !gated.contains(&def.set))
            .cloned()
            .collect();
        let mut counts: IndexMap<String, IndexSet<String>> = IndexMap::new();
        for def in &pool {
            for tag in &def.tags {
                if *tag != Tag::Token && *tag != Tag::Quickdraw && *tag != Tag::Legacy {
                    counts
                        .entry(tag.as_str().to_string())
                        .or_default()
                        .insert(def.id.clone());
                }
            }
        }
        let mut themes: Vec<(String, usize)> = counts
            .into_iter()
            .map(|(tag, cards)| (tag, cards.len()))
            .filter(|(_, count)| *count >= AI_DECK.min_theme_size as usize)
            .collect();
        themes.sort();
        themes
    }

    /// Over `seeds` seeds, with the deck leaning on `lean`, or on no set when `None` (R4784000): the
    /// deck is whole and distinct, at least `leanMinShare` of it is of the set it leans on (`lean`, or
    /// under the AI's soft gate the newest set that ships and is not gated, R1390), at least
    /// `minUnitShare` of it are units, and a theme the pool holds enough cards of for its floor is at
    /// least `themeMinShare` of it.
    fn every_floor_holds(
        size: i32,
        base: Value,
        lean: Option<SetName>,
        theme: Option<(&str, usize)>,
        seeds: usize,
    ) {
        register_cards();
        let mut literal = base;
        if let Some(lean) = lean {
            literal["leanSet"] = json!(lean);
        }
        if let Some((tag, _)) = theme {
            literal["theme"] = json!(tag);
        }
        let leaned = lean.map(|lean| {
            ungated_lean(Some(lean), &gate_of(&literal))
                .unwrap_or_else(|| panic!("{literal}: the gate leaves a set that ships"))
        });
        let lean_label = lean.map_or_else(|| "none".to_string(), |set| set.to_string());
        let opts = options(literal.clone());
        for n in 1..=seeds {
            let deck = build_ai_deck(
                &mut create_rng(&format!("r1370:{size}:{lean_label}:{theme:?}:{n}"), 0),
                size,
                &opts,
            );
            let at = format!("{literal} seed {n}");
            assert_eq!(deck.len(), size as usize, "{at}");
            assert_eq!(deck.iter().collect::<IndexSet<_>>().len(), size as usize, "{at}");
            if let Some(leaned) = leaned {
                assert!(
                    of_set(&deck, leaned) >= floor_of(size, AI_DECK.lean_min_share),
                    "{at}: {deck:?}"
                );
            }
            assert!(
                units_in(&deck) >= floor_of(size, AI_DECK.min_unit_share),
                "{at}: {deck:?}"
            );
            if let Some((tag, in_pool)) = theme {
                let needed = floor_of(size, AI_DECK.theme_min_share);
                // R817000: a deck holding `maxQuickdraw` Quickdraw cards is dealt no more, so a theme's
                // Quickdraw cards are out of reach once it does (#2204: a lean on the set deals TG #40
                // Goetzmann Game Design, a Quickdraw card, which can fill the cap before C+ #37 is dealt).
                let capped = deck
                    .iter()
                    .filter(|id| def_of(None, id).tags.contains(&Tag::Quickdraw))
                    .count()
                    >= AI_DECK.max_quickdraw as usize;
                let barred = if capped {
                    query(&CatalogQueryArgs::default())
                        .into_iter()
                        .filter(|def| {
                            def.tags.iter().any(|t| t.as_str() == tag)
                                && def.tags.contains(&Tag::Quickdraw)
                                && !deck.contains(&def.id)
                        })
                        .count()
                } else {
                    0
                };
                if in_pool.saturating_sub(barred) >= needed {
                    assert!(tagged_in(&deck, tag) >= needed, "{at}: {deck:?}");
                } else {
                    assert_eq!(
                        tagged_in(&deck, tag),
                        in_pool - barred,
                        "{at}: every reachable card of the theme: {deck:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn r1370_without_a_lean_set_these_seeds_deal_the_decks_they_always_did_and_take_no_extra_rng_draw() {
        register_cards();
        // Dealt by the deck builder before R1370, with the cursor its rng stopped at, and before Meditative
        // and each set after it (#1187, #1884, #2204, #3573, #5222) was in any pool, so the literals gate
        // them (R1390: a gate deals what the draw dealt before). A patch that moves the builder's curve or picks re-deals
        // the pins, their seeds stopping at the same cursors (#831, #1149, #1194, #1704, #2179, #2657; #1151
        // the themed pin only, #2521 the human and themed pins, #3042 the hard, human and themed pins, #3139 and
        // #3138 the human, easy and hard pins: Living Bomb costs (2), Snom Bunny Mind Control (5) and a dozen
        // Meditative and Classic+ cards move cost, which moves the curve's buckets; #3837 every pin:
        // Speciesist costs (3), Spiteful Stab, Argusland and Wardrum one less, and Ivory Tower (1); #3951
        // every pin: Wardrum, Jlarna, Jlockeed's Yamato Cannon and Cloaking Module cost one less; #3996
        // the easy, hard and themed pins: Mana Well, Twinspell, Field of Dreams and Income Tax cost one
        // less, Felinor Feelings and Heroic Power one more; #4154 the human pin: Living Bomb (3), Snom
        // Bunny Mind Control (6), K-Pop Fanatic (3), Lockdown and Memory Leak (1), Field of Dreams (0) and others
        // move cost; #4440's second part the human, easy and hard pins: Suppressive Aura costs (1), and the
        // Toe Cracker, Professor Curvature and Wardrum change the deck builder's reads of them). #4784 adds
        // the Book pin, a theme holding no Unit, dealt before R4784000 where it held the units' floor, so
        // R4784000 leaves it as it was. #4783 the pins it re-deals: Mommy Barker 2/1, Outbreak (4), Chaos
        // Machine (3), Yuma (1) and the other cost and stat moves of Stinkyscape+ Balance Changes VIII.
        let pins: [(&str, i32, Value, u32, &[&str]); 5] = [
            (
                "r1370-pin:human",
                20,
                json!({ "banned": [], "gatedSets": ["Meditative", "Meditative+", "Stinkyscape", "Training Grounds", "Stinkyscape+", "Felinors vs Humans", "Stinkyscape++"] }),
                21,
                &[
                    "classicplus-007",
                    "core-091",
                    "classic-022",
                    "classicplus-015",
                    "classic-028",
                    "classic-086",
                    "classic-090",
                    "classic-010",
                    "classicplus-003",
                    "classic-082",
                    "classicplus-013",
                    "classicplus-036",
                    "classicplus-078",
                    "core-019",
                    "core-012",
                    "core-053",
                    "classic-081",
                    "classicplus-030",
                    "core-077",
                    "classicplus-017",
                ],
            ),
            (
                "r1370-pin:easy",
                20,
                json!({ "manaCap": 4, "gatedSets": ["Meditative", "Meditative+", "Stinkyscape", "Training Grounds", "Stinkyscape+", "Felinors vs Humans", "Stinkyscape++"] }),
                21,
                &[
                    "core-091",
                    "classicplus-020",
                    "classic-022",
                    "classic-071",
                    "core-099",
                    "core-069",
                    "classic-013",
                    "core-015",
                    "core-004",
                    "core-054",
                    "classic-002",
                    "classicplus-001",
                    "classicplus-045",
                    "core-032",
                    "classic-049",
                    "classicplus-067",
                    "classic-009",
                    "classicplus-066",
                    "core-042",
                    "core-053",
                ],
            ),
            (
                "r1370-pin:hard",
                30,
                json!({ "manaCap": 7, "gatedSets": ["Meditative", "Meditative+", "Stinkyscape", "Training Grounds", "Stinkyscape+", "Felinors vs Humans", "Stinkyscape++"] }),
                31,
                &[
                    "classicplus-006",
                    "classicplus-051",
                    "core-040",
                    "core-004",
                    "classic-087",
                    "classic-002",
                    "classicplus-044",
                    "classicplus-013",
                    "classic-045",
                    "core-099",
                    "classicplus-031",
                    "core-078",
                    "classic-085",
                    "classicplus-001",
                    "core-005",
                    "classic-040",
                    "core-020",
                    "classic-066",
                    "classicplus-012",
                    "classic-077",
                    "classic-021",
                    "classicplus-003",
                    "classic-062",
                    "classicplus-018",
                    "classicplus-047",
                    "core-026",
                    "classic-013",
                    "classic-009",
                    "classic-020",
                    "classic-086",
                ],
            ),
            (
                "r1370-pin:themed",
                20,
                json!({ "banned": [], "gatedSets": ["Meditative", "Meditative+", "Stinkyscape", "Training Grounds", "Stinkyscape+", "Felinors vs Humans", "Stinkyscape++"], "theme": "Human" }),
                20,
                &[
                    "classic-013",
                    "core-092",
                    "core-004",
                    "classicplus-029",
                    "classic-066",
                    "core-067",
                    "core-091",
                    "classic-006",
                    "classic-030",
                    "classic-082",
                    "classic-067",
                    "classicplus-037",
                    "core-001",
                    "core-066",
                    "core-061",
                    "core-085",
                    "classicplus-064",
                    "core-094",
                    "classic-083",
                    "classicplus-026",
                ],
            ),
            (
                "r4784000-pin:book:6",
                25,
                json!({ "banned": [], "gatedSets": ["Meditative", "Meditative+", "Stinkyscape", "Training Grounds", "Stinkyscape+", "Felinors vs Humans", "Stinkyscape++"], "theme": "Book" }),
                25,
                &[
                    "core-043",
                    "classicplus-044",
                    "core-019",
                    "core-087",
                    "classic-012",
                    "classicplus-039",
                    "classic-077",
                    "classicplus-035",
                    "classic-080",
                    "classic-053",
                    "classic-067",
                    "core-045",
                    "classic-048",
                    "classicplus-038",
                    "core-071",
                    "classicplus-041",
                    "classicplus-049",
                    "classicplus-054",
                    "classic-027",
                    "classic-003",
                    "classicplus-056",
                    "classicplus-057",
                    "classic-016",
                    "classic-024",
                    "classicplus-055",
                ],
            ),
        ];
        // These pins are recorded deals, so they read the pools as they are, not as the pool probe (#3117)
        // rotates them: `gatedSets` (R1390) and R1420 keep a later set out of the pool they name, and a
        // set's release re-pins them by design, so a pool roll is not what they guard.
        // Every pin is dealt before any is compared, so a patch that re-deals them reads every new deck and
        // cursor in one failure.
        with_pool_shift(0, || {
            let mut dealt = Vec::new();
            let mut pinned = Vec::new();
            for (seed, size, literal, cursor, expected) in pins {
                for literal in [literal.clone(), {
                    let mut with_null = literal.clone();
                    with_null["leanSet"] = Value::Null;
                    with_null
                }] {
                    let mut rng = create_rng(seed, 0);
                    let traced = build_ai_deck_traced(&mut rng, size, &options(literal.clone()));
                    let label = format!("{seed} {literal}");
                    dealt.push((label.clone(), traced.deck, rng.cursor(), traced.lean_forced));
                    let expected: Vec<String> = expected.iter().map(|id| id.to_string()).collect();
                    pinned.push((label, expected, cursor, 0));
                }
            }
            assert_eq!(dealt, pinned);
        });
        assert_eq!(AiDeckOptions::default().lean_set, None);
        assert_eq!(
            serde_json::to_value(AiDeckOptions::default()).ok(),
            Some(json!({}))
        );
    }

    #[test]
    fn r4784000_without_a_lean_set_every_theme_keeps_its_floor_and_the_units_floor_on_every_deck_at_every_tier()
     {
        let banned: Vec<String> = SHADOW_BAN_IDS.iter().map(|id| id.to_string()).collect();
        let themes = themes(&banned, AI_DECK_GATED_SETS);
        // Book holds no Unit, so a Book deck's units all come from outside its theme (#4784).
        assert!(themes.iter().any(|(tag, _)| tag == "Book"), "{themes:?}");
        for difficulty in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            let h = AI_DIFFICULTY[difficulty];
            for (tag, in_pool) in &themes {
                every_floor_holds(
                    h.deck_size,
                    json!({ "manaCap": h.mana_cap }),
                    None,
                    Some((tag, *in_pool)),
                    50,
                );
            }
        }
    }

    #[test]
    fn r4784000_without_a_lean_set_a_rolled_theme_or_none_keeps_the_units_floor_on_every_deck_at_every_tier()
    {
        for difficulty in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            let h = AI_DIFFICULTY[difficulty];
            // The AI's own deck (its shadow ban and soft gate) and a player's random deck (neither).
            every_floor_holds(h.deck_size, json!({ "manaCap": h.mana_cap }), None, None, SEEDS);
            every_floor_holds(
                h.deck_size,
                json!({ "manaCap": h.mana_cap, "banned": [], "gatedSets": [] }),
                None,
                None,
                SEEDS,
            );
        }
    }

    #[test]
    fn r4784000_every_deck_the_quality_gates_deal_holds_the_units_floor() {
        use jackioh_ai::{AI_GATE, AI_GATE_BUDGET, Matchup, fixture_game_config, game_config};
        register_cards();
        for matchup in Matchup::ALL {
            for n in 1..=AI_GATE.full_seeds[*matchup] {
                for config in [
                    game_config(*matchup, n, AI_GATE_BUDGET, AI_GATE.seed_series),
                    fixture_game_config(*matchup, n, AI_GATE_BUDGET, AI_GATE.seed_series),
                ] {
                    for (seat, deck) in [("p1", &config.decks.0), ("p2", &config.decks.1)] {
                        let floor = floor_of(deck.len() as i32, AI_DECK.min_unit_share);
                        assert!(
                            units_in(deck) >= floor,
                            "{} {seat}: {} units of {}, the floor is {floor}: {deck:?}",
                            config.seed,
                            units_in(deck),
                            deck.len()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn r4784000_a_book_deck_holds_the_units_floor_on_every_seed_and_a_card_drawn_again_takes_no_extra_rng_draw()
     {
        register_cards();
        let book = options(json!({ "theme": "Book" }));
        for n in 1..=SEEDS {
            let seed = format!("r4784000:book:{n}");
            let mut rng = create_rng(&seed, 0);
            let deck = build_ai_deck(&mut rng, DECK_SIZE, &book);
            assert!(
                units_in(&deck) >= floor_of(DECK_SIZE, AI_DECK.min_unit_share),
                "{seed}: {} units: {deck:?}",
                units_in(&deck)
            );
            // An explicit theme rolls nothing, so the deal takes one draw a card.
            assert_eq!(rng.cursor(), DECK_SIZE as u32, "{seed}");
        }
    }

    #[test]
    fn r1370_lean_set_reads_and_writes_as_lean_set_naming_the_set() {
        let leaning = options(json!({ "leanSet": "Classic+" }));
        assert_eq!(leaning.lean_set, Some(SetName::ClassicPlus));
        assert_eq!(
            serde_json::to_value(&leaning).ok(),
            Some(json!({ "leanSet": "Classic+" }))
        );
        assert_eq!(AI_DECK.lean_min_share, 0.5);
    }

    #[test]
    fn r1370_at_25_cards_half_the_deck_is_of_the_newest_set_on_every_seed_with_no_theme_or_a_rolled_one() {
        let newest = newest_shipped_set();
        // 13 of a human's 25, rounded up from 12.5 (R1705000).
        assert_eq!(floor_of(DECK_SIZE, AI_DECK.lean_min_share), 13);
        // A human's random deck (nothing banned and no gate, R1390), with a theme rolled (absent) and
        // with none (null).
        every_floor_holds(
            DECK_SIZE,
            json!({ "banned": [], "gatedSets": [] }),
            Some(newest),
            None,
            SEEDS,
        );
        every_floor_holds(
            DECK_SIZE,
            json!({ "banned": [], "gatedSets": [], "theme": null }),
            Some(newest),
            None,
            SEEDS,
        );
    }

    #[test]
    fn r1370_at_25_cards_with_every_theme_the_pool_offers_the_lean_the_theme_and_the_units_all_hold() {
        let newest = newest_shipped_set();
        let themes = themes(&[], &[]);
        assert!(themes.len() > 5, "{themes:?}");
        for (tag, in_pool) in &themes {
            every_floor_holds(
                DECK_SIZE,
                json!({ "banned": [], "gatedSets": [] }),
                Some(newest),
                Some((tag, *in_pool)),
                40,
            );
        }
    }

    #[test]
    fn r1370_at_a_handicaps_size_the_floor_rounds_up_and_holds_beside_the_shadow_ban_with_and_without_a_theme()
     {
        let newest = newest_shipped_set();
        let banned: Vec<String> = SHADOW_BAN_IDS.iter().map(|id| id.to_string()).collect();
        // The AI's own decks: its soft gate keeps their pool and their lean off a gated set (R1390),
        // so a lean on the newest set lands on the newest set the gate leaves (the newest itself while
        // the gate is empty, as it is since #732).
        for difficulty in [Difficulty::Medium, Difficulty::Hard] {
            let h = AI_DIFFICULTY[difficulty];
            let base = json!({ "manaCap": h.mana_cap });
            every_floor_holds(h.deck_size, base.clone(), Some(newest), None, SEEDS);
            for (tag, in_pool) in themes(&banned, AI_DECK_GATED_SETS) {
                every_floor_holds(h.deck_size, base.clone(), Some(newest), Some((&tag, in_pool)), 20);
            }
            // The shadow ban still applies to the AI's own decks (R186).
            for n in 1..=50 {
                let deck = build_ai_deck(
                    &mut create_rng(&format!("r1370:ban:{difficulty}:{n}"), 0),
                    h.deck_size,
                    &options(json!({ "manaCap": h.mana_cap, "leanSet": newest })),
                );
                assert!(
                    deck.iter().all(|id| !is_shadow_banned(id)),
                    "{difficulty} {n}: {deck:?}"
                );
            }
        }
        // Medium's 30 cards owe 15 of the set; Hard's 35 owe 18, rounded up from 17.5 (R1705000).
        assert_eq!(
            floor_of(AI_DIFFICULTY.medium.deck_size, AI_DECK.lean_min_share),
            15
        );
        assert_eq!(floor_of(AI_DIFFICULTY.hard.deck_size, AI_DECK.lean_min_share), 18);
    }

    #[test]
    fn r1370_every_shipped_set_can_be_leaned_on_not_only_the_newest() {
        for set in SHIPPED_SETS {
            every_floor_holds(
                DECK_SIZE,
                json!({ "banned": [], "gatedSets": [] }),
                Some(set),
                None,
                100,
            );
        }
    }

    #[test]
    fn r924000_every_pick_resolves_to_a_shipped_set_the_deal_leans_on_and_newest_to_the_newest() {
        use jackioh_engine::LeanPick;
        let picks = LeanPick::choices();
        assert_eq!(picks.len(), SHIPPED_SETS.len() + 1);
        assert_eq!(picks[0], LeanPick::Newest);
        assert_eq!(LeanPick::Newest.resolve(), newest_shipped_set());
        for pick in picks {
            assert_eq!(LeanPick::parse(pick.as_str()), Some(pick));
            assert!(SHIPPED_SETS.contains(&pick.resolve()), "{pick:?}");
            every_floor_holds(
                DECK_SIZE,
                json!({ "banned": [], "gatedSets": [] }),
                Some(pick.resolve()),
                None,
                25,
            );
        }
        for junk in ["Boss", "Boss-X", "NEWEST", "", "Classic+ "] {
            assert_eq!(LeanPick::parse(junk), None, "{junk:?}");
        }
    }

    #[test]
    fn r1370_a_set_short_of_cards_gives_all_it_has_and_the_deck_is_still_dealt_whole() {
        register_cards();
        let newest = newest_shipped_set();
        let mut of_newest: Vec<String> = query(&CatalogQueryArgs::default())
            .into_iter()
            .filter(|def| def.set == newest)
            .map(|def| def.id.clone())
            .collect();
        of_newest.sort();
        let printed: Vec<String> = of_newest
            .iter()
            .filter(|id| {
                let def = def_of(None, id);
                !def.tags.contains(&Tag::Legacy) && !def.tags.contains(&Tag::Quickdraw)
            })
            .cloned()
            .collect();
        // Ban all but six of the set's cards, short of the 13 a 25-card deck owes. A player's deck, so
        // the AI's soft gate (R1390) neither empties the set nor moves the lean elsewhere. The six kept
        // must hold Units for every floor to stay in reach and the units' to be held (R1370, seed 7): the
        // first six of Meditative+ (#1187) are all Spells, its last six hold two Units (M+ #21, #24). In
        // Training Grounds (#2204) the Legacy cards (#41–#60, R2511000) and #40 Goetzmann Game Design, a
        // Quickdraw card the cap may keep out (R817000), are left out: the six are TG #34–#39, two of
        // them Units (#36, #38).
        let kept: Vec<String> = printed[printed.len() - 6..].to_vec();
        assert!(
            kept.iter()
                .all(|id| !def_of(None, id).tags.contains(&Tag::Quickdraw))
        );
        let banned: Vec<String> = of_newest
            .iter()
            .filter(|id| !kept.contains(id))
            .cloned()
            .collect();
        for n in 1..=SEEDS {
            let deck = build_ai_deck(
                &mut create_rng(&format!("r1370:short:{n}"), 0),
                DECK_SIZE,
                &options(json!({ "banned": banned, "gatedSets": [], "leanSet": newest })),
            );
            assert_eq!(deck.len(), DECK_SIZE as usize, "seed {n}");
            for id in &kept {
                assert!(deck.contains(id), "seed {n}: {id} is missing from {deck:?}");
            }
            assert_eq!(of_set(&deck, newest), kept.len(), "seed {n}");
            assert!(
                units_in(&deck) >= floor_of(DECK_SIZE, AI_DECK.min_unit_share),
                "seed {n}"
            );
        }
        // A set the pool holds none of (here the newest, every card of it banned) gives none: the floor
        // narrows nothing and no card weighs more, so with no theme the deck is the one dealt without it.
        for n in 1..=50 {
            let plain = build_ai_deck(
                &mut create_rng(&format!("r1370:none:{n}"), 0),
                DECK_SIZE,
                &options(json!({ "banned": of_newest, "gatedSets": [], "theme": null })),
            );
            let leaning = build_ai_deck(
                &mut create_rng(&format!("r1370:none:{n}"), 0),
                DECK_SIZE,
                &options(json!({ "banned": of_newest, "gatedSets": [], "theme": null, "leanSet": newest })),
            );
            assert_eq!(of_set(&plain, newest), 0, "seed {n}");
            assert_eq!(leaning, plain, "seed {n}");
        }
    }

    #[test]
    fn r1370_the_lean_boost_seldom_leaves_the_floor_to_force_a_card() {
        register_cards();
        // `AI_DECK.leanBoost`'s measurement, at every tier's size: a human's 25 cards, Easy's 25 (the
        // shadow ban kept out), Medium's 30 at cap 5 and Hard's 35 at cap 7 (R1705000), on every set that
        // ships, not the newest alone (#1187): a small newest set and a big pool moved the boost.
        let sizes: [(i32, Option<i32>, bool); 4] = [
            (25, None, true),
            (25, None, false),
            (30, Some(5), false),
            (35, Some(7), false),
        ];
        let seeds = 500;
        let mut measured_somewhere = false;
        for set in SHIPPED_SETS {
            let cards = ai_pool().iter().filter(|id| def_of(None, id).set == set).count();
            for (size, cap, human) in sizes {
                let owed = (f64::from(size) * AI_DECK.lean_min_share).ceil() as usize;
                let mut literal = json!({ "gatedSets": [], "leanSet": set });
                if human {
                    literal["banned"] = json!([]);
                }
                if let Some(cap) = cap {
                    literal["manaCap"] = json!(cap);
                }
                let leaning = options(literal);
                let forced = (1..=seeds)
                    .filter(|n| {
                        build_ai_deck_traced(&mut create_rng(&format!("r1370:forced:{n}"), 0), size, &leaning)
                            .lean_forced
                            > 0
                    })
                    .count();
                measured_somewhere |= forced > 0;
                // Fewer than one deck in ten needs the floor to force a card, wherever the floor owes
                // at most two of the set's cards in five. Where it owes more, forcing is the floor's job.
                if owed * 5 <= cards * 2 {
                    assert!(
                        forced * 10 < seeds,
                        "{set:?} at {size} (cap {cap:?}, human {human}): {forced} of {seeds} decks were forced"
                    );
                }
            }
        }
        // And it is a floor, not a weight: some deck the weights left short was forced to it.
        assert!(
            measured_somewhere,
            "no deck needed the floor, so this measured nothing"
        );
    }
}

// R1390: the AI's decks' soft gate

mod r1390_the_ai_decks_soft_gate {
    use super::*;
    use jackioh_ai::{AI_DECK_GATED_SETS, ungated_lean};
    use jackioh_engine::testkit::{SHIPPED_SETS, SetName, preview_every_set};

    /// The seeds each case deals at each tier.
    const GATE_SEEDS: usize = 200;

    /// A card of the Meditative set, which the sweep forces in by name.
    const FORCED_MEDITATIVE: &str = "meditative-002";

    /// A gate the tests of the gate's mechanics deal under: Meditative, which the AI's decks were
    /// dealt under from #551 until #732 lifted it, Stinkyscape+, which `AI_DECK_GATED_SETS` held from
    /// its release (#3573) until fullsend 2 (#3574), Felinors vs Humans, which it held from its
    /// release (#5222, R5222000) until wave 2 (#5223, R5223002), and Stinkyscape++, which it held from
    /// its release (#5677, R5677000) until wave 2 (#5678, R5678002), so a lean on the first lands on the
    /// newest set that is in none.
    const GATE: &[SetName] = &[
        SetName::Meditative,
        SetName::StinkyscapePlus,
        SetName::FelinorsVsHumans,
        SetName::StinkyscapePlusPlus,
    ];

    fn gated_in(deck: &[String]) -> Vec<&String> {
        deck.iter()
            .filter(|id| GATE.contains(&def_of(None, id).set))
            .collect()
    }

    /// `base` with `GATE` as its `gatedSets`.
    fn under_gate(base: &Value) -> Value {
        let mut gated = base.clone();
        gated["gatedSets"] = json!(GATE);
        gated
    }

    fn of_set(deck: &[String], set: SetName) -> usize {
        deck.iter().filter(|id| def_of(None, id).set == set).count()
    }

    /// R1370's floor: at least `ceil(size × leanMinShare)` cards of the leaned set.
    fn lean_floor(size: i32) -> usize {
        (f64::from(size) * AI_DECK.lean_min_share).ceil() as usize
    }

    /// Each tier's deck as the AI deals itself (practice and the quality gates): its size and options.
    fn ai_rules() -> Vec<(String, i32, Value)> {
        [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard]
            .into_iter()
            .map(|difficulty| {
                let h = AI_DIFFICULTY[difficulty];
                (
                    difficulty.to_string(),
                    h.deck_size,
                    json!({ "manaCap": h.mana_cap }),
                )
            })
            .collect()
    }

    #[test]
    fn r1390_a_gate_on_meditative_deals_no_ai_deck_a_meditative_card_with_the_set_previewed() {
        register_cards();
        // R1420's preview opens the set on this thread exactly as shipping it does.
        let _preview = preview_every_set();
        let mut player_meditative = 0;
        for (tier, size, base) in ai_rules() {
            for n in 1..=GATE_SEEDS {
                let seed = format!("r1390:{tier}:{n}");
                let deck = build_ai_deck(&mut create_rng(&seed, 0), size, &options(under_gate(&base)));
                assert_eq!(deck.len(), size as usize, "{seed}");
                assert!(gated_in(&deck).is_empty(), "{seed}: {deck:?}");
                // An explicit ban list (the arena's and the sweep's) and a named theme the set is full
                // of change nothing.
                let named = build_ai_deck(
                    &mut create_rng(&seed, 0),
                    size,
                    &options(json!({
                        "manaCap": base["manaCap"], "banned": SHADOW_BAN_IDS, "theme": "CN", "gatedSets": GATE
                    })),
                );
                assert!(gated_in(&named).is_empty(), "{seed}: {named:?}");
                // A player's random deck from the same stream is dealt from every set.
                let player = build_ai_deck(
                    &mut create_rng(&seed, 0),
                    size,
                    &options(json!({ "manaCap": base["manaCap"], "banned": [], "gatedSets": [] })),
                );
                player_meditative += of_set(&player, SetName::Meditative);
            }
        }
        assert!(
            player_meditative > 0,
            "no player's deck held a Meditative card, so the preview measured nothing"
        );
        // The sweep's forced card still reaches a gated card by name, and the draw adds no other.
        let forced = build_ai_deck(
            &mut create_rng("r1390:include", 0),
            DECK_SIZE,
            &options(json!({ "include": [FORCED_MEDITATIVE], "gatedSets": GATE })),
        );
        assert!(forced.iter().any(|id| id == FORCED_MEDITATIVE), "{forced:?}");
        assert_eq!(gated_in(&forced).len(), 1, "{forced:?}");
    }

    #[test]
    fn r1390_a_lean_on_meditative_leans_on_the_newest_shipped_set_that_is_not_gated() {
        register_cards();
        let gate = GATE;
        // The newest set that ships, which this gate leaves, is Training Grounds (#2204; Stinkyscape #1884
        // and Meditative+ #1187 before it; Stinkyscape+ #3573, Felinors vs Humans #5222 and Stinkyscape++
        // #5677 are gated), so a lean on gated Meditative lands on it, not on Classic+.
        assert_eq!(
            ungated_lean(Some(SetName::Meditative), gate),
            Some(SetName::TrainingGrounds)
        );
        assert_eq!(
            ungated_lean(Some(SetName::ClassicPlus), gate),
            Some(SetName::ClassicPlus)
        );
        assert_eq!(ungated_lean(Some(SetName::Core), gate), Some(SetName::Core));
        assert_eq!(ungated_lean(None, gate), None);
        // The walk back starts from the newest set that ships, not from the set the lean names, and
        // skips every gated set: past Training Grounds, Stinkyscape, Meditative+ and Meditative, as it
        // skips Classic+ here.
        assert_eq!(
            ungated_lean(
                Some(SetName::Meditative),
                &[
                    SetName::ClassicPlus,
                    SetName::Meditative,
                    SetName::Stinkyscape,
                    SetName::TrainingGrounds,
                    SetName::StinkyscapePlus,
                    SetName::FelinorsVsHumans,
                    SetName::StinkyscapePlusPlus
                ]
            ),
            Some(SetName::MeditativePlus)
        );
        assert_eq!(
            ungated_lean(
                Some(SetName::Meditative),
                &[
                    SetName::ClassicPlus,
                    SetName::Meditative,
                    SetName::MeditativePlus,
                    SetName::Stinkyscape,
                    SetName::TrainingGrounds,
                    SetName::StinkyscapePlus,
                    SetName::FelinorsVsHumans,
                    SetName::StinkyscapePlusPlus
                ]
            ),
            Some(SetName::Classic)
        );
        let every_set: Vec<SetName> = SHIPPED_SETS
            .iter()
            .copied()
            .chain([SetName::Meditative])
            .collect();
        assert_eq!(ungated_lean(Some(SetName::Meditative), &every_set), None);
        // Ungated, a lean is the set it names.
        assert_eq!(
            ungated_lean(Some(SetName::Meditative), &[]),
            Some(SetName::Meditative)
        );

        let _preview = preview_every_set();
        for n in 1..=GATE_SEEDS {
            let seed = format!("r1390:lean:{n}");
            let on_meditative = build_ai_deck(
                &mut create_rng(&seed, 0),
                DECK_SIZE,
                &options(json!({ "leanSet": "Meditative", "gatedSets": GATE })),
            );
            let on_newest = build_ai_deck(
                &mut create_rng(&seed, 0),
                DECK_SIZE,
                &options(json!({ "leanSet": "Training Grounds", "gatedSets": GATE })),
            );
            assert_eq!(on_meditative, on_newest, "{seed}");
            assert!(gated_in(&on_meditative).is_empty(), "{seed}: {on_meditative:?}");
            assert!(
                of_set(&on_meditative, SetName::TrainingGrounds) >= lean_floor(DECK_SIZE),
                "{seed}: {on_meditative:?}"
            );
        }
    }

    #[test]
    fn r1390_an_empty_gate_deals_the_decks_dealt_before_it() {
        register_cards();
        // The gate is a filter on the pool and nothing more: gating a set deals exactly the deck that
        // banning its every card would, and leaves the rng at the same cursor, so an empty gate, which
        // filters nothing, deals what the draw dealt before the gate.
        let gated_ids: Vec<String> = query(&CatalogQueryArgs::default())
            .into_iter()
            .filter(|def| GATE.contains(&def.set))
            .map(|def| def.id.clone())
            .collect();
        assert!(
            !gated_ids.is_empty(),
            "the gated set ships, so the pool holds its cards"
        );
        let mut as_banned: Vec<String> = SHADOW_BAN_IDS.iter().map(|id| id.to_string()).collect();
        as_banned.extend(gated_ids);
        for (tier, size, base) in ai_rules() {
            let mut empty = base.clone();
            empty["gatedSets"] = json!([]);
            empty["banned"] = json!(as_banned);
            for n in 1..=GATE_SEEDS {
                let seed = format!("r1390:empty:{tier}:{n}");
                let mut gated_rng = create_rng(&seed, 0);
                let mut empty_rng = create_rng(&seed, 0);
                assert_eq!(
                    build_ai_deck(&mut gated_rng, size, &options(under_gate(&base))),
                    build_ai_deck(&mut empty_rng, size, &options(empty.clone())),
                    "{seed}"
                );
                assert_eq!(gated_rng.cursor(), empty_rng.cursor(), "{seed}");
            }
        }
        // An empty gate deals the set as the draw did before the gate: AI decks hold its cards, and a
        // lean on it holds R1370's floor of them.
        let mut dealt = 0;
        for n in 1..=GATE_SEEDS {
            let seed = format!("r1390:empty:previewed:{n}");
            let deck = build_ai_deck(
                &mut create_rng(&seed, 0),
                DECK_SIZE,
                &options(json!({ "gatedSets": [] })),
            );
            dealt += of_set(&deck, SetName::Meditative);
            let leaning = build_ai_deck(
                &mut create_rng(&seed, 0),
                DECK_SIZE,
                &options(json!({ "gatedSets": [], "leanSet": "Meditative" })),
            );
            assert!(
                of_set(&leaning, SetName::Meditative) >= lean_floor(DECK_SIZE),
                "{seed}: {leaning:?}"
            );
        }
        assert!(dealt > 0, "an empty gate dealt no Meditative card");
        assert_eq!(AiDeckOptions::default().gated_sets, None);
        assert_eq!(
            serde_json::to_value(options(json!({ "gatedSets": [] }))).ok(),
            Some(json!({ "gatedSets": [] }))
        );
    }

    #[test]
    fn r1390_the_gate_is_lifted_and_the_ai_decks_are_dealt_meditative_cards() {
        register_cards();
        // Issue #732 measured the AI on the Meditative set and took it off the list (R1390): the AI's
        // own decks are dealt from it. Fullsend 2 (#3574, R3574000) lifted the Stinkyscape+ set's gate,
        // and wave 2 (#5223, R5223002) the Felinors vs Humans set's, which it held from its release.
        assert!(!AI_DECK_GATED_SETS.contains(&SetName::Meditative));
        assert_eq!(
            ungated_lean(Some(SetName::Meditative), AI_DECK_GATED_SETS),
            Some(SetName::Meditative)
        );
        let mut dealt = 0;
        for (tier, size, base) in ai_rules() {
            for n in 1..=GATE_SEEDS {
                let seed = format!("r1390:lifted:{tier}:{n}");
                let deck = build_ai_deck(&mut create_rng(&seed, 0), size, &options(base.clone()));
                dealt += of_set(&deck, SetName::Meditative);
            }
        }
        assert!(dealt > 0, "no AI deck held a Meditative card");
        for n in 1..=GATE_SEEDS {
            let seed = format!("r1390:lifted:lean:{n}");
            let leaning = build_ai_deck(
                &mut create_rng(&seed, 0),
                DECK_SIZE,
                &options(json!({ "leanSet": "Meditative" })),
            );
            assert!(
                of_set(&leaning, SetName::Meditative) >= lean_floor(DECK_SIZE),
                "{seed}: {leaning:?}"
            );
        }
    }

    /// The gate holds no Stinkyscape card (#1884, `docs/stinkyscape-set.md` D8; #1885's sweep of record
    /// measured the AI on it): the AI's own decks are dealt from it at every tier.
    #[test]
    fn r1390_the_gate_is_lifted_and_the_ai_decks_are_dealt_stinkyscape_cards() {
        register_cards();
        assert!(SHIPPED_SETS.contains(&SetName::Stinkyscape));
        assert!(!AI_DECK_GATED_SETS.contains(&SetName::Stinkyscape));
        assert_eq!(
            ungated_lean(Some(SetName::Stinkyscape), AI_DECK_GATED_SETS),
            Some(SetName::Stinkyscape)
        );
        let mut dealt = 0;
        for (tier, size, base) in ai_rules() {
            for n in 1..=GATE_SEEDS {
                let seed = format!("r1390:stinkyscape:{tier}:{n}");
                let deck = build_ai_deck(&mut create_rng(&seed, 0), size, &options(base.clone()));
                assert_eq!(deck.len(), size as usize, "{seed}");
                dealt += of_set(&deck, SetName::Stinkyscape);
            }
        }
        assert!(dealt > 0, "no AI deck held a Stinkyscape card");
        let leaning = build_ai_deck(
            &mut create_rng("r1390:stinkyscape:lean", 0),
            DECK_SIZE,
            &options(json!({ "leanSet": "Stinkyscape" })),
        );
        assert!(
            of_set(&leaning, SetName::Stinkyscape) >= lean_floor(DECK_SIZE),
            "{leaning:?}"
        );
    }

    /// R3574000: fullsend 2's sweep of record measured the AI on the Stinkyscape+ set, so the gate holds
    /// none of it: the AI's own decks are dealt from it at every tier, every card the shadow ban leaves
    /// it, and a lean on it leans on it.
    #[test]
    fn r3574000_r1390_the_gate_is_lifted_and_the_ai_decks_are_dealt_stinkyscape_plus_cards() {
        register_cards();
        assert!(SHIPPED_SETS.contains(&SetName::StinkyscapePlus));
        assert!(!AI_DECK_GATED_SETS.contains(&SetName::StinkyscapePlus));
        assert_eq!(
            ungated_lean(Some(SetName::StinkyscapePlus), AI_DECK_GATED_SETS),
            Some(SetName::StinkyscapePlus)
        );
        let mut dealt = 0;
        for (tier, size, base) in ai_rules() {
            for n in 1..=GATE_SEEDS {
                let seed = format!("r3574000:plus:{tier}:{n}");
                let deck = build_ai_deck(&mut create_rng(&seed, 0), size, &options(base.clone()));
                assert_eq!(deck.len(), size as usize, "{seed}");
                assert!(
                    deck.iter().all(|id| !SHADOW_BAN_IDS.contains(&id.as_str())),
                    "{seed}: a shadow-banned card dealt: {deck:?}"
                );
                dealt += of_set(&deck, SetName::StinkyscapePlus);
            }
        }
        assert!(dealt > 0, "no AI deck held a Stinkyscape+ card");
        for n in 1..=GATE_SEEDS {
            let seed = format!("r3574000:plus:lean:{n}");
            let leaning = build_ai_deck(
                &mut create_rng(&seed, 0),
                DECK_SIZE,
                &options(json!({ "leanSet": "Stinkyscape+" })),
            );
            assert!(
                of_set(&leaning, SetName::StinkyscapePlus) >= lean_floor(DECK_SIZE),
                "{seed}: {leaning:?}"
            );
        }
    }

    /// R5678002: wave 2's sweep of record measured the AI on the Stinkyscape++ set (#5678), which wave 1's
    /// release had shipped gated (#5677, R5677000), so the gate holds none of it: the AI's own decks are
    /// dealt from it at every tier, every card the shadow ban leaves it, and a lean on it leans on it.
    #[test]
    fn r5678002_r1390_the_gate_is_lifted_and_the_ai_decks_are_dealt_stinkyscape_plus_plus_cards() {
        register_cards();
        assert!(SHIPPED_SETS.contains(&SetName::StinkyscapePlusPlus));
        assert!(AI_DECK_GATED_SETS.is_empty());
        assert_eq!(
            ungated_lean(Some(SetName::StinkyscapePlusPlus), AI_DECK_GATED_SETS),
            Some(SetName::StinkyscapePlusPlus)
        );
        let mut dealt = 0;
        for (tier, size, base) in ai_rules() {
            for n in 1..=GATE_SEEDS {
                let seed = format!("r5678002:{tier}:{n}");
                let deck = build_ai_deck(&mut create_rng(&seed, 0), size, &options(base.clone()));
                assert_eq!(deck.len(), size as usize, "{seed}");
                assert!(
                    deck.iter().all(|id| !SHADOW_BAN_IDS.contains(&id.as_str())),
                    "{seed}: a shadow-banned card dealt: {deck:?}"
                );
                dealt += of_set(&deck, SetName::StinkyscapePlusPlus);
            }
        }
        assert!(dealt > 0, "no AI deck held a Stinkyscape++ card");
        for n in 1..=GATE_SEEDS {
            let seed = format!("r5678002:lean:{n}");
            let leaning = build_ai_deck(
                &mut create_rng(&seed, 0),
                DECK_SIZE,
                &options(json!({ "leanSet": "Stinkyscape++" })),
            );
            assert!(
                of_set(&leaning, SetName::StinkyscapePlusPlus) >= lean_floor(DECK_SIZE),
                "{seed}: {leaning:?}"
            );
        }
    }

    /// R5678004: the frozen fixture pool deals only from `FIXTURE_SETS`, the sets the AI's decks were
    /// dealt from before #5678 lifted the Stinkyscape++ gate, so neither a lift nor a set that ships later
    /// re-deals a seeded fixture's games: the gate's smoke games here, the e2e practice games through
    /// `PracticeConfig::ai_banned`.
    #[test]
    fn r5678004_the_fixture_pool_deals_from_its_frozen_sets_whatever_the_gate() {
        use jackioh_ai::{
            AI_GATE, AI_GATE_BUDGET, FIXTURE_SETS, Matchup, fixture_game_config, fixture_gated_sets,
        };
        register_cards();
        let gated = fixture_gated_sets();
        assert!(gated.contains(&SetName::StinkyscapePlusPlus));
        assert!(!AI_DECK_GATED_SETS.contains(&SetName::StinkyscapePlusPlus));
        for set in SetName::ALL {
            assert_ne!(FIXTURE_SETS.contains(set), gated.contains(set), "{set:?}");
        }
        for matchup in Matchup::ALL {
            for n in 1..=AI_GATE.full_seeds[*matchup] {
                let config = fixture_game_config(*matchup, n, AI_GATE_BUDGET, AI_GATE.seed_series);
                for deck in [&config.decks.0, &config.decks.1] {
                    assert!(
                        deck.iter().all(|id| FIXTURE_SETS.contains(&def_of(None, id).set)),
                        "{}: a card outside the fixture pool's sets: {deck:?}",
                        config.seed
                    );
                }
            }
        }
    }

    /// R5223002: wave 2's sweep of record measured the AI on the Felinors vs Humans set (#5223), which
    /// wave 1's release had shipped gated (#5222, R5222000), so the gate holds none of it: the AI's own
    /// decks are dealt from it at every tier, every card the shadow ban leaves it, and a lean on it leans
    /// on it.
    #[test]
    fn r5223002_r1390_the_gate_is_lifted_and_the_ai_decks_are_dealt_felinors_vs_humans_cards() {
        register_cards();
        assert!(SHIPPED_SETS.contains(&SetName::FelinorsVsHumans));
        assert!(!AI_DECK_GATED_SETS.contains(&SetName::FelinorsVsHumans));
        assert_eq!(
            ungated_lean(Some(SetName::FelinorsVsHumans), AI_DECK_GATED_SETS),
            Some(SetName::FelinorsVsHumans)
        );
        let mut dealt = 0;
        for (tier, size, base) in ai_rules() {
            for n in 1..=GATE_SEEDS {
                let seed = format!("r5223002:{tier}:{n}");
                let deck = build_ai_deck(&mut create_rng(&seed, 0), size, &options(base.clone()));
                assert_eq!(deck.len(), size as usize, "{seed}");
                assert!(
                    deck.iter().all(|id| !SHADOW_BAN_IDS.contains(&id.as_str())),
                    "{seed}: a shadow-banned card dealt: {deck:?}"
                );
                dealt += of_set(&deck, SetName::FelinorsVsHumans);
            }
        }
        assert!(dealt > 0, "no AI deck held a Felinors vs Humans card");
        for n in 1..=GATE_SEEDS {
            let seed = format!("r5223002:lean:{n}");
            let leaning = build_ai_deck(
                &mut create_rng(&seed, 0),
                DECK_SIZE,
                &options(json!({ "leanSet": "Felinors vs Humans" })),
            );
            assert!(
                of_set(&leaning, SetName::FelinorsVsHumans) >= lean_floor(DECK_SIZE),
                "{seed}: {leaning:?}"
            );
        }
    }
}

// R750000: a ladder bot's deal leans on the cards that win; R3049002: the table it is handed

mod win_rate_strength {
    use super::*;
    use jackioh_ai::AI_WIN_RATE;
    use jackioh_engine::testkit::{
        WinRateRow, WinRateSource, WinRateTable, clear_overrides, register_win_rates,
    };

    /// The rated cards: the first `1 / RATED_SHARE` of the pool's ids, alternately winners and losers.
    /// The share (an eighth) is #3573's, 100 of its 800 cards and 80 of 634 before it; as a share, the
    /// rated cards weigh in a deck as they did then, whatever the pool's size (100 of 1,279 at issue
    /// #5984 left too few to part the strengths).
    const RATED_SHARE: usize = 8;
    /// Each rated row's games, well past `AI_WIN_RATE.min_games`.
    const GAMES: i32 = 80;
    /// A winner's and a loser's wins: 90% and 10%.
    const WINNER_WINS: i32 = 72;
    const LOSER_WINS: i32 = 8;

    fn table(games: i32) -> WinRateTable {
        WinRateTable {
            patch: "test".to_string(),
            source: WinRateSource::Live,
            cards: ai_pool()
                .into_iter()
                .take(ai_pool().len() / RATED_SHARE)
                .enumerate()
                .map(|(at, id)| WinRateRow {
                    id,
                    wins: if at % 2 == 0 { WINNER_WINS } else { LOSER_WINS },
                    games,
                })
                .collect(),
        }
    }

    /// A deck's mean in-deck win rate by `table`, a card with no row counting as even.
    fn mean_rate(deck: &[String], table: &WinRateTable) -> f64 {
        let sum: f64 = deck
            .iter()
            .map(|id| {
                table
                    .cards
                    .iter()
                    .find(|row| &row.id == id)
                    .map_or(0.5, |row| f64::from(row.wins) / f64::from(row.games))
            })
            .sum();
        sum / deck.len() as f64
    }

    fn deal(seed: &str, strength: Option<f64>, win_rates: Option<&WinRateTable>) -> Vec<String> {
        build_ai_deck(
            &mut create_rng(seed, 0),
            DECK_SIZE,
            &AiDeckOptions {
                banned: Some(vec![]),
                gated_sets: Some(vec![]),
                strength,
                win_rates: win_rates.cloned(),
                ..AiDeckOptions::default()
            },
        )
    }

    #[test]
    fn r750000_strength_deals_a_higher_mean_win_rate() {
        register_cards();
        let rates = table(GAMES);
        let (mut plain, mut strong) = (0.0, 0.0);
        for n in 1..=SEEDS {
            let seed = format!("r750000:strength:{n}");
            plain += mean_rate(&deal(&seed, None, Some(&rates)), &rates);
            strong += mean_rate(&deal(&seed, Some(1.0), Some(&rates)), &rates);
        }
        let (plain, strong) = (plain / SEEDS as f64, strong / SEEDS as f64);
        assert!(
            strong - plain >= 0.05,
            "strength 1 deals {strong:.3} against {plain:.3} with none"
        );
    }

    #[test]
    fn r750000_no_strength_deals_the_deck_the_seed_always_dealt() {
        register_cards();
        let before: Vec<Vec<String>> = (1..=50)
            .map(|n| deal(&format!("r750000:identity:{n}"), None, None))
            .collect();
        let rates = table(GAMES);
        for (n, deck) in (1..=50).zip(&before) {
            let seed = format!("r750000:identity:{n}");
            let dealt = |strength: Option<f64>| deal(&seed, strength, Some(&rates));
            assert_eq!(&dealt(None), deck, "{seed}: none");
            assert_eq!(&dealt(Some(0.0)), deck, "{seed}: 0.0");
            assert_eq!(&dealt(Some(-1.0)), deck, "{seed}: below 0 clamps to 0");
            assert_eq!(&dealt(Some(f64::NAN)), deck, "{seed}: NaN is none");
        }
        // A row under `min_games` games moves nothing, whatever the strength.
        let thin = table(AI_WIN_RATE.min_games - 1);
        for (n, deck) in (1..=50).zip(&before) {
            let seed = format!("r750000:identity:{n}");
            assert_eq!(&deal(&seed, Some(1.0), Some(&thin)), deck, "{seed}: thin rows");
        }
        assert_eq!(AiDeckOptions::default().strength, None);
        assert_eq!(
            serde_json::to_value(options(json!({ "strength": 0.5 }))).ok(),
            Some(json!({ "strength": 0.5 }))
        );
    }

    #[test]
    fn r3049002_a_strong_deal_with_no_table_deals_the_seeds_deck() {
        register_cards();
        // The table a state with no snapshot reads is never the deal's: only the one it is handed.
        register_win_rates(table(GAMES));
        for n in 1..=50 {
            let seed = format!("r3049002:none:{n}");
            assert_eq!(
                deal(&seed, Some(1.0), None),
                deal(&seed, Some(0.0), None),
                "{seed}"
            );
        }
        clear_overrides();
        let rates = table(GAMES);
        assert!(
            (1..=50).any(|n| {
                let seed = format!("r3049002:none:{n}");
                deal(&seed, Some(1.0), Some(&rates)) != deal(&seed, Some(0.0), Some(&rates))
            }),
            "a table handed in moves a strong deal"
        );
        // The table crosses as `winRates`, and only when given.
        let handed = AiDeckOptions {
            win_rates: Some(WinRateTable::default()),
            ..AiDeckOptions::default()
        };
        assert_eq!(
            serde_json::to_value(&handed).ok(),
            Some(json!({ "winRates": { "patch": "", "source": "provisional", "cards": [] } }))
        );
        assert_eq!(AiDeckOptions::default().win_rates, None);
    }
}

// R817000: a random deck holds at most two Quickdraw cards

mod r817000_a_random_deck_holds_at_most_two_quickdraw_cards {
    use super::*;

    /// How many Quickdraw cards `deck` holds.
    fn quickdraw_in(deck: &[String]) -> usize {
        defs_of(deck)
            .iter()
            .filter(|def| def.tags.contains(&Tag::Quickdraw))
            .count()
    }

    /// Every non-token Quickdraw card of every set, sorted by id.
    fn quickdraw_ids() -> Vec<String> {
        register_cards();
        let mut ids: Vec<String> = query(&CatalogQueryArgs::default())
            .into_iter()
            .filter(|def| def.tags.contains(&Tag::Quickdraw))
            .map(|def| def.id.clone())
            .collect();
        ids.sort();
        ids
    }

    #[test]
    fn r817000_no_random_deck_holds_more_than_two_quickdraw_cards_at_any_size_lean_or_theme() {
        register_cards();
        assert_eq!(AI_DECK.max_quickdraw, 2);
        let cap = AI_DECK.max_quickdraw as usize;
        // Enough Quickdraw cards ship for a theme, so without the cap a Quickdraw theme dealt six or more.
        assert!(quickdraw_ids().len() >= AI_DECK.min_theme_size as usize);
        let mut rules: Vec<(String, i32, Value)> = vec![
            (
                "human".to_string(),
                DECK_SIZE,
                json!({ "banned": [], "gatedSets": [] }),
            ),
            (
                "human-themed".to_string(),
                DECK_SIZE,
                json!({ "banned": [], "gatedSets": [], "theme": "Quickdraw" }),
            ),
            (
                "human-leaning".to_string(),
                DECK_SIZE,
                json!({ "banned": [], "gatedSets": [], "leanSet": "Meditative", "theme": "Quickdraw" }),
            ),
        ];
        for difficulty in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            let h = AI_DIFFICULTY[difficulty];
            rules.push((
                format!("{difficulty}"),
                h.deck_size,
                json!({ "manaCap": h.mana_cap }),
            ));
            rules.push((
                format!("{difficulty}-themed"),
                h.deck_size,
                json!({ "manaCap": h.mana_cap, "theme": "Quickdraw" }),
            ));
        }
        let mut at_cap = 0;
        for (label, size, literal) in rules {
            let opts = options(literal.clone());
            for n in 1..=SEEDS {
                let deck = build_ai_deck(&mut create_rng(&format!("r817000:{label}:{n}"), 0), size, &opts);
                let at = format!("{literal} seed {n}");
                assert_eq!(deck.len(), size as usize, "{at}");
                assert_eq!(deck.iter().collect::<IndexSet<_>>().len(), size as usize, "{at}");
                let held = quickdraw_in(&deck);
                assert!(held <= cap, "{at}: {held} Quickdraw cards in {deck:?}");
                if held == cap {
                    at_cap += 1;
                }
            }
        }
        // Some deck reached the cap, so the cap is what held the rest to it.
        assert!(at_cap > 0, "no deck reached the cap, so this measured nothing");
    }

    #[test]
    fn r817000_quickdraw_is_never_a_theme_so_a_pool_whose_one_theme_sized_tag_it_is_rolls_none() {
        register_cards();
        // The Quickdraw cards and twenty cards with no tag: Quickdraw is the pool's one tag with
        // `minThemeSize` cards, so a rolled theme would be Quickdraw and take one more draw.
        let mut untagged: Vec<String> = query(&CatalogQueryArgs::default())
            .into_iter()
            .filter(|def| def.tags.is_empty())
            .map(|def| def.id.clone())
            .collect();
        untagged.sort();
        let kept: IndexSet<String> = quickdraw_ids()
            .into_iter()
            .chain(untagged.into_iter().take(DECK_SIZE as usize))
            .collect();
        let banned: Vec<String> = ai_pool().into_iter().filter(|id| !kept.contains(id)).collect();
        let opts = options(json!({ "banned": banned, "gatedSets": [] }));
        for n in 1..=SEEDS {
            let mut rng = create_rng(&format!("r817000:theme:{n}"), 0);
            let deck = build_ai_deck(&mut rng, DECK_SIZE, &opts);
            assert_eq!(deck.len(), DECK_SIZE as usize, "seed {n}");
            assert!(
                quickdraw_in(&deck) <= AI_DECK.max_quickdraw as usize,
                "seed {n}: {deck:?}"
            );
            // The theme's chance and one draw per card, and no draw to pick a theme.
            assert_eq!(rng.cursor(), DECK_SIZE as u32 + 1, "seed {n}");
        }
    }

    /// R2511001: Legacy marks copies of Core cards, not a family, so it is never a theme either: a
    /// pool whose one theme-sized tag it is rolls none (a Legacy-themed deck would be a bag of reprints).
    #[test]
    fn r2511001_legacy_is_never_a_theme_so_a_pool_whose_one_theme_sized_tag_it_is_rolls_none() {
        register_cards();
        let legacy: Vec<String> = query(&CatalogQueryArgs::default())
            .into_iter()
            .filter(|def| def.tags.contains(&Tag::Legacy))
            .map(|def| def.id.clone())
            .collect();
        assert_eq!(legacy.len(), 20);
        let mut untagged: Vec<String> = query(&CatalogQueryArgs::default())
            .into_iter()
            .filter(|def| def.tags.is_empty())
            .map(|def| def.id.clone())
            .collect();
        untagged.sort();
        let kept: IndexSet<String> = legacy
            .into_iter()
            .chain(untagged.into_iter().take(DECK_SIZE as usize))
            .collect();
        let banned: Vec<String> = ai_pool().into_iter().filter(|id| !kept.contains(id)).collect();
        let opts = options(json!({ "banned": banned, "gatedSets": [] }));
        for n in 1..=SEEDS {
            let mut rng = create_rng(&format!("r2511001:theme:{n}"), 0);
            let deck = build_ai_deck(&mut rng, DECK_SIZE, &opts);
            assert_eq!(deck.len(), DECK_SIZE as usize, "seed {n}");
            // The theme's chance and one draw per card, and no draw to pick a theme.
            assert_eq!(rng.cursor(), DECK_SIZE as u32 + 1, "seed {n}");
        }
    }

    /// R5235002: Plagiarized marks the Felinors vs Humans set's frozen copies of Infinite Assault cards, a
    /// provenance tag as Legacy is, so it is never a theme either: with the held set previewed, a pool whose one
    /// theme-sized tag it is rolls none (a Plagiarized-themed deck would be a bag of reprints).
    #[test]
    fn r5235002_plagiarized_is_never_a_theme_so_a_pool_whose_one_theme_sized_tag_it_is_rolls_none() {
        register_cards();
        // R1420's preview opens the held set on this thread exactly as shipping it does.
        let _preview = jackioh_engine::testkit::preview_every_set();
        let plagiarized: Vec<String> = query(&CatalogQueryArgs::default())
            .into_iter()
            .filter(|def| def.tags.contains(&Tag::Plagiarized))
            .map(|def| def.id.clone())
            .collect();
        assert_eq!(plagiarized.len(), 82);
        let mut untagged: Vec<String> = query(&CatalogQueryArgs::default())
            .into_iter()
            .filter(|def| def.tags.is_empty())
            .map(|def| def.id.clone())
            .collect();
        untagged.sort();
        let kept: IndexSet<String> = plagiarized
            .into_iter()
            .chain(untagged.into_iter().take(DECK_SIZE as usize))
            .collect();
        // PREMISE: Plagiarized is the pool's one tag with `minThemeSize` cards, so a rolled theme would be it.
        let mut counts: IndexMap<String, usize> = IndexMap::new();
        for id in &kept {
            for tag in &def_of(None, id).tags {
                *counts.entry(tag.as_str().to_string()).or_insert(0) += 1;
            }
        }
        let theme_sized: Vec<String> = counts
            .into_iter()
            .filter(|(_, count)| *count >= AI_DECK.min_theme_size as usize)
            .map(|(tag, _)| tag)
            .collect();
        assert_eq!(theme_sized, [Tag::Plagiarized.as_str()]);
        let banned: Vec<String> = ai_pool().into_iter().filter(|id| !kept.contains(id)).collect();
        let opts = options(json!({ "banned": banned, "gatedSets": [] }));
        let mut most = 0;
        for n in 1..=SEEDS {
            let mut rng = create_rng(&format!("r5235002:theme:{n}"), 0);
            let deck = build_ai_deck(&mut rng, DECK_SIZE, &opts);
            assert_eq!(deck.len(), DECK_SIZE as usize, "seed {n}");
            // The theme's chance and one draw per card, and no draw to pick a theme.
            assert_eq!(rng.cursor(), DECK_SIZE as u32 + 1, "seed {n}");
            let held = defs_of(&deck)
                .iter()
                .filter(|def| def.tags.contains(&Tag::Plagiarized))
                .count();
            most = most.max(held);
        }
        // The preview dealt the reprints, a theme's worth in a deck, so the deals measured the tag.
        assert!(
            most >= AI_DECK.min_theme_size as usize,
            "no deck held {} Plagiarized cards (at most {most})",
            AI_DECK.min_theme_size
        );
    }

    #[test]
    fn r817000_an_included_quickdraw_card_counts_toward_the_cap_and_is_always_dealt() {
        register_cards();
        let quickdraw = quickdraw_ids();
        // Three forced in, past the cap: all three are dealt and the draw adds none, even themed on it.
        let three: Vec<String> = quickdraw[..3].to_vec();
        // One forced in: the draw adds at most one more.
        let one: Vec<String> = quickdraw[..1].to_vec();
        for n in 1..=SEEDS {
            for (include, theme) in [
                (&three, json!("Quickdraw")),
                (&one, json!("Quickdraw")),
                (&one, Value::Null),
            ] {
                let literal = json!({ "banned": [], "gatedSets": [], "include": include, "theme": theme });
                let deck = build_ai_deck(
                    &mut create_rng(&format!("r817000:include:{}:{theme}:{n}", include.len()), 0),
                    DECK_SIZE,
                    &options(literal.clone()),
                );
                let at = format!("{literal} seed {n}");
                assert_eq!(deck.len(), DECK_SIZE as usize, "{at}");
                for id in include {
                    assert!(deck.contains(id), "{at}: {id} is missing from {deck:?}");
                }
                // At most the cap, or the cards forced in when they are more.
                let held = quickdraw_in(&deck);
                let most = include.len().max(AI_DECK.max_quickdraw as usize);
                assert!(held <= most, "{at}: {held} Quickdraw cards in {deck:?}");
            }
        }
    }
}

/// R2195000, R2511001: a Legacy card is its own card, so a random deck may hold it beside its Core
/// card, and an included Core card keeps neither out. The deals lean on the set so the Legacy cards
/// are dealt often.
mod r2195000_r2511001_a_random_deck_may_hold_a_core_card_and_its_legacy_card {
    use super::*;

    /// The Legacy cards `deck` holds beside their Core cards, the Core card named after "Legacy: ".
    fn both_in(deck: &[String]) -> Vec<String> {
        deck.iter()
            .filter(|id| {
                let name = &def_of(None, id).name;
                name.strip_prefix("Legacy: ").is_some_and(|core| {
                    deck.iter().any(|other| {
                        let other = def_of(None, other);
                        other.set == jackioh_engine::SetName::Core && other.name == core
                    })
                })
            })
            .cloned()
            .collect()
    }

    #[test]
    fn r2195000_r2511001_a_random_deck_may_hold_both_and_an_included_one_keeps_neither_out() {
        register_cards();
        let leaning = json!({ "banned": [], "gatedSets": [], "leanSet": "Training Grounds" });
        let (mut both, mut included_both) = (0, 0);
        for n in 0..SEEDS {
            let seed = format!("r2195000:{n}");
            let deck = build_ai_deck(&mut create_rng(&seed, 0), DECK_SIZE, &options(leaning.clone()));
            both += both_in(&deck).len();

            let mut including = leaning.clone();
            including["include"] = json!(["core-002"]);
            let deck = build_ai_deck(&mut create_rng(&seed, 0), DECK_SIZE, &options(including));
            assert!(deck.contains(&"core-002".to_string()), "{seed}");
            if deck.contains(&"traininggrounds-041".to_string()) {
                included_both += 1;
            }
        }
        assert!(both > 0, "no deck held a Core card beside its Legacy card");
        assert!(
            included_both > 0,
            "an included Core card kept its Legacy card out of every deck"
        );
    }
}
