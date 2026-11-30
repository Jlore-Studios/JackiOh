//! Stinkyscape #61 Flak mk5 (SPEC §8.10 row 61; R2521001, R4665004). Unit 0/4 → 0/8, Weapon, cost 4, Legendary.
//!   Base:    "Starship Piece
//!            Activate: Deal a random {least} to {most} damage to each enemy Unit, three times." — 1 to 3
//!   Radiant: "Starship Piece, Lucky 1
//!            Activate 3: Deal a random {least} to {most} damage to each enemy Unit, three times."
//!            — 1 to 3, the base range since issue #4292 (2 to 4 before)
//!
//! Starship Piece is a catalog keyword the engine plays, and Equip was one through v0.6.7k (R4285001): Equipped onto one of your Units it
//! fuses into it (R1086), which then takes the Activate (R1751000) and is a piece only if it was one
//! (R1852001); played alone, its death fuses its base version into its owner's Dormant Starship
//! (R1852000, R2521000).
//! "each enemy Unit" is every enemy Unit and no hero (#2657), one hit each before one state check
//! (`damage_all`, R59), and "three times" is three such rounds, each after the last one's check, so a
//! Unit a round destroyed is not hit again. Each hit of each round is its own roll, made just before it
//! lands (R2521001). Lucky is the card's Lucky now plus its controller's Luck, as S #145 Fortify Flesh
//! reads it (R1438, R987). Once a turn (R384); the Radiant face's Activate 3 is three uses a turn
//! (R1751000, R1857003). Both ends are declared numbers (R386), read through `param`.
//! Issue #4665 made the top roll rarer: 60%, 33% and 7% (`ODDS`), 60%, 30% and 10% before, which
//! `script_v0_6_12c` keeps (R4665004, R767000).

use jackioh_engine::effects::{DamageOdds, after_state_check, damage_all};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-061";

/// "three times".
const ROUNDS: i32 = 3;

/// "Activate" is once a turn, the Radiant face's "Activate 3" three times (R1857003).
const BASE_USES: i32 = 1;
const RADIANT_USES: i32 = 3;

/// R2521001, R4665004: "60%, 33%, 7%, lowest first" since issue #4665.
const ODDS: [i32; 3] = [60, 33, 7];
/// R767000, R4665004: "60%, 30%, 10%", the odds through v0.6.12c.
const ODDS_V0_6_12C: [i32; 3] = [60, 30, 10];

/// R2521001: `weights` (`ODDS`, or `ODDS_V0_6_12C` for a kept script) over `least..=most`, the low end
/// first; a value past the third is weighted as the third, and a Nerf that crossed the two ends rolls
/// between them.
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

/// R1862001, R2521001: `left` rounds of "deal a random `least` to `most` damage to each enemy", each
/// after the last one's check, every target rolling its own each round, `lucky` more kept at the
/// highest. `heroes`: the enemy hero too, as `script_v0_5_9f` runs it.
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
            "Deal random damage to each enemy, three times".into()
        } else {
            "Deal random damage to each enemy Unit, three times".into()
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
    let base = Script {
        activations: vec![flak(BASE_USES, heroes, weights)],
        ..Script::default()
    };
    // The Radiant face's range and its printed Lucky 1 are its catalog data; its Activate 3 is here.
    let radiant = Script {
        activations: vec![flak(RADIANT_USES, heroes, weights)],
        ..Script::default()
    };
    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    scripts(false, ODDS)
}

/// R767000, R4665004: through v0.6.12c its rolls were 60%, 30% and 10%; `KEPT_SCRIPTS` folds those
/// replays under it.
pub fn script_v0_6_12c() -> CardScripts {
    scripts(false, ODDS_V0_6_12C)
}

/// R767000: through v0.5.9f its rolls hit the enemy hero too, after each enemy Unit; `KEPT_SCRIPTS`
/// folds those replays under it.
pub fn script_v0_5_9f() -> CardScripts {
    scripts(true, ODDS_V0_6_12C)
}

/// R767000: `left` rounds of "deal `amount` damage to all enemies", each after the last one's check.
fn rounds_v0_5_11(amount: i32, left: i32) -> Vec<Effect> {
    let mut round = vec![damage_all(json_as(
        json!({ "amount": amount, "side": "enemy", "heroes": true }),
    ))];
    if left > 1 {
        round.push(after_state_check(move |_ctx| rounds_v0_5_11(amount, left - 1)));
    }
    round
}

/// R767000: the Activate as v0.5.11 ran it, `uses` a turn.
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
        run: hook(|ctx| rounds_v0_5_11(param(&*ctx, "damage"), ROUNDS)),
    }
}

