//! SPEC §8.16 VG #76 Potion Launcher (R5865701, R384, R946).
//! VG #74's `launcher`; Starship Piece is catalog data.

use jackioh_engine::prelude::*;

use super::c074_unstable_potion::launcher;

pub const ID: &str = "vainglorious-076";

pub fn script() -> CardScripts {
    CardScripts {
        base: launcher(false),
        radiant: launcher(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const POTION: &str = "vainglorious-074";
    const TOUGH: &str = "stand-in (1) 0/40";

    /// The potion's first hit on `target` (its Lifesteal rider may add a second).
    fn first_hit(s: &Scenario, target: &CardInstance) -> i32 {
        let hits = collect_events!(s.events(), GameEvent::Damage { target_id, amount, .. } if *target_id == target.id => *amount);
        nonempty(hits, "a hit on the target")[0]
    }

    fn launch(radiant: bool) -> (Scenario, i32) {
        let mut s = crate::weapon_board(
            "vg-076",
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            json!({ "field": [TOUGH] }),
        );
        let target = s.unit_at(P2, 1);
        assert!(has_keyword(&s.stats(ID).keywords, KeywordKind::StarshipPiece));
        s.activate(ID, pick::targets(pick::instance(&target)));
        let lost = first_hit(&s, &target);
        (s, lost)
    }

    #[test]
    fn r5865701_it_casts_an_unstable_potion_at_the_enemy_unit() {
        let (s, lost) = launch(false);
        assert_eq!(lost, 3);
        let cast = collect_events!(s.events(), GameEvent::CardResolved { def_id, radiant, .. } if def_id == POTION => *radiant);
        assert_eq!(cast.len(), 1);
        assert_ne!(cast[0], Some(true));
    }

    #[test]
    fn r5865701_radiant_casts_a_radiant_unstable_potion() {
        let (s, lost) = launch(true);
        assert_eq!(lost, 6);
        let cast = collect_events!(s.events(), GameEvent::CardResolved { def_id, radiant, .. } if def_id == POTION => *radiant);
        assert_eq!(cast, vec![Some(true)]);
    }

    #[test]
    fn the_enemy_hero_is_refused() {
        let mut s = crate::weapon_board(
            "vg-076-hero",
            json!({ "field": [ID] }),
            json!({ "field": [TOUGH] }),
        );
        s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P2))));
    }

    #[test]
    fn r5865701_a_potion_that_cannot_aim_there_is_not_cast_and_the_use_is_spent() {
        let warded = "stand-in (1) 4/4 Immune to Spells";
        let mut s = crate::weapon_board(
            "vg-076-immune",
            json!({ "field": [ID] }),
            json!({ "field": [warded, TOUGH] }),
        );
        let immune = s.unit_at(P2, 1);
        let tough = s.unit_at(P2, 2);
        s.activate(ID, pick::targets(pick::instance(&immune)));
        let cast = collect_events!(s.events(), GameEvent::CardPlayed { def_id, .. } if def_id == POTION => def_id.clone());
        assert!(cast.is_empty(), "no potion cast: {cast:?}");
        s.expect_stats(&immune, json!({ "health": 4 }));
        s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&tough))));
    }
}
