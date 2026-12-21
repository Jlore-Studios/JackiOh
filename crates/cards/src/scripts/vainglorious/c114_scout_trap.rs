//! SPEC §8.16 VG #114 Scout Trap (R5865100, R7774010, R1125, R427, R2198003, R61, R8566011).
//! `scoutsPlays` (R7774010): while it stands face-down, after each action the opponent's hand cards the
//! Pareto judge (R1125) calls optimal in their main phase are revealed to its controller (R5865300), and
//! each opponent play is judged as it is made.
//! It answers §10.5 step 7's `cardResolved` (R427) of an opponent's Unit the judge called optimal, still on
//! the field: `damage` to it; the Radiant face's hits the permanents beside it too, as a Spell's Cleave
//! (R2198003). Every other play leaves it armed (R61).

use jackioh_engine::effects::{TargetSpec, adjacent_permanents_to_aimed, damage};
use jackioh_engine::prelude::*;
use jackioh_engine::query::played_type_of;
use jackioh_engine::subsystems::pareto::judged_optimal;

pub const ID: &str = "vainglorious-114";

/// R7774010: an opponent's Unit, still in play, judged optimal as it was played.
pub(crate) fn scouted_play(ctx: &EffectContext<'_>, event: &GameEvent, types: &[CardType]) -> bool {
    let GameEvent::CardResolved {
        player,
        instance_id,
        permanent,
        ..
    } = event
    else {
        return false;
    };
    *player != ctx.controller
        && *permanent
        && played_type_of(ctx.state, event).is_some_and(|played| types.contains(&played))
        && judged_optimal(ctx.state, instance_id)
}

fn hit(id: &str, amount: i32) -> Effect {
    damage(json_as(json!({ "to": { "of": "instance", "instanceId": id }, "amount": amount })))
}

