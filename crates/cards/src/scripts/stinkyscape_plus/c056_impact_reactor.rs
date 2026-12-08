//! SPEC §8.12 S+ #56 Impact Reactor (R3546000, R3556000, R4783020; R62, R1420, R1848004, R3548004, R3556006, R767000, §6.3).
//! GIGA is catalog data (R3546000). The Cry Overloads its controller by `mana` (§6.3, R1848004,
//! R4783020): a `next_turn_mana` of minus `mana` at their next refresh, nothing the turn after. It is
//! Dormant `dormant` turns (R3556000); awake, its `infinite_mana` flag spends no mana (R3548004), and
//! (R5888005) `when_this_awakens` (R1839002) its controller draws `draw`, the infinite mana starting with it.
//! `script_before_5888` (R767000) kept: no draw on waking.
//! `script_v0_6_13h` (R767000) kept: the Cry queued two stacking losses (R3556006), minus `mana` at the
//! next refresh and a `delay` of minus `mana2` at their next turn start, unwatched, so it stood if the
//! Reactor left.

use jackioh_engine::prelude::*;
use jackioh_engine::prompts::RESUME_HOOK;

pub const ID: &str = "stinkyscapeplus-056";

const DORMANT_TURNS: i32 = 2;
const THE_TURN_AFTER: &str = "the-turn-after";

fn stored(ctx: &EffectContext<'_>, key: &str) -> Option<i32> {
    ctx.data
        .get(key)
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
}

fn impact_reactor(through_v0_6_13h: bool, draws_on_waking: bool) -> Script {
    let mut script = Script {
        static_flags: Some(StaticFlags {
            slumber: Some(SlumberText {
                turns: Some(DORMANT_TURNS),
                wakes_by: None,
            }),
            infinite_mana: Some(true),
            ..StaticFlags::default()
        }),
        // R4783020: "Overload ({mana})", off its controller's next refresh.
        cry: Some(hook(|ctx| {
            vec![next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "mana") })))]
        })),
        // R5888005: "When this awakens: Gain infinite mana and draw {draw}", the flag being the mana.
        triggers: if draws_on_waking {
            vec![when_this_awakens("awakens", |ctx, _event| {
                vec![draw(json_as(json!({ "count": param(&*ctx, "draw") })))]
            })]
        } else {
            vec![]
        },
        ..Script::default()
    };
    if !through_v0_6_13h {
        return script;
    }
    // R3556006 (through v0.6.13h): minus `mana` next refresh, then minus `mana2` the turn after.
    script.cry = Some(hook(|ctx| {
        let mana2 = param(&*ctx, "mana2");
        let name = def_of(Some(&*ctx.state), ID).name.clone();
        vec![
            next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "mana") }))),
            delay(json_as(json!({
                "at": { "phase": "start", "player": "self" },
                "turns": 1,
                "step": THE_TURN_AFTER,
                "hook": RESUME_HOOK,
                "data": { "amount": mana2 },
                "label": format!("{name}: lose {mana2} mana next turn"),
            }))),
        ]
    }));
    script.resume = IndexMap::from([(
        THE_TURN_AFTER,
        hook(|ctx| {
            let Some(amount) = stored(ctx, "amount") else {
                return vec![];
            };
            vec![next_turn_mana(json_as(json!({ "amount": -amount })))]
        }),
    )]);
    script
}

pub fn script() -> CardScripts {
    CardScripts {
        base: impact_reactor(false, true),
        radiant: impact_reactor(false, true),
    }
}

/// R767000: before #5888, no draw on waking (R5888005).
pub fn script_before_5888() -> CardScripts {
    CardScripts {
        base: impact_reactor(false, false),
        radiant: impact_reactor(false, false),
    }
}

