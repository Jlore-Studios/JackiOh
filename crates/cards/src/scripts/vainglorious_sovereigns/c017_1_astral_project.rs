//! SPEC §8.16 VS #17.1 Astral Project (R6063100, R6063103, R57, R64, R384, R385, R3543002).
//! Activate (R384), once a turn: one declared Unit on the field, either side; `summon_copy` of it for the Field
//! Spell's controller (R57: its stats and buffs as they stand) where a Unit goes (R64), then the copy is given
//! Brittle `brittle` (R385) and Evasive (R3543002) for good, as IA #36 Deepfake's copy is found
//! (`summoned_so_far`). The Radiant face makes the copy Radiant first (R6063103: the designer printed one face
//! twice). A full board summons nothing, and nothing is given.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-017-1";

/// "Activate": once a turn (R384).
const USES: i32 = 1;

/// `each` for the copy the activation summoned, none on a full board (IA #36 Deepfake's way to find it).
fn each_copy(each: impl Fn(&str) -> Effect + Send + Sync + 'static) -> Effect {
    for_each_card(ForEachCardArgs {
        cards: Arc::new(|ctx: &mut EffectContext<'_>| summoned_so_far(ctx)),
        each: Arc::new(each),
    })
}

fn project(radiant: bool) -> Script {
    let ability = ActivationDecl {
        id: "project".to_string(),
        label: "Make a copy of a Unit. It has Brittle and Evasive".to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))],
        modes: vec![],
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let Some(unit) = instance_of(ctx, &TargetSpec::Chosen { index: None }) else {
                return vec![];
            };
            let brittle = param(&*ctx, "brittle");
            let mut effects = vec![summon_copy(json_as(json!({
                    "of": { "of": "instance", "instanceId": unit.id },
                    "player": "self",
            })))];
            if radiant {
                effects.push(each_copy(|id| set_radiant(json_as(json!({ "instanceId": id })))));
            }
            effects.push(each_copy(move |id| {
                give_brittle(json_as(json!({ "instanceId": id, "n": brittle })))
            }));
            effects.push(each_copy(|id| {
                gain_keyword_for_good(json_as(
                    json!({ "keyword": { "kind": "Evasive" }, "instanceId": id }),
                ))
            }));
            effects
        }),
    };
    Script {
        activations: vec![ability],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: project(false),
        radiant: project(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const STOCKPILE: &str = "core-005"; // Stockpile
    const OWN: &str = "stand-in (1) 2/3";
    const ENEMY: &str = "stand-in (1) 5/6";

    fn project(radiant: bool, own: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "field": own,
                "hand": [STOCKPILE],
                "library": crate::filler(6),
            },
            "p2": { "field": [ENEMY], "hand": [STOCKPILE], "library": crate::filler(6) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn copies(s: &Scenario, def_id: &str, original: &str) -> Vec<CardInstance> {
        (1..=5)
            .filter_map(|lane| s.unit(P1, lane))
            .filter(|unit| unit.def_id == def_id && unit.id != original)
            .collect()
    }

    fn has(s: &Scenario, card: &CardInstance, kind: KeywordKind) -> bool {
        s.stats(card)
            .keywords
            .iter()
            .any(|keyword| keyword.kind() == kind)
    }

    mod base {
        use super::*;

        #[test]
        fn r57_it_copies_an_enemy_unit_for_you_with_brittle_2_and_evasive() {
            let mut s = project(false, json!([OWN]));
            let enemy = s.unit_at(P2, 1).id;
            s.activate(ID, json!({ "targets": pick::id(&enemy) }));
            let made = copies(&s, ENEMY, &enemy);
            assert_eq!(made.len(), 1);
            let copy = &made[0];
            assert_eq!(copy.controller, P1);
            assert!(!copy.radiant);
            assert_eq!(copy.brittle.map(|brittle| brittle.count), Some(2));
            assert!(has(&s, copy, KeywordKind::Evasive));
            s.expect_stats(copy, json!({ "attack": 5, "health": 6 }));
            assert!(s.unit(P2, 1).is_some(), "the original stays");
        }

        #[test]
        fn r384_once_a_turn() {
            let mut s = project(false, json!([OWN]));
            let own = s.unit_at(P1, 1).id;
            s.activate(ID, json!({ "targets": pick::id(&own) }));
            assert!(s.activations_of(ID).is_empty(), "spent this turn");
            assert_eq!(copies(&s, OWN, &own).len(), 1);
        }

        #[test]
        fn r64_a_full_board_makes_no_copy_and_gives_nothing() {
            let mut s = project(false, json!([OWN, OWN, OWN, OWN, OWN]));
            let own = s.unit_at(P1, 1).id;
            s.activate(ID, json!({ "targets": pick::id(&own) }));
            assert!(
                (1..=5)
                    .filter_map(|lane| s.unit(P1, lane))
                    .all(|unit| unit.brittle.is_none()),
                "no Unit of yours was given Brittle"
            );
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063103_the_copy_is_radiant_with_brittle_2_and_evasive() {
            let mut s = project(true, json!([OWN]));
            let enemy = s.unit_at(P2, 1).id;
            s.activate(ID, json!({ "targets": pick::id(&enemy) }));
            let made = copies(&s, ENEMY, &enemy);
            assert_eq!(made.len(), 1);
            let copy = &made[0];
            assert!(copy.radiant);
            assert_eq!(copy.brittle.map(|brittle| brittle.count), Some(2));
            assert!(has(&s, copy, KeywordKind::Evasive));
            // R349: a stand-in's Radiant face doubles its stats.
            s.expect_stats(copy, json!({ "attack": 10, "health": 12 }));
        }
    }
}
