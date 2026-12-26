//! SPEC §8.16 VG #168 Roll Queue Enabled (R5865100, R7779000, R7779002; §6.2 Float, R1563000, R47,
//! R688, R1869001).
//! "Float reduces this cost" is the engine's `float_reduces_cost`, a hand trigger. The team: one random
//! Unit of each Roll Lock's six (`query::ROLL_LOCKS`), Top to Bot, aimed at lanes 1 to 5; an occupied lane
//! takes none and draws nothing (R47), a Locked one takes it (R688). Once all five are summoned, each one
//! still in its lane has its Cry triggered, Top to Bot, its controller's choices drawn at random (R1869001).

use jackioh_engine::prelude::*;

use crate::query::{ROLL_LOCKS, roll_lock_units};

pub const ID: &str = "vainglorious-168";

/// R7779002: the team summoned this cast, by lane, Top to Bot.
fn the_team(ctx: &mut EffectContext<'_>) -> Vec<String> {
    let summoned = summoned_so_far(ctx);
    ROLL_LOCKS
        .iter()
        .zip(1..)
        .filter_map(|(lock, lane)| {
            let unit = card_at(&*ctx.state, ZoneRef { player: ctx.controller, row: Row::Units, lane })?;
            (summoned.contains(&unit.id) && lock.units.contains(&identity_of(&unit.def_id))).then(|| unit.id.clone())
        })
        .collect()
}

fn face(radiant: bool, float_key: &'static str) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            let mut effects: Vec<Effect> = ROLL_LOCKS
                .iter()
                .zip(1..)
                .map(|(lock, lane)| {
                    summon_random(SummonRandomArgs {
                        query: Some(roll_lock_units(lock)),
                        lane: Some(lane),
                        radiant: Some(radiant),
                        ..SummonRandomArgs::default()
                    })
                })
                .collect();
            effects.push(for_each_card(ForEachCardArgs {
                cards: Arc::new(the_team),
                each: Arc::new(|id: &str| trigger_cry(json_as(json!({ "instanceId": id, "random": true })))),
            }));
            effects
        })),
        hand_triggers: vec![float_reduces_cost(float_key)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false, "roll-queue-enabled-float"),
        radiant: face(true, "roll-queue-enabled-float-radiant"),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::effects::has_triggerable_cry;
    use jackioh_engine::wire::HookKind;

    use super::ID;
    use crate::query::ROLL_LOCKS;
    use crate::testing::*;

    fn cast(radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": field, "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        s.play(ID, json!({}));
        s
    }

    fn summons_a_perfect_team(radiant: bool) {
        let s = cast(radiant, json!([]));
        for (lock, lane) in ROLL_LOCKS.iter().zip(1..) {
            let unit = s.unit_at(P1, lane);
            assert!(lock.units.contains(&unit.def_id.as_str()), "lane {lane}: {} is no {} Unit", unit.def_id, lock.lane);
            assert_eq!(unit.radiant, radiant, "lane {lane}");
        }
    }

    fn an_occupied_lane_is_skipped(radiant: bool) {
        let s = cast(radiant, json!([{ "def": VANILLA, "lane": 2 }]));
        assert_eq!(s.unit_at(P1, 2).def_id, VANILLA);
        for (lock, lane) in ROLL_LOCKS.iter().zip(1..).filter(|(_, lane)| *lane != 2) {
            assert!(lock.units.contains(&s.unit_at(P1, lane).def_id.as_str()), "lane {lane}");
        }
    }

    /// R688: a Lock refuses plays, not summons, so a Locked lane 3 still takes its Mid.
    fn a_locked_lane_takes_its_unit(radiant: bool) {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        s.state_mut().players.p1.locks.units[2] = true;
        s.play(ID, json!({}));
        for (lock, lane) in ROLL_LOCKS.iter().zip(1..) {
            let unit = s.unit_at(P1, lane);
            assert!(lock.units.contains(&unit.def_id.as_str()), "lane {lane}");
            assert_eq!(unit.radiant, radiant, "lane {lane}");
        }
    }

    fn triggers_their_cries(radiant: bool) {
        let s = cast(radiant, json!([]));
        let team: Vec<String> = (1..=5).map(|lane| s.unit_at(P1, lane).id).collect();
        let cried: Vec<String> = s
            .events_of("hookResolving")
            .into_iter()
            .filter_map(|event| match event {
                GameEvent::HookResolving { source_id, hook: HookKind::Cry, .. } => Some(source_id),
                _ => None,
            })
            .collect();
        for unit in &team {
            let card = s.card(unit.as_str());
            let has_cry = has_triggerable_cry(s.state(), card);
            assert_eq!(cried.contains(unit), has_cry, "{} cried: {has_cry}", card.def_id);
        }
        assert!(s.state().pending.is_none(), "every choice of p1's was drawn at random");
    }

    fn a_float_lowers_its_cost(radiant: bool) {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": 3 },
            "p2": idle(),
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.end_turn();
        assert_eq!(s.card(ID).cost_mod, -3);
    }

    mod base {
        use super::*;

        #[test]
        fn r7779002_summons_a_unit_of_each_roll_lock_top_to_bot() {
            summons_a_perfect_team(false);
        }

        #[test]
        fn r7779002_an_occupied_lane_is_skipped() {
            an_occupied_lane_is_skipped(false);
        }

        #[test]
        fn r7779002_a_locked_lane_takes_its_unit() {
            a_locked_lane_takes_its_unit(false);
        }

        #[test]
        fn r7779002_triggers_their_cries_at_random() {
            triggers_their_cries(false);
        }

        #[test]
        fn r1563000_a_float_lowers_its_cost() {
            a_float_lowers_its_cost(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7779002_summons_a_radiant_unit_of_each_roll_lock_top_to_bot() {
            summons_a_perfect_team(true);
        }

        #[test]
        fn r7779002_an_occupied_lane_is_skipped() {
            an_occupied_lane_is_skipped(true);
        }

        #[test]
        fn r7779002_a_locked_lane_takes_its_unit() {
            a_locked_lane_takes_its_unit(true);
        }

        #[test]
        fn r7779002_triggers_their_cries_at_random() {
            triggers_their_cries(true);
        }

        #[test]
        fn r1563000_a_float_lowers_its_cost() {
            a_float_lowers_its_cost(true);
        }
    }
}
