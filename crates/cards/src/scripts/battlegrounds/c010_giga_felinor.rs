//! SPEC §8.18 BG #10 GIGA Felinor (R9249052, R9249053, R9251002).
//! FvH #89 on one lane: Cleave, catalog data, is what its size does, so no script runs.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-010";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn swung(radiant: bool) -> Vec<i32> {
        let wall = "stand-in (1) 0/40";
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant), wall], "library": crate::filler(4) },
            "p2": { "field": [wall, wall, wall, wall], "library": crate::filler(4) },
        }));
        let (me, middle) = (s.unit_at(P1, 1), s.unit_at(P2, 2));
        assert_eq!(s.unit_at(P1, 2).def_id, "stand-in (1) 0/40", "it takes one lane");
        assert!(!has_keyword(&s.stats(&me).keywords, KeywordKind::Giga));
        s.attack(&me, &middle);
        units_of(&s, P2).iter().map(|unit| unit.damage).collect()
    }

    #[test]
    fn base_hits_the_neighbors_too() {
        assert_eq!(swung(false), [5, 5, 5, 0]);
    }

    #[test]
    fn radiant_hits_them_for_10() {
        assert_eq!(swung(true), [10, 10, 10, 0]);
    }
}
