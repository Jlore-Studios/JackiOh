//! Stinkyscape #57 Flak mk4 (SPEC §8.10 row 57; R7203003, R767000, R2521001, R4665004, R4285001, R1086,
//! R1751000, R1852001, R1852000, R2521000, R77, R102, R1862001). "Each enemy Unit" is every enemy Unit and no
//! hero (#2657), one hit each before one state check (`damage_all`, R59); "twice" is two such rounds, the
//! second after the first's check, so a Unit the first destroyed is not hit again. Each hit is its own roll,
//! made just before it lands (R2521001). Lucky is the card's Lucky plus its controller's Luck, as S #145
//! reads it (R1438, R987). Once a turn (R384), the Radiant face's Activate 2 twice since #7203, when it lost
//! its Lucky 1 (R7203003). Both ends are declared (R386), read through `param`. Death fuses a copy of its
//! base version (R2521000). `script_v0_6_12c` keeps the older odds (R4665004, R767000).

use jackioh_engine::effects::{DamageOdds, after_state_check, damage_all};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-057";

/// Once a turn, the Radiant face's Activate 2 twice since #7203 (R1857003, R7203003).
const BASE_USES: i32 = 1;
const RADIANT_USES: i32 = 2;

const ROUNDS: i32 = 2;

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

fn flak(uses: i32, heroes: bool, weights: [i32; 3]) -> ActivationDecl {
    ActivationDecl {
        id: "flak".into(),
        label: if heroes {
            "Deal random damage to each enemy, twice".into()
        } else {
            "Deal random damage to each enemy Unit, twice".into()
        },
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
            rounds(least, most, lucky, ROUNDS, heroes, weights)
        }),
    }
}

fn scripts(heroes: bool, weights: [i32; 3]) -> CardScripts {
    scripts_using(BASE_USES, heroes, weights)
}

fn scripts_using(radiant_uses: i32, heroes: bool, weights: [i32; 3]) -> CardScripts {
    let face = |uses| Script {
        activations: vec![flak(uses, heroes, weights)],
        ..Script::default()
    };
    // The range and any Lucky are catalog data; the Radiant face's uses are here.
    CardScripts {
        base: face(BASE_USES),
        radiant: face(radiant_uses),
    }
}

pub fn script() -> CardScripts {
    scripts_using(RADIANT_USES, false, ODDS)
}

/// R767000: before #7203 the Radiant face activated once a turn, as the base does.
pub fn script_before_7203() -> CardScripts {
    scripts(false, ODDS)
}

/// R767000, R4665004: through v0.6.12c the odds were 60/30/10.
pub fn script_v0_6_12c() -> CardScripts {
    scripts(false, ODDS_V0_6_12C)
}

