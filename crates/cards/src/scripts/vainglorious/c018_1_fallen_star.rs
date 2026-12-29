//! SPEC §8.16 VG #18.1 Fallen Star (R5865707, R10014001).
//! A Field Spell whose Flexible is catalog data; VG #18 Celeste summons it on the enemy's side and Tributes it.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-018-1";

pub fn script() -> CardScripts {
    // Flexible on both faces, and Immutable on the Radiant one: catalog data only.
    CardScripts {
        base: Script::default(),
        radiant: Script::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn lies_as_a_flexible_field_spell(radiant: bool) {
        let s = scenario(json!({
            "p1": { "hand": [FILLER], "field": [{ "def": ID, "radiant": radiant, "row": "units", "lane": 1 }] },
            "p2": { "hand": [FILLER] },
        }));
        let star = s.unit(P1, 1).expect("the Star");
        assert_eq!(card_type_of(s.state(), &star), CardType::FieldSpell);
        assert!(unit_has(s.state(), &star, KeywordKind::Flexible));
        assert!(zones::lies_on_unit_zone(s.state(), &star));
        // R276: the Radiant face is Immutable, the base one not.
        assert_eq!(unit_has(s.state(), &star, KeywordKind::Immutable), radiant);
    }

    #[test]
    fn r10014001_base_it_is_a_flexible_field_spell() {
        lies_as_a_flexible_field_spell(false);
    }

    #[test]
    fn r10014001_radiant_it_is_a_flexible_field_spell() {
        lies_as_a_flexible_field_spell(true);
    }
}
