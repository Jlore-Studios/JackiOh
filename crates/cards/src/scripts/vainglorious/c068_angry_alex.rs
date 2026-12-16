//! SPEC §8.16 VG #68 Angry Alex (R5865100, R5865000, R5865001).
//! Crit 50 rolls each hit at 50 out of 100 less what its misses took (R5865001), so a miss makes its next hit
//! sure; the Radiant face's Crit 100 crits every hit.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-068";

pub fn script() -> CardScripts {
    let base = Script::default();
    // The Radiant face's Crit 100 and doubled stats are catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::crit::{crit_chance, crit_on};

    const START: i32 = 30;

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4), "health": START },
        }))
    }

    #[test]
    fn r5865001_base_crit_50_rolls_at_one_in_two() {
        let mut s = board(false);
        s.play(ID, json!({}));
        let alex = s.card(ID).clone();
        assert_eq!(crit_on(s.state(), &alex), 50);
        assert!((crit_chance(s.state(), &alex) - 0.5).abs() < f64::EPSILON);
        assert!(has_keyword(&s.stats(ID).keywords, KeywordKind::Rush));
    }

    #[test]
    fn r5865000_radiant_crit_100_doubles_its_first_hit() {
        let mut s = scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": true, "lane": 1 }], "hand": [FILLER], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4), "health": START },
        }));
        assert!(has_keyword(&s.stats(ID).keywords, KeywordKind::Rush));
        s.attack(ID, "hero");
        s.expect_health(P2, START - 8 * 2);
    }
}
