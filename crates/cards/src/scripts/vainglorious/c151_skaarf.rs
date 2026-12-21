//! SPEC §8.16 VG #151 Skaarf (R5865100, R81, R8566020).
//! Cry: a #151.1 Goo Puddle summoned into the empty enemy zone its controller declared with the play (R81),
//! the enemy's to control; Radiant on the Radiant face. Since issue #8566 the Puddle is a Flexible Unit, so
//! the zone is a unit zone or a backrow zone, where it stands (R5048000, R1081000).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-151";
pub const GOO_PUDDLE: &str = "vainglorious-151-1";

fn skaarf(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl::zone(1, 1, json!({ "side": "enemy", "of": ["zone"] }))],
        cry: Some(hook(move |ctx| {
            ctx.targets
                .iter()
                .filter_map(|selection| match selection {
                    Selection::Zone { row, lane, .. } => Some(summon(json_as(json!({
                        "defId": GOO_PUDDLE,
                        "player": "enemy",
                        "lane": lane,
                        // R5048000: a fresh Flexible Unit's backrow lane.
                        "backrow": *row == Row::Backrow,
                        "radiant": radiant,
                    })))),
                    _ => None,
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: skaarf(false),
        radiant: skaarf(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{GOO_PUDDLE, ID};
    use crate::testing::*;

    const TRAP: &str = "stand-in (1) Trap";

    fn board(radiant: bool, their_backrow: Value) -> Scenario {
        crate::scenario(json!({
            "seed": "skaarf",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": crate::filler(3), "mana": 10 },
            "p2": { "hand": [FILLER], "backrow": their_backrow, "library": crate::filler(3) },
        }))
    }

    /// The zone picks the play is offered, as `(row, lane)` pairs.
    fn offered(s: &Scenario) -> Vec<(Row, i32)> {
        s.play_targets(ID)
            .iter()
            .filter_map(|selection| match selection {
                Selection::Zone { row, lane, .. } => Some((*row, *lane)),
                _ => None,
            })
            .collect()
    }

    fn summons_a_puddle_into_the_chosen_enemy_backrow_zone(radiant: bool) {
        let mut s = board(radiant, json!([{ "def": TRAP, "lane": 1 }]));
        let zones = offered(&s);
        // R8566020: a unit zone too, the Puddle a Flexible Unit.
        assert!(zones.contains(&(Row::Units, 2)) && zones.contains(&(Row::Backrow, 3)), "{zones:?}");
        assert!(
            !zones.contains(&(Row::Backrow, 1)),
            "an occupied zone is not offered"
        );
        s.play(
            ID,
            json!({ "zone": 1, "targets": [{ "pick": "zone", "player": "p2", "row": "backrow", "lane": 3 }] }),
        );
        let puddle = s.backrow(P2, 3).expect("a Goo Puddle in the chosen zone");
        assert_eq!(puddle.def_id, GOO_PUDDLE);
        assert_eq!(puddle.controller, P2);
        assert_eq!(puddle.radiant, radiant);
    }

    #[test]
    fn base_summons_a_goo_puddle_into_the_chosen_empty_enemy_zone() {
        summons_a_puddle_into_the_chosen_enemy_backrow_zone(false);
    }

    #[test]
    fn radiant_summons_a_radiant_goo_puddle_into_the_chosen_empty_enemy_zone() {
        summons_a_puddle_into_the_chosen_enemy_backrow_zone(true);
    }

    /// R8566020: into an empty enemy unit zone, a 0/1 Unit there.
    #[test]
    fn r8566020_summons_a_goo_puddle_into_a_chosen_enemy_unit_zone() {
        let mut s = board(false, json!([]));
        s.play(
            ID,
            json!({ "zone": 1, "targets": [{ "pick": "zone", "player": "p2", "row": "units", "lane": 2 }] }),
        );
        let puddle = s.unit_at(P2, 2);
        assert_eq!(puddle.def_id, GOO_PUDDLE);
        assert_eq!(puddle.controller, P2);
        assert!(s.backrow(P2, 2).is_none());
    }
}
