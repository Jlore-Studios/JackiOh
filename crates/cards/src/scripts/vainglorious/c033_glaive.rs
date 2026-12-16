//! SPEC §8.16 VG #33 Glaive (R5865100, R5865000).
//! Rush, Crit and Cleave are catalog data; each Cleave splash is a hit of its own and rolls its own crit
//! (R5865000, VG2 #33).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-033";

pub fn script() -> CardScripts {
    let base = Script::default();
    // The Radiant face's Crit 50 and doubled stats are catalog data.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;
    use jackioh_engine::crit::crit_on;

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "field": [{ "def": ID, "radiant": radiant, "lane": 2 }], "hand": [FILLER], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn check(radiant: bool, crit: i32) {
        let s = board(radiant);
        assert_eq!(crit_on(s.state(), s.card(ID)), crit);
        let keywords = s.stats(ID).keywords;
        assert!(has_keyword(&keywords, KeywordKind::Rush) && has_keyword(&keywords, KeywordKind::Cleave));
    }

    #[test]
    fn r5865000_base_has_rush_crit_25_and_cleave() {
        check(false, 25);
    }

    #[test]
    fn r5865000_radiant_has_rush_crit_50_and_cleave() {
        check(true, 50);
    }
}
