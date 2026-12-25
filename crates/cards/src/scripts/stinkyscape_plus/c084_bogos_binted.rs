//! SPEC §8.12 S+ #84 Bogos Binted (R1420, R3535000, R3550007, R1, R4265001).
//! E6's side snapshot and restore (R3550007): the Cry keeps every other permanent of its controller's side on
//! its own memory; the Death rebuilds that side from it, Radiant on the Radiant face, with no Cry.
//! R9023000: the permanents its snapshot holds show on the field, to its controller alone (§10.8).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-084";

fn bogos(radiant: bool) -> Script {
    Script {
        cry: Some(hook(|_ctx| vec![snapshot_side()])),
        death: Some(hook(move |_ctx| {
            vec![restore_side_snapshot(RestoreSideArgs {
                radiant: radiant.then_some(true),
            })]
        })),
        preview: Some(preview()),
        preview_private: true,
        ..Script::default()
    }
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        vec![number_preview("that state", noted_count(ctx.self_).map(count_of))]
    })
}

pub fn script() -> CardScripts {
    CardScripts {
        base: bogos(false),
        radiant: bogos(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    #[test]
    fn issue_4440_it_costs_2_on_both_faces() {
        for radiant in [false, true] {
            let mut s = weapon_board(
                "s084-cost",
                json!({ "hand": [card_spec(ID, radiant)], "library": filler(4) }),
                json!({}),
            );
            crate::expect_costs(&mut s, ID, 2, json!({}));
        }
    }

    fn hit_job(s: &mut Scenario, id: &str) {
        s.play(
            HIT_JOB,
            json!({ "targets": [{ "pick": "instance", "instanceId": id }] }),
        );
    }

    #[test]
    fn its_death_resets_your_side_to_the_snapshot() {
        for radiant in [false, true] {
            let mut s = weapon_board(
                "s084-restore",
                json!({
                    "mana": 10,
                    "field": [VANILLA],
                    "hand": [card_spec(ID, radiant), VANILLA, HIT_JOB],
                    "library": filler(4),
                }),
                json!({}),
            );
            let lane1 = s.unit_at(P1, 1).id;
            s.play(ID, json!({ "zone": 2 }));
            let bogos = s.unit_at(P1, 2).id;
            // After the Cry, a second vanilla joins: the side no longer matches the snapshot.
            s.play(VANILLA, json!({ "zone": 3 }));
            hit_job(&mut s, &bogos);
            // The snapshot's cards stand where they stood; the extra is back in hand.
            let stands = s.unit(P1, 1).expect("the snapshotted Unit stands in lane 1");
            assert_eq!(stands.id, lane1, "radiant {radiant}: the same Unit");
            assert_eq!(stands.radiant, radiant, "radiant {radiant}: rebuilt on the Death's face");
            assert!(s.unit(P1, 2).is_none(), "Bogos is gone");
            assert!(s.unit(P1, 3).is_none(), "the extra left the field");
            assert!(
                s.hand(P1).iter().any(|card| card.def_id == VANILLA),
                "the extra went back to hand"
            );
        }
    }

    /// R3550007: a snapshotted Unit that died after the Cry is lifted out of the graveyard by the Death.
    #[test]
    fn its_death_stands_a_snapshotted_unit_again_that_died_after_the_cry() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = weapon_board(
                "s084-revive",
                json!({
                    "mana": 10,
                    "field": [VANILLA],
                    "hand": [card_spec(ID, radiant), HIT_JOB, HIT_JOB],
                    "library": filler(4),
                }),
                json!({}),
            );
            let lane1 = s.unit_at(P1, 1).id;
            s.play(ID, json!({ "zone": 2 }));
            let bogos = s.unit_at(P1, 2).id;
            hit_job(&mut s, &lane1);
            assert!(s.unit(P1, 1).is_none(), "radiant {radiant}: the lane-1 Unit died after the Cry");
            hit_job(&mut s, &bogos);
            let stands = s.unit(P1, 1).expect("the snapshotted Unit stands again");
            assert_eq!(stands.id, lane1, "radiant {radiant}: the same Unit");
            assert!(s.unit(P1, 2).is_none(), "radiant {radiant}: Bogos is gone");
            assert!(
                !s.pile(P1, "graveyard").iter().any(|card| card.id == lane1),
                "radiant {radiant}: it left the graveyard"
            );
        }
    }

    /// R3550007: only its controller's side is snapshotted, so the Death leaves the opponent's side as it is.
    #[test]
    fn its_snapshot_and_restore_leave_the_opponents_side_alone() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = weapon_board(
                "s084-other-side",
                json!({
                    "mana": 10,
                    "field": [VANILLA],
                    "hand": [card_spec(ID, radiant), HIT_JOB, HIT_JOB],
                    "library": filler(4),
                }),
                json!({ "field": [VANILLA, VANILLA] }),
            );
            let theirs = s.unit_at(P2, 1).id;
            let victim = s.unit_at(P2, 2).id;
            s.play(ID, json!({ "zone": 2 }));
            let bogos = s.unit_at(P1, 2).id;
            hit_job(&mut s, &victim);
            hit_job(&mut s, &bogos);
            let stands = s.unit(P2, 1).expect("p2's lane-1 Unit stands");
            assert_eq!(stands.id, theirs, "radiant {radiant}: p2's Unit untouched");
            assert!(!stands.radiant, "radiant {radiant}: p2's Unit is not rebuilt Radiant");
            assert!(s.unit(P2, 2).is_none(), "radiant {radiant}: p2's dead Unit is not restored");
            assert!(
                s.pile(P2, "graveyard").iter().any(|card| card.id == victim),
                "radiant {radiant}: p2's dead Unit stays in the graveyard"
            );
            assert!(
                !s.hand(P2).iter().any(|card| card.def_id == VANILLA),
                "radiant {radiant}: nothing of p2's is bounced"
            );
        }
    }

    /// M #10 Double Counting: its controller's Deaths run once more (R823).
    const DOUBLE_COUNTING: &str = "meditative-010";
    /// Core #96 My Pawn, a Trap that reveals only on a lethal attack.
    const TRAP: &str = "core-096";

    /// R4265001: the second reset keeps the Trap the first set again, one card (Duos fuzz seed 476).
    #[test]
    fn r4265001_a_death_run_twice_keeps_the_trap_its_first_run_set_again() {
        let mut s = weapon_board(
            "s084-twice",
            json!({
                "mana": 10,
                "field": [VANILLA],
                "backrow": [{ "def": DOUBLE_COUNTING, "lane": 1, "faceUp": true }, { "def": TRAP, "lane": 3 }],
                "hand": [ID, HIT_JOB],
                "library": filler(4),
            }),
            json!({}),
        );
        s.play(ID, json!({ "zone": 2 }));
        let bogos = s.unit_at(P1, 2).id;
        let trap = s.backrow(P1, 3).expect("the set Trap").id;
        let destroy = json!({ "target": { "of": "instance", "instanceId": trap } });
        crate::run_as(&mut s, jackioh_engine::effects::destroy(json_as(destroy)), P1);
        s.end_turn().end_turn();
        assert!(s.backrow(P1, 3).is_none());
        assert!(s.pile(P1, "graveyard").iter().any(|card| card.def_id == TRAP));
        hit_job(&mut s, &bogos);
        assert_eq!(s.last_count(GameEventType::RolledBack), 2);
        let copies: Vec<String> = ["hand", "graveyard", "exile", "library"]
            .iter()
            .flat_map(|zone| s.pile(P1, zone))
            .chain(s.backrow(P1, 3))
            .filter(|card| card.def_id == TRAP)
            .map(|card| card.id)
            .collect();
        let set = s.backrow(P1, 3).expect("the Trap stands set again");
        assert_eq!(copies, vec![set.id.clone()]);
        let bounced =
            |event: &GameEvent| matches!(event, GameEvent::Bounced { instance_id, .. } if *instance_id == set.id);
        assert!(!s.last_events().iter().any(bounced));
    }

    #[test]
    fn the_radiant_death_rebuilds_it_radiant() {
        let mut s = weapon_board(
            "s084-radiant",
            json!({
                "mana": 10,
                "field": [VANILLA],
                "hand": [card_spec(ID, true), HIT_JOB],
                "library": filler(4),
            }),
            json!({}),
        );
        s.play(ID, json!({ "zone": 2 }));
        let bogos = s.unit_at(P1, 2).id;
        hit_job(&mut s, &bogos);
        assert!(
            s.card(&s.unit_at(P1, 1).id).radiant,
            "the rebuilt side is Radiant"
        );
    }

    #[test]
    fn r9023000_on_the_field_it_counts_the_permanents_its_snapshot_holds() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(ID, radiant), HIT_JOB, FILLER], "field": [{ "def": VANILLA, "lane": 2 }], "mana": 10 },
                "p2": idle(),
            }));
            assert_eq!(braced_in_hand(&s, P1, ID), "", "it holds none before its Cry");
            s.play(ID, json!({ "zone": 1 }));
            let vanilla = s.unit_at(P1, 2);
            s.play(HIT_JOB, pick::targets(pick::instance(&vanilla)));
            assert_eq!(braced(&s, P1, ID), "that state {1}", "itself aside, a death since kept");
            assert_eq!(braced(&s, P2, ID), "", "its owner's alone");
            let unsnapped = scenario(json!({ "p1": { "field": [card_spec(ID, radiant)] }, "p2": idle() }));
            assert_eq!(braced(&unsnapped, P1, ID), "that state {—}", "its Cry never ran");
        }
    }
}
