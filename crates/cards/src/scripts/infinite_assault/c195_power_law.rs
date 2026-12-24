//! IA #195 Power Law (SPEC §8.13 row 195, R4577000).
//! A Cry (R1): a permanent `buff` on itself times the plays `played_this_game_from_set` counts for
//! the Infinite Assault set (R4593000).
//! R9023000: in hand, the plays it would count: those so far and its own.

use jackioh_engine::effects::buff;
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-195";

fn power_law() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let count = played_this_game_from_set(ctx.state, ctx.controller, SetName::InfiniteAssault);
            let gain = param(&*ctx, "buff") * count;
            vec![buff(json_as(json!({
                "target": { "of": "self" },
                "attack": gain,
                "health": gain,
            })))]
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
        let count = played_this_game_from_set(ctx.state, ctx.controller, SetName::InfiniteAssault) + 1;
        vec![count_preview("for each Infinite Assault card you've played this game", count)]
    })
}

pub fn script() -> CardScripts {
    // Same script on both faces; `buff` is read off the running face.
    let radiant = power_law();
    CardScripts {
        base: power_law(),
        radiant,
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const SEEDLING: &str = "infiniteassault-193"; // Seedling Mind: another Infinite Assault card.

    fn holding(seed: &str, radiant: bool) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [SEEDLING, FILLER, card_spec(ID, radiant)],
                "library": crate::filler(6),
                "mana": 10,
            },
            "p2": idle(),
        }))
    }

    fn stats(s: &Scenario) -> (i32, i32) {
        let unit = s.unit_at(P1, 1);
        let view = unit_view(s.state(), &unit);
        (view.attack, view.health)
    }

    mod base {
        use super::*;

        #[test]
        fn r4593000_counts_itself_and_an_earlier_infinite_assault_play() {
            let mut s = holding("power-law-base", false);
            s.play(SEEDLING, json!({ "zone": 2 }));
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(stats(&s), (4, 4));
        }

        #[test]
        fn r4593000_a_core_play_adds_nothing_and_writes_no_set_count() {
            let mut s = holding("power-law-core", false);
            s.play(FILLER, json!({}));
            let log = s.state().players[P1]
                .game_log
                .clone()
                .expect("a play writes a game log");
            assert!(log.played_by_set.is_none(), "shipped plays log no set");
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(stats(&s), (3, 3), "only Power Law itself counts");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4593000_counts_itself_and_an_earlier_infinite_assault_play() {
            let mut s = holding("power-law-radiant", true);
            s.play(SEEDLING, json!({ "zone": 2 }));
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(stats(&s), (8, 8));
        }
    }

    #[test]
    fn r9023000_in_hand_it_counts_its_own_play_with_the_ones_before_as_its_cry_then_does() {
        let shown = |n: i32| format!("for each Infinite Assault card you've played this game {{{n}}}");
        for radiant in [false, true] {
            let mut s = holding("power-law-brace", radiant);
            assert_eq!(braced_in_hand(&s, P1, ID), shown(1));
            s.play(SEEDLING, json!({ "zone": 2 }));
            assert_eq!(braced_in_hand(&s, P1, ID), shown(2));
            s.play(ID, json!({ "zone": 1 }));
            let def = card_def(ID);
            let printed = if radiant { &def.radiant } else { &def.base };
            let gain = 2 * if radiant { 2 } else { 1 };
            assert_eq!(stats(&s).0, printed.attack.unwrap_or(0) + gain);
            assert_eq!(braced(&s, P1, ID), "", "its Cry has run");
        }
    }
}
