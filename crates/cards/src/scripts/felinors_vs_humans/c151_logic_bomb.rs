//! SPEC §8.14 FvH #151 Plagiarized: Logic Bomb, a frozen copy of IA #141 Logic Bomb (R2195003, FV4), a card
//! of the held Felinors vs Humans set, built by #5235.
//!
//! The code is a copy of the IA card's as it stood when the set was founded, not a re-export, so a later IA
//! patch does not move it (R2195003). Its `ID` is its own, so every read of it names this card; it is named
//! `Plagiarized: Logic Bomb`, tagged Plagiarized only, and a token it makes stays the IA token. Its change
//! from IA #141: none. The IA file's notes, as they stood:
//!
//! SPEC §8.13 IA #141 Logic Bomb ((2) Unit, Epic, 0/6 → 0/12), a card of the held Infinite Assault set (R4577000).
//!   Base:    "Can't attack. In 3 turns: Destroy every enemy Unit."
//!   Radiant: "Can't attack. In 2 turns: Destroy every enemy Unit."
//!
//! M+ #4 Supply Drop's shape: its arrival arms a `delay` for the start of the controller's Nth turn
//! (played or summoned, R5475000), watching the bomb itself — killing the bomb defuses it (R4590007,
//! R78). When it fires it destroys the Units of whoever does not control the bomb then: the enemy
//! side while the bomb is the caster's, the caster's own once stolen. Can't attack is catalog data.

use jackioh_engine::effects::{delay, destroy_all};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-151";

/// The step answering the armed countdown.
const DETONATE: &str = "detonate";

/// "In 3 turns" (base) or "In 2 turns" (Radiant): the card's declared `turns`, in the controller's
/// own turns (R1181000).
fn bomb_cry() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let Some(this) = &ctx.self_ else {
                return vec![];
            };
            let turns = param(&*ctx, "turns");
            vec![delay(json_as(json!({
                "at": { "phase": "start", "player": "self" },
                "turns": turns,
                "step": DETONATE,
                "hook": RESUME_HOOK,
                "data": { "instanceId": this.id },
                "watch": this.id,
                // The badge adds the countdown ("in 3 turns") to the label itself.
                "label": "Plagiarized: Logic Bomb: destroys every enemy Unit",
            })))]
        })),
        resume: IndexMap::from([(
            DETONATE,
            hook(|ctx| {
                let instance_id = ctx.data.get("instanceId").and_then(Value::as_str);
                let bomb = instance_id.and_then(|id| find_instance(&*ctx.state, id));
                let Some(bomb) = bomb else {
                    return vec![];
                };
                // R4590007: the Units of whoever does not control the bomb when it fires.
                let side = if bomb.controller == ctx.controller {
                    "enemy"
                } else {
                    "self"
                };
                vec![destroy_all(json_as(json!({
                    "side": side,
                    "rows": ["units"],
                })))]
            }),
        )]),
        ..Script::default()
    }
}

/// This card arrived on the field (played or summoned, R5475000): its `Summoned` names its own id.
fn arrived(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let Some(me) = ctx.live_self() else {
        return false;
    };
    matches!(event, GameEvent::Summoned { instance_id, .. } if *instance_id == me.id)
}

