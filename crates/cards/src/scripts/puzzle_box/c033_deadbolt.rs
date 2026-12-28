//! SPEC §8.17 PB #33 Deadbolt (R9983007, R9983002, R9386000).

use jackioh_engine::effects::lock_lane;
use jackioh_engine::prelude::*;
use jackioh_engine::query::is_unit_death;

pub const ID: &str = "puzzlebox-033";

fn bolt(side: &'static str) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tells_death_places: Some(true),
            ..StaticFlags::default()
        }),
        triggers: vec![
            TriggerDef::new("deadbolt", &[GameEventType::Destroyed], move |_ctx, event| match event {
                GameEvent::Destroyed { fell: Some(fell), .. } => (fell.first..=fell.last)
                    .map(|lane| lock_lane(json_as(json!({ "lane": lane, "side": side }))))
                    .collect(),
                _ => vec![],
            })
            .with_when(|ctx, event| is_unit_death(&*ctx.state, event)),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: bolt("any"),
        radiant: bolt("enemy"),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// The Locked zones, as player, row and lane, after p1's lane 2 kills `theirs`.
    fn bolted(radiant: bool, theirs: Value) -> Vec<(PlayerId, Row, i32)> {
        let mut s = scenario(json!({
            "p1": {
                "field": [{ "def": "stand-in (1) 99/99", "lane": 2 }],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "hand": [FILLER],
                "library": filler(2),
            },
            "p2": { "field": [theirs], "library": filler(2) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        let (unit, prey) = (s.unit_at(P1, 2), s.unit_at(P2, 3));
        s.attack(&unit, &prey);
        PLAYER_IDS
            .into_iter()
            .flat_map(|player| [Row::Units, Row::Backrow].map(|row| slots_of(player, row)).concat())
            .filter(|slot| is_locked(s.state(), *slot))
            .map(|slot| (slot.player, slot.row, slot.lane))
            .collect()
    }

    #[test]
    fn r9983007_a_death_locks_its_whole_lane() {
        let lane = [P1, P2].map(|player| [Row::Units, Row::Backrow].map(|row| (player, row, 3))).concat();
        assert_eq!(bolted(false, json!({ "def": "stand-in (1) 1/1", "lane": 3 })), lane);
    }

    #[test]
    fn r9983007_a_giga_unit_locks_both_of_its_lanes() {
        let locked = bolted(false, json!({ "def": "felinorsvshumans-089", "lane": 3 }));
        assert_eq!(locked.len(), 8);
        assert!(locked.iter().all(|(_, _, lane)| [3, 4].contains(lane)));
    }

    #[test]
    fn radiant_locks_the_enemys_side_alone() {
        let locked = bolted(true, json!({ "def": "stand-in (1) 1/1", "lane": 3 }));
        assert_eq!(locked, [(P2, Row::Units, 3), (P2, Row::Backrow, 3)]);
    }
}
