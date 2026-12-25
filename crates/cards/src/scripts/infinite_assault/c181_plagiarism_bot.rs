//! SPEC §8.13 IA #181 Plagiarism Bot (R4577000, R4592000, R4592002, R783005, R2476000, R8686001, R8854001).

use jackioh_engine::catalog::def_of;
use jackioh_engine::effects::{RememberArgs, add_to_hand, remember};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-181";

const MEMORY_KEY: &str = "plagiarism";

const ONCE: i32 = 1;
const TWICE: i32 = 2;

/// The copies made this turn, from the card's own memory; a count from an earlier turn is no count.
fn copies_this_turn(ctx: &EffectContext<'_>) -> i64 {
    copies_in(recalled(ctx, MEMORY_KEY).as_ref(), ctx.state.turn)
}

/// The copies `remembered` counts on `turn`; a count from an earlier turn is none.
fn copies_in(remembered: Option<&Value>, turn: i32) -> i64 {
    let Some(remembered) = remembered else {
        return 0;
    };
    if remembered.get("turn").and_then(Value::as_i64) != Some(i64::from(turn)) {
        return 0;
    }
    remembered.get("count").and_then(Value::as_i64).unwrap_or(0)
}

/// R8686001: this turn's copies of its cap.
fn preview(printed: i32) -> PreviewHook {
    condition_hook(move |ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        let cap = param_or(&ctx, "timesPerTurn", printed);
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let copies = copies_in(ctx.self_.memory.get(MEMORY_KEY), ctx.state.turn);
        let label = match (printed, cap) { (ONCE, _) => "Once per turn".to_string(), (_, 1) => "1 time per turn".to_string(), (_, n) => format!("{n} times per turn") };
        vec![PreviewValue {
            label,
            value: copies as i32,
            display: Some(format!("{copies}/{cap}")),
            ids: None,
        }]
    })
}

fn plagiarism(cap: i32) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("plagiarism-bot", &[GameEventType::CardPlayed], move |ctx, event| {
                let GameEvent::CardPlayed { instance_id, .. } = event else {
                    return vec![];
                };
                vec![
                    remember(RememberArgs {
                        key: MEMORY_KEY.to_string(),
                        value: json!({ "turn": ctx.state.turn, "count": copies_this_turn(ctx) + 1 }),
                    }),
                    add_to_hand(json_as(json!({ "copyOf": instance_id }))),
                ]
            })
            .with_when(move |ctx, event| match event {
                GameEvent::CardPlayed { player, .. } => {
                    if *player == ctx.controller {
                        return false;
                    }
                    // R783005: a set Spell is the Trap played as.
                    if played_type_of(&*ctx.state, event) != Some(CardType::Spell) {
                        return false;
                    }
                    copies_this_turn(ctx) < i64::from(param_or(ctx, "timesPerTurn", cap))
                }
                _ => false,
            }),
        ],
        preview: Some(preview(cap)),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: plagiarism(ONCE),
        radiant: plagiarism(TWICE),
    }
}

