//! SPEC §8.15 S++ #31 Evennist More Padding (R1852000): keywords only, an empty script.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-031";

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
    use crate::{def_ids, expect_costs, filler, scenario};

    const FILLER: &str = "core-005";
    const HIT_JOB: &str = "core-016";
    const FOE: &str = "stand-in (1) 1/1";
    const COST: i32 = 4;

    fn holding(radiant: bool) -> Scenario {
        scenario(json!({
            "seed": "evennist-more-padding",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(4), "mana": 10 },
            "p2": { "field": [FOE], "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn keyword_names(s: &Scenario, id: &str) -> Vec<String> {
        let mut names: Vec<String> = s.stats(id).keywords.iter().map(keyword_key).collect();
        names.sort();
        names
    }

    #[test]
    fn b43_its_faces_are_12_12_and_24_24_with_starship_piece_alone() {
        for (radiant, size) in [(false, 12), (true, 24)] {
            let mut s = holding(radiant);
            s.play(ID, json!({ "zone": 1 }));
            let piece = s.unit_at(P1, 1).id;
            s.expect_stats(piece.as_str(), json!({ "attack": size, "health": size }));
            assert_eq!(keyword_names(&s, &piece), ["Starship Piece"], "radiant {radiant}");
        }
    }

    #[test]
    fn b43_it_costs_4_so_less_mana_is_refused() {
        let mut s = holding(false);
        expect_costs(&mut s, ID, COST, json!({ "zone": 1 }));
        s.state_mut().players[P1].mana.current = COST;
        s.play(ID, json!({ "zone": 1 }));
        s.expect_mana(P1, 0);
    }

    #[test]
    fn b43_the_radiant_face_costs_4_too() {
        let mut s = holding(true);
        expect_costs(&mut s, ID, COST, json!({ "zone": 1 }));
    }

    #[test]
    fn b43_played_it_cannot_attack_that_turn() {
        let mut s = holding(false);
        s.play(ID, json!({ "zone": 1 }));
        let piece = s.unit_at(P1, 1).id;
        let foe = s.unit_at(P2, 1).id;
        s.expect_refused(|s| s.attack(piece.as_str(), foe.as_str()));
        s.expect_refused(|s| s.attack(piece.as_str(), "hero"));
    }

    #[test]
    fn b43_played_it_does_nothing_but_enter() {
        let mut s = holding(false);
        let hero = s.state().players[P2].hero.health;
        s.play(ID, json!({ "zone": 1 }));
        assert_eq!(units_on_field_of(s.state(), P1).len(), 1, "no other Unit");
        assert_eq!(def_ids(&s.hand(P1)), [FILLER], "no card added");
        assert_eq!(s.state().players[P1].mana.next_turn_mod, 0);
        s.expect_health(P2, hero);
        s.expect_stats(FOE, json!({ "health": 1 }));
    }

    #[test]
    fn b43_dying_it_fuses_into_its_owners_dormant_starship() {
        let mut s = scenario(json!({
            "seed": "evennist-more-padding-fuse",
            "p1": { "field": [ID], "hand": [HIT_JOB, FILLER], "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        let piece = s.unit_at(P1, 1).id;
        s.play(HIT_JOB, pick::targets(pick::id(&piece)));
        s.expect_in_zone(piece.as_str(), "graveyard");
        let ship = must(dormant_starship_of(s.state(), P1), "a Dormant Starship");
        let pieces: Vec<String> = starship_pieces_of(ship)
            .into_iter()
            .map(|piece| piece.def_id)
            .collect();
        assert_eq!(pieces, [ID]);
    }
}
