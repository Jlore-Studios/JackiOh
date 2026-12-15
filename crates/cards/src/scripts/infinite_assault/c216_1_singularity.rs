//! IA #216.1 Singularity (SPEC §8.13 row 216.1, R4577000, R4593005, R7203003).
//! "In N turns" starts when the token arrives: its `Summoned` plants the arrival controller's
//! watched `delay` (R1181000) with a badge (R169), so it drops when the token leaves the field
//! (R174); due, its controller wins, the win naming the token on `gameOver` (R7053001).

use jackioh_engine::effects::{delay, win_game};
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-216-1";

const BADGE: &str = "Singularity: you win the game";
const STEP: &str = "singularity";

fn arrived(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let Some(me) = ctx.live_self() else {
        return false;
    };
    matches!(event, GameEvent::Summoned { instance_id, .. } if *instance_id == me.id)
}

fn singularity() -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("singularity", &[GameEventType::Summoned], |ctx, _event| {
                let Some(me) = ctx.live_self() else {
                    return vec![];
                };
                let id = me.id.clone();
                vec![delay(json_as(json!({
                    "at": { "phase": "start", "player": "self" },
                    "step": STEP,
                    "turns": param(&*ctx, "turns"),
                    "label": BADGE,
                    "watch": id,
                })))]
            })
            .with_when(arrived),
        ],
        delayed: Some(hook(|_ctx| vec![win_game(json_as(json!({})))])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // The same script: the Radiant face's 4 turns are its declared `turns`.
    let radiant = singularity();
    CardScripts {
        base: singularity(),
        radiant,
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const SPELL: &str = "infiniteassault-216"; // The Singularity: summons this token.

    fn summoned(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": SPELL, "radiant": radiant }, HIT_JOB, FILLER],
                "library": crate::filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        s.play(SPELL, json!({}));
        s
    }

    fn turns_to_win(s: &mut Scenario, bound: usize) -> (usize, Option<Winner>) {
        for turns in 1..=bound {
            next_turn_of(s, P1);
            if let Some(result) = s.state().result {
                return (turns, Some(result.winner));
            }
        }
        (bound, None)
    }

    /// R7053001: the last `gameOver`'s `wonBy`.
    fn won_by(events: &[GameEvent]) -> Option<String> {
        events.iter().rev().find_map(|event| match event {
            GameEvent::GameOver { won_by, .. } => Some(won_by.clone()),
            _ => None,
        })?
    }

    mod base {
        use super::*;

        #[test]
        fn r7053001_its_win_names_it() {
            let mut s = summoned(false, "singularity-win-base");
            assert_eq!(s.unit_at(P1, 1).def_id, ID);
            assert_eq!(turns_to_win(&mut s, 7), (5, Some(Winner::P1)));
            let result = s.state().result.expect("the game is over");
            assert_eq!(result.reason, GameOverReason::WonByEffect);
            assert_eq!(won_by(s.events()).as_deref(), Some(ID), "the token, not the Spell that summoned it");
        }

        #[test]
        fn r4593005_p1_wins_at_the_5th_own_start() {
            let mut s = summoned(false, "singularity-win-base");
            assert_eq!(s.unit_at(P1, 1).def_id, ID);
            assert_eq!(turns_to_win(&mut s, 7), (5, Some(Winner::P1)));
        }

        #[test]
        fn r4593005_nothing_is_won_once_it_leaves_the_field() {
            let mut s = summoned(false, "singularity-win-gone");
            let unit = s.unit_at(P1, 1);
            s.play(HIT_JOB, pick::targets(pick::instance(&unit)));
            assert_eq!(turns_to_win(&mut s, 7), (7, None));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4593005_p1_wins_at_the_4th_own_start() {
            let mut s = summoned(true, "singularity-win-radiant");
            assert_eq!(turns_to_win(&mut s, 6), (4, Some(Winner::P1)));
        }
    }
}
