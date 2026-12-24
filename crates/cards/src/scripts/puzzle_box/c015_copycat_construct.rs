//! SPEC §8.17 PB #15 Copycat Construct (R8363000, R8364003).
//! The turn's plays are read by id, newest first, so one that died is still found where it lies.

use jackioh_engine::prelude::*;
use jackioh_engine::query::played_ids_this_turn;
use jackioh_engine::state::find_instance;

pub const ID: &str = "puzzlebox-015";

/// R8364003: the last Unit its controller played this turn before it.
fn last_unit(ctx: &EffectContext<'_>) -> Option<(String, bool)> {
    let me = ctx.self_.as_ref()?;
    played_ids_this_turn(ctx.state, ctx.controller)
        .iter()
        .rev()
        .filter(|id| **id != me.id)
        .filter_map(|id| find_instance(ctx.state, id))
        .find(|card| card_type_of(ctx.state, card) == CardType::Unit)
        .map(|card| (card.def_id.clone(), card.radiant))
}

fn copycat(always_radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let Some((def_id, radiant)) = last_unit(&*ctx) else {
                return vec![];
            };
            vec![transform(json_as(json!({
                "target": { "of": "self" },
                "defId": def_id,
                "radiant": radiant || always_radiant,
            })))]
        })),
        ..Script::default()
    }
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
}