/// R767000: through v0.5.9f the rolls hit the enemy hero too, after each Unit.
pub fn script_v0_5_9f() -> CardScripts {
    scripts(true, ODDS_V0_6_12C)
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

fn flak_v0_5_11() -> ActivationDecl {
    ActivationDecl {
        id: "flak".into(),
        label: "Deal damage to all enemies, twice".into(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets: vec![],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(|ctx| rounds_v0_5_11(param(&*ctx, "damage"), ROUNDS)),
    }
}

/// R767000: through v0.5.11 the Activate dealt its declared `damage` to all enemies, no roll, no Lucky.
pub fn script_v0_5_11() -> CardScripts {
    let base = Script {
        activations: vec![flak_v0_5_11()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stinkyscape_family as fam;

    const SEEDS: usize = 80;

    mod base {
        use super::*;

        #[test]
        fn r767000_r4665004_the_script_kept_for_v0_6_12c_rolls_60_30_10() {
            fam::flak_kept_v12(ID, "s057", ROUNDS, SEEDS, 0, script_v0_6_12c);
        }

        #[test]
        fn r767000_the_script_kept_for_v0_5_9f_hits_the_enemy_hero_too() {
            fam::flak_kept_v9(ID, "s005-kept-9e", ROUNDS, script_v0_5_9f);
        }

        #[test]
        fn r767000_the_script_kept_for_v0_5_11_deals_its_declared_damage_and_rolls_nothing() {
            fam::flak_kept_v11(ID, "s057-kept", ROUNDS, script_v0_5_11);
        }

        #[test]
        fn r1862001_r2521001_each_round_each_enemy_unit_takes_its_own_1_to_3_and_the_hero_none() {
            let seen = fam::flak_over_the_seeds(ID, "s057", false, fam::FLAK_BASE_RANGE, 0, ROUNDS, SEEDS);
            let counts = &seen.counts;
            assert!(seen.differed, "two enemies can take different amounts");
            assert!(seen.rerolled, "the second round rolls anew");
            let (lo, hi) = fam::FLAK_BASE_RANGE;
            let [one, two, three] = [lo, lo + 1, hi].map(|amount| counts.get(&amount).copied().unwrap_or(0));
            assert_eq!(
                one + two + three,
                counts.values().sum::<usize>(),
                "1 to 3 only: {counts:?}"
            );
            assert!(one > two && two > three && three > 0, "60/33/7: {counts:?}");
        }

        #[test]
        fn r1862001_a_unit_one_round_destroys_is_not_hit_by_the_next() {
            fam::flak_kill_skips_destroyed(ID, "s057");
        }

        #[test]
        fn r2521001_r1438_given_lucky_rolls_each_hit_again_keeping_the_higher() {
            fam::flak_lucky_again(ID, "s057", fam::FLAK_BASE_RANGE, SEEDS, 0, ROUNDS);
        }

        #[test]
        fn r384_once_a_turn_a_second_use_refused() {
            fam::flak_once_a_turn(ID, "s057", fam::FLAK_BASE_RANGE, 0, ROUNDS);
        }

        #[test]
        fn r1086_r1852001_an_equipped_host_takes_the_activate_and_is_no_starship_piece() {
            fam::flak_equip_takes_activate(ID, "s057", fam::FLAK_BASE_RANGE, 0, ROUNDS);
        }

        #[test]
        fn r386_r2521001_an_upgrade_of_most_rolls_past_the_third_at_the_thirds_weight() {
            fam::flak_upgrade_most(ID, "s057", fam::FLAK_BASE_RANGE, SEEDS, 0, ROUNDS);
        }

        #[test]
        fn r386_r2521001_an_upgrade_of_least_lifts_the_low_end() {
            fam::flak_upgrade_least(ID, "s057", fam::FLAK_BASE_RANGE, 0, ROUNDS);
        }

        #[test]
        fn r2521001_a_lift_of_least_past_most_rolls_between_the_two() {
            fam::flak_roll_between(ID, "s057", fam::FLAK_BASE_RANGE, SEEDS, 0, ROUNDS);
        }
    }

    mod radiant {
        use super::*;

        /// R7203003: the Radiant face prints no Lucky since #7203, so each hit is one roll.
        const LUCKY: i32 = 0;

        #[test]
        fn r1862001_r7203003_each_enemy_unit_rolls_1_to_3_once_at_the_printed_odds() {
            let seen =
                fam::flak_over_the_seeds(ID, "s057", true, fam::FLAK_RADIANT_RANGE, LUCKY, ROUNDS, SEEDS);
            let counts = &seen.counts;
            assert!(seen.differed, "two enemies can take different amounts");
            let (lo, hi) = fam::FLAK_RADIANT_RANGE;
            let [one, two, three] = [lo, lo + 1, hi].map(|amount| counts.get(&amount).copied().unwrap_or(0));
            assert_eq!(
                one + two + three,
                counts.values().sum::<usize>(),
                "1 to 3 only: {counts:?}"
            );
            assert!(one > two && two > three && three > 0, "60/33/7: {counts:?}");
        }

        #[test]
        fn r1857003_r7203003_two_uses_a_turn_and_the_third_refused() {
            fam::flak_uses_limit(ID, "s057", fam::FLAK_RADIANT_RANGE, LUCKY, RADIANT_USES, ROUNDS);
        }

        #[test]
        fn r767000_the_script_kept_before_issue_7203_activates_once_a_turn() {
            crate::under_kept(ID, script_before_7203(), || {
                let mut s = fam::flak_on(ID, "s057-kept-7203", true, json!({}));
                fam::flak_fire(&mut s, ID, fam::FLAK_RADIANT_RANGE, LUCKY, ROUNDS);
                s.expect_refused_with(|s| s.activate(ID, json!({})), "already been used");
            });
        }
    }
}
