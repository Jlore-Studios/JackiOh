//! SPEC §8.16 VG #78.2 Volcanic Potion (R5865100, R346, R59, R386, R8341007, R767000).
//! `damage_all` of `damage` to every Unit on both sides; its printed Pierce passes Armor (R346), every hit
//! landing before one state check (R59).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-078-2";

fn volcanic() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            vec![damage_all(json_as(json!({
                "amount": param(&*ctx, "damage"),
                "side": "any",
                "ignoreArmor": true,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script: the Radiant face's `damage` is 4 (R386).
    CardScripts { base: volcanic(), radiant: volcanic() }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// A body with 9 Health and no text, and one with 7 and Armor 7.
    const BODY: &str = "core-019";
    const ARMORED: &str = "stand-in (4) 7/7 Armor 7 R14/14 Armor 7, Reborn";

    fn erupt(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "field": [{ "def": BODY, "lane": 1 }] },
            "p2": { "hand": [FILLER], "field": [{ "def": ARMORED, "lane": 2 }] },
        }));
        s.play(ID, json!({}));
        s
    }

    fn hit_every_unit_through_armor(radiant: bool, amount: i32) {
        let mut s = erupt(radiant);
        let own = unit_or_blank(&s, P1, 1);
        let armored = unit_or_blank(&s, P2, 2);
        s.expect_stats(&own, json!({ "health": 9 - amount }));
        s.expect_stats(&armored, json!({ "health": 7 - amount }));
        s.expect_health(P1, 30).expect_health(P2, 30);
    }

    mod base {
        use super::*;

        #[test]
        fn deals_2_to_every_unit_through_armor() {
            hit_every_unit_through_armor(false, 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn deals_4_to_every_unit_through_armor() {
            hit_every_unit_through_armor(true, 4);
        }
    }
}
