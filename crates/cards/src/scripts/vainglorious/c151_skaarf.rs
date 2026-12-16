//! SPEC §8.16 VG #151 Skaarf (R5865100, R81).
//! Cry: a #151.1 Goo Puddle, a Field Spell, summoned into the empty enemy backrow zone its controller
//! declared with the play (R81), the enemy's to control; Radiant on the Radiant face.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-151";
pub const GOO_PUDDLE: &str = "vainglorious-151-1";

/// The check `target_checks` reads: only an open zone is offered, so it keeps the backrow's.
const BACKROW_ZONE: &str = "backrowZone";

fn skaarf(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl::zone(
            1,
            1,
            json!({ "side": "enemy", "of": ["zone"], "check": BACKROW_ZONE }),
        )],
        target_checks: IndexMap::from([(
            BACKROW_ZONE,
            target_check(|args| {
                matches!(
                    args.selection,
                    Selection::Zone {
                        row: Row::Backrow,
                        ..
                    }
                )
            }),
        )]),
        cry: Some(hook(move |ctx| {
            ctx.targets
                .iter()
                .filter_map(|selection| match selection {
                    Selection::Zone {
                        row: Row::Backrow,
                        lane,
                        ..
                    } => Some(summon(json_as(json!({
                        "defId": GOO_PUDDLE,
                        "player": "enemy",
                        "lane": lane,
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
        assert!(zones.iter().all(|(row, _)| *row == Row::Backrow));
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
}
