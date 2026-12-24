//! SPEC §8.13 IA #175 Fingerprinter (R4577000, R4592000, R4592001, R4592002, R81).
//! R8973000: a copied Second Jolt costs its printed cost.

use jackioh_engine::effects::{ChooseFromHandArgs, add_to_hand, choose_from_hand};
use jackioh_engine::faces::card_type_of;
use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-175";

const STEP_PICK: &str = "pick";

pub fn script() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| {
            let opp = opponent_of(ctx.controller);
            let spells: Vec<String> = zone_cards(&*ctx.state, opp, OffFieldZone::Hand)
                .iter()
                .filter(|c| card_type_of(&*ctx.state, c) == CardType::Spell)
                .map(|c| c.id.clone())
                .collect();
            if let Some(picked) = ctx.rng.pick(&spells) {
                vec![add_to_hand(json_as(json!({ "copyOf": picked })))]
            } else {
                vec![]
            }
        })),
        ..Script::default()
    };

    let radiant = Script {
        cry: Some(hook(|_ctx| {
            vec![choose_from_hand(ChooseFromHandArgs {
                step: STEP_PICK.into(),
                count: Some(1),
                of: Some(PlayerSpec::Enemy),
                by: Some(PlayerSpec::SelfSide),
                prompt: Some("Choose a card from your opponent's hand".into()),
                ..Default::default()
            })]
        })),
        resume: IndexMap::from([(
            STEP_PICK,
            hook(|ctx| {
                let Some(Selection::Instance { instance_id }) = ctx.targets.first() else {
                    return vec![];
                };
                vec![add_to_hand(json_as(json!({ "copyOf": instance_id })))]
            }),
        )]),
        ..Script::default()
    };

    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const UNIT: &str = "core-019";
    const SPELL: &str = "core-016";

    fn board(radiant: bool, opp_hand: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant)], "mana": 10 },
            "p2": { "hand": opp_hand },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn r4592001_adds_copy_of_random_spell_in_opponents_hand() {
            let mut s = board(false, json!([SPELL, UNIT]));
            s.play(ID, json!({ "zone": 1 }));
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 1, "health": 3 }));
            let hand = s.hand(P1);
            assert_eq!(hand.len(), 1);
            assert_eq!(hand[0].def_id, SPELL);
            assert_eq!(s.hand(P2).len(), 2);
        }

        #[test]
        fn r4592001_with_no_spells_in_hand_adds_nothing() {
            let mut s = board(false, json!([UNIT]));
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(s.hand(P1).len(), 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4592001_lets_player_choose_any_card_from_opponents_hand() {
            let mut s = board(true, json!([UNIT]));
            s.play(ID, json!({ "zone": 1 }));
            s.expect_stats(s.unit_at(P1, 1), json!({ "attack": 2, "health": 6 }));
            assert!(s.state().pending.is_some());
            let pick = match &s.state().pending.as_ref().unwrap().options[0].selection {
                Selection::Instance { instance_id } => instance_id.clone(),
                _ => panic!("expected instance selection"),
            };
            s.answer(json!(pick));
            assert_eq!(s.hand(P1).len(), 1);
            assert_eq!(s.hand(P1)[0].def_id, UNIT);
        }
    }

    #[test]
    fn r8973000_a_copied_second_jolt_costs_its_printed_cost_and_offers_no_x() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = board(radiant, json!([crate::JOLT]));
            let jolt = crate::numbered_jolt(&mut s, crate::JOLT);
            s.play(ID, json!({ "zone": 1 }));
            if radiant {
                s.answer(json!(jolt));
            }
            let copy = s.hand(P1)[0].clone();
            crate::expect_numbers(&copy, Some(4));
            assert_eq!(effective_cost(s.state(), &copy, Default::default()), 4);
            let plays: Vec<Value> = legal_actions(s.state(), P1)
                .iter()
                .map(js)
                .filter(|action| action["type"] == "play" && action["instanceId"] == json!(copy.id))
                .collect();
            assert!(!plays.is_empty());
            assert!(plays.iter().all(|action| action.get("x").is_none()), "{plays:?}");
        }
    }
}
