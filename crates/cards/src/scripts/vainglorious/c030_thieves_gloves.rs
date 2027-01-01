//! SPEC §8.16 VG #30 Thieves Gloves (R5865704, R2198003, R33, R384, R10742006, R767000).
//! Activate, once a turn (R10742006; the start of its controller's turn before #10742, `script_before_10742`): the cards in the backrow lanes beside it are exiled, face-down too (R33),
//! and each such lane gets a random backrow Item (VG #90's `summon_item`; Radiant: Radiant).
//! R3546001: a GIGA is met in both its lanes, the Item going beside the Gloves.
//! R767000: games before issue #8820 fold under `history::thieves_gloves_before_8820`.

use jackioh_engine::effects::{ExileAdjacentToArgs, exile_adjacent_to};
use jackioh_engine::giga::{adjacent_slots, occupant_at};
use jackioh_engine::prelude::*;

use super::c090_armed_and_dangerous::summon_item;

pub const ID: &str = "vainglorious-030";

/// The backrow lanes beside `card` that a card fills now.
fn taken_lanes_beside(state: &GameState, card: &CardInstance) -> Vec<i32> {
    if !matches!(card.zone, Zone::Field { row: Row::Backrow, .. }) {
        return Vec::new();
    }
    adjacent_slots(state, card)
        .into_iter()
        .filter(|slot| occupant_at(state, *slot).is_some())
        .map(|slot| slot.lane)
        .collect()
}

pub(crate) type TakenLanes = fn(&GameState, &CardInstance) -> Vec<i32>;

/// Exile what lies beside it, then an Item in each lane that freed.
fn swap(radiant: bool, taken: TakenLanes) -> Hook {
    hook(move |ctx| {
            let Some(me) = ctx.live_self().cloned() else {
                return Vec::new();
            };
            let lanes = taken(&*ctx.state, &me);
            if lanes.is_empty() {
                return Vec::new();
            }
            let mut effects = vec![exile_adjacent_to(ExileAdjacentToArgs {
                target: json_as(json!({ "of": "self" })),
                scope: BoardScope::default(),
            })];
            effects.extend(lanes.into_iter().map(|lane| summon_item(Some(lane), radiant)));
            effects
    })
}

/// R10742006: offered while a card lies beside it.
fn activated(radiant: bool) -> Script {
    Script {
        activations: vec![ActivationDecl {
            id: "swap".to_string(),
            label: if radiant {
                "Exile the cards beside this and replace each with a random Radiant Item".to_string()
            } else {
                "Exile the cards beside this and replace each with a random Item".to_string()
            },
            uses: ActivationUses::Count(1),
            cost: None,
            targets: vec![],
            modes: vec![],
            can_activate: Some(condition_hook(|c| !taken_lanes_beside(c.state, c.self_).is_empty())),
            has: None,
            run: swap(radiant, taken_lanes_beside),
        }],
        ..Script::default()
    }
}

/// R767000: at the start of its controller's turn.
fn gloves(radiant: bool, taken: TakenLanes) -> Script {
    Script {
        start_of_turn: Some(swap(radiant, taken)),
        ..Script::default()
    }
}

pub(crate) fn both_faces(taken: TakenLanes) -> CardScripts {
    CardScripts {
        base: gloves(false, taken),
        radiant: gloves(true, taken),
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: activated(false),
        radiant: activated(true),
    }
}

/// R767000: before #10742.
pub fn script_before_10742() -> CardScripts {
    both_faces(taken_lanes_beside)
}

#[cfg(test)]
mod tests {
    use super::{ID, script_before_10742};
    use crate::testing::*;

    const TRAP: &str = "stand-in (1) Trap";

