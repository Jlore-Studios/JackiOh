//! SPEC §8.16 VS #13.1 Ride-or-Die Stan (R6063100, R42, R361, R963, R2657000, §6.2).
//! Can't Defend (R2657000) and, on the Radiant face, Reborn are catalog keywords. Death (§6.2): the Unit its
//! kill is credited to (`killer_of`, R42, R361: one acting on the field, read off its last-known state) is
//! Allured (`allure_unit`, R963), its controller taking it at its next turn; a kill by a Spell, a hero or no one
//! Allures nothing, as "Miss" Mrow's steal (Core #86).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-013-1";

fn stan() -> Script {
    Script {
        death: Some(hook(|ctx| {
            match killer_of(ctx.state, ctx.self_.as_ref()).map(|killer| killer.id.clone()) {
                None => vec![],
                Some(instance_id) => vec![allure_unit(AllureUnitArgs {
                    instance_id: Some(instance_id),
                    random_enemy: None,
                })],
            }
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: stan(),
        radiant: stan(),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const STOCKPILE: &str = "core-005"; // Stockpile
    const HIT_JOB: &str = "core-016"; // Hit Job: destroy target Unit

    fn attacked(radiant: bool, attacker: &str) -> Scenario {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": {
                "field": [{ "def": ID, "radiant": radiant }],
                "hand": [STOCKPILE],
                "library": crate::filler(4),
            },
            "p2": { "field": [attacker], "hand": [STOCKPILE, HIT_JOB], "library": crate::filler(4) },
        }));
        s.state_mut().players[P2].auto_end_turn = Some(false);
        s
    }

    fn keywords(s: &Scenario, card: &CardInstance) -> Vec<KeywordKind> {
        s.stats(card)
            .keywords
            .iter()
            .map(|keyword| keyword.kind())
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r2657000_it_cant_defend() {
            let s = attacked(false, "stand-in (1) 1/1");
            assert_eq!(keywords(&s, &s.unit_at(P1, 1)), vec![KeywordKind::CantDefend]);
        }

        #[test]
        fn r42_the_unit_that_destroyed_it_is_allured() {
            let mut s = attacked(false, "stand-in (1) 5/5");
            let (stan, killer) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
            s.attack(killer.as_str(), stan.as_str());
            s.expect_in_zone(stan.as_str(), "graveyard");
            crate::next_turn_of(&mut s, P1);
            assert_eq!(
                s.card(killer.as_str()).controller,
                P1,
                "the Allurer takes it at their next turn"
            );
        }

        #[test]
        fn r42_a_spells_kill_allures_nothing() {
            let mut s = attacked(false, "stand-in (1) 5/5");
            let (stan, unit) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
            s.play(HIT_JOB, pick::targets(pick::id(&stan)));
            s.expect_in_zone(stan.as_str(), "graveyard");
            crate::next_turn_of(&mut s, P1);
            assert_eq!(s.card(unit.as_str()).controller, P2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r2657000_it_cant_defend_and_has_reborn() {
            let s = attacked(true, "stand-in (1) 1/1");
            assert_eq!(
                keywords(&s, &s.unit_at(P1, 1)),
                vec![KeywordKind::CantDefend, KeywordKind::Reborn]
            );
        }

        #[test]
        fn r42_the_unit_that_destroyed_it_is_allured_and_it_is_reborn() {
            let mut s = attacked(true, "stand-in (1) 9/9");
            let (stan, killer) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
            s.attack(killer.as_str(), stan.as_str());
            let back = (1..=5)
                .filter_map(|lane| s.unit(P1, lane))
                .filter(|unit| unit.def_id == ID)
                .count();
            assert_eq!(back, 1, "Reborn brought it back");
            crate::next_turn_of(&mut s, P1);
            assert_eq!(s.card(killer.as_str()).controller, P1);
        }
    }
}
