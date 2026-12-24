//! SPEC §8.17 PB #15 Copycat Construct (R8363000, R8364003).
//! The turn's plays are read by id, newest first, so one that died is still found where it lies.
//! R9023000: in hand, the Unit it would copy, on the face it stands with.

use jackioh_engine::prelude::*;
use jackioh_engine::query::played_ids_this_turn;
use jackioh_engine::state::find_instance;

pub const ID: &str = "puzzlebox-015";

/// R8364003: the last Unit its controller played this turn before it.
fn last_unit(state: &GameState, player: PlayerId, me: &CardInstance) -> Option<(String, bool)> {
    played_ids_this_turn(state, player)
        .iter()
        .rev()
        .filter(|id| **id != me.id)
        .filter_map(|id| find_instance(state, id))
        .find(|card| card_type_of(state, card) == CardType::Unit)
        .map(|card| (card.def_id.clone(), card.radiant))
}

fn copycat(always_radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let last = ctx.self_.as_ref().and_then(|me| last_unit(ctx.state, ctx.controller, me));
            let Some((def_id, radiant)) = last else {
                return vec![];
            };
            vec![transform(json_as(json!({
                "target": { "of": "self" },
                "defId": def_id,
                "radiant": radiant || always_radiant,
            })))]
        })),
        preview: Some(preview()),
        ..Script::default()
    }
}

fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Hand {
            return vec![];
        }
        let last = last_unit(ctx.state, ctx.controller, ctx.self_);
        let named = last.as_ref().map(|(def_id, radiant)| (def_id.as_str(), *radiant));
        vec![card_preview(ctx.state, "the last Unit you played this turn", named)]
    })
}

pub fn script() -> CardScripts {
    CardScripts { base: copycat(false), radiant: copycat(true) }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// PB #5 Lever, 1/1 on its base face and 2/2 on its Radiant.
    const LEVER: &str = "puzzlebox-005";
    const KEY: &str = "puzzlebox-004";

    fn board(radiant: bool, first: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [first, card_spec(ID, radiant), KEY, FILLER], "library": crate::filler(2), "mana": 4 },
            "p2": { "library": crate::filler(2) },
        }))
    }

    #[test]
    fn r8364003_base_becomes_the_last_unit_played_on_its_face() {
        let mut s = board(false, card_spec(LEVER, true));
        s.play(LEVER, json!({}));
        s.play(KEY, json!({}));
        s.play(ID, json!({}));
        let copy = s.unit_at(P1, 2);
        assert_eq!((copy.def_id.as_str(), copy.radiant), (LEVER, true));
        s.expect_stats(&copy, json!({ "attack": 2, "health": 2 }));
        assert!(s.attacks_of(&copy).is_empty(), "it entered this turn");
    }

    #[test]
    fn r8364003_with_no_unit_played_before_it_stays_itself() {
        let mut s = board(false, card_spec(LEVER, false));
        s.play(ID, json!({}));
        let own = s.unit_at(P1, 1);
        assert_eq!(own.def_id, ID);
        s.expect_stats(&own, json!({ "attack": 1, "health": 1 }));
    }

    #[test]
    fn r8364003_radiant_becomes_a_radiant_copy() {
        let mut s = board(true, card_spec(LEVER, false));
        s.play(LEVER, json!({}));
        s.play(ID, json!({}));
        let copy = s.unit_at(P1, 2);
        assert_eq!((copy.def_id.as_str(), copy.radiant), (LEVER, true));
    }

    #[test]
    fn r9023000_in_hand_it_names_the_unit_it_then_becomes() {
        let label = "the last Unit you played this turn";
        for radiant in [false, true] {
            for face in [false, true] {
                let mut s = board(radiant, card_spec(LEVER, face));
                assert_eq!(braced_in_hand(&s, P1, ID), format!("{label} {{—}}"));
                s.play(LEVER, json!({}));
                s.play(KEY, json!({}));
                let printed = if face { "Radiant " } else { "" };
                let named = format!("{label} {{{printed}{}}}", card_def(LEVER).name);
                assert_eq!(braced_in_hand(&s, P1, ID), named);
                let held = s.hand(P1).into_iter().find(|card| card.def_id == ID).expect("in hand");
                assert_eq!(braced(&s, P2, &held.id), "", "the opponent reads nothing");
                s.play(ID, json!({}));
                let copy = s.unit_at(P1, 2);
                assert_eq!((copy.def_id.as_str(), copy.radiant), (LEVER, radiant || face));
            }
            let mut s = board(radiant, card_spec(LEVER, false));
            s.play(ID, json!({}));
            assert_eq!(braced(&s, P1, ID), "", "its Cry has run");
        }
    }
}
