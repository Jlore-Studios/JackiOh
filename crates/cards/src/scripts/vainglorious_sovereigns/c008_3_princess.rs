//! SPEC §8.16 VS #8.3 Princess (R6063100, R6063104, R1, R90, §6.3).
//! Cry (R1): one declared Unit with the Felinor tag, either side (R6063104). Its Attack and Health are read as
//! the Cry begins; it is destroyed (§6.3), then those are gained as a lasting buff, Radiant twice each, whether
//! or not the destroy took (an Indestructible Felinor). No Felinor, nothing (R90). VS #8.4 Cupcake is a copy,
//! not a re-export, so a later patch of one does not move the other.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-008-3";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::target(
        1,
        1,
        json!({ "side": "any", "of": ["unit"], "tags": ["Felinor"] }),
    )]
}

/// `times`: 1 on the base face, 2 on the Radiant one.
fn princess(times: i32) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| {
            let Some(felinor) = instance_of(ctx, &TargetSpec::Chosen { index: None }) else {
                return vec![]; // R90
            };
            let state = &*ctx.state;
            if !in_units_row_or_standing(state, &felinor) || !tags_of(state, &felinor).contains(&Tag::Felinor)
            {
                return vec![];
            }
            // R6063104: read before the destroy, which the effects apply in order.
            let view = unit_view(state, &felinor);
            vec![
                destroy(json_as(json!({ "target": { "of": "chosen" } }))),
                buff(json_as(json!({
                    "target": { "of": "self" },
                    "attack": view.attack.max(0) * times,
                    "health": view.health.max(0) * times,
                }))),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: princess(1),
        radiant: princess(2),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const STOCKPILE: &str = "core-005"; // Stockpile
    /// Duplicating Felinors: a 3/4 Felinor whose only text is a Cry, which `field` never fires.
    const FELINOR: &str = "core-012";
    const OTHER: &str = "stand-in (1) 3/4";

    fn board(radiant: bool, own: Value, theirs: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, STOCKPILE],
                "field": own,
                "library": crate::filler(4),
            },
            "p2": { "field": theirs, "hand": [STOCKPILE], "library": crate::filler(4) },
        }))
    }

    fn princess_at(s: &Scenario) -> CardInstance {
        must(
            (1..=5)
                .filter_map(|lane| s.unit(P1, lane))
                .find(|unit| unit.def_id == ID),
            "Princess on the field",
        )
    }

    mod base {
        use super::*;

        #[test]
        fn r6063104_it_destroys_an_enemy_felinor_and_gains_its_stats() {
            let mut s = board(false, json!([]), json!([FELINOR]));
            let felinor = s.unit_at(P2, 1).id;
            s.play(ID, pick::targets(pick::id(&felinor)));
            s.expect_in_zone(felinor.as_str(), "graveyard");
            let me = princess_at(&s);
            s.expect_stats(&me, json!({ "attack": 5, "health": 6 }));
        }

        #[test]
        fn r6063104_your_own_felinor_will_do_and_its_damage_counts() {
            let mut s = board(false, json!([FELINOR]), json!([]));
            let felinor = s.unit_at(P1, 1).id;
            s.card_mut(felinor.as_str()).damage = 1;
            s.play(ID, pick::targets(pick::id(&felinor)));
            s.expect_in_zone(felinor.as_str(), "graveyard");
            let me = princess_at(&s);
            s.expect_stats(&me, json!({ "attack": 5, "health": 5 }));
        }

        #[test]
        fn r6063104_a_unit_with_no_felinor_tag_is_not_offered() {
            let s = board(false, json!([]), json!([OTHER, FELINOR]));
            let offered = pick::instance_ids(&s.play_targets(ID));
            assert!(offered.contains(&s.unit_at(P2, 2).id), "{offered:?}");
            assert!(!offered.contains(&s.unit_at(P2, 1).id), "{offered:?}");
        }

        #[test]
        fn r90_with_no_felinor_it_lands_as_a_2_2() {
            let mut s = board(false, json!([]), json!([OTHER]));
            s.play(ID, json!({}));
            let me = princess_at(&s);
            s.expect_stats(&me, json!({ "attack": 2, "health": 2 }));
            assert!(s.unit(P2, 1).is_some());
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063104_it_gains_twice_the_felinors_stats() {
            let mut s = board(true, json!([]), json!([FELINOR]));
            let felinor = s.unit_at(P2, 1).id;
            s.play(ID, pick::targets(pick::id(&felinor)));
            s.expect_in_zone(felinor.as_str(), "graveyard");
            let me = princess_at(&s);
            s.expect_stats(&me, json!({ "attack": 10, "health": 12 }));
        }
    }
}
