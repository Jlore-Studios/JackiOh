//! `redact` and the recursion log (R185, R4589000, R5224000). Each player's recursion log, every face-up
//! play this game and every Unit that died under them, is public history: both seats are shown each play
//! and death. The Recursion cards summon and copy by the ids it keeps. A fused Unit (R77, R179) that died
//! is named by nothing else once gone, so step 6 dropped its definition and a Recursion card's copy of it
//! panicked in the AI's search with `unknown defId` (FvH #163 Plagiarized: Scrape the Graveyard's `error`
//! ban). The case: FvH #180 Plagiarized: Rollback Point ("Summon copies of the three most expensive
//! friendly Units that died this game") in the AI's hand, a fused Unit in its log of deaths on no zone.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN};

const ROLLBACK: &str = "felinorsvshumans-180";
const VANILLA: &str = "core-008";
const FUSED: &str = "t-1:core-008+core-011";

/// The AI's turn: Rollback Point in hand, the fused Unit in its log of deaths and on no zone.
fn fused_unit_died() -> Scenario {
    jackioh_cards::register_all();
    let mut s = scenario(json!({
        "active": "p1",
        "p1": { "hand": [ROLLBACK], "mana": 10, "library": [VANILLA, VANILLA] },
        "p2": { "field": [VANILLA], "library": [VANILLA, VANILLA] },
    }));
    subsystems::rebuild_fused_def(s.state_mut(), FUSED, AI).expect("the two Units fuse");
    let turn = s.state().turn;
    s.state_mut().players[AI].recursion = Some(json_as(json!({
        "deaths": [{ "defId": FUSED, "radiant": false, "turn": turn }],
    })));
    s
}

mod redact_keeps_what_the_recursion_log_names_r5224000 {
    use super::*;

    #[test]
    fn r5224000_a_fused_unit_in_the_seats_log_of_deaths_keeps_its_definition_and_a_recursion_card_summons_its_copy()
     {
        let s = fused_unit_died();
        let public = redact(s.state(), AI);
        assert!(public.transient_defs.contains_key(FUSED));
        // The panic: the copy's summon reads the fused definition (`faces::card_type_of`).
        let rollback = s.card(ROLLBACK).id.clone();
        let body: ActionBody = json_as(json!({ "type": "play", "instanceId": rollback }));
        let played = reduce(&public, &Action::new(body, AI, "redact-recursion-log-1"));
        assert_eq!(played.error, None);
        let copy = units_on_field_of(&played.state, AI)
            .into_iter()
            .find(|unit| unit.def_id == FUSED)
            .map(|unit| unit.id.clone());
        assert!(copy.is_some(), "Rollback Point summons a copy of the fused Unit");
        let _ = view_for(&played.state, AI);
    }

    #[test]
    fn r5224000_the_log_alone_keeps_the_definition_and_without_it_step_6_drops_it() {
        let s = fused_unit_died();
        let kept = |state: &GameState| redact(state, AI).transient_defs.contains_key(FUSED);
        assert!(kept(s.state()));
        let mut none = s.state().clone();
        none.players[AI].recursion = None;
        assert!(!kept(&none), "nothing else names the dead fused Unit");
        let mut theirs = none.clone();
        theirs.players[HUMAN].recursion = s.state().players[AI].recursion.clone();
        assert!(kept(&theirs));
        let mut played = none;
        played.players[AI].recursion = Some(json_as(json!({
            "played": [{ "defId": FUSED, "radiant": false, "type": "Unit", "turn": s.state().turn }],
        })));
        assert!(kept(&played));
    }
}
