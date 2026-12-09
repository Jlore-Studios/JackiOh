//! SPEC §8.14 FvH #81 Old-Timer Catboy (R5719000, R1, R5257001, R21, R5239004, R3548000, R5238011, R767000).
//! Cry (R1). Both faces draw the offer as the effect resolves, from R21's combat pool it lacks (R5239004):
//! base, three keywords; Radiant, three pairs of six different ones (R5257001). The match rng deals the
//! amounts 1, 2 and 3 to the options, one each (R5719000), and each option is its label,
//! `<keyword or pair> (+N Woozy)`. The pick is granted for good and `gain_woozy` raises its controller's
//! Woozy counter (R3548000, R5238011) by that option's amount; with nothing to offer, no pick and no Woozy.
//! The offer is drawn inside a `for_each_card` (its one "card" is the whole offer) and asked as a `choose_mode`.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-081";

const WOOZY_LEAST: i32 = 1;
const WOOZY_MOST: i32 = 3;

const PAIR: usize = 2;

/// Carries an offer's options through `for_each_card`.
const PAIR_JOIN: &str = " + ";
const OFFER_JOIN: &str = "|";

const GAIN: &str = "gainKeyword";
const GAIN_PAIR: &str = "gainKeywordPair";

/// R5257001: the Woozy roll with a pick, uniform 1 to 3; the step is built once, the roll drawn once.
fn woozy_roll_before_5719(ctx: &mut EffectContext<'_>) -> Effect {
    let amount = WOOZY_LEAST + ctx.sink.rng.int(WOOZY_MOST - WOOZY_LEAST + 1);
    gain_woozy(GainWoozyArgs { player: None, amount })
}

/// R21's combat keywords this lacks now (§10.4), no Taunt for an Indestructible one (R5239004).
fn lacking_keywords(ctx: &EffectContext<'_>) -> Vec<Keyword> {
    let held = ctx
        .live_self()
        .map(|me| unit_view(&*ctx.state, me).keywords)
        .unwrap_or_default();
    let indestructible = has_keyword(&held, KeywordKind::Indestructible);
    random_pool_keywords()
        .into_iter()
        .filter(|keyword| {
            !has_keyword(&held, keyword.kind()) && !(indestructible && keyword.kind() == KeywordKind::Taunt)
        })
        .collect()
}

fn pair_label(pair: &[Keyword]) -> String {
    pair.iter()
        .map(|keyword| keyword.kind().as_str())
        .collect::<Vec<_>>()
        .join(PAIR_JOIN)
}

fn keyword_named(name: &str) -> Option<Keyword> {
    random_pool_keywords()
        .into_iter()
        .find(|keyword| keyword.kind().as_str() == name)
}

/// R5257001: the Radiant offer: six different keywords it lacks, two to an option; with fewer than two left, one.
fn pair_offer_before_5719(ctx: &mut EffectContext<'_>) -> Vec<String> {
    let lacking = lacking_keywords(ctx);
    let wanted = PAIR * usize::try_from(DISCOVER_OPTIONS).unwrap_or(0);
    let drawn: Vec<Keyword> = ctx.sink.rng.shuffle(&lacking).into_iter().take(wanted).collect();
    let mut options: Vec<String> = drawn
        .chunks(PAIR)
        .filter(|pair| pair.len() == PAIR)
        .map(pair_label)
        .collect();
    if options.is_empty() {
        options = drawn.iter().map(|keyword| keyword.kind().as_str().to_string()).collect();
    }
    if options.is_empty() {
        return vec![];
    }
    vec![options.join(OFFER_JOIN)]
}

fn resumes_before_5719() -> IndexMap<&'static str, Hook> {
    IndexMap::from([
        (
            GAIN,
            hook(|ctx| {
                let Some(keyword) = discovered_keyword(ctx) else {
                    return vec![];
                };
                vec![
                    grant_keyword(GrantKeywordArgs {
                        target: TargetSpec::SelfCard,
                        keyword,
                    }),
                    woozy_roll_before_5719(ctx),
                ]
            }),
        ),
        (
            GAIN_PAIR,
            hook(|ctx| {
                let Some(picked) = chosen_options(ctx).into_iter().next() else {
                    return vec![];
                };
                let keywords: Vec<Keyword> = picked.split(PAIR_JOIN).filter_map(keyword_named).collect();
                if keywords.is_empty() {
                    return vec![];
                }
                vec![
                    grant_keywords(GrantKeywordsArgs {
                        target: TargetSpec::SelfCard,
                        keywords,
                    }),
                    woozy_roll_before_5719(ctx),
                ]
            }),
        ),
    ])
}

