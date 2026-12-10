//! FvH #112.12 Debuff Module (SPEC §8.14 row 112.12; R4783001, R5239007, R77).
//! Base `StaticFlags.damage_also_burns`, as S+ #151's (R4783001): each hit it deals lands as damage, then
//! gives a target that survived it Burn equal to what it dealt. Radiant `damage_also_toxic` (R5239007):
//! the same with Toxic. A fusion carries the flag (R77).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-112-12";

pub fn script() -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            damage_also_burns: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    let radiant = Script {
        static_flags: Some(StaticFlags {
            damage_also_toxic: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::query::{burn_on, toxic_on};
    use crate::testing::*;

    use super::ID;

    const TARGET: &str = "stand-in (1) 0/30";
    const ATTACK: i32 = 6;
    const RADIANT_ATTACK: i32 = 12;

    /// A Unit its hit kills.
    const FRAIL: &str = "stand-in (1) 0/1";

    /// The module attacks the enemy `target`: the game after, and the target as it stood.
    fn strike(radiant: bool, target: &str) -> (Scenario, CardInstance) {
        let mut s = scenario(json!({
            "p1": { "hand": ["core-005"], "field": [{ "def": ID, "radiant": radiant }] },
            "p2": { "hand": ["core-005"], "field": [target] },
        }));
        let module = s.unit_at(P1, 1);
        let target = s.unit_at(P2, 1);
        s.attack(&module, &target);
        (s, target)
    }

    fn struck(radiant: bool) -> CardInstance {
        let (s, target) = strike(radiant, TARGET);
        s.card(target.id.as_str()).clone()
    }

    /// A target its hit kills is given no Burn and no Toxic: the rider is a survivor's.
    fn a_target_it_killed_gets_nothing(radiant: bool) {
        let (mut s, target) = strike(radiant, FRAIL);
        s.expect_in_zone(target.id.as_str(), "graveyard");
        let counters = collect_events!(s.events(), GameEvent::CounterChanged { instance_id, counter, .. } if *instance_id == target.id => *counter);
        assert!(counters.is_empty(), "radiant {radiant}: {counters:?}");
        let dead = s.card(target.id.as_str());
        assert_eq!((burn_on(dead), toxic_on(dead)), (0, 0), "radiant {radiant}");
    }

    #[test]
    fn its_card_declares_no_numbers() {
        crate::register_all();
        assert!(card_def(ID).params.is_none());
    }

    #[test]
    fn r4783001_the_base_face_s_hit_also_burns_as_much_as_it_dealt() {
        let target = struck(false);
        assert_eq!(target.damage, ATTACK);
        assert_eq!(burn_on(&target), ATTACK);
        assert_eq!(toxic_on(&target), 0);
    }

    #[test]
    fn r5239007_the_radiant_face_s_hit_also_gives_toxic_as_much_as_it_dealt() {
        let target = struck(true);
        assert_eq!(target.damage, RADIANT_ATTACK);
        assert_eq!(toxic_on(&target), RADIANT_ATTACK);
        assert_eq!(burn_on(&target), 0);
    }

    #[test]
    fn r4783001_the_base_face_burns_no_target_its_hit_killed() {
        a_target_it_killed_gets_nothing(false);
    }

    #[test]
    fn r5239007_the_radiant_face_gives_no_toxic_to_a_target_its_hit_killed() {
        a_target_it_killed_gets_nothing(true);
    }
}
