//! SPEC §8.13 IA #4 Wave Spawner (R4577000).
//! S T-AI-8's end-of-turn summon of IA #4.1, behind `played_ids_this_turn`: a play the game still holds that
//! is Created (R943) counts, this one among them; a token gone (R11) is not read (R4577005).
//! R64: the Drone is summoned into the leftmost open unit zone.
//! R9023000: a check once the condition is met, for its controller alone (a face-down card's back hides that it is Created).

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-004";

/// IA #4.1 Drone.
const DRONE: &str = "infiniteassault-004-1";

const DRONES: i32 = 1;
const RADIANT_DRONES: i32 = 2;

fn played_a_created_card(state: &GameState, player: PlayerId) -> bool {
    played_ids_this_turn(state, player)
        .iter()
        .filter_map(|id| find_instance(state, id))
        .any(is_created)
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        let own_play = ctx.zone == ConditionZone::Hand && is_created(ctx.self_);
        let met = ctx.your_turn && (own_play || played_a_created_card(ctx.state, ctx.controller));
        vec![met_preview("played a Created card this turn", met)]
    })
}

fn spawner(drones: i32) -> Script {
    Script {
        end_of_turn: Some(hook(move |ctx| {
            if !played_a_created_card(ctx.state, ctx.controller) {
                return vec![];
            }
            (0..param_or(&*ctx, "drones", drones))
                .map(|_| summon(json_as(json!({ "defId": DRONE, "player": "self" }))))
                .collect()
        })),
        preview: Some(preview()),
        preview_private: true,
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: spawner(DRONES),
        radiant: spawner(RADIANT_DRONES),
    }
}

#[cfg(test)]
mod tests {
    use super::{DRONE, ID};
    use crate::testing::*;

    const SPELL: &str = "stand-in (0) Spell";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": SPELL, "created": true }, SPELL],
                "field": [card_spec(ID, radiant)],
                "library": crate::filler(2),
            },
            "p2": { "hand": [SPELL], "library": crate::filler(2) },
        }))
    }

    fn drones(s: &Scenario) -> Vec<CardInstance> {
        active_units_of(s.state(), P1)
            .into_iter()
            .filter(|unit| unit.def_id == DRONE)
            .cloned()
            .collect()
    }

    fn play_the_created_one(s: &mut Scenario) {
        let made = s
            .hand(P1)
            .into_iter()
            .find(|card| card.created == Some(true))
            .expect("the Created card");
        s.play(&made, json!({}));
    }

    fn play_the_dealt_one(s: &mut Scenario) {
        let dealt = s
            .hand(P1)
            .into_iter()
            .find(|card| card.created != Some(true))
            .expect("the dealt card");
        s.play(&dealt, json!({}));
    }

    mod base {
        use super::*;

        #[test]
        fn a_created_card_played_this_turn_summons_a_drone_at_its_end() {
            let mut s = board(false);
            play_the_created_one(&mut s);
            assert!(drones(&s).is_empty(), "not before the end of turn");
            s.end_turn();
            let drones = drones(&s);
            assert_eq!(drones.len(), 1);
            for drone in nonempty(drones, "the Drone") {
                assert!(!drone.radiant);
            }
        }

        #[test]
        fn a_dealt_card_or_no_play_summons_nothing() {
            let mut s = board(false);
            play_the_dealt_one(&mut s);
            s.end_turn();
            assert!(drones(&s).is_empty());
            let mut quiet = board(false);
            quiet.end_turn();
            assert!(drones(&quiet).is_empty());
        }

        #[test]
        fn r4577005_a_created_wave_spawner_reads_its_own_play() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": ID, "created": true }], "library": crate::filler(2) },
                "p2": { "hand": [SPELL], "library": crate::filler(2) },
            }));
            s.play(ID, json!({}));
            s.end_turn();
            assert_eq!(drones(&s).len(), 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn a_created_card_played_this_turn_summons_two_drones() {
            let mut s = board(true);
            play_the_created_one(&mut s);
            play_the_dealt_one(&mut s);
            s.end_turn();
            assert_eq!(drones(&s).len(), 2);
        }

        #[test]
        fn a_dealt_card_summons_nothing() {
            let mut s = board(true);
            play_the_dealt_one(&mut s);
            s.end_turn();
            assert!(drones(&s).is_empty());
        }
    }

    const CHECK: &str = "played a Created card this turn {✓}";
    const DASH: &str = "played a Created card this turn {—}";

    fn spawner(s: &Scenario) -> String {
        braced(s, P1, ID)
    }

    #[test]
    fn r9023000_a_check_marks_the_condition_its_end_then_reads() {
        for radiant in [false, true] {
            let mut s = board(radiant);
            assert_eq!(spawner(&s), DASH);
            play_the_dealt_one(&mut s);
            assert_eq!(spawner(&s), DASH, "a dealt card is no Created one");
            s.end_turn();
            assert!(drones(&s).is_empty());
            let mut s = board(radiant);
            play_the_created_one(&mut s);
            assert_eq!(spawner(&s), CHECK);
            s.end_turn();
            assert!(!drones(&s).is_empty());
        }
    }

    #[test]
    fn r9023000_off_its_turn_it_counts_none() {
        let mut s = board(false);
        play_the_created_one(&mut s);
        s.end_turn();
        assert_eq!(spawner(&s), DASH, "its next end reads its own turn");
    }

    #[test]
    fn r9023000_a_created_one_in_hand_is_met_by_its_own_play() {
        for (created, shown) in [(true, CHECK), (false, DASH)] {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": ID, "created": created }, FILLER], "library": crate::filler(2), "mana": 10 },
                "p2": idle(),
            }));
            assert_eq!(braced_in_hand(&s, P1, ID), shown);
            s.play(ID, json!({}));
            assert_eq!(spawner(&s), shown);
            s.end_turn();
            assert_eq!(drones(&s).len(), usize::from(created));
            assert_eq!(braced(&s, P1, ID), DASH);
        }
    }

    #[test]
    fn r9023000_a_face_down_play_never_reaches_the_opponents_view() {
        const TRAP: &str = "stand-in (1) Trap";
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": TRAP, "created": true }, FILLER],
                "field": [ID],
                "library": crate::filler(2),
                "mana": 10,
            },
            "p2": idle(),
        }));
        assert_eq!(braced(&s, P2, ID), "");
        s.play(TRAP, json!({ "zone": 1 }));
        assert_eq!(spawner(&s), CHECK, "its controller knows the card they set");
        assert_eq!(
            braced(&s, P2, ID),
            "",
            "the opponent does not learn it is Created"
        );
    }
}
