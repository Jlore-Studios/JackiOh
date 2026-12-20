//! SPEC §8.16 VG #132 Turret (R5865100, R3550001, R7772002).
//! Flexible and Ranged are catalog data. Armor 5 (Radiant 10) is a conditional keyword while no enemy Unit
//! stands across its lane (engine I's `no_enemy_unit_across`, E30), read in the layers with its printed ones.

use std::sync::Arc;

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-132";

/// Its Armor while the zone across is empty, base and Radiant.
const ARMOR: i32 = 5;
const RADIANT_ARMOR: i32 = 10;

fn turret(armor: i32) -> Script {
    Script {
        conditional_keywords: Some(Arc::new(move |args: HookArgs<'_>| {
            if no_enemy_unit_across(args.state, args.self_) {
                vec![Keyword::Armor { n: param_or(&args, "armor", armor) }]
            } else {
                Vec::new()
            }
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: turret(ARMOR),
        radiant: turret(RADIANT_ARMOR),
    }
}

#[cfg(test)]
mod tests {
    use super::{ARMOR, ID, RADIANT_ARMOR};
    use crate::testing::*;

    const STRIKER: &str = "stand-in (1) 6/40";

    /// p1's Turret (`radiant` its face) in lane 1; p2's striker in `lane`.
    fn board(radiant: bool, lane: i32) -> Scenario {
        crate::scenario(json!({
            "seed": "turret",
            "p1": { "field": [card_spec(ID, radiant)], "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "field": [{ "def": STRIKER, "lane": lane }], "hand": [FILLER], "library": crate::filler(4) },
        }))
    }

    fn armor(radiant: bool, lane: i32) -> i32 {
        let s = board(radiant, lane);
        s.stats(&s.unit_at(P1, 1).id).armor
    }

    #[test]
    fn base_has_armor_5_while_no_enemy_unit_is_across() {
        assert_eq!(armor(false, 3), ARMOR);
    }

    #[test]
    fn radiant_has_armor_10_while_no_enemy_unit_is_across() {
        assert_eq!(armor(true, 3), RADIANT_ARMOR);
    }

    #[test]
    fn an_enemy_unit_across_takes_the_armor_away() {
        assert_eq!(armor(false, 1), 0);
        assert_eq!(armor(true, 1), 0);
    }
}
