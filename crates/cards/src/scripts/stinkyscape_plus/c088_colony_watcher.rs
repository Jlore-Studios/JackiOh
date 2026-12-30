//! SPEC §8.12 S+ #88 Colony Watcher (R1420, R3535000, R7619000, R767000).
//! Its own `positionSwitched` trigger, each time since #10232 (`script_before_10232`: the first time a stay,
//! `first_time`, R7619000): the event names this
//! card and the Attack Position, so a move into Defense or another Unit's move does nothing. `recruit`
//! (§6.3): the library's first summonable Unit from the top down (R4238000), into the leftmost open zone
//! (R64, no Cry, R1), then the next for each more; one that finds none recruits nothing.
//! Row: R767000, R3536001, R3536000.

use jackioh_engine::prelude::*;

use crate::first_time::{first_time, first_time_preview};

pub const ID: &str = "stinkyscapeplus-088";

const BASE_CARDS: i32 = 1;

fn recruit_units(ctx: &EffectContext<'_>) -> Vec<Effect> {
    let count = if ctx.radiant {
        param(ctx, "card")
    } else {
        BASE_CARDS
    };
    vec![recruit(json_as(json!({ "filter": { "type": "Unit" }, "count": count })))]
}

fn it_moves_to_attack_position(once: bool) -> TriggerDef {
    TriggerDef::new(
        "recruitOnRising",
        &[GameEventType::PositionSwitched],
        move |ctx, event| {
            let GameEvent::PositionSwitched {
                instance_id,
                position,
            } = event
            else {
                return vec![];
            };
            let mine = ctx.self_.as_ref().is_some_and(|me| me.id == *instance_id);
            if !mine || *position != Position::Atk {
                return vec![];
            }
            let recruits = recruit_units(ctx);
            if once { first_time(ctx, recruits) } else { recruits }
        },
    )
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![it_moves_to_attack_position(false)],
        ..Script::default()
    };
    // One script: the face's count is `BASE_CARDS` or its declared `card`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: replays before #10232, which Recruited the first time alone.
