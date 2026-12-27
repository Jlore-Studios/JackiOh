//! SPEC §8.13 IA #99 Recall (R4577000, R7239000).
//! IA #110 Infinite Loop's shape, adding to hand: one match-rng pick (R60) over `deaths_this_game`
//! (R4589000), a fresh copy on the face it died with (R4577002, R8817000), two copies from the one pick on
//! the Radiant face (R4589001); no deaths, nothing (R129).
//! R9023000: how many deaths it picks among shows in hand.

use jackioh_engine::effects::add_to_hand;
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-099";

const COPIES: i32 = 1;
const RADIANT_COPIES: i32 = 2;

fn recall(copies: i32) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let deaths = deaths_this_game(&*ctx.state, ctx.controller);
            let Some(picked) = ctx.rng.pick(&deaths).map(DeadCopy::from) else {
                return vec![];
            };
            (0..param_or(&*ctx, "copies", copies))
                .map(|_| add_to_hand(picked.hand_args()))
                .collect()
        })),
        preview: Some(preview()),
        ..Script::default()
    }
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Hand {
            return vec![];
        }
        let deaths = deaths_this_game(ctx.state, ctx.controller);
        vec![count_preview("a random friendly Unit that died this game", count_of(deaths.len()))]
    })
}

pub fn script() -> CardScripts {
    CardScripts {
        base: recall(COPIES),
        radiant: recall(RADIANT_COPIES),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const FODDER: &str = "stand-in (1) 2/2";
    const FILLER: &str = "stand-in (0) Spell";

    /// p1's Fodder dies to Hit Job then Recall is cast, with IA #97 in the library to keep the log.
    fn recalled(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [HIT_JOB, card_spec(ID, radiant)],
                "field": [FODDER],
                "library": ["infiniteassault-097", FILLER, FILLER],
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        let fodder = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&fodder)));
        s.play(ID, json!({}));
        s
    }

    fn recalled_count(s: &Scenario) -> usize {
        s.hand(P1).iter().filter(|card| card.def_id == FODDER).count()
    }

    mod base {
        use super::*;

        #[test]
        fn with_no_friendly_death_it_adds_nothing() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [{ "def": ID }],
                    "field": [FODDER],
                    "library": ["infiniteassault-097", FILLER, FILLER],
                    "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": crate::filler(3) },
            }));
            s.play(ID, json!({}));
            assert!(s.hand(P1).is_empty());
        }


        #[test]
        fn r4589001_adds_a_unit_that_died() {
            let s = recalled(false);
            assert_eq!(recalled_count(&s), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4589001_adds_two_copies_of_a_unit_that_died() {
            let s = recalled(true);
            assert_eq!(recalled_count(&s), 2);
        }
    }

    #[test]
    fn r7239000_a_buffed_radiant_recall_adds_three_copies() {
        let mut s = scenario(json!({
            "p1": {
                "hand": [HIT_JOB, card_spec(ID, true)],
                "field": [FODDER],
                "library": ["infiniteassault-097", FILLER, FILLER],
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        step_param(s.card_mut(ID), "copies", 1);
        let fodder = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&fodder)));
        s.play(ID, json!({}));
        assert_eq!(recalled_count(&s), 3);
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
            let copies: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
            assert_eq!(copies.len(), if radiant { 2 } else { 1 });
            for copy in &copies {
                s.play(copy.as_str(), json!({}));
            }
            assert_eq!(standing(&s, P1, BREAD), vec![(6, 6); copies.len()], "radiant {radiant}");
        }
    }

    #[test]
    fn r9023000_in_hand_it_counts_the_deaths_it_then_picks_among() {
        let shown = |n: i32| format!("a random friendly Unit that died this game {{{n}}}");
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [HIT_JOB, card_spec(ID, radiant), FILLER], "field": [FODDER], "mana": 10 },
                "p2": idle(),
            }));
            assert_eq!(braced_in_hand(&s, P1, ID), shown(0));
            let fodder = s.unit_at(P1, 1);
            s.play(HIT_JOB, pick::targets(pick::instance(&fodder)));
            assert_eq!(braced_in_hand(&s, P1, ID), shown(1));
            s.play(ID, json!({}));
            assert_eq!(recalled_count(&s), if radiant { 2 } else { 1 });
        }
    }
}
