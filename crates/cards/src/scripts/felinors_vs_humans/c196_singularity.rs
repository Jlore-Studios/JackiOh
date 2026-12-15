//! SPEC §8.14 FvH #196 Plagiarized: Singularity, a frozen copy of IA #216.1 (R2195003, R4577000, FV4; §8.13,
//! R5235001, R380, R1420, R5113000).
//! Differs from IA: a Mythic card, not a token, tagged Plagiarized and Wincon (FV4's one exception, so M+ #1
//! Bob's Plan's pool holds it), Immutable on both faces, played from the hand.
//! "In N turns" starts when it arrives (R4593005): the arrival's `Summoned` names it, and the trigger plants
//! the controller's watched `delay` (R1181000) of the declared `turns` with a badge, so it drops when the
//! card leaves the field (R174); due, its controller wins, the win naming it on `gameOver` (R7053001).

use jackioh_engine::effects::{delay, win_game};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-196";

/// The countdown's badge (R169), naming the card.
const BADGE: &str = "Plagiarized: Singularity: you win the game";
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

// IA #216.1's tests (R4593005), on this card.
#[cfg(test)]
mod tests {
    use jackioh_engine::catalog::def_of;
    use crate::testing::*;

    use super::ID;

    /// FV4: a card of its own, played from the hand (IA #216.1 is a token IA #216 summons); its
    /// countdown starts as it arrives, played or summoned (R4593005).
    fn played(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, HIT_JOB, FILLER],
                "library": crate::filler(6),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    /// FV4: a Mythic card, not a token, tagged Plagiarized and Wincon, Immutable on the field.
    fn expect_a_mythic_immutable_card(radiant: bool, seed: &str) {
        let s = played(radiant, seed);
        let unit = s.unit_at(P1, 1);
        assert_eq!(unit.def_id, ID);
        assert!(is_immutable(s.state(), &unit), "radiant {radiant}");
        let def = def_of(Some(s.state()), ID);
        assert!(!def.is_token());
        assert_eq!(def.rarity, Rarity::Mythic);
        assert_eq!(def.tags, vec![Tag::Plagiarized, Tag::Wincon]);
    }

    /// How many of p1's own turns pass after the play before the game is won, and the winner.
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
        fn r4593005_p1_wins_at_the_5th_own_start() {
            let mut s = played(false, "singularity-win-base");
            assert_eq!(s.unit_at(P1, 1).def_id, ID);
            assert_eq!(turns_to_win(&mut s, 7), (5, Some(Winner::P1)));
        }

        #[test]
        fn r7053001_its_win_names_it() {
            let mut s = played(false, "singularity-win-base");
            assert_eq!(turns_to_win(&mut s, 7), (5, Some(Winner::P1)));
            let result = s.state().result.expect("the game is over");
            assert_eq!(result.reason, GameOverReason::WonByEffect);
            assert_eq!(won_by(s.events()).as_deref(), Some(ID));
        }

        #[test]
        fn r4593005_nothing_is_won_once_it_leaves_the_field() {
            let mut s = played(false, "singularity-win-gone");
            let unit = s.unit_at(P1, 1);
            s.play(HIT_JOB, pick::targets(pick::instance(&unit)));
            assert_eq!(turns_to_win(&mut s, 7), (7, None));
        }

        #[test]
        fn fv4_a_mythic_immutable_card_played_from_the_hand() {
            expect_a_mythic_immutable_card(false, "singularity-card-base");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4593005_p1_wins_at_the_4th_own_start() {
            let mut s = played(true, "singularity-win-radiant");
            assert_eq!(turns_to_win(&mut s, 6), (4, Some(Winner::P1)));
        }

        #[test]
        fn fv4_a_mythic_immutable_card_played_from_the_hand() {
            expect_a_mythic_immutable_card(true, "singularity-card-radiant");
        }
    }
}
