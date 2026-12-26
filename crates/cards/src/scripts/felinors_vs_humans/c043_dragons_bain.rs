//! SPEC §8.14 FvH #43 Dragon's Bane (R5235000, R5382015).
//! End of its controller's turn (R62): `damage_random_enemies` of count 1, the enemy hero or a standing enemy
//! Unit (R60, R1860004). Radiant: twice, each hit its own pick, so one enemy may take both and a destroyed
//! one is not picked again; its Pierce is read off the source for every hit (R346).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-043";

fn dragons_bain(hits: i32) -> Script {
    Script {
        end_of_turn: Some(hook(move |ctx| {
            let amount = param(&*ctx, "damage");
            (0..param_or(&*ctx, "times", hits))
                .map(|_| damage_random_enemies(json_as(json!({ "count": 1, "amount": amount }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: dragons_bain(1),
        radiant: dragons_bain(2),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    /// Dragon's Bane on p1's side, the enemy side empty, the enemy hero with `armor`.
    fn standing(radiant: bool, armor: i32) -> Scenario {
        scenario(json!({
            "p1": { "hand": [FILLER], "field": [card_spec(ID, radiant)], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4), "armor": armor },
        }))
    }

    /// Seeds the random enemy is drawn under.
    const SEEDS: usize = 16;
    /// An enemy Unit the 5 damage destroys.
    const FRAIL: &str = "stand-in (1) 1/5";

    /// The hits of Dragon's Bane's end of turn under `seed`, p2's side holding one `FRAIL`: (the
    /// Unit's id, the hits).
    fn hits_on_a_unit_and_hero(seed: &str, radiant: bool) -> (String, Vec<(String, i32)>) {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [FILLER], "field": [card_spec(ID, radiant)], "library": filler(4) },
            "p2": { "hand": [FILLER], "field": [FRAIL], "library": filler(4) },
        }));
        let unit = s.unit_at(P2, 1).id;
        s.end_turn();
        (unit, crate::hits(s.events()))
    }

    mod base {
        use super::*;

        #[test]
        fn r60_a_standing_enemy_unit_may_take_the_hit_as_well_as_the_hero() {
            let mut on_the_unit = 0;
            for n in 0..SEEDS {
                let (unit, hits) = hits_on_a_unit_and_hero(&format!("fvh-043-base-{n}"), false);
                assert_eq!(hits.len(), 1, "one hit: {hits:?}");
                assert!(
                    hits[0] == (unit.clone(), 5) || hits[0] == ("hero-p2".to_string(), 5),
                    "{hits:?}"
                );
                on_the_unit += usize::from(hits[0].0 == unit);
            }
            assert!(on_the_unit > 0, "some seed picks the enemy Unit");
            assert!(on_the_unit < SEEDS, "and some the enemy hero");
        }

        #[test]
        fn r62_at_its_controllers_end_of_turn_it_hits_the_only_enemy_for_5() {
            let mut s = standing(false, 0);
            s.end_turn();
            s.expect_health(P2, HERO_HEALTH - 5);
            assert_eq!(crate::hits(s.events()), vec![("hero-p2".to_string(), 5)]);
            // The opponent's end of turn is not its controller's.
            s.end_turn();
            s.expect_health(P2, HERO_HEALTH - 5);
        }

        #[test]
        fn without_pierce_the_enemy_heros_armor_takes_the_hit() {
            let mut s = standing(false, 5);
            s.end_turn();
            s.expect_health(P2, HERO_HEALTH);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r62_at_its_controllers_end_of_turn_it_hits_a_random_enemy_twice() {
            let mut s = standing(true, 0);
            s.end_turn();
            assert_eq!(
                crate::hits(s.events()),
                vec![("hero-p2".to_string(), 5), ("hero-p2".to_string(), 5)],
                "two picks, both the only enemy"
            );
            s.expect_health(P2, HERO_HEALTH - 10);
        }

        #[test]
        fn r346_its_pierce_takes_both_hits_past_the_enemy_heros_armor() {
            let mut s = standing(true, 5);
            s.end_turn();
            s.expect_health(P2, HERO_HEALTH - 10);
        }

        #[test]
        fn r1860004_each_hit_is_its_own_pick_and_a_destroyed_unit_is_not_picked_again() {
            let mut unit_first = 0;
            for n in 0..SEEDS {
                let (unit, hits) = hits_on_a_unit_and_hero(&format!("fvh-043-radiant-{n}"), true);
                assert_eq!(hits.len(), 2, "two hits: {hits:?}");
                if hits[0].0 == unit {
                    unit_first += 1;
                    assert_eq!(
                        hits[1],
                        ("hero-p2".to_string(), 5),
                        "the destroyed Unit is passed by"
                    );
                }
            }
            assert!(unit_first > 0, "some seed picks the enemy Unit first");
        }
    }
}