    /// The Gloves in backrow lane 2, a Trap in lanes 1 and 4, lane 3 empty; its Activate used.
    fn used(radiant: bool) -> (Scenario, CardInstance, CardInstance) {
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "backrow": [
                { "def": TRAP, "lane": 1 },
                { "def": ID, "radiant": radiant, "faceUp": true, "lane": 2 },
                { "def": TRAP, "lane": 4 },
            ] },
            "p2": { "hand": [FILLER] },
        }));
        let left = s.backrow(P1, 1).expect("the left Trap");
        let far = s.backrow(P1, 4).expect("the far Trap");
        s.activate(ID, json!({}));
        (s, left, far)
    }

    fn swaps(radiant: bool) {
        let (mut s, left, far) = used(radiant);
        s.expect_in_zone(&left, "exile");
        let item = s.backrow(P1, 1).expect("an Item in lane 1");
        let def = card_def(&item.def_id);
        assert!(def.tags.contains(&Tag::Item) && !def.token, "{}", item.def_id);
        assert_eq!(item.radiant, radiant);
        assert_eq!(item.controller, P1);
        assert!(s.backrow(P1, 3).is_none(), "an empty zone beside it gets nothing");
        assert_eq!(
            s.backrow(P1, 4).map(|card| card.id),
            Some(far.id),
            "only the zones beside it"
        );
    }

    #[test]
    fn r5865704_it_exiles_the_card_beside_it_and_puts_an_item_there() {
        swaps(false);
    }

    #[test]
    fn r5865704_radiant_puts_a_radiant_item_there() {
        swaps(true);
    }

    #[test]
    fn r10742006_it_is_used_once_a_turn_and_only_beside_a_card() {
        let (s, ..) = used(false);
        assert!(s.activations_of(ID).is_empty(), "once a turn");
        for (lane, offered) in [(1, 1), (4, 0)] {
            let s = scenario(json!({
                "p1": { "hand": [FILLER], "backrow": [
                    { "def": TRAP, "lane": lane },
                    { "def": ID, "faceUp": true, "lane": 2 },
                ] },
                "p2": { "hand": [FILLER] },
            }));
            assert_eq!(s.activations_of(ID).len(), offered, "a Trap in lane {lane}");
        }
    }

    /// Whether p1's Trap beside the Gloves still lies there at p1's next turn.
    fn trap_waits() -> bool {
        let mut s = gloves_in_3(false, &[(TRAP, 2)]);
        let trap = s.backrow(P1, 2).expect("the Trap");
        s.end_turn();
        s.end_turn();
        s.backrow(P1, 2).is_some_and(|card| card.id == trap.id)
    }

    #[test]
    fn r10742006_its_controllers_turn_start_takes_nothing() {
        assert!(trap_waits());
        crate::under_kept(ID, script_before_10742(), || assert!(!trap_waits(), "R767000"));
    }

    #[test]
    fn r5865704_both_neighbours_held_are_both_swapped() {
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "backrow": [
                { "def": TRAP, "lane": 1 },
                { "def": ID, "faceUp": true, "lane": 2 },
                { "def": TRAP, "lane": 3 },
            ] },
            "p2": { "hand": [FILLER] },
        }));
        let left = s.backrow(P1, 1).expect("the left Trap");
        let right = s.backrow(P1, 3).expect("the right Trap");
        s.activate(ID, json!({}));
        s.expect_in_zone(&left, "exile");
        s.expect_in_zone(&right, "exile");
        for lane in [1, 3] {
            let item = s.backrow(P1, lane).expect("an Item beside it");
            assert!(card_def(&item.def_id).tags.contains(&Tag::Item), "{}", item.def_id);
        }
    }

    #[test]
    fn r5865704_an_item_that_is_a_trap_is_set_face_down() {
        use jackioh_engine::face_down::face_down_cards;
        let mut traps = 0;
        for seed in 0..200 {
            let mut s = scenario(json!({
                "seed": format!("gloves-{seed}"),
                "p1": { "hand": [FILLER], "backrow": [
                    { "def": TRAP, "lane": 1 },
                    { "def": ID, "faceUp": true, "lane": 2 },
                    { "def": TRAP, "lane": 3 },
                ] },
                "p2": { "hand": [FILLER] },
            }));
            s.activate(ID, json!({}));
            let hidden = face_down_cards(s.state(), P1);
            for lane in [1, 3] {
                let Some(item) = s.backrow(P1, lane) else { continue };
                let type_ = card_def(&item.def_id).type_;
                if matches!(type_, CardType::Trap | CardType::FieldTrap) {
                    traps += 1;
                    assert!(hidden.iter().any(|card| card.id == item.id), "seed {seed}: {} face-up", item.def_id);
                }
            }
        }
        assert!(traps > 0, "no seed put a Trap Item beside it");
    }

    const DRILL: &str = "stinkyscapeplus-052";

    /// p1's Gloves in backrow lane 3 beside `others`.
    fn gloves_in_3(radiant: bool, others: &[(&str, i32)]) -> Scenario {
        let mut backrow = vec![json!({ "def": ID, "radiant": radiant, "faceUp": true, "lane": 3 })];
        backrow.extend(
            others
                .iter()
                .map(|(def, lane)| json!({ "def": def, "faceUp": true, "lane": lane })),
        );
        scenario(json!({
            "seed": "gloves-big",
            "p1": { "hand": [FILLER], "library": crate::filler(6), "backrow": backrow },
            "p2": { "hand": [FILLER], "library": crate::filler(6) },
        }))
    }

    fn use_gloves(s: &mut Scenario) {
        s.activate(ID, json!({}));
    }

    /// The backrow lanes the last step summoned p1 an Item in, one Animated since included.
    fn item_lanes(s: &Scenario) -> Vec<i32> {
        let mut lanes: Vec<i32> = s
            .last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned {
                    player: P1,
                    row: Row::Backrow,
                    lane,
                    def_id,
                    ..
                } if card_def(def_id).tags.contains(&Tag::Item) => Some(*lane),
                _ => None,
            })
            .collect();
        lanes.sort_unstable();
        lanes
    }

    #[test]
    fn r3546001_a_giga_field_spell_on_either_side_is_exiled_for_one_item_beside_the_gloves() {
        for radiant in [false, true] {
            // The Drill's first lane, and the lane beside the Gloves it fills.
            for (anchor, beside) in [(1, 2), (4, 4)] {
                let mut s = gloves_in_3(radiant, &[(DRILL, anchor)]);
                let drill = s.backrow(P1, anchor).expect("the Drill");
                use_gloves(&mut s);
                s.expect_in_zone(&drill, "exile");
                assert_eq!(item_lanes(&s), vec![beside], "radiant {radiant}, Drill in {anchor}");
                let item = s.backrow(P1, beside).expect("an Item");
                assert_eq!(item.radiant, radiant);
            }
        }
    }

    #[test]
    fn r3546001_a_giga_on_the_left_and_a_trap_on_the_right_are_both_replaced() {
        for radiant in [false, true] {
            let mut s = gloves_in_3(radiant, &[(DRILL, 1), (TRAP, 4)]);
            let drill = s.backrow(P1, 1).expect("the Drill");
            let trap = s.backrow(P1, 4).expect("the Trap");
            use_gloves(&mut s);
            s.expect_in_zone(&drill, "exile");
            s.expect_in_zone(&trap, "exile");
            assert_eq!(item_lanes(&s), vec![2, 4], "radiant {radiant}");
        }
    }

    #[test]
    fn r3546001_giga_gloves_read_past_their_own_second_lane() {
        for radiant in [false, true] {
            let mut s = gloves_in_3(radiant, &[(TRAP, 2), (TRAP, 5)]);
            let gloves = s.backrow(P1, 3).expect("the Gloves");
            crate::stamp_giga(&mut s, &gloves.id);
            let left = s.backrow(P1, 2).expect("the left Trap");
            let right = s.backrow(P1, 5).expect("the right Trap");
            use_gloves(&mut s);
            s.expect_in_zone(&left, "exile");
            s.expect_in_zone(&right, "exile");
            assert_eq!(item_lanes(&s), vec![2, 5], "radiant {radiant}");
        }
    }

    #[test]
    fn r767000_the_kept_gloves_leave_a_giga_on_their_left() {
        crate::under_kept(ID, crate::history::thieves_gloves_before_8820(), || {
            for radiant in [false, true] {
                let mut s = gloves_in_3(radiant, &[(DRILL, 1)]);
                let drill = s.backrow(P1, 1).expect("the Drill");
                s.end_turn();
                s.end_turn();
                s.expect_in_zone(&drill, "field");
                assert_eq!(item_lanes(&s), Vec::<i32>::new(), "radiant {radiant}");
            }
        });
    }
}
