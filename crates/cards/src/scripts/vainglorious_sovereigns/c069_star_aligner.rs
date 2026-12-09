//! SPEC §8.16 VS #69 Star Aligner (R6063100, R6063105, R1, R59).
//! Cry (R1): with every unit zone of its controller's filled (a GIGA-covered or void zone counting as filled,
//! as nothing enters it) and every Unit of theirs acting on the field, itself included, at exactly
//! `ALIGNED` Attack (Radiant: `ALIGNED` or more), `HITS` hits of `HIT` damage, each at a random enemy, the
//! hero or a Unit, picked among those still standing as it lands (`damage_split`, R6063105). The 7s are the
//! card's structure, not amounts a step moves, so they are named here and declared nowhere.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-069";

/// The Attack its Units must stand at.
const ALIGNED: i32 = 7;
/// How many hits.
const HITS: i32 = 7;
/// Each hit's damage.
const HIT: i32 = 7;

fn aligned(ctx: &EffectContext<'_>, or_more: bool) -> bool {
    let state = &*ctx.state;
    let full = slots_of(ctx.controller, Row::Units)
        .into_iter()
        .all(|slot| !is_empty(state, slot));
    full && active_units_of(state, ctx.controller).into_iter().all(|unit| {
        let attack = unit_view(state, unit).attack;
        if or_more {
            attack >= ALIGNED
        } else {
            attack == ALIGNED
        }
    })
}

fn aligner(or_more: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            if !aligned(ctx, or_more) {
                return vec![];
            }
            vec![damage_split(json_as(json!({
                "amount": HITS * HIT,
                "perHit": HIT,
                "among": "enemies",
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: aligner(false),
        radiant: aligner(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const STOCKPILE: &str = "core-005"; // Stockpile
    const SEVEN: &str = "stand-in (1) 7/7";
    const EIGHT: &str = "stand-in (1) 8/8";
    /// The enemy hero's health, enough to take all seven hits.
    const DEEP: i32 = 60;

    fn cast(radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, STOCKPILE],
                "field": field,
                "library": crate::filler(4),
            },
            "p2": { "hand": [STOCKPILE], "health": DEEP, "library": crate::filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn hits(s: &Scenario) -> usize {
        s.events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Damage { amount: 7, .. }))
            .count()
    }

    mod base {
        use super::*;

        #[test]
        fn r6063105_a_full_board_of_7s_deals_7_damage_7_times() {
            let mut s = cast(false, json!([SEVEN, SEVEN, SEVEN, SEVEN]));
            assert_eq!(hits(&s), 7);
            s.expect_health(P2, DEEP - 49);
        }

        #[test]
        fn r6063105_an_open_unit_zone_deals_nothing() {
            let mut s = cast(false, json!([SEVEN, SEVEN, SEVEN]));
            assert_eq!(hits(&s), 0);
            s.expect_health(P2, DEEP);
        }

        #[test]
        fn r6063105_one_unit_off_7_deals_nothing() {
            let mut s = cast(false, json!([SEVEN, SEVEN, SEVEN, EIGHT]));
            assert_eq!(hits(&s), 0);
            s.expect_health(P2, DEEP);
        }

        /// A full board of 7s against a 1/7 and a deep hero: the play, and how many hits the 1/7 took.
        fn split(seed: &str) -> (Scenario, usize) {
            let mut s = scenario(json!({
                "seed": seed,
                "p1": {
                    "hand": [ID, STOCKPILE],
                    "field": [SEVEN, SEVEN, SEVEN, SEVEN],
                    "library": crate::filler(4),
                },
                "p2": {
                    "field": ["stand-in (1) 1/7"],
                    "hand": [STOCKPILE],
                    "health": DEEP,
                    "library": crate::filler(4),
                },
            }));
            let enemy = s.unit_at(P2, 1).id;
            s.play(ID, json!({}));
            let on_unit = s
                .events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Damage { target_id, .. } if *target_id == enemy))
                .count();
            (s, on_unit)
        }

        #[test]
        fn r6063105_each_hit_picks_among_the_enemies_still_standing() {
            let seed = seed_where("star-aligner-split", |probe| split(probe).1 > 0);
            let (mut s, on_unit) = split(&seed);
            assert_eq!(on_unit, 1, "a Unit 7 kills takes no second hit");
            assert!(s.unit(P2, 1).is_none());
            s.expect_health(P2, DEEP - 7 * 6);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063105_7_or_more_attack_will_do() {
            let mut s = cast(true, json!([SEVEN, EIGHT, SEVEN, EIGHT]));
            assert_eq!(hits(&s), 7);
            s.expect_health(P2, DEEP - 49);
        }

        #[test]
        fn r6063105_one_unit_under_7_deals_nothing() {
            let mut s = cast(true, json!([SEVEN, EIGHT, SEVEN, "stand-in (1) 6/6"]));
            assert_eq!(hits(&s), 0);
            s.expect_health(P2, DEEP);
            assert_eq!(s.unit_at(P1, 5).def_id, ID);
        }
    }
}
