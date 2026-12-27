//! SPEC §8.17 PB #21 Fault Line (R9689002).
//! A Field Spell's trigger on `destroyed`: one for each Unit that died, whichever side's, answered once the
//! check that took them has settled, so its hit may bring down the next (R59).

use jackioh_engine::prelude::*;
use jackioh_engine::query::is_unit_death;

pub const ID: &str = "puzzlebox-021";

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![
            TriggerDef::new("fault-line", &[GameEventType::Destroyed], |ctx, event| {
                if !is_unit_death(&*ctx.state, event) {
                    return vec![];
                }
                vec![damage_all(json_as(json!({ "amount": param(&*ctx, "damage"), "side": "any" })))]
            })
            .with_when(|ctx, event| is_unit_death(&*ctx.state, event)),
        ],
        ..Script::default()
    };
    // The same script: the numbers are catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn quake(radiant: bool, enemy: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "field": ["stand-in (1) 9/9"],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "hand": [FILLER],
                "library": filler(2),
            },
            "p2": { "field": enemy, "library": filler(2) },
        }));
        let first = s.unit_at(P1, 1);
        s.attack(&first, s.unit_at(P2, 1));
        s
    }

    fn health(s: &Scenario, player: PlayerId, lane: i32) -> i32 {
        let unit = s.unit_at(player, lane);
        unit_view(s.state(), &unit).health
    }

    #[test]
    fn r9689002_base_a_death_shakes_every_unit_for_1() {
        let s = quake(false, json!(["stand-in (1) 1/1", "stand-in (1) 1/5"]));
        assert_eq!(health(&s, P1, 1), 7, "the blow back and the quake");
        assert_eq!(health(&s, P2, 2), 4);
    }

    #[test]
    fn r9689002_each_unit_it_brings_down_shakes_the_board_again() {
        let s = quake(
            false,
            json!(["stand-in (1) 0/1", "stand-in (1) 0/1", "stand-in (1) 0/2", "stand-in (1) 0/9"]),
        );
        assert!(s.unit(P2, 3).is_none(), "the second quake took it");
        assert_eq!(health(&s, P2, 4), 6, "three deaths, three quakes");
    }

    #[test]
    fn radiant_shakes_for_2() {
        let s = quake(true, json!(["stand-in (1) 0/1", "stand-in (1) 1/5"]));
        assert_eq!(health(&s, P1, 1), 7);
        assert_eq!(health(&s, P2, 2), 3);
    }
}
