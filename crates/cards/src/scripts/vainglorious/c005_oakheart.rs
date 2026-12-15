//! SPEC §8.16 VG #5 Oakheart (R5865100, R5865203).
//! A Field Spell whose `StaticFlags.hero_health_aura` (A5, R5865203) lends its controller's hero 10
//! (Radiant 20) max health and health while it acts, the declared `heroHealth` (R386); when it stops, max
//! health falls back and health only as far as the new max (Hearthstone's aura rule).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-005";

fn printed(radiant: bool) -> i32 {
    let def = crate::card_def(ID);
    match def
        .params
        .iter()
        .flatten()
        .find(|param| param.key == "heroHealth")
    {
        Some(param) if radiant => param.radiant,
        Some(param) => param.base,
        None => panic!("{ID} declares heroHealth"),
    }
}

fn oakheart(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            hero_health_aura: Some(printed(radiant)),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: oakheart(false),
        radiant: oakheart(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::items::hero_max_health;

    const BASE_HEALTH: i32 = 10;
    const RADIANT_HEALTH: i32 = 20;

    fn played(radiant: bool) -> Scenario {
        let mut s = crate::scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    #[test]
    fn base_the_hero_gains_ten_health_and_max_health() {
        let mut s = played(false);
        s.expect_health(P1, HERO_HEALTH + BASE_HEALTH);
        assert_eq!(hero_max_health(s.state(), P1), HERO_HEALTH + BASE_HEALTH);
    }

    #[test]
    fn radiant_the_hero_gains_twenty() {
        let mut s = played(true);
        s.expect_health(P1, HERO_HEALTH + RADIANT_HEALTH);
        assert_eq!(hero_max_health(s.state(), P1), HERO_HEALTH + RADIANT_HEALTH);
    }
}