pub fn script_before_10232() -> CardScripts {
    let base = Script {
        triggers: vec![it_moves_to_attack_position(true)],
        preview: Some(first_time_preview("The first time this switches from Defense Position to Attack Position")),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::prelude::*;

    const BASE_CARDS: i32 = 1;

    fn swarm() -> Value {
        json!({ "tags": ["Swarm"] })
    }

    fn evolves_when_it_moves_to_attack_position() -> TriggerDef {
        TriggerDef::new(
            "evolveOnRising",
            &[GameEventType::PositionSwitched],
            |ctx, event| {
                let GameEvent::PositionSwitched {
                    instance_id,
                    position,
                } = event
                else {
                    return vec![];
                };
                let mine = ctx.self_.as_ref().is_some_and(|me| me.id == *instance_id);
                if mine && *position == Position::Atk {
                    vec![evolve(json_as(json!({ "target": { "of": "self" } })))]
                } else {
                    vec![]
                }
            },
        )
    }

    fn recruit_swarm() -> Hook {
        hook(|ctx| {
            let count = if ctx.radiant {
                param(ctx, "card")
            } else {
                BASE_CARDS
            };
            vec![recruit(json_as(json!({ "filter": swarm(), "count": count })))]
        })
    }

    pub fn script() -> CardScripts {
        let base = Script {
            evolve: Some(recruit_swarm()),
            triggers: vec![evolves_when_it_moves_to_attack_position()],
            ..Script::default()
        };
        let radiant = base.clone();
        CardScripts { base, radiant }
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_10232};
    use crate::testing::*;

    const SPELL: &str = "stand-in (0) Spell";
    const UNIT: &str = "stand-in (2) 2/3";

    /// A Colony Watcher in `position`, over a library of one Spell on top and five Units.
    fn board(radiant: bool, position: &str) -> Scenario {
        let mut library = vec![json!(SPELL)];
        library.extend((0..5).map(|_| json!(UNIT)));
        scenario(json!({
            "p1": {
                "hand": [VANILLA],
                "field": [{ "def": ID, "radiant": radiant, "position": position }],
                "library": library,
            },
            "p2": { "library": crate::filler(4) },
        }))
    }

    fn recruited(s: &Scenario) -> usize {
        (1..=5)
            .filter_map(|lane| s.unit(P1, lane))
            .filter(|card| card.def_id == UNIT)
            .count()
    }

    fn before_10232(run: impl FnOnce()) {
        crate::under_kept(ID, script_before_10232(), run);
    }

    fn library_units(s: &Scenario) -> usize {
        s.pile(P1, "library")
            .iter()
            .filter(|card| card.def_id == UNIT)
            .count()
    }

    #[test]
    fn another_units_switch_to_attack_position_does_nothing() {
        crate::register_all();
        for radiant in [false, true] {
            let mut library = vec![json!(SPELL)];
            library.extend((0..5).map(|_| json!(UNIT)));
            let mut s = scenario(json!({
                "p1": {
                    "hand": [VANILLA],
                    "field": [
                        { "def": ID, "radiant": radiant, "position": "DEF" },
                        { "def": VANILLA, "position": "DEF" },
                    ],
                    "library": library,
                },
                "p2": { "field": [{ "def": VANILLA, "position": "DEF" }], "library": crate::filler(4) },
            }));
            let watcher = s.unit_at(P1, 1);
            let own = s.unit_at(P1, 2);
            s.switch_position(&own);
            let enemy = s.unit_at(P2, 1);
            s.end_turn();
            s.switch_position(&enemy);
            for risen in [&own, &enemy] {
                assert_eq!(s.card(risen).position, Some(Position::Atk), "radiant {radiant}: the premise");
            }
            assert!(!first_time_spent(&s, &watcher), "radiant {radiant}");
            assert_eq!(recruited(&s), 0, "radiant {radiant}");
            assert_eq!(library_units(&s), 5, "radiant {radiant}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn moving_to_attack_position_recruits_one_unit() {
            let mut s = board(false, "DEF");
            let watcher = s.unit_at(P1, 1);
            s.switch_position(&watcher);
            assert!(!first_time_spent(&s, &watcher));
            assert_eq!(recruited(&s), 1, "one Unit");
            assert_eq!(s.unit_at(P1, 2).def_id, UNIT, "R64: the leftmost open zone");
            assert_eq!(library_units(&s), 4);
            assert_eq!(
                s.pile(P1, "library")[0].def_id,
                SPELL,
                "the Spell on top is passed over, not drawn"
            );
            assert!(s.state().pending.is_none(), "it opens no prompt");
        }

        #[test]
        fn moving_to_defense_position_does_nothing() {
            let mut s = board(false, "ATK");
            let watcher = s.unit_at(P1, 1);
            s.switch_position(&watcher);
            assert!(!first_time_spent(&s, &watcher));
            assert_eq!(recruited(&s), 0);
        }

        #[test]
        fn r767000_before_10232_a_second_rise_recruited_nothing_more() {
            before_10232(|| {
            let mut s = board(false, "DEF");
            let watcher = s.unit_at(P1, 1);
            s.switch_position(&watcher);
            s.end_turn();
            s.end_turn();
            s.switch_position(&watcher);
            s.end_turn();
            s.end_turn();
            s.switch_position(&watcher);
            assert_eq!(recruited(&s), 1);
            });
        }

        #[test]
        fn every_rise_recruits_again() {
            let mut s = board(false, "DEF");
            let watcher = s.unit_at(P1, 1);
            for rise in 1..=2 {
                s.switch_position(&watcher);
                assert_eq!(recruited(&s), rise, "rise {rise}");
                s.end_turn().end_turn();
                s.switch_position(&watcher);
                assert_eq!(recruited(&s), rise, "back down");
                s.end_turn().end_turn();
            }
        }

        #[test]
        fn a_library_with_no_unit_recruits_nothing() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [VANILLA],
                    "field": [{ "def": ID, "position": "DEF" }],
                    "library": [SPELL, SPELL],
                },
                "p2": { "library": crate::filler(4) },
            }));
            let watcher = s.unit_at(P1, 1);
            s.switch_position(&watcher);
            assert!(s.unit(P1, 2).is_none());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn moving_to_attack_position_recruits_four_units() {
            let mut s = board(true, "DEF");
            let watcher = s.unit_at(P1, 1);
            s.expect_stats(&watcher, json!({ "attack": 4, "health": 14 }));
            s.switch_position(&watcher);
            assert_eq!(recruited(&s), 4);
            assert_eq!(library_units(&s), 1);
            assert_no_prompt(&s);
        }

        #[test]
        fn moving_to_defense_position_does_nothing() {
            let mut s = board(true, "ATK");
            let watcher = s.unit_at(P1, 1);
            s.switch_position(&watcher);
            assert!(!first_time_spent(&s, &watcher));
            assert_eq!(recruited(&s), 0);
        }
    }
}
