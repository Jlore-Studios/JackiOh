//! SPEC §8.16 VS #71 Take 'Em Upstate (R6063100, R6063102, R101, R11, §3, §6.3).
//! Tribute 1 (R101): `staticFlags.tribute`, the play's cost, paid at its step 2 (§6.3), as S #18 Imitated
//! Instrumentality's. One declared permanent on the field, either side, is exiled (§3). The Radiant face keeps
//! the units its Tribute paid with (`keeps_tributed`) and gives each Flashback for good wherever it went
//! (`subsystems::play_tributed`, R6063102); a Unit token, gone with its death (R11), gains nothing.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-071";

/// R101, R366: printed, declared nowhere (`tests/cross/params.rs` lists it as a `FIXED` price, R1748003).
const TRIBUTE: i32 = 1;

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::target(
        1,
        1,
        json!({ "side": "any", "of": ["unit", "backrow"] }),
    )]
}

fn upstate(radiant: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE),
            keeps_tributed: radiant.then_some(true),
            ..StaticFlags::default()
        }),
        targets: targets(),
        cry: Some(hook(move |ctx| {
            let mut effects = vec![exile(json_as(json!({ "target": { "of": "chosen" } })))];
            if radiant {
                // R6063102: each paid unit's card, wherever it went; one no longer in the game is skipped.
                for unit in subsystems::play_tributed(ctx) {
                    if find_instance(&*ctx.state, &unit.instance_id).is_none() {
                        continue;
                    }
                    effects.push(gain_keyword_for_good(json_as(json!({
                        "keyword": { "kind": "Flashback" },
                        "instanceId": unit.instance_id,
                    }))));
                }
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: upstate(false),
        radiant: upstate(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const STOCKPILE: &str = "core-005"; // Stockpile
    /// The unit its Tribute 1 takes.
    const BODY: &str = "stand-in (1) 1/1";
    const ENEMY: &str = "stand-in (1) 6/6";
    const FIELD_SPELL: &str = "stand-in (1) Field Spell";
    const RUSH: &str = "core-t-rush"; // Rush Token: a Unit token

    fn upstate(radiant: bool, own: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, STOCKPILE],
                "field": own,
                "library": crate::filler(4),
            },
            "p2": {
                "field": [ENEMY],
                "backrow": [{ "def": FIELD_SPELL, "faceUp": true }],
                "hand": [STOCKPILE],
                "library": crate::filler(4),
            },
        }))
    }

    fn play_on(s: &mut Scenario, tribute: &str, target: &str) {
        s.play(ID, json!({ "tributes": [tribute], "targets": pick::id(target) }));
    }

    fn graveyard_card(s: &Scenario, def_id: &str) -> CardInstance {
        must(
            s.pile(P1, "graveyard")
                .into_iter()
                .find(|card| card.def_id == def_id),
            "the tributed card in the graveyard",
        )
    }

    #[test]
    fn r101_with_no_unit_to_tribute_it_is_not_offered() {
        let s = upstate(false, json!([]));
        assert!(!s.can_play(ID));
    }

    mod base {
        use super::*;

        #[test]
        fn r101_it_tributes_1_and_exiles_an_enemy_unit() {
            let mut s = upstate(false, json!([BODY]));
            let (body, enemy) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
            play_on(&mut s, &body, &enemy);
            assert!(s.unit(P1, 1).is_none(), "the Tribute was paid");
            assert!(s.pile(P2, "exile").iter().any(|card| card.id == enemy));
            assert!(
                !has_flashback(s.state(), &graveyard_card(&s, BODY)),
                "the base face gives nothing"
            );
        }

        #[test]
        fn it_exiles_a_backrow_permanent_too() {
            let mut s = upstate(false, json!([BODY]));
            let (body, field_spell) = (s.unit_at(P1, 1).id, must(s.backrow(P2, 1), "the Field Spell").id);
            play_on(&mut s, &body, &field_spell);
            assert!(s.backrow(P2, 1).is_none());
            assert!(s.pile(P2, "exile").iter().any(|card| card.id == field_spell));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063102_the_tributed_card_gains_flashback_in_the_graveyard() {
            let mut s = upstate(true, json!([BODY]));
            let (body, enemy) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
            play_on(&mut s, &body, &enemy);
            let tributed = graveyard_card(&s, BODY);
            assert_eq!(tributed.id, body);
            assert!(has_flashback(s.state(), &tributed));
            assert!(
                s.can_play(tributed.id.as_str()),
                "a graveyard play of it is offered"
            );
        }

        #[test]
        fn r6063102_a_unit_token_tributed_gains_nothing() {
            let mut s = upstate(true, json!([RUSH]));
            let (rush, enemy) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
            play_on(&mut s, &rush, &enemy);
            assert!(
                find_instance(s.state(), &rush).is_none(),
                "the token is gone (R11)"
            );
            assert!(s.pile(P2, "exile").iter().any(|card| card.id == enemy));
            assert!(
                !s.events()
                    .iter()
                    .any(|event| matches!(event, GameEvent::KeywordGranted { .. })),
                "no Flashback was given"
            );
        }

        #[test]
        fn r6063102_only_this_play_keeps_its_tributes() {
            let mut s = upstate(true, json!([BODY]));
            let (body, enemy) = (s.unit_at(P1, 1).id, s.unit_at(P2, 1).id);
            play_on(&mut s, &body, &enemy);
            let granted: Vec<String> = s
                .events()
                .iter()
                .filter_map(|event| match event {
                    GameEvent::KeywordGranted { instance_id, .. } => Some(instance_id.clone()),
                    _ => None,
                })
                .collect();
            assert_eq!(granted, vec![body]);
        }
    }
}
