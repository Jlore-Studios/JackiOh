//! §17.5, R8354002: the rating model, monotone in each feature and clamped into its tier's band.

use super::rate::rate_lab;
use super::*;
use crate::config::{HARD_LAB, LabProfile, LabTarget, MEDIUM_LAB};

fn middling() -> RatingFeatures {
    RatingFeatures {
        solution_actions: 6,
        tree_states: 2_000,
        distractors: 2,
        order_share_percent: 50,
        solutions: 1,
    }
}

/// A feature's name, how to step it up, and whether the rating should rise (or else fall) with it.
type Step = (&'static str, fn(&mut RatingFeatures), bool);

/// Each feature stepped up alone.
fn steps() -> Vec<Step> {
    vec![
        ("solution actions", |f| f.solution_actions += 1, true),
        ("tree states", |f| f.tree_states *= 2, true),
        ("distractors", |f| f.distractors += 1, true),
        ("order share", |f| f.order_share_percent += 10, false),
        ("solutions", |f| f.solutions += 1, false),
    ]
}

#[test]
fn r8354002_rating_is_monotone_in_each_feature() {
    for tier in [Tier::Easy, Tier::Medium, Tier::Hard] {
        for (name, step, rises) in steps() {
            let mut features = middling();
            let mut last = rate(&features, tier);
            for _ in 0..10 {
                step(&mut features);
                let now = rate(&features, tier);
                if rises {
                    assert!(
                        now >= last,
                        "{tier:?}: {name} up lowered the rating {last} to {now}"
                    );
                } else {
                    assert!(
                        now <= last,
                        "{tier:?}: {name} up raised the rating {last} to {now}"
                    );
                }
                last = now;
            }
        }
        // Away from the band's edges each feature moves the rating at all.
        let base = rate(&middling(), tier);
        for (name, step, _) in steps() {
            let mut features = middling();
            step(&mut features);
            assert_ne!(
                rate(&features, tier),
                base,
                "{tier:?}: {name} does not move the rating"
            );
        }
    }
}

#[test]
fn r8354002_rating_is_clamped_to_its_band() {
    let easiest = RatingFeatures {
        solution_actions: 0,
        tree_states: 0,
        distractors: 0,
        order_share_percent: 100,
        solutions: 5,
    };
    let hardest = RatingFeatures {
        solution_actions: 200,
        tree_states: u64::MAX,
        distractors: 50,
        order_share_percent: 0,
        solutions: 1,
    };
    for tier in [Tier::Easy, Tier::Medium, Tier::Hard, Tier::HallOfFame] {
        let (low, high) = band(tier);
        assert_eq!(rate(&easiest, tier), low, "{tier:?}");
        assert_eq!(rate(&hardest, tier), high, "{tier:?}");
        let middle = rate(&middling(), tier);
        assert!((low..=high).contains(&middle), "{tier:?}: {middle}");
    }
    assert_eq!(band(Tier::Easy), crate::config::PUZZLE_BAND_EASY);
    assert_eq!(band(Tier::Medium), crate::config::PUZZLE_BAND_MEDIUM);
    assert_eq!(band(Tier::Hard), crate::config::PUZZLE_BAND_HARD);
    assert_eq!(band(Tier::HallOfFame), crate::config::PUZZLE_BAND_EXTREME);
}

fn least(target: &LabTarget) -> LabAnswer {
    LabAnswer {
        moves: target.moves as u32,
        quiet: target.quiet as u32,
        rarity: target.rarity,
        links: target.links as u32,
        drawn: 0,
        positions: 1,
    }
}

/// A part of a lab answer, and how to step it up.
type LabStep = (&'static str, fn(&mut LabAnswer));

#[test]
fn r9689000_a_lab_puzzle_rates_by_what_its_answer_has_past_the_least() {
    let steps: [LabStep; 4] = [
        ("moves", |a| a.moves += 1),
        ("quiet moves", |a| a.quiet += 1),
        ("rarity", |a| a.rarity += 1),
        ("Deaths", |a| a.links += 1),
    ];
    for (
        tier,
        LabProfile {
            target, clear_all, ..
        },
    ) in [(Tier::Medium, &MEDIUM_LAB), (Tier::Hard, &HARD_LAB)]
    {
        for target in [target, clear_all] {
            let (low, high) = band(tier);
            assert_eq!(rate_lab(&least(target), target, tier), low);
            for (name, step) in steps {
                let mut answer = least(target);
                step(&mut answer);
                assert!(
                    rate_lab(&answer, target, tier) > low,
                    "{tier:?}: {name} does not raise the rating"
                );
            }
            let mut longest = least(target);
            longest.moves += 100;
            assert_eq!(rate_lab(&longest, target, tier), high);
        }
    }
}
