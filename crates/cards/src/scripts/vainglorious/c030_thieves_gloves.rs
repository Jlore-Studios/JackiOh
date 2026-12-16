//! SPEC §8.16 VG #30 Thieves Gloves (R5865704, R2198003, R33).
//! Start of its controller's turn: the cards in the backrow lanes beside it are exiled, face-down too (R33),
//! and each such lane gets a random backrow Item (VG #90's `summon_item`; Radiant: Radiant).

use jackioh_engine::effects::{ExileAdjacentToArgs, exile_adjacent_to};
use jackioh_engine::prelude::*;

use super::c090_armed_and_dangerous::summon_item;

pub const ID: &str = "vainglorious-030";

/// The backrow lanes beside `card` that hold a card now.
fn taken_lanes_beside(state: &GameState, card: &CardInstance) -> Vec<i32> {
    let Zone::Field {
        player,
        row: Row::Backrow,
        lane,
    } = card.zone
    else {
        return Vec::new();
    };
    [lane - 1, lane + 1]
        .into_iter()
        .filter(|beside| (1..=row_size(Row::Backrow)).contains(beside))
        .filter(|beside| {
            card_at(
                state,
                ZoneSlot {
                    player,
                    row: Row::Backrow,
                    lane: *beside,
                },
            )
            .is_some()
        })
        .collect()
}

fn gloves(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |ctx| {
            let Some(me) = ctx.live_self().cloned() else {
                return Vec::new();
            };
            let lanes = taken_lanes_beside(&*ctx.state, &me);
            if lanes.is_empty() {
                return Vec::new();
            }
            let mut effects = vec![exile_adjacent_to(ExileAdjacentToArgs {
                target: json_as(json!({ "of": "self" })),
                scope: BoardScope::default(),
            })];
            effects.extend(lanes.into_iter().map(|lane| summon_item(Some(lane), radiant)));
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: gloves(false),
        radiant: gloves(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const TRAP: &str = "stand-in (1) Trap";

    /// The Gloves in backrow lane 2, a Trap in lanes 1 and 4, lane 3 empty; p1's next turn starts.
    fn next_turn(radiant: bool) -> (Scenario, CardInstance, CardInstance) {
        let _held = preview_sets(&[SetName::Vainglorious]);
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
        s.end_turn();
        s.end_turn();
        (s, left, far)
    }

    fn swaps(radiant: bool) {
        let (mut s, left, far) = next_turn(radiant);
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
    fn nothing_happens_on_the_opponents_turn() {
        let _held = preview_sets(&[SetName::Vainglorious]);
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "backrow": [{ "def": TRAP, "lane": 1 }, { "def": ID, "faceUp": true, "lane": 2 }] },
            "p2": { "hand": [FILLER] },
        }));
        let left = s.backrow(P1, 1).expect("the left Trap");
        s.end_turn();
        s.expect_in_zone(&left, "field");
    }

    #[test]
    fn r5865704_both_neighbours_held_are_both_swapped() {
        let _held = preview_sets(&[SetName::Vainglorious]);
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
        s.end_turn();
        s.end_turn();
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
        let _held = preview_sets(&[SetName::Vainglorious]);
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
            s.end_turn();
            s.end_turn();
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
}