/// R767000: through v0.5.11 its Activate dealt its declared `damage` to all enemies, with no roll and
/// no Lucky; `KEPT_SCRIPTS` folds those replays under it, the definitions they carry declaring `damage`.
pub fn script_v0_5_11() -> CardScripts {
    let base = Script {
        activations: vec![flak_v0_5_11(BASE_USES)],
        ..Script::default()
    };
    let radiant = Script {
        activations: vec![flak_v0_5_11(RADIANT_USES)],
        ..Script::default()
    };
    CardScripts { base, radiant }
}

// Stinkyscape #61 Flak mk5 — SPEC §8.10 row 61, BUILD M12 row S 61 (#2657, R2521001).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::stinkyscape_family as fam;

    /// How many seeds a sweep of seeds walks.
    const SEEDS: usize = 60;

    mod base {
        use super::*;

        #[test]
        fn r767000_r4665004_the_script_kept_for_v0_6_12c_rolls_60_30_10() {
            fam::flak_kept_v12(ID, "s061", ROUNDS, SEEDS, script_v0_6_12c);
        }

        #[test]
        fn r767000_the_script_kept_for_v0_5_9f_hits_the_enemy_hero_too() {
            fam::flak_kept_v9(ID, "s006-kept-9e", ROUNDS, script_v0_5_9f);
        }

        #[test]
        fn r767000_the_script_kept_for_v0_5_11_deals_its_declared_damage_and_rolls_nothing() {
            fam::flak_kept_v11(ID, "s061-kept", ROUNDS, script_v0_5_11);
        }

        #[test]
        fn r1862001_r2521001_each_round_each_enemy_unit_takes_its_own_1_to_3_and_the_hero_none() {
            let seen = fam::flak_over_the_seeds(ID, "s061", false, fam::FLAK_BASE_RANGE, 0, ROUNDS, SEEDS);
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
            assert!(one > two && two > three && three > 0, "60/33/7: {counts:?}");
        }

        #[test]
        fn r1862001_a_unit_one_round_destroys_is_not_hit_by_the_next() {
            fam::flak_kill_skips_destroyed(ID, "s061");
        }

        #[test]
        fn r2521001_r1438_given_lucky_rolls_each_hit_again_keeping_the_higher() {
            fam::flak_lucky_again(ID, "s061", fam::FLAK_BASE_RANGE, SEEDS, ROUNDS);
        }

        #[test]
        fn r384_once_a_turn_a_second_use_refused() {
            fam::flak_once_a_turn(ID, "s061", fam::FLAK_BASE_RANGE, ROUNDS);
        }

        #[test]
        fn r1086_r1852001_an_equipped_host_takes_the_activate_and_is_no_starship_piece() {
            fam::flak_equip_takes_activate(ID, "s061", fam::FLAK_BASE_RANGE, ROUNDS);
        }

        #[test]
        fn r386_r2521001_an_upgrade_of_most_rolls_past_the_third_at_the_thirds_weight() {
            fam::flak_upgrade_most(ID, "s061", fam::FLAK_BASE_RANGE, SEEDS, ROUNDS);
        }

        #[test]
        fn r386_r2521001_an_upgrade_of_least_lifts_the_low_end() {
            fam::flak_upgrade_least(ID, "s061", fam::FLAK_BASE_RANGE, ROUNDS);
        }

        #[test]
        fn r2521001_a_lift_of_least_past_most_rolls_between_the_two() {
            fam::flak_roll_between(ID, "s061", fam::FLAK_BASE_RANGE, SEEDS, ROUNDS);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r1862001_r2521001_each_round_each_enemy_rolls_1_to_3_twice_keeping_the_higher() {
            let seen = fam::flak_over_the_seeds(
                ID,
                "s061",
                true,
                fam::FLAK_RADIANT_RANGE,
                fam::FLAK_RADIANT_LUCKY,
                ROUNDS,
                SEEDS,
            );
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
            // Lucky 1 lifts the odds off the low end: a 1 needs both rolls to be 1s (36%, not 60%).
            let low = counts.get(&lo).copied().unwrap_or(0);
            assert!(2 * low < total, "{counts:?}");
        }

        #[test]
        fn r2521001_a_radiant_first_hit_is_the_higher_of_its_two_rolls() {
            fam::flak_radiant_pair(
                ID,
                "s061",
                fam::FLAK_RADIANT_RANGE,
                fam::FLAK_RADIANT_LUCKY,
                SEEDS,
                ROUNDS,
            );
        }
        #[test]
        fn r1857003_three_uses_a_turn_and_the_fourth_refused() {
            fam::flak_uses_limit(
                ID,
                "s061",
                fam::FLAK_RADIANT_RANGE,
                fam::FLAK_RADIANT_LUCKY,
                RADIANT_USES,
                ROUNDS,
            );
        }
    }
}
