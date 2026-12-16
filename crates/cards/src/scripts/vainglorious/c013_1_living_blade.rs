//! SPEC §8.16 VG #13.1 Living Blade (R5865705).
//! Its keywords are catalog data; VG #13 Ishtar's hook sends it after Ishtar's target.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-013-1";

pub fn script() -> CardScripts {
    // Flexible, Ranged and Pierce, the Radiant face's Reborn too: catalog data only.
    CardScripts {
        base: Script::default(),
        radiant: Script::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn keywords(radiant: bool) -> Vec<KeywordKind> {
        let s = scenario(json!({
            "p1": { "hand": [FILLER], "field": [{ "def": ID, "radiant": radiant }] },
            "p2": { "hand": [FILLER] },
        }));
        let blade = s.unit_at(P1, 1);
        [
            KeywordKind::Flexible,
            KeywordKind::Ranged,
            KeywordKind::Pierce,
            KeywordKind::Reborn,
        ]
        .into_iter()
        .filter(|kind| unit_has(s.state(), &blade, *kind))
        .collect()
    }

    #[test]
    fn it_is_flexible_ranged_and_pierces() {
        assert_eq!(
            keywords(false),
            [KeywordKind::Flexible, KeywordKind::Ranged, KeywordKind::Pierce]
        );
    }

    #[test]
    fn radiant_it_also_has_reborn() {
        assert_eq!(
            keywords(true),
            [
                KeywordKind::Flexible,
                KeywordKind::Ranged,
                KeywordKind::Pierce,
                KeywordKind::Reborn
            ]
        );
    }
}
