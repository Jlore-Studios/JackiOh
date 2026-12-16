//! SPEC §8.16 VG #73 Baptiste (R5865701, R384, R946).
//! VG #74's `launcher`: the cast potion is its controller's, so Baptiste's Spell Damage raises its hits.

use jackioh_engine::prelude::*;

use super::c074_unstable_potion::launcher;

pub const ID: &str = "vainglorious-073";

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

    fn board(radiant: bool) -> Scenario {
        crate::weapon_board(
            "vg-073",
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            json!({ "field": [TOUGH] }),
        )
    }

    fn potions_cast(s: &Scenario) -> Vec<(PlayerId, i32)> {
        collect_events!(s.events(), GameEvent::CardPlayed { player, def_id, cost_paid, .. } if def_id == POTION => (*player, *cost_paid))
    }

    fn faces(s: &Scenario) -> Vec<Option<bool>> {
        collect_events!(s.events(), GameEvent::CardResolved { def_id, radiant, .. } if def_id == POTION => *radiant)
    }

    /// The potion's first hit, raised by Baptiste's Spell Damage.
    fn hit_by_potion(radiant: bool, raised: i32) {
        let mut s = board(radiant);
        let target = s.unit_at(P2, 1);
        s.activate(ID, pick::targets(pick::instance(&target)));
        assert_eq!(potions_cast(&s), vec![(P1, 0)]);
        let lost = first_hit(&s, &target);
        assert_eq!(lost, raised);
        let faces = nonempty(faces(&s), "a resolved potion");
        assert!(
            faces.iter().all(|face| (*face == Some(true)) == radiant),
            "{faces:?}"
        );
    }

    #[test]
    fn r5865701_it_casts_a_potion_at_the_enemy_unit_raised_by_its_spell_damage() {
        hit_by_potion(false, 3 + 1);
    }

    #[test]
    fn r5865701_radiant_casts_a_radiant_potion_raised_by_spell_damage_2() {
        hit_by_potion(true, 6 + 2);
    }

    #[test]
    fn the_enemy_hero_and_its_own_side_are_refused() {
        for radiant in [false, true] {
            let mut s = board(radiant);
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P2))));
            let own = s.unit_at(P1, 1);
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&own))));
            assert!(potions_cast(&s).is_empty());
        }
    }

    #[test]
    fn r384_once_a_turn() {
        let mut s = board(false);
        let target = s.unit_at(P2, 1);
        s.activate(ID, pick::targets(pick::instance(&target)));
        s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&target))));
        assert_eq!(potions_cast(&s).len(), 1);
    }

    #[test]
    fn r5865701_a_potion_that_cannot_aim_there_is_not_cast_and_the_use_is_spent() {
        let warded = "stand-in (1) 4/4 Immune to Spells";
        let mut s = crate::weapon_board(
            "vg-073-immune",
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
