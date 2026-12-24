//! SPEC §8.17 PB #1 Practice Golem (R8363000).
//! Keywords only: catalog data (§6.1).

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-001";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "hand": [FILLER], "library": crate::filler(2) },
            "p2": { "field": ["stand-in (1) 2/2"], "library": crate::filler(2) },
        }))
    }

    fn has(s: &Scenario, kind: KeywordKind) -> bool {
        has_keyword(&s.stats(s.unit_at(P1, 1)).keywords, kind)
    }

    #[test]
    fn base_is_a_0_8_that_cannot_attack() {
        let mut s = board(false);
        let golem = s.unit_at(P1, 1);
        s.expect_stats(&golem, json!({ "attack": 0, "health": 8 }));
        assert!(s.attacks_of(&golem).is_empty());
        assert!(has(&s, KeywordKind::CantAttack));
        assert!(!has(&s, KeywordKind::Taunt));
    }

    #[test]
    fn radiant_is_a_0_16_taunt_that_cannot_attack() {
        let mut s = board(true);
        let golem = s.unit_at(P1, 1);
        s.expect_stats(&golem, json!({ "attack": 0, "health": 16 }));
        assert!(s.attacks_of(&golem).is_empty());
        assert!(has(&s, KeywordKind::CantAttack));
        assert!(has(&s, KeywordKind::Taunt));
    }
}
