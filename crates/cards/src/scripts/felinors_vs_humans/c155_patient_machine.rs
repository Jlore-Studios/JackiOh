//! SPEC §8.14 FvH #155 Plagiarized: Patient Machine (R2195003, R4577000, R1839000, R1839001, R1839002, §8.13).
//! A copy of IA #199 as of the set's founding (FV4), not a re-export. Change: it costs (1), from (2). Dormant
//! (`StaticFlags.slumber { turns: 1 }`), awake at the start of its controller's next turn; Radiant's
//! `when_this_awakens` deals `damage` to one random enemy still standing (`damage_random_enemies`).

use jackioh_engine::effects::damage_random_enemies;
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-155";

const DORMANT_TURNS: i32 = 1;

fn patient(radiant_face: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            slumber: Some(SlumberText {
                turns: Some(DORMANT_TURNS),
                wakes_by: None,
            }),
            ..StaticFlags::default()
        }),
        triggers: if radiant_face {
            vec![when_this_awakens("awakens", |ctx, _event| {
                vec![damage_random_enemies(json_as(json!({
                    "count": 1,
                    "amount": param(&*ctx, "damage"),
                })))]
            })]
        } else {
            vec![]
        },
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: patient(false),
        radiant: patient(true),
    }
}

// FvH #155 — SPEC §8.14 row 155; IA #199's tests (SPEC §8.13 row 199), on this card.
#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const FILLER: &str = "core-005"; // Stockpile

    fn played(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "library": crate::filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn awake(s: &mut Scenario) {
        s.end_turn();
        s.end_turn();
        assert_eq!(s.state().active, P1);
    }

    mod base {
        use super::*;

        #[test]
        fn wakes_at_the_next_own_start_and_deals_nothing() {
            let mut s = played(false, "patient-base");
            assert!(is_slumbering(&s.unit_at(P1, 1)));
            awake(&mut s);
            assert!(!is_slumbering(&s.unit_at(P1, 1)));
            assert_eq!(s.state().players[P2].hero.health, HERO_HEALTH);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn wakes_at_the_next_own_start_and_hits_the_enemy_hero_on_an_empty_board() {
            let mut s = played(true, "patient-radiant");
            awake(&mut s);
            assert!(!is_slumbering(&s.unit_at(P1, 1)));
            assert_eq!(s.state().players[P2].hero.health, HERO_HEALTH - 4);
        }
    }
}
