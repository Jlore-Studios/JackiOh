//! SPEC §8.16 VG #9 Slumbering Husk (R8853000, R5865100, R5865200).
//! A Field Spell capping each hit on its controller's Units and hero (A1) at 60% (Radiant 25%) of the
//! target's max health, rounded down (§4.4 step 3), the declared `hitCap` (R386).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-009";

const RADIANT_HIT_CAP_BEFORE_8853: i32 = 40;

fn printed(radiant: bool) -> i32 {
    let def = crate::card_def(ID);
    match def.params.iter().flatten().find(|param| param.key == "hitCap") {
        Some(param) if radiant => param.radiant,
        Some(param) => param.base,
        None => panic!("{ID} declares hitCap"),
    }
}

fn husk(hit_cap: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            hit_cap_percent: Some(hit_cap),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: husk(printed(false)),
        radiant: husk(printed(true)),
    }
}

/// R767000: before the Radiant pass (#8853).
pub fn script_before_8853() -> CardScripts {
    CardScripts {
        base: husk(printed(false)),
        radiant: husk(RADIANT_HIT_CAP_BEFORE_8853),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const GIANT: &str = "stand-in (1) 25/25";
    const WALL: &str = "stand-in (1) 0/10";

    fn attacked(radiant: bool) -> Scenario {
        crate::scenario(json!({
            "active": "p2",
            "p1": {
                "hand": [FILLER],
                "field": [WALL],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(4),
            },
            "p2": { "hand": [FILLER], "field": [GIANT, GIANT], "library": filler(4) },
        }))
    }

    #[test]
    fn base_a_hit_takes_at_most_sixty_percent_of_max_health() {
        let mut s = attacked(false);
        let wall = s.unit_at(P1, 1);
        let (first, second) = (s.unit_at(P2, 1), s.unit_at(P2, 2));
        s.attack(&first, &wall);
        s.expect_stats(&wall, json!({ "health": 4 }));
        s.attack(&second, "hero");
        s.expect_health(P1, HERO_HEALTH - HERO_HEALTH * 60 / 100);
    }

    #[test]
    fn radiant_a_hit_takes_at_most_25_percent() {
        let mut s = attacked(true);
        let wall = s.unit_at(P1, 1);
        let (first, second) = (s.unit_at(P2, 1), s.unit_at(P2, 2));
        s.attack(&first, &wall);
        // 25% of 10 is 2.5, rounded down (§4.4 step 3).
        s.expect_stats(&wall, json!({ "health": 8 }));
        s.attack(&second, "hero");
        s.expect_health(P1, HERO_HEALTH - HERO_HEALTH * 25 / 100);
    }
}
