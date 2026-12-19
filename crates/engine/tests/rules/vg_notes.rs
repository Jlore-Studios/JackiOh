//! VG tracked notes (B10, R5865314).

use jackioh_engine::effects::{self, TrackPlayArgs, tracked_plays_of};
use jackioh_engine::testkit::PlayerId::{P1, P2};
use jackioh_engine::testkit::*;
use jackioh_engine::zones::active_units_of;

use crate::rules::fixtures::harness::{Bench, both, setup_catalog};

const VIOLA: &str = "vg-notes-viola";
const NOTE: &str = "vg-notes-note";
const PAWN: &str = "vg-notes-pawn";

const KEEP: i32 = 3;
const MANA: i32 = 10;

fn card(index: u32, id: &str, type_: &str) -> CardDef {
    let face = if type_ == "Unit" {
        json!({ "attack": 1, "health": 9, "keywords": [], "text": id })
    } else {
        json!({ "keywords": [], "text": id })
    };
    json_as(json!({
        "id": id,
        "index": index.to_string(),
        "name": format!("{id} (VG notes fixture)"),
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

fn board(seed: &str) -> Scenario {
    setup_catalog();
    let mut catalog: CardDefs = registered_catalog().clone();
    let mut scripts: IndexMap<String, CardScripts> = registered_scripts().clone();
    for (index, id, type_) in [
        (5865323, VIOLA, "Unit"),
        (5865324, NOTE, "Spell"),
        (5865325, PAWN, "Unit"),
    ] {
        catalog.insert(id.to_string(), card(index, id, type_));
        scripts.insert(id.to_string(), both(Script::default()));
    }
    register_catalog(catalog);
    register_scripts(scripts);
    let mut s = scenario(json!({
        "seed": seed,
        "p1": { "field": [VIOLA], "hand": [VIOLA], "library": [PAWN, PAWN, PAWN, PAWN, PAWN, PAWN], "mana": MANA },
        "p2": { "hand": [PAWN], "library": [PAWN, PAWN, PAWN, PAWN, PAWN, PAWN], "mana": MANA },
    }));
    for player in [P1, P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

fn viola_on_field(s: &Scenario) -> CardInstance {
    active_units_of(s.state(), P1)
        .into_iter()
        .find(|card| card.def_id == VIOLA)
        .cloned()
        .expect("viola on the field")
}

/// Effects run by `card`, then settle.
fn run_by(s: &mut Scenario, card: &CardInstance, effect: Effect) {
    let state = s.state_mut();
    let mut bench = Bench::new(state);
    {
        let mut engine = bench.sink(state);
        {
            let mut ctx = make_context(
                &mut engine,
                Some(card),
                HookOptions {
                    controller: Some(P1),
                    ..Default::default()
                },
            );
            (effect.apply)(&mut ctx);
        }
        settle(&mut engine, Default::default());
    }
    state.rng_cursor = bench.rng.cursor();
}

fn track(def: &str) -> Effect {
    effects::track_play(TrackPlayArgs {
        def_id: def.to_string(),
        radiant: false,
        keep: KEEP,
        instance_id: None,
    })
}

fn tracked(s: &Scenario, id: &str) -> Vec<String> {
    tracked_plays_of(s.card(id))
        .into_iter()
        .map(|play| play.def_id)
        .collect()
}

mod r5865314_plays_a_card_tracks_on_itself {
    use super::*;

    #[test]
    fn r5865314_the_newest_are_kept_oldest_first_and_shown_on_the_unit() {
        let mut s = board("vg-notes-keep");
        let viola = viola_on_field(&s);
        for def in [PAWN, NOTE, PAWN, NOTE] {
            run_by(&mut s, &viola, track(def));
        }
        assert_eq!(tracked(&s, &viola.id), vec![NOTE, PAWN, NOTE]);
        let shown = s
            .view(P2)
            .opponent
            .units
            .iter()
            .flatten()
            .find(|unit| unit.instance_id == viola.id)
            .cloned();
        let shown = shown.expect("in the view");
        assert_eq!(shown.tracked_plays.map(|plays| plays.len()), Some(KEEP as usize));
    }

    #[test]
    fn r5865314_a_card_off_the_field_tracks_nothing() {
        let mut s = board("vg-notes-hand");
        let in_hand = s.hand(P1)[0].clone();
        run_by(&mut s, &in_hand, track(PAWN));
        assert!(tracked(&s, &in_hand.id).is_empty());
        assert!(s.card(&in_hand.id).tracked_plays.is_none());
    }

    #[test]
    fn r5865314_spending_them_clears_all() {
        let mut s = board("vg-notes-spend");
        let viola = viola_on_field(&s);
        run_by(&mut s, &viola, track(PAWN));
        run_by(&mut s, &viola, effects::clear_tracked_plays());
        assert!(s.card(&viola.id).tracked_plays.is_none());
    }

    /// I6: a tracked play's definition is public, though a copy of it lies in a library (the fuzz's seed 1808).
    #[test]
    fn r5865314_a_tracked_play_names_a_public_definition_beside_a_hidden_copy() {
        let mut s = board("vg-notes-public");
        let viola = viola_on_field(&s);
        run_by(&mut s, &viola, track(PAWN));
        // p2's own Pawns would make the definition readable by themselves: only p1's library holds one.
        s.state_mut().players[P2].hand.clear();
        s.state_mut().players[P2].library.clear();
        let state = s.state().clone();
        let view = s.view(P2);
        let violations = hidden_information_violations(&state, P2, &view, &legal_actions(&state, P2));
        assert!(violations.is_empty(), "violations: {violations:?}");
    }
}
