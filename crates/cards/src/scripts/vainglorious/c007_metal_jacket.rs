//! SPEC §8.16 VG #7 Metal Jacket (R5865100, R5865201, R5865800).
//! A Field Spell. Its controller's hero has Armor 2 (Radiant 4) through `StaticFlags.hero_armor`, Going
//! Long's grant (R124), which reads the declared `armor`; its Units have it by an aura (R5865800). The
//! hero takes 15% (Radiant 30%) less from each hit, the cut rounded down after Armor (A2, R5865201), the
//! declared `damageCut` (R386).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-007";

fn printed(radiant: bool) -> i32 {
    let def = crate::card_def(ID);
    match def.params.iter().flatten().find(|param| param.key == "damageCut") {
        Some(param) if radiant => param.radiant,
        Some(param) => param.base,
        None => panic!("{ID} declares damageCut"),
    }
}

fn armor_aura() -> AuraHook {
    aura_hook(|args: HookArgs<'_>| {
        let armor = param(&args, "armor");
        let controller = args.self_.controller;
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| unit.controller == controller),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Armor { n: armor }]),
                ..StatMod::default()
            },
        }]
    })
}

fn jacket(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            hero_armor: Some(FlagOrCount::Flag(true)),
            hero_damage_cut_percent: Some(printed(radiant)),
            ..StaticFlags::default()
        }),
        aura: Some(armor_aura()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: jacket(false),
        radiant: jacket(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::damage::hero_armor_of;
    use jackioh_engine::wire::armor_of;

    const GIANT: &str = "stand-in (1) 22/22";
    const SMALL: &str = "stand-in (1) 5/5";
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
            "p2": { "hand": [FILLER], "field": [GIANT, SMALL], "library": filler(4) },
        }))
    }

    /// The hero's Armor and its Units', then a 22 to the hero: Armor first, then the cut rounded down.
    fn run(radiant: bool, armor: i32, cut: i32) {
        let mut s = attacked(radiant);
        assert_eq!(hero_armor_of(s.state(), P1), armor);
        let wall = s.unit_at(P1, 1);
        assert_eq!(armor_of(&s.stats(&wall).keywords), armor);
        let giant = s.unit_at(P2, 1);
        s.attack(&giant, "hero");
        let after_armor = 22 - armor;
        s.expect_health(P1, HERO_HEALTH - (after_armor - after_armor * cut / 100));
    }

    #[test]
    fn base_armor_two_and_fifteen_percent_less() {
        run(false, 2, 15);
    }

    #[test]
    fn radiant_armor_four_and_thirty_percent_less() {
        run(true, 4, 30);
    }

    #[test]
    fn r5865800_its_units_have_its_armor_and_not_the_heros_cut() {
        let mut s = attacked(false);
        let wall = s.unit_at(P1, 1);
        let small = s.unit_at(P2, 2);
        s.attack(&small, &wall);
        // 5 less Armor 2 is 3.
        s.expect_stats(&wall, json!({ "health": 7 }));
    }
}
