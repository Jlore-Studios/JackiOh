//! SPEC §9.9, R185, R385, R386, B5 E39: hidden card's Brittle count, tuning, enchantments redacted; and its
//! set X, granted stats, Temporary count, play count and Vanilla mark, as on a known own library card
//! (R2691000).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, card_by_id, clone, js};

fn p1_side() -> Value {
    json!({ "hand": ["core-008"], "field": ["core-011"], "library": ["core-020", "core-053"] })
}

fn p2_side() -> Value {
    json!({ "hand": ["core-002", "core-011"], "field": ["core-019"], "library": ["core-005", "core-016"] })
}

/// Stamps the marks a card carries into a hidden zone: a set X (R1848003), granted stats and Armor (§7), a
/// Temporary count (R2179001), a play count (R429) and the Vanilla mark.
fn mark(card: &mut CardInstance) {
    card.fixed_x = Some(3);
    card.stats_override = Some(AttackHealth { attack: 5, health: 6 });
    card.armor_override = Some(5);
    card.temporary = Some(2);
    card.times_played = Some(4);
    card.vanilla = true;
}

fn assert_unmarked(card: &CardInstance, id: &str) {
    assert_eq!(card.fixed_x, None, "{id}");
    assert_eq!(card.stats_override, None, "{id}");
    assert_eq!(card.armor_override, None, "{id}");
    assert_eq!(card.temporary, None, "{id}");
    assert_eq!(card.times_played, None, "{id}");
    assert!(!card.vanilla, "{id}");
}

mod r185_the_ai_never_reads_a_hidden_cards_instance_data {
    use super::*;

    /// R185 a hidden card's Brittle count, tuning and enchantments go with its face
    #[test]
    fn r185_a_hidden_cards_brittle_count_tuning_and_enchantments_go_with_its_face() {
        jackioh_cards::register_all();
        let base = scenario(json!({ "seed": "observe-instance", "p1": p1_side(), "p2": p2_side() }))
            .state()
            .clone();
        let mut changed = clone(&base);
        let side = &mut changed.players[PlayerId::P2];
        for card in side.hand.iter_mut().chain(side.library.iter_mut()) {
            card.brittle = Some(BrittleCounter {
                count: 2,
                since: 1,
                printed: None,
            });
            card.tuning = Some(json_as(json!({ "attack": 3, "numbers": { "damage": 1 } })));
            card.enchantments = Some(vec![json_as(json!({ "kind": "castOnDraw" }))]);
        }
        let hidden = hidden_instance_ids(&changed, AI);
        let public = redact(&changed, AI);
        for id in &hidden {
            let card = card_by_id(&public, id);
            assert!(card.as_ref().is_none_or(|card| card.tuning.is_none()), "{id}");
            assert!(card.as_ref().is_none_or(|card| card.brittle.is_none()), "{id}");
            assert!(
                card.as_ref().is_none_or(|card| card.enchantments.is_none()),
                "{id}"
            );
        }
        assert_eq!(hash_state(&redact(&changed, AI)), hash_state(&redact(&base, AI)));
    }

    /// R185 a hidden card's set X (R1848003), granted stats and Armor, Temporary count (R2179001), play count
    /// (R429) and Vanilla mark go with its face
    #[test]
    fn r185_a_hidden_cards_set_x_granted_stats_temporary_count_play_count_and_vanilla_go_with_its_face() {
        jackioh_cards::register_all();
        let base = scenario(json!({ "seed": "observe-instance-marks", "p1": p1_side(), "p2": p2_side() }))
            .state()
            .clone();
        let mut changed = clone(&base);
        let side = &mut changed.players[PlayerId::P2];
        for card in side.hand.iter_mut().chain(side.library.iter_mut()) {
            mark(card);
        }
        let hidden = hidden_instance_ids(&changed, AI);
        let public = redact(&changed, AI);
        let mut checked = 0;
        for id in &hidden {
            let Some(card) = card_by_id(&public, id) else {
                continue;
            };
            assert_unmarked(card, id);
            checked += 1;
        }
        assert!(
            checked >= 4,
            "the opponent's hand and library are hidden and redacted"
        );
        assert_eq!(hash_state(&redact(&changed, AI)), hash_state(&redact(&base, AI)));
    }

