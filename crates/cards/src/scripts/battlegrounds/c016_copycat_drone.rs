//! SPEC §8.18 BG #16 Plagiarized: Copycat Drone (R9252002, R9249052, R9249053, R9249020, R57).
//! FvH #141 at the start of combat, a skirmish's start of turn: `transform_into_copy`, whose copy keeps what the
//! Unit gained, of the enemy Unit with the highest Attack as it runs, the leftmost of equals.

use jackioh_engine::effects::transform_into_copy;
use jackioh_engine::prelude::*;
use jackioh_engine::skirmish::fighters_of;

pub const ID: &str = "battlegrounds-016";

fn strongest(state: &GameState, player: PlayerId) -> Option<String> {
    let mut best: Option<(i32, &str)> = None;
    for unit in fighters_of(state, player) {
        let attack = unit_view(state, unit).attack;
        if best.is_none_or(|(most, _)| attack > most) {
            best = Some((attack, &unit.id));
        }
    }
    best.map(|(_, id)| id.to_string())
}

fn copycat(radiant: bool) -> Script {
    Script {
        start_of_turn: Some(hook(move |ctx| {
            let Some(id) = strongest(ctx.state, opponent_of(ctx.controller)) else {
                return vec![];
            };
            vec![transform_into_copy(json_as(json!({
                "target": { "of": "self" },
                "of": { "of": "instance", "instanceId": id },
                "radiant": radiant,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: copycat(false),
        radiant: copycat(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const STEVEN: &str = "traininggrounds-001"; // Spikey Steven

    fn copied(radiant: bool, foes: Value) -> CardInstance {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "library": crate::filler(6) },
            "p2": { "field": foes, "library": crate::filler(6) },
        }));
        crate::next_turn_of(&mut s, P1);
        s.unit_at(P1, 1)
    }

    #[test]
    fn r9252002_base_becomes_the_enemys_highest_attack_the_leftmost_of_equals() {
        let copy = copied(false, json!(["stand-in (1) 1/9", STEVEN, "stand-in (1) 4/9"]));
        assert_eq!((copy.def_id.as_str(), copy.radiant), (STEVEN, false));
        assert_eq!(copied(false, json!([])).def_id, ID, "with no enemy Unit it stays itself");
    }

    #[test]
    fn r9252002_radiant_becomes_a_radiant_copy() {
        let copy = copied(true, json!([STEVEN]));
        assert_eq!((copy.def_id.as_str(), copy.radiant), (STEVEN, true));
    }
}