/// "In 3 turns" (base) or "In 2 turns" (Radiant): IA #205 Doomsday Clock's shape (R4593005): the
/// arrival plants the arrival controller's watched `delay` of the declared `turns`.
fn bomb() -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("logic-bomb", &[GameEventType::Summoned], |ctx, _event| {
                let Some(me) = ctx.live_self() else {
                    return vec![];
                };
                let id = me.id.clone();
                let turns = param(&*ctx, "turns");
                vec![delay(json_as(json!({
                    "at": { "phase": "start", "player": "self" },
                    "turns": turns,
                    "step": DETONATE,
                    "hook": RESUME_HOOK,
                    "data": { "instanceId": id },
                    "watch": id,
                    // The badge adds the countdown ("in 3 turns") to the label itself.
                    "label": "Plagiarized: Logic Bomb: destroys every enemy Unit",
                })))]
            })
            .with_when(arrived),
        ],
        resume: IndexMap::from([(
            DETONATE,
            hook(|ctx| {
                let instance_id = ctx.data.get("instanceId").and_then(Value::as_str);
                let bomb = instance_id.and_then(|id| find_instance(&*ctx.state, id));
                let Some(bomb) = bomb else {
                    return vec![];
                };
                // R4590007: the Units of whoever does not control the bomb when it fires.
                let side = if bomb.controller == ctx.controller {
                    "enemy"
                } else {
                    "self"
                };
                vec![destroy_all(json_as(json!({
                    "side": side,
                    "rows": ["units"],
                })))]
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // The Radiant face's 2 is its declared `turns`.
    let base = bomb();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: until issue #5475 the countdown armed only in the Cry, so a summoned, copied or
/// reborn bomb never counted down; `KEPT_SCRIPTS` folds those replays under it.
pub fn script_kept_5475() -> CardScripts {
    CardScripts {
        base: bomb_cry(),
        radiant: bomb_cry(),
    }
}

// FvH #151 Plagiarized: Logic Bomb — SPEC §8.14 row 151; IA #141's tests (SPEC §8.13 row 141, R4590007),
// and R5475000's, on this card.
#[cfg(test)]
mod tests {
    use super::ID;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const FILLER: &str = "core-005"; // Stockpile: Draw 2. Heal your hero 2.
    const HIT_JOB: &str = "core-016"; // Hit Job: Destroy a Unit.
    const PHOENIX: &str = "felinorsvshumans-195"; // Plagiarized: Phoenix Protocol: Cry: Give your other Units Reborn.
    const REDUNDANT_COPY: &str = "felinorsvshumans-133"; // Plagiarized: Redundant Copy: when a friendly Unit dies, summon a copy of it.
    const DEEPFAKE: &str = "felinorsvshumans-143"; // Plagiarized: Deepfake: summon a copy of an enemy Unit for yourself.

    fn board(radiant: bool, seed: &str, p2_hand: Value) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "mana": 10,
                "library": crate::filler(4),
            },
            "p2": { "hand": p2_hand, "field": [VANILLA, VANILLA], "mana": 10, "library": crate::filler(4) },
        }))
    }

    /// `GameState.turn` counts player-turns: a round is p1's and p2's.
    const PLAYER_TURNS_A_ROUND: i32 = 2;

    /// Both sides pass `rounds` full rounds (p1 then p2).
    fn pass_rounds(s: &mut Scenario, rounds: usize) {
        for _ in 0..rounds {
            s.end_turn().end_turn();
        }
    }

    fn p1_badges(s: &Scenario, viewer: PlayerId) -> Vec<String> {
        let view = s.view(viewer);
        let seat = if viewer == P1 { view.you } else { view.opponent };
        seat.modifiers.into_iter().map(|badge| badge.label).collect()
    }

    fn enemy_units(s: &Scenario) -> usize {
        jackioh_engine::zones::units_on_field_of(s.state(), P2).len()
    }

    fn own_units(s: &Scenario) -> usize {
        jackioh_engine::zones::units_on_field_of(s.state(), P1).len()
    }

    /// A bomb put on the field by a summon, not a play, on P1's side: the set trap copies the
    /// bomb that died (the issue's example). The second Hit Job is for the defused test's copy.
    fn summoned(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [HIT_JOB, HIT_JOB, FILLER],
                "field": [{ "def": ID, "radiant": radiant }],
                "backrow": [{ "def": REDUNDANT_COPY, "faceUp": false, "lane": 1 }],
                "mana": 10,
                "library": crate::filler(4),
            },
            "p2": { "hand": [FILLER], "field": [VANILLA, VANILLA], "mana": 10, "library": crate::filler(4) },
        }));
        let bomb = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&bomb)));
        s
    }

    mod base {
        use super::*;

        #[test]
        fn r4590007_it_fires_on_turn_3_not_turn_2_and_shows_a_badge() {
            let mut s = board(false, "logic-bomb", json!([FILLER]));
            s.play(ID, json!({ "zone": 1 }));
            let played_on = s.state().turn;
            assert_eq!(
                p1_badges(&s, P1),
                vec!["Plagiarized: Logic Bomb: destroys every enemy Unit in 3 turns".to_string()]
            );
            pass_rounds(&mut s, 2);
            assert_eq!(s.state().turn, played_on + 2 * PLAYER_TURNS_A_ROUND);
            assert_eq!(enemy_units(&s), 2, "alive at the start of p1's second turn after it");
            s.end_turn().end_turn();
            assert_eq!(s.state().turn, played_on + 3 * PLAYER_TURNS_A_ROUND);
            assert_eq!(enemy_units(&s), 0, "destroyed at the start of p1's third turn after it");
        }

        #[test]
        fn r4590007_it_is_defused_when_the_bomb_is_killed() {
            let mut s = board(false, "logic-bomb-defused", json!([HIT_JOB, FILLER]));
            s.play(ID, json!({ "zone": 1 }));
            s.end_turn();
            let bomb = s.unit_at(P1, 1);
            s.play(HIT_JOB, pick::targets(pick::instance(&bomb)));
            s.expect_in_zone(&bomb, "graveyard");
            s.end_turn();
            pass_rounds(&mut s, 3);
            assert_eq!(enemy_units(&s), 2, "the defused bomb destroys nothing");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4590007_it_fires_a_turn_earlier() {
            let mut s = board(true, "logic-bomb-radiant", json!([FILLER]));
            s.play(ID, json!({ "zone": 1 }));
            let played_on = s.state().turn;
            pass_rounds(&mut s, 1);
            assert_eq!(s.state().turn, played_on + PLAYER_TURNS_A_ROUND);
            assert_eq!(enemy_units(&s), 2, "alive at the start of p1's first turn after it");
            s.end_turn().end_turn();
            assert_eq!(s.state().turn, played_on + 2 * PLAYER_TURNS_A_ROUND);
            assert_eq!(enemy_units(&s), 0, "destroyed at the start of p1's second turn after it");
        }
    }

    mod arrival {
        use super::*;

        #[test]
        fn r5475000_a_summoned_bomb_fires_on_its_controller_3rd_turn_and_shows_a_badge() {
            let mut s = summoned(false, "logic-bomb-summoned");
            let arrived_on = s.state().turn;
            assert_eq!(
                p1_badges(&s, P1),
                vec!["Plagiarized: Logic Bomb: destroys every enemy Unit in 3 turns".to_string()]
            );
            pass_rounds(&mut s, 2);
            assert_eq!(s.state().turn, arrived_on + 2 * PLAYER_TURNS_A_ROUND);
            assert_eq!(enemy_units(&s), 2, "alive at the start of p1's second turn after it");
            s.end_turn().end_turn();
            assert_eq!(s.state().turn, arrived_on + 3 * PLAYER_TURNS_A_ROUND);
            assert_eq!(enemy_units(&s), 0, "destroyed at the start of p1's third turn after it");
        }

        #[test]
        fn r5475000_a_summoned_radiant_bomb_fires_on_the_2nd_turn() {
            let mut s = summoned(true, "logic-bomb-summoned-radiant");
            let arrived_on = s.state().turn;
            pass_rounds(&mut s, 1);
            assert_eq!(s.state().turn, arrived_on + PLAYER_TURNS_A_ROUND);
            assert_eq!(enemy_units(&s), 2, "alive at the start of p1's first turn after it");
            s.end_turn().end_turn();
            assert_eq!(s.state().turn, arrived_on + 2 * PLAYER_TURNS_A_ROUND);
            assert_eq!(enemy_units(&s), 0, "destroyed at the start of p1's second turn after it");
        }

        #[test]
        fn r5475000_a_summoned_bomb_killed_before_it_fires_is_defused() {
            let mut s = summoned(false, "logic-bomb-summoned-defused");
            let bomb = s.unit_at(P1, 1);
            s.play(HIT_JOB, pick::targets(pick::instance(&bomb)));
            s.expect_in_zone(&bomb, "graveyard");
            pass_rounds(&mut s, 3);
            assert_eq!(enemy_units(&s), 2, "the defused bomb destroys nothing");
        }

        #[test]
        fn r5475000_a_reborn_bomb_starts_a_fresh_countdown() {
            let mut s = scenario(json!({
                "seed": "logic-bomb-reborn",
                "p1": { "hand": [ID, PHOENIX, HIT_JOB, FILLER], "mana": 10, "library": crate::filler(6) },
                "p2": { "hand": [FILLER], "field": [VANILLA, VANILLA], "mana": 10, "library": crate::filler(4) },
            }));
            s.play(ID, json!({ "zone": 1 }));
            s.play(PHOENIX, json!({ "zone": 2 }));
            let bomb = s.unit_at(P1, 1);
            s.play(HIT_JOB, pick::targets(pick::instance(&bomb)));
            // Reborn brings the bomb back: the return arms a fresh countdown.
            let back = s.unit_at(P1, 1);
            assert_eq!(back.def_id, ID);
            let returned_on = s.state().turn;
            assert_eq!(
                p1_badges(&s, P1),
                vec!["Plagiarized: Logic Bomb: destroys every enemy Unit in 3 turns".to_string()]
            );
            pass_rounds(&mut s, 2);
            assert_eq!(enemy_units(&s), 2, "alive at the start of p1's second turn after the return");
            s.end_turn().end_turn();
            assert_eq!(s.state().turn, returned_on + 3 * PLAYER_TURNS_A_ROUND);
            assert_eq!(enemy_units(&s), 0, "destroyed at the start of p1's third turn after the return");
        }

        #[test]
        fn r5475000_a_summoned_copy_counts_its_arrival_controller_turns() {
            let mut s = scenario(json!({
                "seed": "logic-bomb-copy-side",
                "p1": { "hand": [{ "def": DEEPFAKE, "radiant": true }, FILLER], "field": [VANILLA], "mana": 10, "library": crate::filler(4) },
                "p2": { "hand": [FILLER], "field": [{ "def": ID }, VANILLA], "mana": 10, "library": crate::filler(4) },
            }));
            // A copy of the opponent's bomb summoned on P1's side: P1's arrival, P1's turns. The
            // Radiant face copies with no Brittle, so the copy is a plain bomb.
            let source = s.unit_at(P2, 1);
            s.play(
                DEEPFAKE,
                json!({ "targets": [{ "pick": "instance", "instanceId": source.id }] }),
            );
            let arrived_on = s.state().turn;
            pass_rounds(&mut s, 2);
            assert_eq!(s.state().turn, arrived_on + 2 * PLAYER_TURNS_A_ROUND);
            assert_eq!(enemy_units(&s), 2, "p2's Units alive at the start of p1's second turn after it");
            assert_eq!(own_units(&s), 2, "p1's own Units alive then too");
            s.end_turn().end_turn();
            assert_eq!(s.state().turn, arrived_on + 3 * PLAYER_TURNS_A_ROUND);
            assert_eq!(enemy_units(&s), 0, "p2's Units destroyed at the start of p1's third turn after it");
            assert_eq!(own_units(&s), 2, "p1's own Units survive: R4590007's side rule");
        }
    }
}
