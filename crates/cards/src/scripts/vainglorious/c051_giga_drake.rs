//! SPEC §8.16 VG #51 GIGA Drake (R5865100, R386, R1143, R1438, R987).
//! One draw picks "per card in hand" or "per empty space in it", then the Drake gains that count times its
//! `gain` in Attack and Health (§10.4 layer 4). Its Lucky (R1438, Radiant's printed Lucky 1) and its
//! controller's Luck (R987) draw again, keeping the larger count.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-051";

fn giga() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let held = zone_count(&*ctx.state, ctx.controller, OffFieldZone::Hand);
            let empty = (hand_cap_of(&*ctx.state, ctx.controller) - held).max(0);
            let lucky = ctx.live_self().map_or(0, |me| lucky_on(&*ctx.state, me)) + luck_of(&*ctx.state, ctx.controller);
            // `true` counts the cards held, `false` the empty spaces; luck keeps the larger.
            let count_of = |per_card: bool| if per_card { held } else { empty };
            let per_card = ctx.rng.lucky(lucky, |rng| rng.coin(), |a, b| if count_of(b) > count_of(a) { b } else { a });
            let gain = count_of(per_card) * param(&*ctx, "gain");
            let mut sides = [(true, "Per card in your hand"), (false, "Per empty space in it")];
            sides.sort_by_key(|(per_card, _)| count_of(*per_card));
            let sides = sides.map(|(per_card, words)| (per_card.to_string(), words.to_string(), 1.0));
            vec![
                report_chance(ChanceRoll::new(per_card, lucky, sides.to_vec())),
                buff(json_as(json!({ "target": { "of": "self" }, "attack": gain, "health": gain }))),
            ]
        })),
        preview: Some(crate::live_counts::cards_or_spaces()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script: the Radiant face's `gain` is 2 (R386) and its Lucky 1 is printed (R1438).
    CardScripts { base: giga(), radiant: giga() }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const SEEDS: usize = 40;

    /// Two fillers stay in hand as the Cry resolves: 2 cards held, 8 spaces empty.
    fn gains(radiant: bool) -> Vec<i32> {
        (0..SEEDS)
            .map(|seed| {
                let mut s = scenario(json!({
                    "seed": format!("giga-{seed}"),
                    "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER, FILLER], "mana": 10 },
                    "p2": { "hand": [FILLER] },
                }));
                s.play(ID, json!({}));
                let stats = s.stats(ID);
                assert!(has_keyword(&stats.keywords, KeywordKind::Giga));
                assert_eq!(stats.attack - stats.health, 0, "+X/+X");
                stats.attack
            })
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn gains_1_1_per_card_held_or_per_empty_space_at_random() {
            let seen = gains(false);
            assert!(seen.iter().all(|attack| *attack == 4 + 2 || *attack == 4 + 8), "{seen:?}");
            assert!(seen.contains(&6) && seen.contains(&12), "both counts come up: {seen:?}");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn gains_2_2_and_lucky_1_keeps_the_larger_count_more_often() {
            let seen = gains(true);
            assert!(seen.iter().all(|attack| *attack == 8 + 4 || *attack == 8 + 16), "{seen:?}");
            let larger = seen.iter().filter(|attack| **attack == 24).count();
            assert!(larger > SEEDS / 2 && larger < SEEDS, "Lucky 1 keeps the larger most of the time: {larger}");
        }
    }
}