    /// R185 a public card's instance data stays, since the seat reads it
    #[test]
    fn r185_a_public_cards_instance_data_stays_since_the_seat_reads_it() {
        jackioh_cards::register_all();
        let mut state =
            scenario(json!({ "seed": "observe-instance-public", "p1": p1_side(), "p2": p2_side() }))
                .state()
                .clone();
        let unit_id = state.players[PlayerId::P2]
            .units
            .iter()
            .flatten()
            .flatten()
            .next()
            .unwrap_or_else(|| panic!("expected a unit"))
            .id
            .clone();
        {
            let unit = find_instance_mut(&mut state, &unit_id).expect("the unit is on the field");
            unit.tuning = Some(json_as(json!({ "attack": 1 })));
            unit.brittle = Some(BrittleCounter {
                count: 1,
                since: 1,
                printed: None,
            });
        }
        let public = redact(&state, AI);
        assert_eq!(
            js(card_by_id(&public, &unit_id).and_then(|card| card.tuning.clone())),
            json!({ "attack": 1 })
        );
        assert_eq!(
            js(card_by_id(&public, &unit_id).and_then(|card| card.brittle)),
            json!({ "count": 1, "since": 1 })
        );
    }
}

mod r2691000_own_library_marks {
    use super::*;

    /// R2691000: a seat's own library card it was shown reads as its owner's list shows it, its known face
    /// and nothing a change inside the library wrote: no set X, play count, Temporary count, granted stats
    /// or Vanilla mark.
    #[test]
    fn r2691000_a_known_own_library_card_drops_its_set_x_play_count_and_temporary_count() {
        jackioh_cards::register_all();
        let mut base =
            scenario(json!({ "seed": "observe-own-library-marks", "p1": p1_side(), "p2": p2_side() }))
                .state()
                .clone();
        let card = &mut base.players[AI].library[0];
        let id = card.id.clone();
        let known = KnownAs {
            def_id: card.def_id.clone(),
            radiant: false,
        };
        card.known_as = Some(known.clone());
        let mut changed = clone(&base);
        mark(find_instance_mut(&mut changed, &id).expect("the library card"));

        assert!(!hidden_instance_ids(&changed, AI).contains(&id));
        assert_ne!(hash_state(&changed), hash_state(&base));
        let public = redact(&changed, AI);
        let shown = card_by_id(&public, &id).expect("the library card");
        assert_eq!(shown.def_id, known.def_id);
        assert_eq!(shown.known_as.as_ref(), Some(&known));
        assert_unmarked(shown, &id);
        assert_eq!(hash_state(&public), hash_state(&redact(&base, AI)));
    }
}

mod r943_a_hidden_cards_created_flag_goes_with_its_face {
    use super::*;

    /// R943: a hidden card's Created flag goes with its face; a public card's stays.
    #[test]
    fn r943_a_hidden_cards_created_flag_goes_with_its_face() {
        jackioh_cards::register_all();
        let base = scenario(json!({ "seed": "observe-created", "p1": p1_side(), "p2": p2_side() }))
            .state()
            .clone();
        let unit_id = base.players[PlayerId::P2]
            .units
            .iter()
            .flatten()
            .flatten()
            .next()
            .unwrap_or_else(|| panic!("expected a unit"))
            .id
            .clone();
        // The public unit is marked on both sides, so the true states differ only in the hidden marks.
        let mut base = base;
        find_instance_mut(&mut base, &unit_id)
            .expect("the unit is on the field")
            .created = Some(true);
        let mut changed = clone(&base);
        let side = &mut changed.players[PlayerId::P2];
        for card in side.hand.iter_mut().chain(side.library.iter_mut()) {
            card.created = Some(true);
        }
        let hidden = hidden_instance_ids(&changed, AI);
        let public = redact(&changed, AI);
        for id in &hidden {
            let card = card_by_id(&public, id);
            assert!(card.as_ref().is_none_or(|card| card.created.is_none()), "{id}");
        }
        assert_eq!(
            card_by_id(&public, &unit_id).and_then(|card| card.created),
            Some(true),
            "a public card's mark stays, since the seat reads it"
        );
        assert_eq!(hash_state(&redact(&changed, AI)), hash_state(&redact(&base, AI)));
    }
}
