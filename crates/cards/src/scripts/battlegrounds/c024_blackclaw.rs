//! SPEC §8.18 BG #24 Blackclaw (R9249052, R9249053, R4783001, R9253001).
//! VG #189's damage that also Burns, with neither its lane, its Tribute nor its attack at each turn's end.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-024";

pub fn script() -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            damage_also_burns: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn hit(radiant: bool) -> (i32, Option<i32>, i32) {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant)], "library": crate::filler(4) },
            "p2": { "field": ["stand-in (1) 8/40"], "library": crate::filler(4) },
        }));
        let (me, wall) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
        s.attack(me.as_str(), wall.as_str());
        let wall = s.unit_at(P2, 1);
        (wall.damage, wall.counters.burn, s.unit_at(P1, 1).damage)
    }

    #[test]
    fn base_burns_what_it_hits_for_and_blocks_3() {
        assert_eq!(hit(false), (6, Some(6), 5));
    }

    #[test]
    fn radiant_burns_for_12_and_blocks_6() {
        assert_eq!(hit(true), (12, Some(12), 2));
    }
}
