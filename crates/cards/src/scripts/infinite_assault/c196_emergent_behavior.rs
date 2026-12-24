//! IA #196 Emergent Behavior (SPEC §8.13 row 196, R4577000).
//! One declared friendly Unit, aimed to help (R656); a Cry (R1): a permanent `buff` times the caster's
//! `turns_started_of`, the current turn included (R4593001).
//! R9023000: the turns it counts show in hand.

use jackioh_engine::effects::buff;
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-196";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl {
        aim: Some(TargetAim::Help),
        ..TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"] }))
    }]
}

fn emergent() -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(|ctx| {
            let turns = turns_started_of(ctx.state, ctx.controller);
            let gain = param(&*ctx, "buff") * turns;
            vec![buff(json_as(json!({
                "target": { "of": "chosen" },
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
        let turns = turns_started_of(ctx.state, ctx.controller);
        vec![count_preview("for each turn you've started this game", turns)]
    })
}

pub fn script() -> CardScripts {
    // Same script on both faces; `buff` is read off the running face.
    let radiant = emergent();
    CardScripts {
        base: emergent(),
        radiant,
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    /// On p1's third started turn (turn 5), casting at the 4/4: the current turn counts.
    fn cast(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "turn": 5,
            "active": "p1",
            "p1": {
                "field": [VANILLA],
                "hand": [card_spec(ID, radiant), FILLER],
                "library": crate::filler(4),
                "mana": 10,
            },
            "p2": idle(),
        }));
        assert_eq!(turns_started_of(s.state(), P1), 3);
        let unit = s.unit_at(P1, 1);
        s.play(ID, pick::targets(pick::instance(&unit)));
        s
    }

    fn stats(s: &Scenario) -> (i32, i32) {
        let unit = s.unit_at(P1, 1);
        let view = unit_view(s.state(), &unit);
        (view.attack, view.health)
    }

    mod base {
        use super::*;

        #[test]
        fn r4593001_gives_1_1_for_each_turn_started() {
            let s = cast(false, "emergent-base");
            assert_eq!(stats(&s), (7, 7));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4593001_gives_2_2_for_each_turn_started() {
            let s = cast(true, "emergent-radiant");
            assert_eq!(stats(&s), (10, 10));
        }
    }

    #[test]
    fn r9023000_in_hand_it_counts_the_turns_its_buff_then_does() {
        let label = "for each turn you've started this game";
        for radiant in [false, true] {
            let first = scenario(json!({
                "turn": 1,
                "p1": idle(),
                "p2": { "hand": [card_spec(ID, radiant)], "library": crate::filler(4) },
            }));
            assert_eq!(braced_in_hand(&first, P2, ID), format!("{label} {{0}}"), "p2 has started none");
            let mut s = scenario(json!({
                "turn": 5,
                "active": "p1",
                "p1": { "field": [VANILLA], "hand": [card_spec(ID, radiant), FILLER], "library": crate::filler(4), "mana": 10 },
                "p2": idle(),
            }));
            assert_eq!(braced_in_hand(&s, P1, ID), format!("{label} {{3}}"));
            let unit = s.unit_at(P1, 1);
            s.play(ID, pick::targets(pick::instance(&unit)));
            let each = if radiant { 2 } else { 1 };
            assert_eq!(stats(&s), (4 + 3 * each, 4 + 3 * each));
        }
    }
}
