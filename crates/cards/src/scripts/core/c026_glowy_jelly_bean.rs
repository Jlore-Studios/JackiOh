//! #26 Glowy Jelly Bean (SPEC §8.2, §8, R81, R90, R74, R386, R767000, R6510011).
//! The hand pick is declared in the play action (R81, R90; hidden hand, §9.1, R177, R97); the flag swaps
//! stats and text in hand (§5.2, R74, §6.3). R6510011: since issue #6510 each pick is then Buffed, an
//! `upgrade` (R386), an Immutable card left alone; `history::glowy_jelly_bean_before_6510` keeps the card
//! that Buffed nothing, frozen there so this file stays a Simple card (R767000, R5558000).

use jackioh_engine::{effects::upgrade, prelude::*};

pub const ID: &str = "core-026";

/// R6510011: the `index`th pick made Radiant, then Buffed.
fn glow(index: i32) -> [Effect; 2] {
    let chosen = json!({ "target": { "of": "chosen", "index": index } });
    [set_radiant(json_as(chosen.clone())), upgrade(json_as(chosen))]
}

fn glowy_jelly_bean(picks: i32) -> Script {
    Script {
        targets: vec![TargetDecl::hand(picks, picks, json!({ "of": ["hand"] }))],
        cry: Some(hook(move |_| (0..picks).flat_map(glow).collect())),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: glowy_jelly_bean(1),
        radiant: glowy_jelly_bean(2),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    fn radiant_hand(state: &GameState) -> Vec<String> {
        state
            .players
            .p1
            .hand
            .iter()
            .filter(|card| card.radiant)
            .map(|card| card.id.clone())
            .collect()
    }

    fn hand_id_of(state: &GameState, def_id: &str) -> String {
        match state.players.p1.hand.iter().find(|held| held.def_id == def_id) {
            Some(card) => card.id.clone(),
            None => panic!("no {def_id} in p1's hand"),
        }
    }

    /// R74 leaves the cost alone when a card becomes Radiant (§5.2).
    fn glowy(hand: Value) -> Scenario {
        scenario(json!({ "p1": { "hand": hand, "mana": 3 } }))
    }

    /// R386: a Buffed card carries an Upgrade, its tuning or a cost step.
    fn buffed(s: &Scenario, id: &str) -> bool {
        let card = s.card(id);
        card.tuning.is_some() || card.cost_mod != 0
    }

    fn play_picking(s: &mut Scenario, picks: &[&str]) {
        let targets: Vec<Value> = picks
            .iter()
            .map(|id| json!({ "pick": "instance", "instanceId": id }))
            .collect();
        s.play("core-026", json!({ "targets": targets }));
    }

    mod n26_glowy_jelly_bean_base {
        use super::*;

        #[test]
        fn r81_flags_the_hand_card_the_play_chose_with_no_prompt_opened() {
            crate::register_all();
            let mut s = glowy(json!(["core-026", "core-005", "core-016"]));
            let chosen = hand_id_of(s.state(), "core-005");
            let other = hand_id_of(s.state(), "core-016");

            s.play(
                "core-026",
                json!({ "targets": [{ "pick": "instance", "instanceId": chosen }] }),
            );

            assert!(s.state().pending.is_none());
            assert_eq!(radiant_hand(s.state()), vec![chosen.clone()]);
            assert!(!s.card(&other).radiant);
            s.expect_in_zone("core-026", "graveyard")
                .expect_events(json!(["cardPlayed", "radiantSet"]));
        }

        #[test]
        fn r6510011_the_pick_is_made_radiant_then_buffed_and_no_other_card_is() {
            crate::register_all();
            let mut s = glowy(json!(["core-026", "core-005", "core-016"]));
            let chosen = hand_id_of(s.state(), "core-005");
            let other = hand_id_of(s.state(), "core-016");
            play_picking(&mut s, &[&chosen]);
            assert!(s.card(&chosen).radiant);
            assert!(buffed(&s, &chosen), "the pick is Buffed");
            assert!(!buffed(&s, &other));
        }

        #[test]
        fn r767000_r6510011_the_script_kept_before_6510_buffs_nothing() {
            crate::under_kept("core-026", crate::history::glowy_jelly_bean_before_6510(), || {
                let mut s = glowy(json!(["core-026", "core-005"]));
                let chosen = hand_id_of(s.state(), "core-005");
                play_picking(&mut s, &[&chosen]);
                assert!(s.card(&chosen).radiant);
                assert!(!buffed(&s, &chosen));
            });
        }

        #[test]
        fn r6510011_it_has_neither_tradable_nor_flashback() {
            let def = crate::card_def("core-026");
            for face in [&def.base, &def.radiant] {
                for kind in [KeywordKind::Tradable, KeywordKind::Flashback] {
                    assert!(
                        !face.keywords.iter().any(|keyword| keyword.kind() == kind),
                        "{kind:?}"
                    );
                }
            }
        }

        #[test]
        fn s8_conventions_an_empty_hand_fizzles_the_pick_and_the_spell_still_counts_as_played() {
            crate::register_all();
            let mut s = glowy(json!(["core-026"]));

            s.play("core-026", json!({}));

            assert!(s.state().pending.is_none());
            assert!(radiant_hand(s.state()).is_empty());
            // "Still counts as played": the `cardPlayed` event and game counter, not `turnLog` (cleared by auto-end).
            assert_eq!(
                s.events()
                    .iter()
                    .filter(|event| matches!(event, GameEvent::CardPlayed { .. }))
                    .count(),
                1
            );
            assert_eq!(s.state().counters.played, 1);
            s.expect_in_zone("core-026", "graveyard");
        }
    }

    mod n26_glowy_jelly_bean_radiant {
        use super::*;

        #[test]
        fn chooses_2_and_both_cards_get_the_flag_from_one_play_r81() {
            crate::register_all();
            let mut s =
                glowy(json!([{ "def": "core-026", "radiant": true }, "core-005", "core-016", "core-010"]));
            let first = hand_id_of(s.state(), "core-005");
            let second = hand_id_of(s.state(), "core-016");
            let untouched = hand_id_of(s.state(), "core-010");

            s.play(
                "core-026",
                json!({
                    "targets": [
                        { "pick": "instance", "instanceId": first },
                        { "pick": "instance", "instanceId": second },
                    ],
                }),
            );

            assert!(s.state().pending.is_none());
            let mut flagged = radiant_hand(s.state());
            flagged.sort();
            let mut wanted = vec![first.clone(), second.clone()];
            wanted.sort();
            assert_eq!(flagged, wanted);
            assert!(!s.card(&untouched).radiant);
            // R6510011: both picks are Buffed, the third card is not.
            assert!(buffed(&s, &first) && buffed(&s, &second));
            assert!(!buffed(&s, &untouched));
        }

        #[test]
        fn r90_takes_the_one_card_available_when_the_hand_holds_only_one_other() {
            crate::register_all();
            let mut s = glowy(json!([{ "def": "core-026", "radiant": true }, "core-005"]));
            let only = hand_id_of(s.state(), "core-005");

            // R90: one selection meets a declaration asking for two; the second `setRadiant` finds nothing.
            s.play(
                "core-026",
                json!({ "targets": [{ "pick": "instance", "instanceId": only }] }),
            );

            assert_eq!(radiant_hand(s.state()), vec![only.clone()]);
            s.expect_in_zone("core-026", "graveyard");
        }
    }
}
