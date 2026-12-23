//! SPEC §8.13 IA #116 Groundhog Day (R4577000).
//! One summon per record of `deaths_since_last_turn` (R4589000, R4589001), oldest first, every Unit
//! not one pick, each a fresh copy on the face it died with (R4577002, R8817000), no Cry (R1); Rush as IA #7's.

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-116";

fn groundhog(rush: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            deaths_since_last_turn(&*ctx.state, ctx.controller)
                .into_iter()
                .map(|death| {
                    summon(SummonArgs {
                        keywords: rush.then(|| vec![Keyword::Rush]),
                        ..DeadCopy::from(&death).summon_args()
                    })
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: groundhog(false),
        radiant: groundhog(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const FODDER: &str = "stand-in (1) 2/2";
    const OTHER: &str = "stand-in (1) 3/3";
    const FILLER: &str = "stand-in (0) Spell";

    /// p1's two Units die, then Groundhog Day is cast, with IA #97 in the library to keep the log.
    fn day(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [HIT_JOB, HIT_JOB, card_spec(ID, radiant)],
                "field": [FODDER, OTHER],
                "library": ["infiniteassault-097", FILLER, FILLER],
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        let first = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&first)));
        let second = s.unit_at(P1, 2);
        s.play(HIT_JOB, pick::targets(pick::instance(&second)));
        s.play(ID, json!({}));
        s
    }

    fn summoned(s: &Scenario) -> Vec<CardInstance> {
        active_units_of(s.state(), P1)
            .into_iter()
            .filter(|unit| unit.def_id == FODDER || unit.def_id == OTHER)
            .cloned()
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r4589001_summons_the_deaths_since_last_turn() {
            let s = day(false);
            assert_eq!(summoned(&s).len(), 2, "both deaths come back");
            for copy in nonempty(summoned(&s), "the copies") {
                assert!(!has_keyword(&s.stats(&copy).keywords, KeywordKind::Rush));
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4589001_the_copies_have_rush() {
            let s = day(true);
            let back = summoned(&s);
            assert_eq!(back.len(), 2, "both deaths come back");
            for copy in nonempty(back, "the copies") {
                assert!(has_keyword(&s.stats(&copy).keywords, KeywordKind::Rush));
            }
        }
    }

    #[test]
    fn r8817000_a_dead_x_x_token_s_copy_keeps_its_x_x() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [HIT_JOB, card_spec(ID, radiant)],
                    "field": [xx_token(BREAD, 6)],
                    "library": ["infiniteassault-097", FILLER, FILLER],
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": crate::filler(3) },
            }));
            let dying = s.unit_at(P1, 1);
            s.play(HIT_JOB, pick::targets(pick::instance(&dying)));
            s.play(ID, json!({}));
            assert_eq!(standing(&s, P1, BREAD), vec![(6, 6)], "radiant {radiant}");
        }
    }
}
