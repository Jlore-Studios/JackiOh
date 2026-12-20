//! SPEC §8.16 VG #39 Coldlight Joracle (R5865657, R783012).
//! "Each player draws 2": its controller's draws, then the opponent's, each "draw 2" two draws (§2.4).
//! The Radiant face's Flashback is catalog data (R783012): played again from the graveyard once.

use jackioh_engine::effects::draw;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-039";

/// The printed `draw`, for a replay folding a definition without it (R2657006).
const DRAWS: i32 = 2;

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let count = param_or(&*ctx, "draw", DRAWS);
            vec![
                draw(json_as(json!({ "count": count, "player": "self" }))),
                draw(json_as(json!({ "count": count, "player": "enemy" }))),
            ]
        })),
        ..Script::default()
    };
    // Same script: the Radiant face's stats and Flashback are catalog data.
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    fn joracle(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": super::ID, "radiant": radiant }], "library": filler(6) },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }))
    }

    fn drawn_by(s: &Scenario, player: PlayerId) -> Vec<usize> {
        s.events()
            .iter()
            .enumerate()
            .filter(|(_, event)| matches!(event, GameEvent::Drawn { player: who, .. } if *who == player))
            .map(|(at, _)| at)
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r5865657_each_player_draws_two_its_controller_first() {
            let mut s = joracle(false);
            s.play(super::super::ID, json!({ "zone": 1 }));
            assert_eq!(s.hand(P1).len(), 2);
            assert_eq!(s.hand(P2).len(), 3);
            let (mine, theirs) = (drawn_by(&s, P1), drawn_by(&s, P2));
            assert_eq!((mine.len(), theirs.len()), (2, 2));
            assert!(mine.iter().max() < theirs.iter().min());
        }

        #[test]
        fn r5865657_it_has_no_flashback_so_it_stays_in_the_graveyard() {
            let s = scenario(json!({
                "p1": { "hand": [FILLER], "graveyard": [super::super::ID], "library": filler(6) },
                "p2": { "hand": [FILLER], "library": filler(6) },
            }));
            let id = s.pile(P1, "graveyard")[0].id.clone();
            assert!(!s.can_play(&id));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865657_r783012_flashback_plays_it_again_from_the_graveyard_and_both_draw_again() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [FILLER],
                    "graveyard": [{ "def": super::super::ID, "radiant": true }],
                    "library": filler(6),
                },
                "p2": { "hand": [FILLER], "library": filler(6) },
            }));
            let id = s.pile(P1, "graveyard")[0].id.clone();
            let play = s.plays_of(&id).into_iter().next().expect("Flashback offers it from the graveyard");
            s.act(play, P1, "flashback");
            assert_eq!(s.card(&id).zone.z(), ZoneName::Field);
            assert_eq!(s.hand(P1).len(), 3);
            assert_eq!(s.hand(P2).len(), 3);
        }
    }
}