/// R767000: kept pre-#7249 fold.
pub fn script_kept_7249() -> CardScripts {
    let kept = |cap: i32| Script {
        triggers: vec![
            TriggerDef::new("plagiarism-bot", &[GameEventType::CardPlayed], move |ctx, event| {
                let GameEvent::CardPlayed { instance_id, .. } = event else {
                    return vec![];
                };
                vec![
                    remember(RememberArgs {
                        key: MEMORY_KEY.to_string(),
                        value: json!({ "turn": ctx.state.turn, "count": copies_this_turn(ctx) + 1 }),
                    }),
                    add_to_hand(json_as(json!({ "copyOf": instance_id }))),
                ]
            })
            .with_when(move |ctx, event| match event {
                GameEvent::CardPlayed { player, def_id, .. } => {
                    if *player == ctx.controller {
                        return false;
                    }
                    if def_of(Some(&*ctx.state), def_id).type_ != CardType::Spell {
                        return false;
                    }
                    copies_this_turn(ctx) < i64::from(cap)
                }
                _ => false,
            }),
        ],
        ..Script::default()
    };
    CardScripts {
        base: kept(ONCE),
        radiant: kept(TWICE),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// A Spell that needs no target.
    const SPELL: &str = "stand-in (0) Spell";
    /// A Unit that needs no target.
    const UNIT: &str = "stand-in (1) 2/2";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "field": [{ "def": ID, "radiant": radiant, "lane": 1 }],
                "library": crate::filler(4),
                "mana": 10,
            },
            "p2": {
                "hand": [SPELL, SPELL, SPELL, SPELL, SPELL, SPELL],
                "library": crate::filler(4),
                "mana": 10,
            },
            "active": "p2",
        }))
    }

    fn copies(s: &Scenario) -> usize {
        s.hand(P1).iter().filter(|card| card.def_id == SPELL).count()
    }

    fn opponents_next_turn(s: &mut Scenario) {
        s.end_turn().end_turn();
        assert_eq!(s.state().active, P2, "the opponent's turn again");
    }

    mod base {
        use super::*;

        #[test]
        fn triggers_once_per_turn_on_enemy_spell() {
            let mut s = board(false);
            s.play(SPELL, json!({}));
            assert_eq!(s.hand(P1).len(), 1);
            assert_eq!(s.hand(P1)[0].def_id, SPELL);
            s.play(SPELL, json!({}));
            assert_eq!(s.hand(P1).len(), 1);
        }

        #[test]
        fn answers_again_on_the_opponents_next_turn() {
            let mut s = board(false);
            s.play(SPELL, json!({}));
            s.play(SPELL, json!({}));
            assert_eq!(copies(&s), 1);
            opponents_next_turn(&mut s);
            s.play(SPELL, json!({}));
            assert_eq!(copies(&s), 2);
            s.play(SPELL, json!({}));
            assert_eq!(copies(&s), 2);
        }

        #[test]
        fn its_controllers_own_spell_is_not_copied() {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": ID }], "hand": [SPELL, UNIT], "mana": 10 },
                "p2": { "hand": [SPELL], "mana": 10 },
                "active": "p1",
            }));
            s.play(SPELL, json!({}));
            assert!(s.hand(P1).iter().all(|card| card.def_id != SPELL), "no copy of its own Spell");
            s.end_turn();
            s.play(SPELL, json!({}));
            assert_eq!(copies(&s), 1, "the opponent's Spell is copied");
        }

        #[test]
        fn an_opponents_unit_play_is_not_copied() {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": ID }], "mana": 10 },
                "p2": { "hand": [UNIT, SPELL], "mana": 10 },
                "active": "p2",
            }));
            s.play(UNIT, json!({}));
            assert!(s.hand(P1).is_empty(), "a Unit play gives nothing");
            s.play(SPELL, json!({}));
            assert_eq!(copies(&s), 1, "the Unit did not use the turn's copy");
            assert_eq!(s.hand(P1).len(), 1);
        }

        #[test]
        fn r783005_a_spell_set_face_down_under_paranoia_is_not_copied() {
            const PARANOIA: &str = "meditative-099"; // Paranoia: lends Cloaked.
            let mut s = scenario(json!({
                "p1": {
                    "field": [{ "def": ID, "lane": 1 }],
                    "library": crate::filler(4),
                    "mana": 10,
                },
                "p2": {
                    "field": [{ "def": PARANOIA, "lane": 1 }],
                    "hand": [SPELL],
                    "library": crate::filler(4),
                    "mana": 10,
                },
                "active": "p2",
            }));
            crate::set_cloaked(&mut s, P2, SPELL, 2);
            assert!(s.hand(P1).is_empty(), "a face-down set is no Spell play");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn is_6_6_and_triggers_twice_per_turn() {
            let mut s = board(true);
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 6, "health": 6 }));
            s.play(SPELL, json!({}));
            assert_eq!(s.hand(P1).len(), 1);
            s.play(SPELL, json!({}));
            assert_eq!(s.hand(P1).len(), 2);
            s.play(SPELL, json!({}));
            assert_eq!(s.hand(P1).len(), 2);
        }

        #[test]
        fn r8854001_a_buffed_cap_copies_a_third_spell() {
            let mut s = board(true);
            step_param(s.card_mut(ID), "timesPerTurn", 1);
            for _ in 0..4 {
                s.play(SPELL, json!({}));
            }
            assert_eq!(copies(&s), 3);
        }

        #[test]
        fn answers_twice_again_on_the_opponents_next_turn() {
            let mut s = board(true);
            s.play(SPELL, json!({}));
            s.play(SPELL, json!({}));
            s.play(SPELL, json!({}));
            assert_eq!(copies(&s), 2);
            opponents_next_turn(&mut s);
            s.play(SPELL, json!({}));
            s.play(SPELL, json!({}));
            assert_eq!(copies(&s), 4);
            s.play(SPELL, json!({}));
            assert_eq!(copies(&s), 4);
        }
    }

    mod r8686001_shows_what_it_remembers {
        use super::*;
        fn board(def: Value) -> Scenario {
            scenario(json!({
                "seed": "remembered",
                "p1": { "field": [def], "hand": [FILLER, FILLER], "library": crate::filler(4), "mana": 10 },
                "p2": idle(),
            }))
        }

        fn shown(label: &str, used: i32, cap: i32) -> Vec<(String, i32, Option<String>)> {
            vec![(label.to_string(), used, Some(format!("{used}/{cap}")))]
        }

        #[test]
        fn r8686001_it_shows_this_turns_uses_of_its_cap_and_forgets_an_earlier_turns() {
            for (radiant, label, cap) in [(false, "Once per turn", 1), (true, "2 times per turn", 2)] {
                let mut s = board(json!({ "def": super::super::ID, "lane": 1, "radiant": radiant }));
                let id = s.card(super::super::ID).id.clone();
                assert_eq!(crate::preview_seen(&s, P1, &id), shown(label, 0, cap));
                let turn = s.state().turn;
                crate::remembering(&mut s, &id, super::super::MEMORY_KEY, json!({ "turn": turn, "count": 1 }));
                assert_eq!(crate::preview_seen(&s, P2, &id), shown(label, 1, cap));
                crate::remembering(&mut s, &id, super::super::MEMORY_KEY, json!({ "turn": turn - 1, "count": 1 }));
                assert_eq!(crate::preview_seen(&s, P1, &id), shown(label, 0, cap));
            }
        }
    }
}
