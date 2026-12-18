//! VG hand pieces (B1, B2; R5865300 to R5865302).

use jackioh_engine::effects;
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;

use crate::rules::fixtures::harness::{Bench, both, setup_catalog};

const FLARE: &str = "vg-hand-flare";
const PAWN: &str = "vg-hand-pawn";
const BLANK: &str = "vg-hand-blank";

const MANA: i32 = 10;
const FOOT_LUCKY: i32 = 1;
const RADIANT_FOOT_LUCKY: i32 = 3;
/// R1143's cap a hand is raised to (VG #50 Conjure Drakes).
const RAISED_CAP: i32 = 12;

fn card(index: u32, id: &str, type_: &str) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": 1, "health": 1, "keywords": [], "text": id })
    } else {
        json!({ "keywords": [], "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (VG hand fixture)"),
        "set": "Core",
        "type": type_,
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": 0,
        "base": face.clone(),
        "radiant": face,
    }))
}

fn register() {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    for def in [
        card(5865300, FLARE, "Spell"),
        card(5865301, PAWN, "Unit"),
        card(5865302, BLANK, "Spell"),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog(catalog);
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    scripts.insert(
        FLARE.to_string(),
        both(Script {
            cry: Some(hook(|_ctx| vec![effects::reveal_hand(Default::default())])),
            ..Script::default()
        }),
    );
    scripts.insert(PAWN.to_string(), both(Script::default()));
    scripts.insert(BLANK.to_string(), both(Script::default()));
    register_scripts(scripts);
}

fn board(p1_hand: Value, p2_hand: Value) -> Scenario {
    register();
    let mut s = scenario(json!({
        "seed": "vg-hand",
        "p1": { "hand": p1_hand, "library": [BLANK, BLANK, BLANK], "mana": MANA },
        "p2": { "hand": p2_hand, "library": [BLANK, BLANK, BLANK], "mana": MANA },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// One effect for `controller` outside any card, then settle, as a resolution does.
fn run(s: &mut Scenario, effect: Effect, controller: PlayerId) {
    let state = s.state_mut();
    let mut bench = Bench::new(state);
    {
        let mut engine = bench.sink(state);
        {
            let mut ctx = make_context(
                &mut engine,
                None,
                HookOptions {
                    controller: Some(controller),
                    ..Default::default()
                },
            );
            (effect.apply)(&mut ctx);
        }
        settle(&mut engine, Default::default());
    }
    state.rng_cursor = bench.rng.cursor();
}

fn first_in_hand(s: &Scenario, player: PlayerId, def: &str) -> String {
    s.hand(player)
        .iter()
        .find(|card| card.def_id == def)
        .map(|card| card.id.clone())
        .expect("in hand")
}

/// The opponent's revealed cards in `viewer`'s view: (place, def id).
fn revealed_in_view(s: &Scenario, viewer: PlayerId) -> Vec<(i32, String)> {
    s.view(viewer)
        .opponent
        .revealed_hand
        .unwrap_or_default()
        .into_iter()
        .map(|shown| (shown.index, shown.card.def_id))
        .collect()
}

fn hand_count_in_view(s: &Scenario, viewer: PlayerId) -> Option<i32> {
    match s.view(viewer).opponent.hand {
        HandView::Count { count } => Some(count),
        HandView::Cards(_) => None,
    }
}

fn lucky_granted(s: &Scenario, id: &str) -> i32 {
    numbered_sum(&s.card(id).granted_keywords, KeywordKind::Lucky).unwrap_or(0)
}

mod r5865300_a_hand_revealed_card_by_card {
    use super::*;

    #[test]
    fn r5865300_the_cards_in_hand_show_to_the_caster_and_the_hand_stays_a_count() {
        let mut s = board(json!([FLARE]), json!([PAWN, BLANK]));
        assert_eq!(revealed_in_view(&s, P1), vec![]);
        s.play(first_in_hand(&s, P1, FLARE).as_str(), json!({}));
        assert_eq!(
            revealed_in_view(&s, P1),
            vec![(0, PAWN.to_string()), (1, BLANK.to_string())]
        );
        assert_eq!(hand_count_in_view(&s, P1), Some(2), "the hand is still a count");
        assert_eq!(
            revealed_in_view(&s, P2),
            vec![],
            "the caster's own hand is not revealed"
        );
    }

    #[test]
    fn r5865300_a_card_drawn_later_stays_hidden() {
        let mut s = board(json!([FLARE]), json!([PAWN]));
        s.play(first_in_hand(&s, P1, FLARE).as_str(), json!({}));
        s.end_turn();
        assert_eq!(s.hand(P2).len(), 2, "p2 drew");
        s.end_turn();
        assert_eq!(revealed_in_view(&s, P1), vec![(0, PAWN.to_string())]);
        assert_eq!(hand_count_in_view(&s, P1), Some(2));
    }

    #[test]
    fn r5865300_a_card_leaving_the_hand_is_hidden_again_should_it_return() {
        let mut s = board(json!([FLARE]), json!([PAWN, BLANK]));
        s.play(first_in_hand(&s, P1, FLARE).as_str(), json!({}));
        let pawn = first_in_hand(&s, P2, PAWN);
        let blank = first_in_hand(&s, P2, BLANK);
        s.end_turn();
        s.play(pawn.as_str(), json!({}));
        assert_eq!(
            s.state().players[P2].revealed_hand_cards,
            Some(vec![blank.clone()]),
            "the played card left the reveal"
        );
        s.play(blank.as_str(), json!({}));
        assert_eq!(
            s.state().players[P2].revealed_hand_cards,
            None,
            "none left: absent (D14)"
        );
    }

    #[test]
    fn r5865300_a_game_with_no_reveal_serializes_without_the_field() {
        let s = board(json!([]), json!([PAWN]));
        let json = serde_json::to_value(&s.state().players[P2]).expect("serializes");
        assert!(json.get("revealedHandCards").is_none());
    }

    #[test]
    fn r5865300_the_concealed_copy_keeps_each_revealed_card() {
        use jackioh_engine::subsystems::scorer::{HIDDEN_CARD_DEF_ID, concealed_copy};

        let mut s = board(json!([FLARE]), json!([PAWN, BLANK]));
        s.play(first_in_hand(&s, P1, FLARE).as_str(), json!({}));
        // A later draw stays hidden, sharing the revealed card's definition on purpose.
        s.end_turn();
        s.end_turn();
        let state = s.state().clone();
        assert_eq!(state.players[P2].hand.len(), 3, "p2 drew");

        let copy = concealed_copy(&state, P1);
        let held: Vec<String> = copy.players[P2]
            .hand
            .iter()
            .map(|card| card.def_id.clone())
            .collect();
        assert_eq!(
            held,
            vec![
                PAWN.to_string(),
                BLANK.to_string(),
                HIDDEN_CARD_DEF_ID.to_string()
            ],
            "revealed cards keep their faces, the later draw is blanked"
        );
        // The full faces ride along, not just the definitions.
        assert_eq!(copy.players[P2].hand[0].id, state.players[P2].hand[0].id);
        assert_eq!(copy.players[P2].hand[1].id, state.players[P2].hand[1].id);
        // Both libraries stay blanked.
        for player in [P1, P2] {
            assert!(
                copy.players[player]
                    .library
                    .iter()
                    .all(|card| card.def_id == HIDDEN_CARD_DEF_ID),
                "{player}'s library is blanked"
            );
        }
        // The hidden set and the copy agree, so the invariant check stays quiet.
        assert_eq!(concealed_copy_findings(&state, P1), Vec::<String>::new());
        assert_eq!(concealed_copy_findings(&state, P2), Vec::<String>::new());
    }

    #[test]
    fn r5865300_the_concealed_copy_and_the_view_agree_on_the_revealed_set() {
        use jackioh_engine::subsystems::scorer::{HIDDEN_CARD_DEF_ID, concealed_copy};

        let mut s = board(json!([FLARE]), json!([PAWN, BLANK]));
        s.play(first_in_hand(&s, P1, FLARE).as_str(), json!({}));
        let state = s.state().clone();
        let shown = revealed_in_view(&s, P1);
        assert_eq!(shown, vec![(0, PAWN.to_string()), (1, BLANK.to_string())]);

        let copy = concealed_copy(&state, P1);
        for (index, def) in &shown {
            let held = &copy.players[P2].hand[*index as usize];
            assert_eq!(&held.def_id, def, "copy shows the revealed card at {index}");
            assert_eq!(
                held.id, state.players[P2].hand[*index as usize].id,
                "the same card, not a stand-in"
            );
        }
        assert_eq!(
            copy.players[P2]
                .hand
                .iter()
                .filter(|card| card.def_id == HIDDEN_CARD_DEF_ID)
                .count(),
            copy.players[P2].hand.len() - shown.len(),
            "only the revealed cards keep their faces"
        );
        assert_eq!(concealed_copy_findings(&state, P1), Vec::<String>::new());
    }
}

mod r5865301_your_next_card_has_lucky {
    use super::*;

    fn give(amount: i32) -> Effect {
        effects::give_next_card_lucky(json_as(json!({ "amount": amount })))
    }

    #[test]
    fn r5865301_uses_sum_onto_the_next_card_played_and_are_spent() {
        let mut s = board(json!([PAWN, PAWN]), json!([]));
        run(&mut s, give(FOOT_LUCKY), P1);
        run(&mut s, give(RADIANT_FOOT_LUCKY), P1);
        let first = first_in_hand(&s, P1, PAWN);
        s.play(first.as_str(), json!({}));
        assert_eq!(lucky_granted(&s, &first), FOOT_LUCKY + RADIANT_FOOT_LUCKY);
        let second = first_in_hand(&s, P1, PAWN);
        s.play(second.as_str(), json!({}));
        assert_eq!(lucky_granted(&s, &second), 0, "spent by the first");
        assert!(s.state().players[P1].mods.is_empty());
    }

    #[test]
    fn r5865301_it_waits_past_the_turn_end_for_a_play() {
        let mut s = board(json!([PAWN]), json!([]));
        run(&mut s, give(FOOT_LUCKY), P1);
        s.end_turn();
        s.end_turn();
        let pawn = first_in_hand(&s, P1, PAWN);
        s.play(pawn.as_str(), json!({}));
        assert_eq!(lucky_granted(&s, &pawn), FOOT_LUCKY);
    }

    #[test]
    fn r5865301_the_badge_names_the_sum_waiting() {
        let mut s = board(json!([]), json!([]));
        run(&mut s, give(FOOT_LUCKY), P1);
        let labels: Vec<String> = s.view(P1).you.modifiers.iter().map(|m| m.label.clone()).collect();
        assert_eq!(labels, vec![format!("Your next card has Lucky +{FOOT_LUCKY}")]);
    }
}

mod r5865302_cards_missing_from_a_hand {
    use super::*;

    #[test]
    fn r5865302_missing_is_the_hand_size_less_the_cards_held() {
        let mut s = board(json!([PAWN, PAWN]), json!([]));
        assert_eq!(missing_cards_in_hand(s.state(), P1), HAND_CAP - 2);
        run(
            &mut s,
            effects::set_hand_cap(json_as(json!({ "cap": RAISED_CAP }))),
            P1,
        );
        assert_eq!(missing_cards_in_hand(s.state(), P1), RAISED_CAP - 2);
        assert_eq!(missing_cards_in_hand(s.state(), P2), HAND_CAP, "per player");
    }
}
