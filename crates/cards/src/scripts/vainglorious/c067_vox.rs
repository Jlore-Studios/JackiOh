//! SPEC §8.16 VG #67 Vox (R5865100, R5865214, R5865857, R3554006, R767000). After a hit Vox deals, attacking or
//! striking back, each Unit of the hit one's adjacent group is hit once for the same amount (`chains_attack_damage`).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-067";

fn vox() -> Script {
    Script {
        static_flags: Some(StaticFlags {
            chains_attack_damage: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // The same script: Radiant's Frenzy and stats are catalog data.
    CardScripts {
        base: vox(),
        radiant: vox(),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const WALL: &str = "stand-in (1) 0/30";

    fn check(radiant: bool, attack: i32) {
        let wall = |lane: i32| json!({ "def": WALL, "position": "ATK", "lane": lane });
        let mut s = crate::scenario(json!({
            "seed": "vox",
            "p1": { "field": [{ "def": ID, "radiant": radiant, "position": "ATK" }],
                    "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "field": [wall(1), wall(2), wall(3), wall(5)], "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let vox = s.unit_at(P1, 1).id;
        let middle = s.unit_at(P2, 2).id;
        assert!(has_keyword(&s.stats(&vox).keywords, KeywordKind::Rush));
        assert!(has_keyword(&s.stats(&vox).keywords, KeywordKind::Windfury));
        assert_eq!(has_keyword(&s.stats(&vox).keywords, KeywordKind::Frenzy), radiant);
        s.attack(vox.as_str(), middle.as_str());
        assert_eq!(
            [1, 2, 3, 5].map(|lane| s.unit_at(P2, lane).damage),
            [attack, attack, attack, 0]
        );
    }

    #[test]
    fn base_its_hit_chains_through_the_adjacent_group_once_each() {
        check(false, 2);
    }

    #[test]
    fn radiant_its_hit_chains_through_the_adjacent_group_once_each() {
        check(true, 4);
    }

    #[test]
    fn base_its_chain_jumps_into_the_backrow_behind_the_hit_unit() {
        const BACK: &str = "stand-in (1) 0/30 Flying";
        let mut s = crate::scenario(json!({
            "seed": "vox-backrow",
            "p1": { "field": [{ "def": ID, "position": "ATK" }], "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "field": [
                { "def": WALL, "position": "ATK", "lane": 1 },
                { "def": BACK, "row": "backrow", "lane": 1 },
                { "def": BACK, "row": "backrow", "lane": 4 },
            ], "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let vox = s.unit_at(P1, 1).id;
        let front = s.unit_at(P2, 1).id;
        s.attack(vox.as_str(), front.as_str());
        let back = s.backrow(P2, 1).expect("the backrow Unit");
        let far = s.backrow(P2, 4).expect("the far one");
        assert_eq!(s.unit_at(P2, 1).damage, 2);
        assert_eq!(back.damage, 2, "the backrow Unit behind is the next jump");
        assert_eq!(far.damage, 0, "a backrow Unit with no hit neighbour is not");
    }

    #[test]
    fn r5865857_radiant_its_strike_back_chains_too() {
        let wall = |lane: i32| json!({ "def": WALL, "position": "ATK", "lane": lane });
        let mut s = crate::scenario(json!({
            "seed": "vox-strike-back",
            "p1": { "field": [wall(1), wall(2), wall(3)], "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "field": [{ "def": ID, "radiant": true, "position": "ATK", "lane": 2 }],
                    "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let attacker = s.unit_at(P1, 2).id;
        let vox = s.unit_at(P2, 2).id;
        s.card_mut(attacker.as_str()).buffs.attack = 1;
        s.attack(attacker.as_str(), vox.as_str());
        assert_eq!([1, 2, 3].map(|lane| s.unit_at(P1, lane).damage), [4, 4, 4]);
    }
}
