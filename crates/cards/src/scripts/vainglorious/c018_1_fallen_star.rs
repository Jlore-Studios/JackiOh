//! SPEC §8.16 VG #18.1 Fallen Star (R5865707).
//! Its keywords are catalog data; VG #18 Celeste summons it on the enemy's side and Tributes it.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-018-1";

pub fn script() -> CardScripts {
    // Flexible and Can't Defend on both faces: catalog data only.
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
        let star = s.unit_at(P1, 1);
        [KeywordKind::Flexible, KeywordKind::CantDefend]
            .into_iter()
            .filter(|kind| unit_has(s.state(), &star, *kind))
            .collect()
    }

    #[test]
    fn it_is_flexible_and_cannot_defend() {
        assert_eq!(keywords(false), [KeywordKind::Flexible, KeywordKind::CantDefend]);
    }

    #[test]
    fn radiant_it_is_flexible_and_cannot_defend() {
        assert_eq!(keywords(true), [KeywordKind::Flexible, KeywordKind::CantDefend]);
    }
}
