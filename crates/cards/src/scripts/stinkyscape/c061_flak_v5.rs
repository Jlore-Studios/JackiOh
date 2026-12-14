//! Stinkyscape #61 Flak mk5 (SPEC §8.10 row 61; R7203003, R767000, R2521001, R4665004, R4285001, R1086,
//! R1751000, R1852001, R1852000, R2521000, R77, R102, R1862001). "Each enemy Unit" is every enemy Unit and no
//! hero (#2657), one hit each before one state check (`damage_all`, R59); "two times" (three before #5691,
//! R5691006) is that many rounds, each after the last one's check. Each hit is its own roll, made just before
//! it lands (R2521001). Lucky is the card's Lucky plus its controller's Luck, as S #145 reads it (R1438,
//! R987). Once a turn (R384); the Radiant face's Activate 2 is two uses a turn (three before #7203;
//! R1857003), and it fires three rounds again since #5700 (R5700003). Both ends are declared (R386), read
//! through `param`. Death fuses the base version. `script_v0_6_12c` keeps the older odds (R4665004, R767000).

use jackioh_engine::effects::{DamageOdds, after_state_check, damage_all};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-061";

/// "Two times" since issue #5691 (R5691006), Radiant three (R5700003).
const ROUNDS: i32 = 2;
const RADIANT_ROUNDS: i32 = 3;
/// "Three times", before issue #5691.
const ROUNDS_BEFORE_5691: i32 = 3;

/// Once a turn, the Radiant face's Activate 2 twice since #7203 (R1857003, R7203003).
const BASE_USES: i32 = 1;
const RADIANT_USES: i32 = 2;
/// The Radiant face's Activate 3, before #7203.
const RADIANT_USES_BEFORE_7203: i32 = 3;

/// R2521001, R4665004: "60%, 33%, 7%, lowest first".
const ODDS: [i32; 3] = [60, 33, 7];
/// R767000, R4665004: the odds through v0.6.12c.
const ODDS_V0_6_12C: [i32; 3] = [60, 30, 10];

/// R2521001: `weights` over `least..=most`, the low end first; a value past the third is weighted as
/// the third, and a Nerf that crossed the ends rolls between them.
fn odds(least: i32, most: i32, weights: [i32; 3]) -> Vec<DamageOdds> {
    let (lo, hi) = if least <= most { (least, most) } else { (most, least) };
    (lo..=hi)
        .enumerate()
        .map(|(at, amount)| DamageOdds {
            amount,
            weight: weights[at.min(weights.len() - 1)],
        })
        .collect()
}

/// R1862001, R2521001: `left` rounds, each after the last one's check, every target rolling its own,
/// `lucky` more kept at the highest. `heroes`: the enemy hero too, as `script_v0_5_9f` runs it.
fn rounds(least: i32, most: i32, lucky: i32, left: i32, heroes: bool, weights: [i32; 3]) -> Vec<Effect> {
    let mut round = vec![damage_all(json_as(json!({
        "amount": least.min(most),
        "odds": odds(least, most, weights),
        "lucky": lucky,
        "side": "enemy",
        "heroes": heroes,
    })))];
    if left > 1 {
        round.push(after_state_check(move |_ctx| {
            rounds(least, most, lucky, left - 1, heroes, weights)
        }));
    }
    round
}

/// The Activate, `times` rounds.
fn flak(uses: i32, heroes: bool, weights: [i32; 3], times: i32) -> ActivationDecl {
    let enemies = if heroes { "each enemy" } else { "each enemy Unit" };
    let times_label = if times == ROUNDS { "two times" } else { "three times" };
    ActivationDecl {
        id: "flak".into(),
        label: format!("Deal random damage to {enemies}, {times_label}"),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me))
                + luck_of(&*ctx.state, ctx.controller);
            let (least, most) = (param(&*ctx, "least"), param(&*ctx, "most"));
            rounds(least, most, lucky, times, heroes, weights)
        }),
    }
}

fn scripts(heroes: bool, weights: [i32; 3], times: i32, radiant_times: i32) -> CardScripts {
    scripts_using(RADIANT_USES_BEFORE_7203, heroes, weights, times, radiant_times)
}

fn scripts_using(
    radiant_uses: i32,
    heroes: bool,
    weights: [i32; 3],
    times: i32,
    radiant_times: i32,
) -> CardScripts {
    let base = Script {
        activations: vec![flak(BASE_USES, heroes, weights, times)],
        ..Script::default()
    };
    // Its range and Lucky are catalog data; the Radiant face's uses are here.
    let radiant = Script {
        activations: vec![flak(radiant_uses, heroes, weights, radiant_times)],
        ..Script::default()
    };
    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    scripts_using(RADIANT_USES, false, ODDS, ROUNDS, RADIANT_ROUNDS)
}

/// R767000: before #7203 the Radiant face's Activate 3.
pub fn script_before_7203() -> CardScripts {
    scripts(false, ODDS, ROUNDS, RADIANT_ROUNDS)
}

pub fn script_before_5700() -> CardScripts {
    scripts(false, ODDS, ROUNDS, ROUNDS)
}

