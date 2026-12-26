//! SPEC §8.18 BG #17 Plagiarized: Model Collapse (R9249052, R9249053, R9249020).
//! FvH #194 at the start of combat, a skirmish's start of turn: one `buff` down for each enemy Unit there, of at
//! most the Attack it shows and all but 1 of its Health. One that arrives later loses nothing.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-017";

pub fn script() -> CardScripts {
    let base = Script {
        start_of_turn: Some(hook(|ctx| {
            let loss = param(&*ctx, "debuff");
            active_units_of(ctx.state, opponent_of(ctx.controller))
                .into_iter()
                .map(|unit| {
                    let view = unit_view(ctx.state, unit);
                    buff(json_as(json!({
                        "target": { "of": "instance", "instanceId": unit.id },
                        "attack": -loss.min(view.attack.max(0)),
                        "health": -loss.min((view.health - 1).max(0)),
                    })))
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

    fn left(radiant: bool) -> Vec<(i32, i32)> {
        let foes = ["stand-in (1) 9/9", "stand-in (1) 2/2", "stand-in (1) 0/4"];
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant), "stand-in (1) 9/9"], "library": crate::filler(6) },
            "p2": { "field": foes, "library": crate::filler(6) },
        }));
        crate::next_turn_of(&mut s, P1);
        assert_eq!(s.stats(s.unit_at(P1, 2)).attack, 9, "its own side keeps its stats");
        let units = units_of(&s, P2);
        units.iter().map(|unit| (s.stats(unit).attack, s.stats(unit).health)).collect()
    }

    #[test]
    fn base_takes_3_and_leaves_1_health() {
        assert_eq!(left(false), [(6, 6), (0, 1), (0, 1)]);
    }

    #[test]
    fn radiant_takes_6() {
        assert_eq!(left(true), [(3, 3), (0, 1), (0, 1)]);
    }
}
