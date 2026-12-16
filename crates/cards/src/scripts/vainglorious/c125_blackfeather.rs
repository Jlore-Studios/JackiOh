//! SPEC §8.16 VG #125 Blackfeather (R5865100, R7779001; §6.3 Allure, R5238008).
//! "Whenever this attacks": its `whenAttacks`, as the attack is declared, Allures the enemy Unit it attacks
//! (`allure_unit`), a Human on the base face and any Unit on the Radiant one; a hero is no Unit.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-125";

fn blackfeather(any_unit: bool) -> Script {
    Script {
        when_attacks: Some(hook(move |ctx| {
            let Some(target) = ctx.data.get("targetId").and_then(Value::as_str).map(str::to_string) else {
                return vec![];
            };
            let allured = find_instance(ctx.state, &target).is_some_and(|card| {
                card.controller != ctx.controller
                    && card.zone.z() == ZoneName::Field
                    && (any_unit || tags_of(ctx.state, card).contains(&Tag::Human))
            });
            if !allured {
                return vec![];
            }
            vec![allure_unit(AllureUnitArgs {
                instance_id: Some(target),
                random_enemy: None,
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: blackfeather(false),
        radiant: blackfeather(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// Blackfeather on p1's field, a Human and a non-Human Vanilla on p2's.
    fn board(radiant: bool) -> (Scenario, CardInstance, CardInstance) {
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "field": [card_spec(ID, radiant)], "library": filler(4) },
            "p2": { "hand": [FILLER], "field": [VANILLA, VANILLA], "library": filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let (human, other) = (s.unit_at(P2, 1), s.unit_at(P2, 2));
        s.card_mut(&human).granted_tags = Some(vec![Tag::Human]);
        (s, human, other)
    }

    fn back_to_p1(s: &mut Scenario) {
        s.end_turn();
        s.end_turn();
        assert_eq!(s.state().active, P1);
    }

    /// R7779001: attacking a Human Allures it; it is p1's at p1's next turn start.
    fn allures_the_human_it_attacks(radiant: bool) {
        let (mut s, human, _) = board(radiant);
        s.attack(ID, &human);
        assert_eq!(s.state().delayed.len(), 1, "one Allure waits");
        back_to_p1(&mut s);
        assert_eq!(s.card(&human).controller, P1);
    }

    /// R7779001: attacking the hero Allures nothing.
    fn the_hero_is_no_unit(radiant: bool) {
        let (mut s, _, _) = board(radiant);
        s.attack(ID, "hero");
        assert!(s.state().delayed.is_empty());
    }

    mod base {
        use super::*;

        #[test]
        fn r7779001_attacking_a_human_allures_it() {
            allures_the_human_it_attacks(false);
        }

        #[test]
        fn r7779001_attacking_a_unit_that_is_no_human_allures_nothing() {
            let (mut s, _, other) = board(false);
            s.attack(ID, &other);
            assert!(s.state().delayed.is_empty());
            back_to_p1(&mut s);
            assert_eq!(s.card(&other).controller, P2);
        }

        #[test]
        fn r7779001_attacking_the_hero_allures_nothing() {
            the_hero_is_no_unit(false);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7779001_attacking_a_human_allures_it() {
            allures_the_human_it_attacks(true);
        }

        #[test]
        fn r7779001_attacking_any_unit_allures_it() {
            let (mut s, _, other) = board(true);
            s.attack(ID, &other);
            back_to_p1(&mut s);
            assert_eq!(s.card(&other).controller, P1);
        }

        #[test]
        fn r7779001_attacking_the_hero_allures_nothing() {
            the_hero_is_no_unit(true);
        }
    }
}
