//! SPEC §8.15 S++ #32 Reality Stabilizer (R23, R1852000): keywords only, an empty script.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-032";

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
    const SURGERY: &str = "core-063"; // Plastic Surgery: Give a Unit +3/+3 and a random combat keyword.
    const BODY: &str = "stand-in (1) 1/1";
    const ATTACKER: &str = "stand-in (1) 3/3";

    fn mine(radiant: bool, hand: Value) -> Scenario {
        scenario(json!({
            "seed": "reality-stabilizer",
            "p1": {
                "field": [{ "def": ID, "radiant": radiant }, BODY],
                "hand": hand,
                "library": filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn keyword_names(s: &Scenario, id: &str) -> Vec<String> {
        let mut names: Vec<String> = s.stats(id).keywords.iter().map(keyword_key).collect();
        names.sort();
        names
    }

    #[test]
    fn b44_its_faces_are_5_9_and_10_18_the_radiant_one_immune_to_spells() {
        let mut s = mine(false, json!([FILLER]));
        let stabilizer = s.unit_at(P1, 1).id;
        s.expect_stats(stabilizer.as_str(), json!({ "attack": 5, "health": 9 }));
        assert_eq!(
            keyword_names(&s, &stabilizer),
            ["Immutable", "Starship Piece", "Taunt"]
        );
        let mut s = mine(true, json!([FILLER]));
        let stabilizer = s.unit_at(P1, 1).id;
        s.expect_stats(stabilizer.as_str(), json!({ "attack": 10, "health": 18 }));
        assert_eq!(
            keyword_names(&s, &stabilizer),
            ["Immune to Spells", "Immutable", "Starship Piece", "Taunt"]
        );
    }

    #[test]
    fn b44_taunt_an_enemy_attacker_may_attack_only_it() {
        let mut s = scenario(json!({
            "seed": "reality-stabilizer-taunt",
            "active": "p2",
            "turn": 10,
            "p1": { "field": [ID, BODY], "hand": [FILLER], "library": filler(4) },
            "p2": { "field": [ATTACKER], "hand": [FILLER], "library": filler(4) },
        }));
        let stabilizer = s.unit_at(P1, 1).id;
        let body = s.unit_at(P1, 2).id;
        let attacker = s.unit_at(P2, 1).id;
        s.expect_refused(|s| s.attack(attacker.as_str(), "hero"));
        s.expect_refused(|s| s.attack(attacker.as_str(), body.as_str()));
        s.attack(attacker.as_str(), stabilizer.as_str());
        s.expect_stats(stabilizer.as_str(), json!({ "health": 6 }));
    }

    #[test]
    fn b44_immutable_another_cards_buff_leaves_it_as_printed() {
        let mut s = mine(false, json!([SURGERY, FILLER]));
        let stabilizer = s.unit_at(P1, 1).id;
        let before = keyword_names(&s, &stabilizer);
        s.play(SURGERY, pick::targets(pick::id(&stabilizer)));
        s.expect_stats(stabilizer.as_str(), json!({ "attack": 5, "health": 9 }));
        assert_eq!(keyword_names(&s, &stabilizer), before);
    }

    #[test]
    fn b44_base_a_spell_may_target_it_and_dying_it_fuses_into_the_dormant_starship() {
        let mut s = mine(false, json!([HIT_JOB, FILLER]));
        let stabilizer = s.unit_at(P1, 1).id;
        assert!(pick::instance_ids(&s.play_targets(HIT_JOB)).contains(&stabilizer));
        s.play(HIT_JOB, pick::targets(pick::id(&stabilizer)));
        s.expect_in_zone(stabilizer.as_str(), "graveyard");
        let ship = must(dormant_starship_of(s.state(), P1), "a Dormant Starship");
        let pieces: Vec<String> = starship_pieces_of(ship)
            .into_iter()
            .map(|piece| piece.def_id)
            .collect();
        assert_eq!(pieces, [ID]);
    }

    #[test]
    fn b44_radiant_immune_to_spells_no_spell_may_target_it() {
        let s = mine(true, json!([HIT_JOB, SURGERY, FILLER]));
        let stabilizer = s.unit_at(P1, 1).id;
        let body = s.unit_at(P1, 2).id;
        for spell in [HIT_JOB, SURGERY] {
            let targets = pick::instance_ids(&s.play_targets(spell));
            assert!(!targets.contains(&stabilizer), "{spell} may not target it");
            assert!(targets.contains(&body), "{spell} still targets other Units");
        }
    }
}
