//! `redact` keeps every match-made definition (R77, R179) a string its redacted state names (R5666000,
//! R243, R185): a continuation's data, a player modifier and a key of a script's free-form data, which
//! step 6's old list of places never read, keep a fused Unit's definition that no card holds, and one
//! only a hidden card uses, on the card or in its own open prompt, still goes.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN};

const VANILLA: &str = "core-008";
/// Two Units fused as R179 names it.
const FUSED: &str = "t-1:core-008+core-011";

/// The AI's turn, with `FUSED` in the state's definitions and on no card.
fn fused_on_no_card() -> GameState {
    jackioh_cards::register_all();
    let mut s = scenario(json!({
        "active": "p1",
        "p1": { "hand": [VANILLA], "field": [VANILLA], "library": [VANILLA, VANILLA] },
        "p2": { "hand": [VANILLA], "field": [VANILLA], "library": [VANILLA, VANILLA] },
    }));
    subsystems::rebuild_fused_def(s.state_mut(), FUSED, HUMAN).expect("the two Units fuse");
    s.state().clone()
}

/// A continuation of Vanilla's whose data holds `data`, as `triggers.rs` stages a play watcher's answer.
fn resume_with(data: Value, instance_id: Option<&str>) -> Value {
    let mut resume = json!({
        "defId": VANILLA,
        "hook": "delayed",
        "step": "named",
        "radiant": false,
        "data": data,
    });
    if let Some(id) = instance_id {
        resume["instanceId"] = json!(id);
    }
    resume
}

fn naming_fused() -> Value {
    json!({ "defId": FUSED })
}

fn delayed_with(state: &mut GameState, data: Value, instance_id: Option<&str>) {
    state.delayed.push(json_as(json!({
        "id": "redact-named-defs-delayed",
        "seq": 1,
        "owner": "p2",
        "at": { "phase": "end", "player": "p2" },
        "resume": resume_with(data, instance_id),
    })));
}

/// The human's hand card, made the fused Unit: a card the AI cannot see.
fn hide_fused_in_hand(state: &mut GameState) -> String {
    let hidden = state.players[HUMAN].hand[0].id.clone();
    find_instance_mut(state, &hidden)
        .expect("the human's hand card")
        .def_id = FUSED.to_string();
    hidden
}

/// The redaction for the AI still finds `FUSED`, and the seat's actions and view run on it.
fn kept(state: &GameState) -> bool {
    let public = redact(state, AI);
    let _ = legal_actions(&public, AI);
    let _ = view_for(&public, AI);
    find_def(Some(&public), FUSED).is_some()
}

mod redact_keeps_every_definition_its_state_names_r5666000 {
    use super::*;

    #[test]
    fn r5666000_a_definition_on_no_card_and_named_by_nothing_goes() {
        assert!(!kept(&fused_on_no_card()));
    }

    #[test]
    fn r5666000_a_delayed_continuations_data_alone_keeps_the_definition() {
        let mut state = fused_on_no_card();
        delayed_with(&mut state, naming_fused(), None);
        assert!(kept(&state));
    }

    #[test]
    fn r5666000_a_key_of_a_continuations_data_alone_keeps_the_definition() {
        let mut state = fused_on_no_card();
        delayed_with(&mut state, json!({ "counts": { FUSED: 2 } }), None);
        assert!(kept(&state));
    }

    #[test]
    fn r5666000_a_queued_triggers_data_alone_keeps_the_definition() {
        let mut state = fused_on_no_card();
        state.trigger_queue.push(json_as(json!({
            "id": "w1",
            "seq": 1,
            "instanceId": "m1",
            "hook": "playWatch",
            "resume": resume_with(naming_fused(), None),
        })));
        assert!(kept(&state));
    }

    #[test]
    fn r5666000_a_play_watch_modifier_alone_keeps_the_definition() {
        let mut state = fused_on_no_card();
        state.players[HUMAN].mods.push(json_as(json!({
            "id": "m1",
            "expiry": { "until": "never" },
            "kind": "playWatch",
            "defIds": [FUSED],
            "resume": { "defId": VANILLA, "hook": "playWatch", "step": "watch", "radiant": false, "data": {} },
            "label": "watch",
        })));
        assert!(kept(&state));
    }

    #[test]
    fn r5666000_a_fused_card_in_the_hidden_hand_takes_its_definition_with_it_and_its_own_continuation() {
        let mut state = fused_on_no_card();
        let hidden = hide_fused_in_hand(&mut state);
        // Step 5 drops the hidden card's own continuation before step 6 reads what is left.
        delayed_with(&mut state, naming_fused(), Some(&hidden));
        let public = redact(&state, AI);
        assert!(!public.transient_defs.contains_key(FUSED));
        assert!(public.delayed.is_empty());
        let _ = legal_actions(&public, AI);
    }

    #[test]
    fn r5666000_a_hidden_cards_own_open_prompt_does_not_keep_the_definition() {
        let mut state = fused_on_no_card();
        let hidden = hide_fused_in_hand(&mut state);
        state.pending = Some(json_as(json!({
            "id": "q900",
            "playerId": "p2",
            "kind": "mode",
            "prompt": "choose",
            "options": [],
            "min": 1,
            "max": 1,
            "resume": resume_with(naming_fused(), Some(&hidden)),
        })));
        assert!(!redact(&state, AI).transient_defs.contains_key(FUSED));
    }
}
