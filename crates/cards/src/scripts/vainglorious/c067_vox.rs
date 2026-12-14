//! SPEC §8.16 VG #67 Vox (R5865100, R5865214, R3554006). Rush and Windfury (Radiant also Frenzy) are
//! catalog data. After a hit Vox deals, attacking or striking back, the same amount jumps to a Unit next
//! to the hit one, and on until no unhit neighbour is left: each Unit of the hit one's adjacent group is
//! hit once (`StaticFlags.chains_attack_damage`).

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
}
