//! SPEC §8.17 PB #30 The Floor Is Lava (R9983004, R2199000).

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-030";

fn walks(state: &GameState, unit: &CardInstance) -> bool {
    !has_keyword(&unit_view(state, unit).keywords, KeywordKind::Flying)
}

pub fn script() -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            hears_enemy_attacks: Some(true),
            ..StaticFlags::default()
        }),
        ally_attack: Some(hook(|ctx| {
            let amount = param(&*ctx, "damage");
            let state = &*ctx.state;
            active_first(state)
                .into_iter()
                .flat_map(|player| active_units_of(state, player))
                .filter(|unit| walks(state, unit))
                .map(|unit| {
                    let target = json!({ "of": "instance", "instanceId": unit.id });
                    damage(json_as(json!({ "to": target, "amount": amount })))
                })
                .collect()
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn burned(radiant: bool, mine: bool) -> Vec<i32> {
        let lava = json!([{ "def": ID, "radiant": radiant, "faceUp": true }]);
        let mut s = scenario(json!({
            "p1": {
                "field": ["stand-in (1) 1/9", "stand-in (1) 1/9 Flying"],
                "backrow": if mine { lava.clone() } else { json!([]) },
                "hand": [FILLER],
                "library": filler(2),
            },
            "p2": {
                "field": ["stand-in (1) 0/9"],
                "backrow": if mine { json!([]) } else { lava },
                "library": filler(2),
            },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        let unit = s.unit_at(P1, 1);
        s.attack(&unit, "hero");
        [s.unit_at(P1, 1), s.unit_at(P1, 2), s.unit_at(P2, 1)]
            .iter()
            .map(|unit| unit.damage)
            .collect()
    }

    #[test]
    fn r9983004_every_attack_burns_what_does_not_fly() {
        assert_eq!(burned(false, true), [1, 0, 1]);
        assert_eq!(burned(false, false), [1, 0, 1], "under the opponent too");
    }

    #[test]
    fn radiant_burns_for_2() {
        assert_eq!(burned(true, true), [2, 0, 2]);
    }
}
