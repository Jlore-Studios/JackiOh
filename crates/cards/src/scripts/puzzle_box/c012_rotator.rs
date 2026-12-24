//! SPEC §8.17 PB #12 Rotator (R8363000, R8364002).

use jackioh_engine::effects::step_enemy_row;
use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-012";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|_ctx| vec![step_enemy_row()])),
        ..Script::default()
    };
    // The same script: the Radiant face adds stats and Rush, catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn turn(radiant: bool, enemy: Value) -> (Scenario, Vec<(String, i32)>) {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": [VANILLA], "library": crate::filler(2) },
            "p2": enemy,
        }));
        let before = lanes(&s);
        s.play(ID, json!({}));
        (s, before)
    }

    fn lanes(s: &Scenario) -> Vec<(String, i32)> {
        (1..=5).filter_map(|lane| s.unit(P2, lane).map(|unit| (unit.id.clone(), lane))).collect()
    }

    fn stepped(before: Vec<(String, i32)>) -> Vec<(String, i32)> {
        let mut after: Vec<(String, i32)> = before.into_iter().map(|(id, lane)| (id, lane % 5 + 1)).collect();
        after.sort_by_key(|(_, lane)| *lane);
        after
    }

    #[test]
    fn r8364002_base_moves_every_enemy_unit_one_lane_right_and_the_last_to_the_first() {
        let (s, before) = turn(false, json!({
            "field": [VANILLA, { "def": VANILLA, "lane": 3, "damage": 1 }, { "def": VANILLA, "lane": 5 }],
            "library": crate::filler(2),
        }));
        assert_eq!(lanes(&s), stepped(before));
        assert_eq!(s.unit_at(P2, 4).damage, 1, "its damage travels with it");
        assert!(s.unit(P1, 1).is_some(), "its own side stays put");
        let own = s.unit_at(P1, 2);
        assert!(s.attacks_of(&own).is_empty());
    }

    #[test]
    fn r8364002_a_full_row_turns_whole() {
        let (s, before) = turn(false, json!({
            "field": [VANILLA, VANILLA, VANILLA, VANILLA, VANILLA],
            "library": crate::filler(2),
        }));
        assert_eq!(before.len(), 5);
        assert_eq!(lanes(&s), stepped(before));
    }

    #[test]
    fn r8364002_a_locked_zone_takes_the_unit() {
        const SIGIL: &str = "puzzlebox-010";
        let mut s = scenario(json!({
            "p1": { "hand": [SIGIL, card_spec(ID, false), FILLER], "library": crate::filler(2) },
            "p2": { "field": [VANILLA], "library": crate::filler(2) },
        }));
        s.play(SIGIL, json!({ "targets": [{ "pick": "zone", "player": "p2", "row": "units", "lane": 2 }] }));
        let before = lanes(&s);
        s.play(ID, json!({}));
        assert_eq!(lanes(&s), stepped(before));
    }

    #[test]
    fn radiant_turns_the_row_and_rushes() {
        let (mut s, before) = turn(true, json!({ "field": [VANILLA], "library": crate::filler(2) }));
        assert_eq!(lanes(&s), stepped(before));
        let own = s.unit_at(P1, 2);
        s.expect_stats(&own, json!({ "attack": 4, "health": 4 }));
        assert!(!s.attacks_of(&own).is_empty());
    }
}
