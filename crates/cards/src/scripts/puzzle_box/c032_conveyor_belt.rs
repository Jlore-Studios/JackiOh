//! SPEC §8.17 PB #32 Conveyor Belt (R9983006, R8364002, R384).

use jackioh_engine::effects::step_row;
use jackioh_engine::prelude::*;
use jackioh_engine::query::is_unit_death;

pub const ID: &str = "puzzlebox-032";

const USES: i32 = 1;

fn step(player: PlayerId) -> Vec<Effect> {
    vec![step_row(json_as(json!({ "player": player })))]
}

fn belt(activations: Vec<ActivationDecl>) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("conveyor-belt", &[GameEventType::Destroyed], |_ctx, event| match event {
                GameEvent::Destroyed { controller, .. } => step(*controller),
                _ => vec![],
            })
            .with_when(|ctx, event| is_unit_death(&*ctx.state, event)),
        ],
        activations,
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: belt(vec![]),
        radiant: belt(vec![ActivationDecl {
            id: "step".to_string(),
            label: "Move your Units".to_string(),
            uses: ActivationUses::Count(USES),
            cost: None,
            targets: Vec::new(),
            modes: Vec::new(),
            can_activate: None,
            has: None,
            run: hook(|ctx| step(ctx.controller)),
        }]),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn rolling(radiant: bool, theirs: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "field": ["stand-in (1) 9/9", { "def": "stand-in (1) 1/9", "lane": 5 }],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "hand": [FILLER],
                "library": filler(2),
            },
            "p2": { "field": theirs, "library": filler(2) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s
    }

    fn lanes(s: &Scenario, player: PlayerId) -> Vec<i32> {
        (1..=5).filter(|lane| s.unit(player, *lane).is_some()).collect()
    }

    #[test]
    fn r9983006_a_death_moves_its_side_one_lane_right() {
        let field = json!(["stand-in (1) 1/1", "stand-in (1) 1/9", { "def": "stand-in (1) 1/9", "lane": 5 }]);
        let mut s = rolling(false, field);
        let unit = s.unit_at(P1, 1);
        s.attack(&unit, s.unit_at(P2, 1));
        assert_eq!(lanes(&s, P2), [1, 3]);
        assert_eq!(lanes(&s, P1), [1, 5]);
    }

    #[test]
    fn r9983006_a_row_with_a_giga_unit_stays() {
        let field = json!(["stand-in (1) 1/1", { "def": "felinorsvshumans-089", "lane": 3 }]);
        let mut s = rolling(false, field);
        let unit = s.unit_at(P1, 1);
        s.attack(&unit, s.unit_at(P2, 1));
        assert_eq!(lanes(&s, P2), [3]);
    }

    #[test]
    fn radiant_activates_to_move_your_units() {
        let mut s = rolling(true, json!([]));
        s.activate(s.backrow(P1, 1).expect("a card there"), json!({}));
        assert_eq!(lanes(&s, P1), [1, 2]);
    }
}
