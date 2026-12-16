//! SPEC §8.15 S++ #6.1 Tiny Spacemine (R6510004, R89, R60, R63; S #49's R1852000, R1860004, R4396000).
//! S++ #6 Spacemine Launcher's token: S #49 Spacemine's script on a 3/1 (Radiant 6/2) body. Its Death is one hit
//! of the Attack it died with to each of `targets` different random enemies, then its copy fuses into the
//! Dormant Starship, as any Starship Piece's does.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-006-1";

pub fn script() -> CardScripts {
    crate::scripts::stinkyscape::c049_spacemine::script()
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::expect_costs;
    use crate::testing::*;

    /// Rapid Replenish: a Spell to hold (§2.5).
    const ANCHOR: &str = "core-010";

    /// A Tiny Spacemine of p1's destroyed, two Vanillas across: the mine's id.
    fn mined(radiant: bool) -> (Scenario, String) {
        let mut s = scenario(json!({
            "p1": {
                "hand": [HIT_JOB, ANCHOR],
                "mana": 10,
                "field": [card_spec(ID, radiant)],
                "library": filler(4),
            },
            "p2": { "hand": [ANCHOR], "field": [VANILLA, VANILLA], "library": filler(4) },
        }));
        let me = s.card(ID).clone();
        s.play(HIT_JOB, json!({ "targets": pick::instance(&me) }));
        (s, me.id)
    }

    fn hits_from(s: &Scenario, source: &str) -> Vec<i32> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Damage {
                    source_id: Some(from),
                    amount,
                    ..
                } if from == source => Some(*amount),
                _ => None,
            })
            .collect()
    }

    /// R6510004: the token is a (1) Cost 3/1, Radiant 6/2, Starship Piece alone.
    #[test]
    fn r6510004_its_faces_are_3_1_and_6_2_starship_piece_at_a_cost_of_1() {
        for (radiant, attack, health) in [(false, 3, 1), (true, 6, 2)] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(ID, radiant), ANCHOR], "library": filler(4), "mana": 10 },
                "p2": { "hand": [ANCHOR], "library": filler(4) },
            }));
            expect_costs(&mut s, ID, 1, json!({ "zone": 1 }));
            s.state_mut().players.p1.mana.current = 10;
            s.play(ID, json!({ "zone": 1 }));
            let mine = s.unit_at(P1, 1).id;
            s.expect_stats(mine.as_str(), json!({ "attack": attack, "health": health }));
            let keywords: Vec<String> = s.stats(mine.as_str()).keywords.iter().map(keyword_key).collect();
            assert_eq!(keywords, ["Starship Piece"], "radiant {radiant}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r6510004_its_death_deals_its_3_attack_to_one_random_enemy() {
            let (s, me) = mined(false);
            assert_eq!(hits_from(&s, &me), vec![3]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6510004_its_death_deals_its_6_attack_to_two_random_enemies() {
            let (s, me) = mined(true);
            assert_eq!(hits_from(&s, &me), vec![6, 6]);
        }
    }
}
