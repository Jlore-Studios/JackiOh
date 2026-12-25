//! SPEC §8.13 IA #110 Infinite Loop (R4577000, R7239000).
//! One match-rng pick (R60) over `deaths_this_turn` (R4589000, R4589001), a fresh copy on the face
//! it died with (R4577002, R8817000), two from the one pick on Radiant; no deaths, nothing (R129); no Cry (R1).
//! R9023000: how many deaths its end picks among: none off its controller's turn, since that end reads its own turn's.

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-110";

const COPIES: i32 = 1;
const RADIANT_COPIES: i32 = 2;

fn infinite_loop(copies: i32) -> Script {
    Script {
        end_of_turn: Some(hook(move |ctx| {
            let deaths = deaths_this_turn(&*ctx.state, ctx.controller);
            let Some(picked) = ctx.rng.pick(&deaths).map(DeadCopy::from) else {
                return vec![];
            };
            (0..param_or(&*ctx, "copies", copies))
                .map(|_| summon(picked.summon_args()))
                .collect()
        })),
        preview: Some(preview()),
        ..Script::default()
    }
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        let deaths = if ctx.your_turn { deaths_this_turn(ctx.state, ctx.controller) } else { vec![] };
        vec![count_preview("a random friendly Unit that died this turn", count_of(deaths.len()))]
    })
}

pub fn script() -> CardScripts {
    CardScripts {
        base: infinite_loop(COPIES),
        radiant: infinite_loop(RADIANT_COPIES),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const FODDER: &str = "stand-in (1) 2/2";
    const FILLER: &str = "stand-in (0) Spell";

    /// p1's Loop stands in the backrow and its Fodder in lane 1; the Fodder dies, then the turn ends.
    fn looped(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [HIT_JOB],
                "field": [FODDER],
                "backrow": [card_spec(ID, radiant)],
                "library": ["infiniteassault-097", FILLER, FILLER],
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        let fodder = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&fodder)));
        s
    }

    fn copies(s: &Scenario) -> usize {
        active_units_of(s.state(), P1)
            .into_iter()
            .filter(|unit| unit.def_id == FODDER)
            .count()
    }

    mod base {
        use super::*;

        #[test]
        fn r4589001_summons_a_unit_that_died_this_turn() {
            let mut s = looped(false);
            s.end_turn();
            assert_eq!(copies(&s), 1);
        }

        #[test]
        fn no_death_no_summon() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [FILLER],
                    "field": [FODDER],
                    "backrow": [{ "def": ID }],
                    "library": ["infiniteassault-097", FILLER, FILLER],
                },
                "p2": { "hand": [FILLER], "library": crate::filler(3) },
            }));
            s.end_turn();
            assert_eq!(copies(&s), 1, "only the Fodder that never died stands");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4589001_summons_two_copies_of_a_unit_that_died_this_turn() {
            let mut s = looped(true);
            s.end_turn();
            assert_eq!(copies(&s), 2);
        }
    }

    #[test]
    fn r7239000_a_buffed_radiant_loop_summons_three_copies() {
        let mut s = scenario(json!({
            "p1": {
                "hand": [HIT_JOB],
                "field": [FODDER],
                "backrow": [card_spec(ID, true)],
                "library": ["infiniteassault-097", FILLER, FILLER],
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        step_param(s.card_mut(ID), "copies", 1);
        let fodder = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&fodder)));
        s.end_turn();
        assert_eq!(copies(&s), 3);
    }

    #[test]
    fn r8817000_a_dead_x_x_token_s_copy_keeps_its_x_x() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [HIT_JOB],
                    "field": [xx_token(BREAD, 6)],
                    "backrow": [card_spec(ID, radiant)],
                    "library": ["infiniteassault-097", FILLER, FILLER],
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": crate::filler(3) },
            }));
            let dying = s.unit_at(P1, 1);
            s.play(HIT_JOB, pick::targets(pick::instance(&dying)));
            s.end_turn();
            let copies = if radiant { 2 } else { 1 };
            assert_eq!(standing(&s, P1, BREAD), vec![(6, 6); copies], "radiant {radiant}");
        }
    }

    fn shown(n: i32) -> String {
        format!("a random friendly Unit that died this turn {{{n}}}")
    }

    #[test]
    fn r9023000_it_counts_the_deaths_its_end_then_picks_among() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [HIT_JOB, card_spec(ID, radiant), FILLER],
                    "field": [FODDER],
                    "library": [FILLER, FILLER],
                    "mana": 10,
                },
                "p2": idle(),
            }));
            assert_eq!(braced_in_hand(&s, P1, ID), shown(0));
            let fodder = s.unit_at(P1, 1);
            s.play(HIT_JOB, pick::targets(pick::instance(&fodder)));
            assert_eq!(braced_in_hand(&s, P1, ID), shown(1));
            s.play(ID, json!({}));
            for viewer in [P1, P2] {
                assert_eq!(braced(&s, viewer, ID), shown(1));
            }
            s.end_turn();
            assert_eq!(copies(&s), if radiant { 2 } else { 1 });
        }
    }

    #[test]
    fn r9023000_off_its_turn_it_counts_none() {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "backrow": [card_spec(ID, false)], "field": [FODDER], "hand": [FILLER], "library": crate::filler(3) },
            "p2": { "hand": [HIT_JOB, STOCKPILE], "library": crate::filler(3), "mana": 10 },
        }));
        let fodder = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&fodder)));
        assert_eq!(braced(&s, P1, ID), shown(0), "its next end reads its own turn");
    }
}
