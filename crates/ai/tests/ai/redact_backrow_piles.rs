//! R185, B5 E21 (R447): a face-down card dormant under a backrow pile is hidden from the other seat; `redact`
//! makes it a placeholder and `determinize` fills it from the pool. The carrier's Unit (R446) and a face-up
//! card beneath (R10178000) stay public.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{dealt_game, det, face_down_pool, trap_pool};

fn field_spell() -> String {
    jackioh_cards::register_all();
    query(&json_as(json!({ "set": "Core", "type": ["Field Spell"] })))
        .first()
        .map(|def| def.id.clone())
        .unwrap_or_default()
}

fn buried_def(state: &GameState, player: PlayerId) -> Option<String> {
    state.players[player]
        .backrow_piles
        .as_ref()
        .and_then(|piles| piles.first())
        .and_then(|pile| pile.first())
        .map(|card| card.def_id.clone())
}

fn pile_game(seed: &str, trap_def: &str) -> (GameState, String, String) {
    let mut state = dealt_game(seed);
    let slot = ZoneSlot {
        player: PlayerId::P2,
        row: Row::Backrow,
        lane: 1,
    };
    let mut trap = new_instance(
        &mut state,
        trap_def,
        PlayerId::P2,
        Zone::Hand { player: PlayerId::P2 },
    );
    if !place_on_field(&mut state, &mut trap, slot, PlaceOnFieldOptions::default()) {
        panic!("no zone");
    }
    let mut top = new_instance(
        &mut state,
        &field_spell(),
        PlayerId::P2,
        Zone::Hand { player: PlayerId::P2 },
    );
    if !place_on_field(
        &mut state,
        &mut top,
        slot,
        PlaceOnFieldOptions { stack: Some(true) },
    ) {
        panic!("no stack");
    }
    (state, trap.id.clone(), top.id.clone())
}

mod r447_the_ais_seat_and_a_backrow_pile {
    use super::*;

    /// R447 a face-down trap under the opponent's pile is hidden, placeholdered and resampled
    #[test]
    fn r447_a_face_down_trap_under_the_opponents_pile_is_hidden_placeholdered_and_resampled_from_the_face_down_pool()
     {
        let traps = trap_pool();
        let first = traps.first().cloned().unwrap_or_default();
        let (state, trap, top) = pile_game("ai-backrow-pile", &first);
        let hidden = hidden_instance_ids(&state, PlayerId::P1);
        assert!(hidden.contains(&trap));
        assert!(!hidden.contains(&top));

        let seen = redact(&state, PlayerId::P1);
        assert_eq!(buried_def(&seen, PlayerId::P2), Some(HIDDEN_DEF_ID.to_string()));
        assert_eq!(
            seen.players[PlayerId::P2]
                .backrow
                .first()
                .and_then(|card| card.as_ref())
                .map(|card| card.def_id.clone()),
            Some(field_spell())
        );

        let (other, _, _) = pile_game("ai-backrow-pile", traps.get(1).unwrap_or(&first));
        assert_eq!(hash_state(&redact(&other, PlayerId::P1)), hash_state(&seen));

        let world = det(&seen, PlayerId::P1, &mut create_rng("ai-backrow-pile-world", 0));
        let sampled = buried_def(&world, PlayerId::P2).unwrap_or_default();
        assert!(face_down_pool().contains(&sampled), "{sampled}");
    }

    /// R447 the seat's own buried trap stays readable to it
    #[test]
    fn r447_the_seats_own_buried_trap_stays_readable_to_it() {
        let first = trap_pool().first().cloned().unwrap_or_default();
        let (state, trap, _) = pile_game("ai-backrow-pile-own", &first);
        assert!(!hidden_instance_ids(&state, PlayerId::P2).contains(&trap));
        assert_eq!(
            buried_def(&redact(&state, PlayerId::P2), PlayerId::P2),
            trap_pool().first().cloned()
        );
    }
}

mod r10178000_the_ais_seat_and_the_cards_beneath {
    use super::*;

    /// `under` on p2's side at lane 1 of `row`, `over` stacked on it.
    fn covered(state: &mut GameState, row: Row, under: &str, over: &str) -> String {
        let player = PlayerId::P2;
        let slot = ZoneSlot { player, row, lane: 1 };
        let mut low = new_instance(state, under, player, Zone::Hand { player });
        assert!(place_on_field(
            state,
            &mut low,
            slot,
            PlaceOnFieldOptions::default()
        ));
        let mut top = new_instance(state, over, player, Zone::Hand { player });
        assert!(place_on_field(
            state,
            &mut top,
            slot,
            PlaceOnFieldOptions { stack: Some(true) }
        ));
        low.id
    }

    #[test]
    fn r10178000_a_face_up_card_beneath_stays_readable_to_the_ai_and_a_face_down_one_does_not() {
        let trap = trap_pool().first().cloned().unwrap_or_default();
        // The AI reads beneath an enemy pile what its seat's view names, no more and no less (R185).
        for (row, under, over, readable) in [
            (Row::Units, "core-008".to_string(), "core-008".to_string(), true),
            (Row::Backrow, field_spell(), field_spell(), true),
            (Row::Backrow, field_spell(), trap.clone(), true),
            (Row::Backrow, trap.clone(), field_spell(), false),
        ] {
            let mut state = dealt_game("ai-beneath");
            let id = covered(&mut state, row, &under, &over);
            let hidden = hidden_instance_ids(&state, PlayerId::P1);
            assert_eq!(!hidden.contains(&id), readable, "{under} under {over}");
            let seen = redact(&state, PlayerId::P1);
            let kept = find_instance(&seen, &id).map(|card| card.def_id.clone());
            assert_eq!(kept == Some(under.clone()), readable, "{under} under {over}");
            let view = serde_json::to_string(&view_for(&state, PlayerId::P1)).expect("a view serializes");
            assert_eq!(
                view.contains(&format!("\"{id}\"")),
                readable,
                "{under} under {over}"
            );
        }
    }
}
