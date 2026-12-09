//! SPEC §8.15 S++ #34 Anchor (R783010, R1852000): keywords only, an empty script.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-034";

pub fn script() -> CardScripts {
    let base = Script::default();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const FILLER: &str = "core-005";
    const HIT_JOB: &str = "core-016";
    const BODY: &str = "stand-in (1) 1/1";
    const STRIKER: &str = "stand-in (1) 12/12";

    fn fielded(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "anchor",
            "p1": {
                "field": [{ "def": ID, "radiant": radiant }],
                "hand": [HIT_JOB, FILLER],
                "library": filler(4),
                "mana": 10,
            },
            "p2": { "field": [BODY], "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn keyword_names(s: &Scenario, id: &str) -> Vec<String> {
        let mut names: Vec<String> = s.stats(id).keywords.iter().map(keyword_key).collect();
        names.sort();
        names
    }

    fn unit_zone_2_locked(s: &Scenario) -> bool {
        is_locked(
            s.state(),
            ZoneSlot {
                player: P1,
                row: Row::Units,
                lane: 2,
            },
        )
    }

    #[test]
    fn b46_its_faces_are_10_10_armor_5_and_20_20_armor_10() {
        for (radiant, size, armor) in [(false, 10, 5), (true, 20, 10)] {
            let mut s = fielded(radiant);
            let anchor = s.unit_at(P1, 1).id;
            s.expect_stats(anchor.as_str(), json!({ "attack": size, "health": size }));
            assert_eq!(s.stats(anchor.as_str()).armor, armor, "radiant {radiant}");
            let armor_key = format!("Armor {armor}");
            assert_eq!(
                keyword_names(&s, &anchor),
                [armor_key.as_str(), "Can't attack", "Crater", "Starship Piece"],
                "radiant {radiant}"
            );
        }
    }

    #[test]
    fn b46_it_cannot_attack_the_hero() {
        for radiant in [false, true] {
            let mut s = fielded(radiant);
            let anchor = s.unit_at(P1, 1).id;
            s.expect_refused(|s| s.attack(anchor.as_str(), "hero"));
        }
    }

    #[test]
    fn b46_it_cannot_attack_a_unit() {
        for radiant in [false, true] {
            let mut s = fielded(radiant);
            let anchor = s.unit_at(P1, 1).id;
            let body = s.unit_at(P2, 1).id;
            s.expect_refused(|s| s.attack(anchor.as_str(), body.as_str()));
            s.expect_stats(body.as_str(), json!({ "health": 1 }));
        }
    }

    #[test]
    fn b46_its_armor_takes_5_or_10_off_each_hit() {
        for (radiant, left) in [(false, 10 - (12 - 5)), (true, 20 - (12 - 10))] {
            let mut s = scenario(json!({
                "seed": "anchor-armor",
                "active": "p2",
                "turn": 10,
                "p1": {
                    "field": [{ "def": ID, "radiant": radiant }],
                    "hand": [FILLER],
                    "library": filler(4),
                },
                "p2": { "field": [STRIKER], "hand": [FILLER], "library": filler(4) },
            }));
            let anchor = s.unit_at(P1, 1).id;
            let striker = s.unit_at(P2, 1).id;
            s.attack(striker.as_str(), anchor.as_str());
            s.expect_stats(anchor.as_str(), json!({ "health": left }));
        }
    }

    #[test]
    fn b46_crater_played_it_locks_its_zone_which_refuses_a_play_once_it_is_gone() {
        let mut s = scenario(json!({
            "seed": "anchor-crater",
            "p1": { "hand": [ID, HIT_JOB, BODY, FILLER], "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        assert!(!unit_zone_2_locked(&s));
        s.play(ID, json!({ "zone": 2 }));
        let anchor = s.unit_at(P1, 2).id;
        assert!(unit_zone_2_locked(&s), "it locks its zone as it arrives");
        s.play(HIT_JOB, pick::targets(pick::id(&anchor)));
        s.expect_in_zone(anchor.as_str(), "graveyard");
        assert!(unit_zone_2_locked(&s), "the Lock outlasts it");
        s.expect_refused(|s| s.play(BODY, json!({ "zone": 2 })));
        s.play(BODY, json!({ "zone": 3 }));
        assert_eq!(s.unit_at(P1, 3).def_id, BODY);
    }

    #[test]
    fn b46_dying_it_fuses_into_its_owners_dormant_starship() {
        let mut s = fielded(false);
        let anchor = s.unit_at(P1, 1).id;
        s.play(HIT_JOB, pick::targets(pick::id(&anchor)));
        s.expect_in_zone(anchor.as_str(), "graveyard");
        let ship = must(dormant_starship_of(s.state(), P1), "a Dormant Starship");
        let pieces: Vec<String> = starship_pieces_of(ship)
            .into_iter()
            .map(|piece| piece.def_id)
            .collect();
        assert_eq!(pieces, [ID]);
    }
}
