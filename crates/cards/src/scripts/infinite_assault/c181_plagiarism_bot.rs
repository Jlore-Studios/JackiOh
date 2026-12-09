//! SPEC §8.13 IA #181 Plagiarism Bot (R4577000, R4592000, R4592002).

use jackioh_engine::catalog::def_of;
use jackioh_engine::effects::{RememberArgs, add_to_hand, remember};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-181";

const MEMORY_KEY: &str = "plagiarism";

const ONCE: i64 = 1;
const TWICE: i64 = 2;

/// The copies made this turn, from the card's own memory; a count from an earlier turn is no count.
fn copies_this_turn(ctx: &EffectContext<'_>) -> i64 {
    let Some(remembered) = recalled(ctx, MEMORY_KEY) else {
        return 0;
    };
    if remembered.get("turn").and_then(Value::as_i64) != Some(i64::from(ctx.state.turn)) {
        return 0;
    }
    remembered.get("count").and_then(Value::as_i64).unwrap_or(0)
}

fn plagiarism(cap: i64) -> Script {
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
                GameEvent::CardPlayed { player, def_id, .. } => {
                    if *player == ctx.controller {
                        return false;
                    }
                    if def_of(Some(&*ctx.state), def_id).type_ != CardType::Spell {
                        return false;
                    }
                    copies_this_turn(ctx) < cap
                }
                _ => false,
            }),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: plagiarism(ONCE),
        radiant: plagiarism(TWICE),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use crate::scenario;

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
}
