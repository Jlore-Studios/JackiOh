//! SPEC §8.18 BG #94 Paul Allen's Ghost (R9249052, R9249053, R9254001, R9966005).
//! A trigger in its graveyard on a death that leaves its side no Unit, its own too. A mark by its instance outlives its
//! return, so two of them cannot call each other back for ever.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::my_last_unit_died;

pub const ID: &str = "battlegrounds-094";

fn ghost() -> TriggerDef {
    TriggerDef::new("paul-allens-ghost", &[GameEventType::Destroyed], |ctx, event| {
        let Some(me) = ctx.self_.as_ref().map(|me| me.id.clone()) else {
            return Vec::new();
        };
        let key = format!("{ID}:{me}");
        if once_a_game_used(ctx.state, ctx.controller, &key) || !my_last_unit_died(ctx, event) {
            return Vec::new();
        }
        vec![
            mark_once_a_game(json_as(json!({ "key": key }))),
            summon(json_as(json!({ "instance": { "of": "self" } }))),
        ]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        graveyard_triggers: vec![ghost()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    fn after_each(mine: Value) -> Vec<Vec<(String, i32, i32)>> {
        let giant = "stand-in (1) 40/90";
        let mut s = scenario(json!({
            "active": "p2",
            "p1": { "field": mine, "library": crate::filler(4) },
            "p2": { "field": [giant, giant, giant, giant], "library": crate::filler(4) },
        }));
        let mut seen = Vec::new();
        for lane in 1..=4 {
            let Some(first) = units_of(&s, P1).into_iter().next() else {
                break;
            };
            s.attack(s.unit_at(P2, lane), first);
            seen.push(board(&s, P1));
        }
        seen
    }

    fn ghost(attack: i32, health: i32) -> (String, i32, i32) {
        (ID.to_string(), attack, health)
    }

    #[test]
    fn base_it_is_back_once_when_the_last_unit_dies() {
        let seen = after_each(json!([ID, PREY]));
        assert_eq!(seen[0].len(), 1, "another still stands");
        assert_eq!(seen[1..], [vec![ghost(5, 6)], vec![]]);
    }

    #[test]
    fn radiant_is_back_radiant_even_if_it_was_the_last() {
        assert_eq!(after_each(json!([card_spec(ID, true)])), [vec![ghost(10, 12)], vec![]]);
    }

    #[test]
    fn r9966005_two_come_back_once_each() {
        let seen = after_each(json!([ID, ID]));
        assert_eq!(seen.iter().map(Vec::len).collect::<Vec<_>>(), [1, 1, 1, 0]);
    }
}