fn scout_trap(cleave: bool) -> Script {
    let trigger = TriggerDef::new("scout-trap", &[GameEventType::CardResolved], move |ctx, event| {
        let GameEvent::CardResolved { instance_id, .. } = event else {
            return Vec::new();
        };
        let amount = param(&*ctx, "damage");
        let mut effects = vec![hit(instance_id, amount)];
        if cleave {
            let spec: TargetSpec = json_as(json!({ "of": "instance", "instanceId": instance_id }));
            effects.extend(
                adjacent_permanents_to_aimed(&*ctx, &spec, &BoardScope::default(), TargetAim::Harm)
                    .iter()
                    .map(|beside| hit(&beside.id, amount)),
            );
        }
        effects
    })
    .with_when(|ctx, event| scouted_play(ctx, event, &[CardType::Unit]));
    Script {
        static_flags: Some(StaticFlags {
            scouts_plays: Some(true),
            ..StaticFlags::default()
        }),
        triggers: vec![trigger],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: scout_trap(false),
        radiant: scout_trap(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::subsystems::pareto::scouted_ids;

    const BIG: &str = "stand-in (1) 9/20";
    const SMALL: &str = "stand-in (1) 1/1";
    const SIDE: &str = "stand-in (1) 2/20";
    const FLASHBACK_BIG: &str = "stand-in (1) 9/20 Flashback";

    fn scouted(radiant: bool, p2_field: Value) -> Scenario {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": {
                "hand": [FILLER],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": false }],
                "library": filler(6),
            },
            "p2": { "hand": [BIG, SMALL], "field": p2_field, "library": filler(6) },
        }));
        s.state_mut().players[P2].auto_end_turn = Some(false);
        s
    }

    fn play(s: &mut Scenario, def: &str, zone: i32) -> String {
        let id = s.hand(P2).iter().find(|card| card.def_id == def).expect("in hand").id.clone();
        s.play(&id, json!({ "zone": zone }));
        id
    }

    fn set(s: &Scenario) -> bool {
        s.backrow(P1, 1).is_some_and(|card| card.def_id == ID && card.face_up != Some(true))
    }

    mod base {
        use super::*;

        #[test]
        fn r7774010_r5865300_after_their_action_its_controller_sees_their_optimal_card() {
            let mut s = scouted(false, json!([]));
            let big = s.hand(P2).iter().find(|card| card.def_id == BIG).expect("Big").id.clone();
            assert_eq!(scouted_ids(s.state(), P1), vec![big.clone()]);
            assert!(scouted_ids(s.state(), P2).is_empty(), "the opponent scouts nothing");
            play(&mut s, SMALL, 1);
            let shown: Vec<String> = s
                .view(P1)
                .opponent
                .revealed_hand
                .unwrap_or_default()
                .into_iter()
                .map(|card| card.card.instance_id)
                .collect();
            assert_eq!(shown, vec![big]);
        }

        /// R8566011: on its controller's own turn it shows the card their opponent would play best, before
        /// that opponent's turn comes.
        #[test]
        fn r8566011_on_its_controllers_turn_it_reveals_the_card_the_opponent_would_play_best() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [FILLER, FILLER],
                    "backrow": [{ "def": ID, "faceUp": false }],
                    "library": filler(6),
                },
                "p2": { "hand": [BIG, SMALL], "library": filler(6) },
            }));
            s.state_mut().players[P1].auto_end_turn = Some(false);
            assert_eq!(s.state().active, P1);
            let big = s.hand(P2).iter().find(|card| card.def_id == BIG).expect("Big").id.clone();
            assert_eq!(scouted_ids(s.state(), P1), vec![big.clone()]);
            let filler = s.hand(P1)[0].id.clone();
            s.play(&filler, json!({}));
            let shown: Vec<String> = s
                .view(P1)
                .opponent
                .revealed_hand
                .unwrap_or_default()
                .into_iter()
                .map(|card| card.card.instance_id)
                .collect();
            assert_eq!(shown, vec![big]);
            assert!(
                s.view(P2).opponent.revealed_hand.unwrap_or_default().is_empty(),
                "p2 scouts nothing"
            );
        }

        #[test]
        fn r7774010_a_weaker_play_leaves_it_armed() {
            let mut s = scouted(false, json!([]));
            let small = play(&mut s, SMALL, 1);
            assert!(set(&s));
            s.expect_in_zone(&small, "field");
        }

        #[test]
        fn r7774010_the_optimal_unit_played_takes_7() {
            let mut s = scouted(false, json!([]));
            let big = play(&mut s, BIG, 2);
            assert!(!set(&s), "it fired");
            assert_eq!(s.card(&big).damage, 7);
        }

        /// R5865300's list holds hand cards only, so an optimal play from the graveyard is never revealed.
        #[test]
        fn r7774010_r5865300_an_optimal_play_from_the_graveyard_is_revealed_nowhere() {
            let mut s = scenario(json!({
                "active": "p2",
                "p1": {
                    "hand": [FILLER],
                    "backrow": [{ "def": ID, "faceUp": false }],
                    "library": filler(6),
                },
                "p2": { "hand": [SMALL], "graveyard": [FLASHBACK_BIG], "library": filler(6) },
            }));
            s.state_mut().players[P2].auto_end_turn = Some(false);
            let big = s.state().players[P2].graveyard[0].id.clone();
            assert_eq!(
                jackioh_engine::subsystems::pareto::optimal_play_ids(s.state(), P2),
                vec![big.clone()],
                "PREMISE: its Flashback play from the graveyard is the optimal one"
            );
            assert!(scouted_ids(s.state(), P1).is_empty());
            play(&mut s, SMALL, 1);
            assert_eq!(s.state().players[P2].revealed_hand_cards, None);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r2198003_the_optimal_unit_and_the_permanents_beside_it_take_14() {
            let mut s = scouted(true, json!([{ "def": SIDE, "lane": 1 }, { "def": SIDE, "lane": 3 }]));
            let big = play(&mut s, BIG, 2);
            assert!(!set(&s), "it fired");
            assert_eq!(s.card(&big).damage, 14);
            for lane in [1, 3] {
                let side = s.unit_at(P2, lane).id;
                assert_eq!(s.card(&side).damage, 14);
            }
        }
    }
}