/// R767000: the script before issue #5719, folded under by `KEPT_SCRIPTS`.
pub fn script_before_5719() -> CardScripts {
    let base = Script {
        cry: Some(hook(|_ctx| {
            vec![discover_keyword(DiscoverKeywordArgs {
                step: GAIN.to_string(),
                lacking_on: Some(TargetSpec::SelfCard),
                ..DiscoverKeywordArgs::default()
            })]
        })),
        resume: resumes_before_5719(),
        ..Script::default()
    };
    let radiant = Script {
        cry: Some(hook(|_ctx| {
            vec![for_each_card(ForEachCardArgs {
                cards: Arc::new(|ctx: &mut EffectContext<'_>| pair_offer_before_5719(ctx)),
                each: Arc::new(|offer: &str| {
                    choose_mode(ChooseModeArgs {
                        options: offer.split(OFFER_JOIN).map(str::to_string).collect(),
                        step: GAIN_PAIR.to_string(),
                        prompt: Some("Discover a pair of combat keywords".to_string()),
                        ..ChooseModeArgs::default()
                    })
                }),
            })]
        })),
        resume: resumes_before_5719(),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

/// R5719000: the amounts dealt to an offer's options, one each: the text's 1, 2 and 3.
const WOOZY_AMOUNTS: &[i32] = &[1, 2, 3];
const WOOZY_OPEN: &str = " (+";
const WOOZY_CLOSE: &str = " Woozy)";

const GAIN_PICKED: &str = "gainPicked";

fn option_label(names: &str, amount: i32) -> String {
    format!("{names}{WOOZY_OPEN}{amount}{WOOZY_CLOSE}")
}

/// An option's keyword names and its Woozy amount.
fn split_option(option: &str) -> Option<(&str, i32)> {
    let (names, amount) = option.strip_suffix(WOOZY_CLOSE)?.rsplit_once(WOOZY_OPEN)?;
    Some((names, amount.parse().ok()?))
}

/// R5719000: up to three options of `per_option` keywords it lacks (R5257001: with too few for one, one
/// keyword each), then a shuffle of 1, 2 and 3 dealt one to an option; with no option, no amounts drawn.
fn deal_offer(lacking: &[Keyword], per_option: usize, rng: &mut Rng) -> Vec<String> {
    let wanted = per_option * usize::try_from(DISCOVER_OPTIONS).unwrap_or(0);
    let drawn: Vec<Keyword> = rng.shuffle(lacking).into_iter().take(wanted).collect();
    let mut names: Vec<String> = drawn
        .chunks(per_option)
        .filter(|chunk| chunk.len() == per_option)
        .map(pair_label)
        .collect();
    if names.is_empty() {
        names = drawn.iter().map(|keyword| keyword.kind().as_str().to_string()).collect();
    }
    if names.is_empty() {
        return vec![];
    }
    let amounts = rng.shuffle(WOOZY_AMOUNTS);
    names
        .iter()
        .zip(amounts)
        .map(|(name, amount)| option_label(name, amount))
        .collect()
}

fn offer(ctx: &mut EffectContext<'_>, per_option: usize) -> Vec<String> {
    if ctx.live_self().is_none() {
        return vec![];
    }
    let lacking = lacking_keywords(ctx);
    let options = deal_offer(&lacking, per_option, ctx.sink.rng);
    if options.is_empty() {
        return vec![];
    }
    vec![options.join(OFFER_JOIN)]
}

fn resumes() -> IndexMap<&'static str, Hook> {
    IndexMap::from([(
        GAIN_PICKED,
        hook(|ctx| {
            let picked = chosen_options(ctx);
            let Some((names, amount)) = picked.first().and_then(|option| split_option(option)) else {
                return vec![];
            };
            let mut keywords: Vec<Keyword> = names.split(PAIR_JOIN).filter_map(keyword_named).collect();
            let grant = match keywords.len() {
                0 => return vec![],
                1 => grant_keyword(GrantKeywordArgs {
                    target: TargetSpec::SelfCard,
                    keyword: keywords.remove(0),
                }),
                _ => grant_keywords(GrantKeywordsArgs {
                    target: TargetSpec::SelfCard,
                    keywords,
                }),
            };
            vec![grant, gain_woozy(GainWoozyArgs { player: None, amount })]
        }),
    )])
}

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|_ctx| {
            vec![for_each_card(ForEachCardArgs {
                cards: Arc::new(|ctx: &mut EffectContext<'_>| offer(ctx, 1)),
                each: Arc::new(|offer: &str| {
                    choose_mode(ChooseModeArgs {
                        options: offer.split(OFFER_JOIN).map(str::to_string).collect(),
                        step: GAIN_PICKED.to_string(),
                        prompt: Some("Discover a combat keyword".to_string()),
                        ..ChooseModeArgs::default()
                    })
                }),
            })]
        })),
        resume: resumes(),
        ..Script::default()
    };
    let radiant = Script {
        cry: Some(hook(|_ctx| {
            vec![for_each_card(ForEachCardArgs {
                cards: Arc::new(|ctx: &mut EffectContext<'_>| offer(ctx, PAIR)),
                each: Arc::new(|offer: &str| {
                    choose_mode(ChooseModeArgs {
                        options: offer.split(OFFER_JOIN).map(str::to_string).collect(),
                        step: GAIN_PICKED.to_string(),
                        prompt: Some("Discover a pair of combat keywords".to_string()),
                        ..ChooseModeArgs::default()
                    })
                }),
            })]
        })),
        resume: resumes(),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::{deal_offer, split_option, ID, PAIR, PAIR_JOIN, WOOZY_AMOUNTS, WOOZY_LEAST, WOOZY_MOST};
    use jackioh_engine::effects::random_pool_keywords;
    use jackioh_engine::rng::Rng;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const WEAPONS: &str = "core-014"; // Jlockeed's Weapons: Rush and First Strike aura
    const FILLER: &str = "core-005"; // Stockpile

    fn played(radiant: bool, seed: &str, backrow: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "backrow": backrow, "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn catboy(s: &Scenario) -> CardInstance {
        must(
            active_units_of(s.state(), P1)
                .into_iter()
                .find(|unit| unit.def_id == ID)
                .cloned(),
            "the Old-Timer Catboy on p1's field",
        )
    }

    fn has(s: &Scenario, kind: KeywordKind) -> bool {
        s.stats(catboy(s)).keywords.iter().any(|keyword| keyword.kind() == kind)
    }

    fn woozy(s: &Scenario) -> Option<i32> {
        s.state().players.p1.woozy.map(|counter| counter.count)
    }

    fn woozy_rises(s: &Scenario) -> usize {
        s.events_of(GameEventType::CounterChanged)
            .iter()
            .filter(|event| matches!(event, GameEvent::CounterChanged { counter: CounterKind::Woozy, .. }))
            .count()
    }

    fn kind_named(name: &str) -> KeywordKind {
        must(
            random_pool_keywords()
                .into_iter()
                .map(|keyword| keyword.kind())
                .find(|kind| kind.as_str() == name),
            "a combat keyword of that name",
        )
    }

    fn kinds_of(names: &str) -> Vec<KeywordKind> {
        names.split(PAIR_JOIN).map(kind_named).collect()
    }

    fn open_kind(s: &Scenario) -> PromptKind {
        must(s.state().pending.as_ref(), "an open prompt").kind
    }

    /// Each option's answer, its label, its keyword names and its amount.
    fn offer(s: &Scenario) -> Vec<(String, String, String, i32)> {
        let pending = must(s.state().pending.as_ref(), "an open prompt");
        let labels: Vec<String> = pending.options.iter().map(|option| option.label.clone()).collect();
        s.prompt_modes()
            .into_iter()
            .zip(labels)
            .map(|(option, label)| {
                let (names, amount) = must(split_option(&option), "an option naming its Woozy");
                (option.clone(), label, names.to_string(), amount)
            })
            .collect()
    }

    fn sorted_amounts(offer: &[(String, String, String, i32)]) -> Vec<i32> {
        let mut amounts: Vec<i32> = offer.iter().map(|option| option.3).collect();
        amounts.sort_unstable();
        amounts
    }

    #[test]
    fn r767000_the_kept_script_rolls_the_woozy_after_the_pick() {
        crate::under_kept(ID, super::script_before_5719(), || {
            let mut s = played(false, "catboy-kept", json!([]));
            assert_eq!(open_kind(&s), PromptKind::Discover);
            let choice = must(s.prompt_modes().into_iter().next(), "an option");
            assert!(split_option(&choice).is_none(), "a bare keyword: {choice}");
            assert_eq!(woozy(&s), None, "no Woozy before the pick");
            s.answer(pick::mode(&choice));
            assert!(has(&s, kind_named(&choice)));
            assert!((WOOZY_LEAST..=WOOZY_MOST).contains(&must(woozy(&s), "a Woozy counter")));
            assert_eq!(woozy_rises(&s), 1);

            let mut s = played(true, "catboy-kept-radiant", json!([]));
            assert_eq!(open_kind(&s), PromptKind::Mode);
            let choice = must(s.prompt_modes().into_iter().next(), "an option");
            let pair = kinds_of(&choice);
            assert_eq!(pair.len(), PAIR);
            s.answer(pick::mode(&choice));
            assert!(pair.iter().all(|kind| has(&s, *kind)));
            assert!((WOOZY_LEAST..=WOOZY_MOST).contains(&must(woozy(&s), "a Woozy counter")));
            assert_eq!(woozy_rises(&s), 1);
        });
    }

    mod base {
        use super::*;

        #[test]
        fn r5719000_the_offer_deals_1_2_and_3_woozy_one_to_each_option() {
            for seed in 0..8 {
                let s = played(false, &format!("catboy-deal-{seed}"), json!([]));
                assert_eq!(open_kind(&s), PromptKind::Mode);
                let offer = offer(&s);
                assert_eq!(offer.len(), 3);
                for (option, label, names, amount) in &offer {
                    assert_eq!(option, label, "the option is its label");
                    assert_eq!(*label, format!("{names} (+{amount} Woozy)"));
                    assert_eq!(kinds_of(names).len(), 1, "{option} is one combat keyword (R21)");
                }
                assert_eq!(sorted_amounts(&offer), WOOZY_AMOUNTS.to_vec());
                assert_eq!(woozy(&s), None, "no Woozy before the pick");
            }
        }

        #[test]
        fn r5719000_each_pick_raises_the_woozy_counter_by_its_amount_in_one_change() {
            for seed in 0..4 {
                for at in 0..3 {
                    let mut s = played(false, &format!("catboy-pick-{seed}"), json!([]));
                    let (option, _, names, amount) = offer(&s).swap_remove(at);
                    s.answer(pick::mode(&option));
                    assert!(has(&s, kind_named(&names)), "it gained {names}");
                    assert_eq!(woozy(&s), Some(amount), "{option}");
                    assert_eq!(woozy_rises(&s), 1, "one change for the one pick");
                }
            }
        }

        #[test]
        fn r5719000_the_amounts_are_dealt_by_the_match_rng_not_fixed_to_a_keyword() {
            let mut amounts_of: Vec<(String, Vec<i32>)> = Vec::new();
            for seed in 0..24 {
                let seed = format!("catboy-rng-{seed}");
                let first = offer(&played(false, &seed, json!([])));
                assert_eq!(first, offer(&played(false, &seed, json!([]))), "a replay deals the same");
                for (_, _, names, amount) in first {
                    match amounts_of.iter_mut().find(|(name, _)| *name == names) {
                        Some((_, seen)) if !seen.contains(&amount) => seen.push(amount),
                        Some(_) => {}
                        None => amounts_of.push((names, vec![amount])),
                    }
                }
            }
            assert!(
                amounts_of.iter().any(|(_, seen)| seen.len() > 1),
                "some keyword comes with different amounts: {amounts_of:?}"
            );
        }

        #[test]
        fn r5719000_only_the_chooser_reads_the_offer() {
            let s = played(false, "catboy-hidden", json!([]));
            assert!(must(serde_json::to_string(&s.view(P1)).ok(), "p1's view").contains(" Woozy)"));
            assert!(!must(serde_json::to_string(&s.view(P2)).ok(), "p2's view").contains(" Woozy)"));
        }

        #[test]
        fn r5257001_the_offer_leaves_out_what_it_has() {
            for seed in 0..8 {
                let s = played(false, &format!("catboy-lacks-{seed}"), json!([WEAPONS]));
                for (option, _, names, _) in nonempty(offer(&s), "the keywords offered") {
                    let kind = kind_named(&names);
                    assert!(kind != KeywordKind::Rush && kind != KeywordKind::FirstStrike, "{option}");
                }
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5719000_the_pairs_deal_1_2_and_3_woozy_and_a_pick_grants_the_pair_together() {
            for seed in 0..8 {
                let seed = format!("catboy-radiant-{seed}");
                let s = played(true, &seed, json!([]));
                assert_eq!(open_kind(&s), PromptKind::Mode);
                let offer = offer(&s);
                assert_eq!(offer.len(), 3);
                assert_eq!(sorted_amounts(&offer), WOOZY_AMOUNTS.to_vec());
                for (at, (option, label, names, amount)) in offer.into_iter().enumerate() {
                    assert_eq!(option, label);
                    let pair = kinds_of(&names);
                    assert_eq!(pair.len(), PAIR);
                    assert_ne!(pair[0], pair[1], "two different keywords");
                    let mut s = played(true, &seed, json!([]));
                    assert_eq!(s.prompt_modes()[at], option);
                    s.answer(pick::mode(&option));
                    for kind in pair {
                        assert!(has(&s, kind), "it gained {kind:?}");
                    }
                    assert_eq!(woozy(&s), Some(amount), "{option}");
                    assert_eq!(woozy_rises(&s), 1, "one change for the one pair");
                }
            }
        }

        #[test]
        fn r5257001_the_pairs_hold_six_different_keywords_it_lacks() {
            for seed in 0..8 {
                let s = played(true, &format!("catboy-pairs-{seed}"), json!([WEAPONS]));
                let mut kinds: Vec<KeywordKind> = Vec::new();
                for (option, _, names, _) in nonempty(offer(&s), "the pairs offered") {
                    for kind in kinds_of(&names) {
                        assert!(kind != KeywordKind::Rush && kind != KeywordKind::FirstStrike, "{option}");
                        assert!(!kinds.contains(&kind), "{kind:?} is offered once");
                        kinds.push(kind);
                    }
                }
                assert_eq!(kinds.len(), PAIR * 3);
            }
        }
    }

    /// A field cannot leave fewer than three combat keywords lacking, so the short offers are dealt directly.
    mod dealing {
        use super::*;

        fn amounts(options: &[String]) -> Vec<i32> {
            options
                .iter()
                .map(|option| must(split_option(option), "an option naming its Woozy").1)
                .collect()
        }

        fn distinct_and_dealt(amounts: &[i32]) {
            for (at, amount) in amounts.iter().enumerate() {
                assert!(WOOZY_AMOUNTS.contains(amount), "{amount}");
                assert!(!amounts[..at].contains(amount), "{amounts:?} differ");
            }
        }

        #[test]
        fn r5719000_with_fewer_than_three_keywords_left_the_amounts_still_differ() {
            let pool = random_pool_keywords();
            for seed in 0..16 {
                let mut rng = Rng::new(&format!("catboy-few-{seed}"), 0);
                for (lacking, per_option, options, per) in
                    [(2, 1, 2, 1), (1, 1, 1, 1), (3, 2, 1, 2), (5, 2, 2, 2), (1, 2, 1, 1)]
                {
                    let offer = deal_offer(&pool[..lacking], per_option, &mut rng);
                    assert_eq!(offer.len(), options, "{lacking} lacking, {per_option} each: {offer:?}");
                    for option in &offer {
                        let names = must(split_option(option), "an option naming its Woozy").0;
                        assert_eq!(kinds_of(names).len(), per, "{option}");
                    }
                    distinct_and_dealt(&amounts(&offer));
                }
            }
        }

        #[test]
        fn r5719000_with_nothing_to_offer_there_is_no_pick_and_no_woozy() {
            let mut rng = Rng::new("catboy-none", 0);
            assert!(deal_offer(&[], 1, &mut rng).is_empty());
            assert!(deal_offer(&[], PAIR, &mut rng).is_empty());
            assert_eq!(rng, Rng::new("catboy-none", 0), "no amounts drawn");
        }
    }
}