/// R767000: before #5691.
pub fn script_before_5691() -> CardScripts {
    scripts(false, ODDS, ROUNDS_BEFORE_5691, ROUNDS_BEFORE_5691)
}

/// R767000, R4665004: through v0.6.12c the odds were 60/30/10.
pub fn script_v0_6_12c() -> CardScripts {
    scripts(false, ODDS_V0_6_12C, ROUNDS_BEFORE_5691, ROUNDS_BEFORE_5691)
}

/// R767000: through v0.5.9f the rolls hit the enemy hero too, after each Unit.
pub fn script_v0_5_9f() -> CardScripts {
    scripts(true, ODDS_V0_6_12C, ROUNDS_BEFORE_5691, ROUNDS_BEFORE_5691)
}

/// R767000: `left` rounds of `amount` damage to all enemies, each after the last one's check.
fn rounds_v0_5_11(amount: i32, left: i32) -> Vec<Effect> {
    let mut round = vec![damage_all(json_as(
        json!({ "amount": amount, "side": "enemy", "heroes": true }),
    ))];
    if left > 1 {
        round.push(after_state_check(move |_ctx| rounds_v0_5_11(amount, left - 1)));
    }
    round
}

fn flak_v0_5_11(uses: i32) -> ActivationDecl {
    ActivationDecl {
        id: "flak".into(),
        label: "Deal damage to all enemies, three times".into(),
        uses: ActivationUses::Count(uses),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(|ctx| rounds_v0_5_11(param(&*ctx, "damage"), ROUNDS_BEFORE_5691)),
    }
}