/// R767000: through v0.6.13h, with the Cry's second loss, `mana2`, the turn after (R3556006).
pub fn script_v0_6_13h() -> CardScripts {
    CardScripts {
        base: impact_reactor(true, false),
        radiant: impact_reactor(true, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::testkit::*;

    use crate::{filler, next_turn_of, weapon_board};

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const FILLER: &str = "core-005";
    const DEAR: &str = "core-025";

    fn reactor_board(seed: &str, radiant: bool) -> Scenario {
        let mut s = weapon_board(
            seed,
            json!({
                "mana": 10,
                "hand": [{ "def": ID, "radiant": radiant }, FILLER, DEAR],
                "library": filler(6),
            }),
            json!({
                "hand": [FILLER],
                "library": filler(6),
            }),
        );
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn mana(s: &Scenario, player: PlayerId) -> (i32, i32) {
        let mana = &s.state().players[player].mana;
        (mana.current, mana.max)
    }

    fn losses(s: &mut Scenario) -> (i32, i32) {
        next_turn_of(s, P2);
        let (current, max) = mana(s, P2);
        assert_eq!(current, max, "p2 untouched");
        next_turn_of(s, P1);
        let (current, max) = mana(s, P1);
        let next = max - current;
        next_turn_of(s, P2);
        next_turn_of(s, P1);
        let (current, max) = mana(s, P1);
        (next, max - current)
    }

    /// R5888005: the cards its waking draws: the hand on the turn it wakes, less the turn before's and the
    /// turn's own draw.
    fn drawn_on_waking(s: &mut Scenario) -> usize {
        next_turn_of(s, P1);
        let id = s.card(ID).id.clone();
        assert_eq!(slumber_turns_of(s.card(id.as_str())), Some(1), "still Dormant");
        let before = s.pile(P1, "hand").len();
        next_turn_of(s, P1);
        assert_eq!(slumber_turns_of(s.card(id.as_str())), None, "awake");
        s.pile(P1, "hand").len() - before - 1
    }

    #[test]
    fn r5888005_kept_script_draws_nothing_on_waking() {
        for radiant in [false, true] {
            crate::under_kept(ID, script_before_5888(), || {
                let mut s = reactor_board("s56-kept-5888", radiant);
                assert_eq!(drawn_on_waking(&mut s), 0, "Radiant {radiant}");
            });
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5888005_when_it_awakens_it_draws_2() {
            let mut s = reactor_board("s56-draw", false);
            assert_eq!(drawn_on_waking(&mut s), 2);
            assert_eq!(s.view(P1).you.infinite_mana, Some(true), "and the mana is infinite");
        }

        #[test]
        fn r3546000_it_is_giga() {
            let s = reactor_board("s56-giga", false);
            let card = s.card(ID);
            assert!(is_giga(card), "the Reactor stands GIGA");
            assert_eq!(lanes_of(card).len(), 2, "in both lanes");
        }

        #[test]
        fn r4783020_the_cry_overloads_2_next_turn_and_nothing_the_turn_after() {
            let mut s = reactor_board("s56-cry", false);
            assert_eq!(losses(&mut s), (2, 0));
        }

        #[test]
        fn r4783020_the_overload_is_its_declared_number() {
            let s = reactor_board("s56-declared", false);
            let mana = param_value(s.state(), Some(s.card(ID)), "mana", ParamValueOptions::default());
            assert_eq!(mana, 2);
        }

        #[test]
        fn r3556000_it_enters_dormant_and_awakens_on_the_second_own_turn_with_infinite_mana() {
            let mut s = reactor_board("s56-wake", false);
            let id = s.card(ID).id.clone();
            assert_eq!(slumber_turns_of(s.card(id.as_str())), Some(2));
            assert_eq!(s.view(P1).you.infinite_mana, None, "no infinite mana while Dormant");
            next_turn_of(&mut s, P1);
            assert_eq!(slumber_turns_of(s.card(id.as_str())), Some(1), "counting down");
            assert_eq!(s.view(P1).you.infinite_mana, None);
            next_turn_of(&mut s, P1);
            assert_eq!(slumber_turns_of(s.card(id.as_str())), None, "awake on the second own turn");
            assert_eq!(s.view(P1).you.infinite_mana, Some(true), "infinite mana once awake");
            let before = mana(&s, P1);
            s.play(DEAR, json!({ "zone": 3 }));
            assert_eq!(mana(&s, P1), before, "nothing spent");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5888005_when_it_awakens_radiant_draws_4() {
            let mut s = reactor_board("s56-draw-radiant", true);
            assert_eq!(drawn_on_waking(&mut s), 4);
        }

        #[test]
        fn r4783020_radiant_overloads_1_next_turn_and_nothing_the_turn_after() {
            let mut s = reactor_board("s56-radiant", true);
            assert_eq!(losses(&mut s), (1, 0));
        }
    }

    /// R767000: the script kept for v0.6.13h and before, under its numbers: `mana` 4 (Radiant 2), `mana2` 2 (Radiant 1).
    mod kept_v0_6_13h {
        use super::*;

        fn v0_6_13h(def: &mut CardDef) {
            def.params = serde_json::from_value(json!([
                { "key": "mana", "base": 4, "radiant": 2, "better": "down", "step": 1, "min": 1, "read": "cry" },
                { "key": "mana2", "base": 2, "radiant": 1, "better": "down", "step": 1, "min": 1, "read": "cry" },
                { "key": "dormant", "base": 2, "radiant": 2, "better": "down", "step": 1, "min": 1 }
            ]))
            .expect("the v0.6.13h params");
        }

        #[test]
        fn r767000_r3556006_the_cry_cost_4_next_turn_and_2_the_turn_after() {
            crate::under_kept_as(ID, script_v0_6_13h(), v0_6_13h, || {
                let mut s = reactor_board("s56-kept", false);
                assert_eq!(losses(&mut s), (4, 2));
            });
        }

        #[test]
        fn r767000_r3556006_radiant_cost_2_then_1() {
            crate::under_kept_as(ID, script_v0_6_13h(), v0_6_13h, || {
                let mut s = reactor_board("s56-kept-radiant", true);
                assert_eq!(losses(&mut s), (2, 1));
            });
        }
    }
}
