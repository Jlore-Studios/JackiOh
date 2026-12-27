//! SPEC §8.17 PB #26 War Drum (R9689002, R9659000, R2657004, R1081000).
//! Its Death gives each Unit its controller has then one attack back (`may_attack_again`); one that entered this
//! turn stays summoning sick, so only the Radiant face's Rush lets it at an enemy Unit.

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-026";

fn drum(rush: bool) -> Script {
    Script {
        death: Some(hook(move |ctx| {
            active_units_of(ctx.state, ctx.controller)
                .iter()
                .flat_map(|unit| {
                    let target = json!({ "of": "instance", "instanceId": unit.id });
                    let rushing = rush.then(|| {
                        grant_keyword(json_as(json!({ "target": target, "keyword": { "kind": "Rush" } })))
                    });
                    rushing
                        .into_iter()
                        .chain([may_attack_again(json_as(json!({ "target": target })))])
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: drum(false),
        radiant: drum(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const WALL: &str = "stand-in (1) 9/99";

    /// The Unit in lane 1 attacks, then the drum in lane 2 breaks.
    fn beaten(radiant: bool, hand: &str) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "field": ["stand-in (1) 3/99", card_spec(ID, radiant)],
                "hand": [hand, FILLER],
                "library": filler(2),
                "mana": 1,
            },
            "p2": { "field": [WALL], "library": filler(2) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s
    }

    fn strike(s: &mut Scenario, lane: i32) {
        let unit = s.unit_at(P1, lane);
        s.attack(&unit, s.unit_at(P2, 1));
    }

    #[test]
    fn r9689002_base_lets_a_spent_unit_attack_again() {
        let mut s = beaten(false, FILLER);
        strike(&mut s, 1);
        strike(&mut s, 2);
        strike(&mut s, 1);
        let wall = s.unit_at(P2, 1);
        assert_eq!(unit_view(s.state(), &wall).health, 99 - 3 - 1 - 3);
    }

    #[test]
    fn r9689002_base_wakes_no_unit_played_this_turn() {
        let mut s = beaten(false, "stand-in (1) 2/2");
        s.play("stand-in (1) 2/2", json!({ "zone": 3 }));
        strike(&mut s, 2);
        let (played, wall) = (s.unit_at(P1, 3), s.unit_at(P2, 1));
        s.expect_refused(|s| s.attack(&played, &wall));
    }

    #[test]
    fn radiant_gives_it_rush() {
        let mut s = beaten(true, "stand-in (1) 2/2");
        s.play("stand-in (1) 2/2", json!({ "zone": 3 }));
        strike(&mut s, 2);
        strike(&mut s, 3);
        assert!(s.unit(P1, 3).is_none());
    }
}