/// R767000: through v0.5.11 the Activate dealt its declared `damage` to all enemies, no roll, no Lucky.
pub fn script_v0_5_11() -> CardScripts {
    let base = Script {
        activations: vec![flak_v0_5_11(BASE_USES)],
        ..Script::default()
    };
    let radiant = Script {
        activations: vec![flak_v0_5_11(RADIANT_USES_BEFORE_7203)],
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stinkyscape_family as fam;

    const SEEDS: usize = 60;
    /// R7203003: the faces' printed Lucky since issue #7203 (2 and 4 since #5691, R5691006), catalog data.
    const BASE_LUCKY: i32 = 1;
    const RADIANT_LUCKY: i32 = 1;

    #[test]
    fn r5691006_r7203003_both_faces_print_lucky_1() {
        let def = crate::card_def(ID);
        let lucky = |face: &CardFace| {
            face.keywords
                .iter()
                .find_map(|keyword| match keyword {
                    Keyword::Lucky { n } => Some(*n),
                    _ => None,
                })
                .unwrap_or_default()
        };
        assert_eq!((lucky(&def.base), lucky(&def.radiant)), (BASE_LUCKY, RADIANT_LUCKY));
    }

    mod base {
        use super::*;

        #[test]
        fn r767000_r4665004_the_script_kept_for_v0_6_12c_rolls_60_30_10() {
            fam::flak_kept_v12(ID, "s061", ROUNDS_BEFORE_5691, SEEDS, BASE_LUCKY, script_v0_6_12c);
        }

        #[test]
        fn r767000_the_script_kept_for_v0_5_9f_hits_the_enemy_hero_too() {
            fam::flak_kept_v9(ID, "s006-kept-9e", ROUNDS_BEFORE_5691, script_v0_5_9f);
        }

        #[test]
        fn r767000_the_script_kept_for_v0_5_11_deals_its_declared_damage_and_rolls_nothing() {
            fam::flak_kept_v11(ID, "s061-kept", ROUNDS_BEFORE_5691, script_v0_5_11);
        }

        #[test]
        fn r5691006_the_script_kept_before_issue_5691_fires_three_rounds() {
            crate::under_kept(ID, script_before_5691(), || {
                let mut s = fam::flak_on(ID, "s061-kept-5691", false, fam::flak_walls());
                fam::flak_fire(&mut s, ID, fam::FLAK_BASE_RANGE, BASE_LUCKY, ROUNDS_BEFORE_5691);
            });
        }

        #[test]
        fn r1862001_r2521001_r5691006_each_of_two_rounds_each_enemy_unit_takes_its_own_1_to_3_and_the_hero_none() {
            assert_eq!(ROUNDS, 2);
            let seen = fam::flak_over_the_seeds(ID, "s061", false, fam::FLAK_BASE_RANGE, BASE_LUCKY, ROUNDS, SEEDS);
            let counts = &seen.counts;
            assert!(seen.differed, "two enemies can take different amounts");
            assert!(seen.rerolled, "a later round rolls anew");
            let (lo, hi) = fam::FLAK_BASE_RANGE;
            let [one, two, three] = [lo, lo + 1, hi].map(|amount| counts.get(&amount).copied().unwrap_or(0));
            assert_eq!(
                one + two + three,
                counts.values().sum::<usize>(),
                "1 to 3 only: {counts:?}"
            );
            // The best of two: 1 at 36%, 2 at 50%, 3 at 14%.
            assert!(two > one && two > three && one > 0 && three > 0, "{counts:?}");
        }

        #[test]
        fn r1862001_a_unit_one_round_destroys_is_not_hit_by_the_next() {
            fam::flak_kill_skips_destroyed(ID, "s061");
        }

        #[test]
        fn r2521001_r1438_given_lucky_rolls_each_hit_again_keeping_the_higher() {
            fam::flak_lucky_again(ID, "s061", fam::FLAK_BASE_RANGE, SEEDS, BASE_LUCKY, ROUNDS);
        }

        #[test]
        fn r384_once_a_turn_a_second_use_refused() {
            fam::flak_once_a_turn(ID, "s061", fam::FLAK_BASE_RANGE, BASE_LUCKY, ROUNDS);
        }

        #[test]
        fn r1086_r1852001_an_equipped_host_takes_the_activate_and_is_no_starship_piece() {
            fam::flak_equip_takes_activate(ID, "s061", fam::FLAK_BASE_RANGE, BASE_LUCKY, ROUNDS);
        }

        #[test]
        fn r386_r2521001_an_upgrade_of_most_rolls_past_the_third_at_the_thirds_weight() {
            fam::flak_upgrade_most(ID, "s061", fam::FLAK_BASE_RANGE, SEEDS, BASE_LUCKY, ROUNDS);
        }

        #[test]
        fn r386_r2521001_an_upgrade_of_least_lifts_the_low_end() {
            fam::flak_upgrade_least(ID, "s061", fam::FLAK_BASE_RANGE, BASE_LUCKY, ROUNDS);
        }

        #[test]
        fn r2521001_a_lift_of_least_past_most_rolls_between_the_two() {
            fam::flak_roll_between(ID, "s061", fam::FLAK_BASE_RANGE, SEEDS, BASE_LUCKY, ROUNDS);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1862001_r2521001_r7203003_each_round_each_enemy_rolls_1_to_3_twice_keeping_the_higher() {
            let seen =
                fam::flak_over_the_seeds(ID, "s061", true, fam::FLAK_RADIANT_RANGE, RADIANT_LUCKY, RADIANT_ROUNDS, SEEDS);
            let counts = &seen.counts;
            assert!(seen.differed, "two enemies can take different amounts");
            assert!(seen.rerolled, "a later round rolls anew");
            let total: usize = counts.values().sum();
            let (lo, hi) = fam::FLAK_RADIANT_RANGE;
            assert!(
                counts.keys().all(|amount| (lo..=hi).contains(amount)),
                "{counts:?}"
            );
            assert!((lo..=hi).all(|amount| counts.contains_key(&amount)), "{counts:?}");
            // A 1 needs both rolls to be 1s (36%).
            let low = counts.get(&lo).copied().unwrap_or(0);
            assert!(2 * low < total, "{counts:?}");
        }

        #[test]
        fn r2521001_a_radiant_first_hit_is_the_highest_of_its_rolls() {
            for seed in 0..SEEDS {
                let mut s = fam::flak_on(ID, &format!("s061-radiant-best-{seed}"), true, fam::flak_walls());
                let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
                let best = (0..=RADIANT_LUCKY)
                    .map(|_| fam::flak_printed_roll(&mut rng, fam::FLAK_RADIANT_RANGE))
                    .max();
                let got = fam::flak_fire(&mut s, ID, fam::FLAK_RADIANT_RANGE, RADIANT_LUCKY, RADIANT_ROUNDS);
                assert_eq!(Some(got[0].1), best);
            }
        }

        #[test]
        fn r5700003_it_fires_three_rounds_and_the_script_kept_before_issue_5700_two() {
            let mut s = fam::flak_on(ID, "s061-radiant-5700", true, fam::flak_walls());
            let got = fam::flak_fire(&mut s, ID, fam::FLAK_RADIANT_RANGE, RADIANT_LUCKY, 3);
            assert_eq!(got.len(), 3 * 2);
            crate::under_kept(ID, script_before_5700(), || {
                let mut s = fam::flak_on(ID, "s061-radiant-kept-5700", true, fam::flak_walls());
                let got = fam::flak_fire(&mut s, ID, fam::FLAK_RADIANT_RANGE, RADIANT_LUCKY, 2);
                assert_eq!(got.len(), 2 * 2);
            });
        }

        #[test]
        fn r1857003_r7203003_two_uses_a_turn_and_the_third_refused() {
            fam::flak_uses_limit(ID, "s061", fam::FLAK_RADIANT_RANGE, RADIANT_LUCKY, RADIANT_USES, RADIANT_ROUNDS);
        }

        #[test]
        fn r767000_the_script_kept_before_issue_7203_takes_three_uses_a_turn() {
            crate::under_kept(ID, script_before_7203(), || {
                fam::flak_uses_limit(
                    ID,
                    "s061-kept-7203",
                    fam::FLAK_RADIANT_RANGE,
                    RADIANT_LUCKY,
                    RADIANT_USES_BEFORE_7203,
                    RADIANT_ROUNDS,
                );
            });
        }
    }
}
