//! R7998000: an aura that counts its controller's Spell Damage (VG #103 Crystal Hoarder, R7773001) reads past
//! the AI's redacted placeholder (R185) for a face-down backrow card, which adds none: the redaction and the
//! search no longer panic on `ai:hidden` (the 2026-12-19 sweep of record's `error` bans, R8388000).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, TEST_BUDGET, ai_options, card_by_id};

/// VG #103 Crystal Hoarder.
const HOARDER: &str = "vainglorious-103";
/// Classic+ #38 Solarius: Spell Damage +2.
const SOLARIUS: &str = "classicplus-038";
/// Classic #88 Siphon Squad, a Trap the AI cannot read face-down.
const TRAP: &str = "classic-088";

/// p1 (the AI) on its turn; p2 holds Crystal Hoarder beside Solarius, and a set Trap (`face_down`) or none.
fn hoarding(face_down: bool, radiant: bool) -> GameState {
    jackioh_cards::register_all();
    let backrow = if face_down {
        json!([{ "def": TRAP, "faceUp": false }])
    } else {
        json!([])
    };
    scenario(json!({
        "seed": "r7998000-hoarder",
        "active": "p1",
        "turn": 9,
        "p1": { "field": ["core-019"], "hand": ["core-008"], "mana": 3, "library": ["core-020", "core-053"] },
        "p2": {
            "field": [{ "def": HOARDER, "radiant": radiant }, SOLARIUS],
            "backrow": backrow,
            "library": ["core-005", "core-016"],
        },
    }))
    .state()
    .clone()
}

fn hoarder(state: &GameState) -> CardInstance {
    jackioh_engine::every_instance(state)
        .find(|card| card.def_id == HOARDER)
        .cloned()
        .expect("Crystal Hoarder on p2's field")
}

#[test]
fn r7998000_redact_reads_crystal_hoarders_spell_damage_past_a_hidden_backrow_card() {
    for radiant in [false, true] {
        let open = hoarding(false, radiant);
        let set = hoarding(true, radiant);
        let trap = set.players[HUMAN]
            .backrow
            .iter()
            .flatten()
            .next()
            .cloned()
            .expect("a face-down Trap");
        let seen = redact(&set, AI);
        assert_eq!(
            card_by_id(&seen, &trap.id).map(|card| card.def_id.clone()),
            Some(HIDDEN_DEF_ID.to_string()),
            "the set Trap stays hidden"
        );
        let truth = unit_view(&set, &hoarder(&set));
        let shown = unit_view(&seen, &hoarder(&seen));
        let without = unit_view(&open, &hoarder(&open));
        // Solarius's +2, once (base) or twice (Radiant), on Crystal Hoarder's own Attack and Health.
        assert_eq!(
            (shown.attack, shown.health),
            (truth.attack, truth.health),
            "radiant {radiant}"
        );
        assert_eq!(
            (shown.attack, shown.health),
            (without.attack, without.health),
            "radiant {radiant}"
        );
        let def = def_of(None, HOARDER);
        let face = if radiant { &def.radiant } else { &def.base };
        let per = if radiant { 2 } else { 1 };
        assert_eq!(
            without.attack,
            face.attack.unwrap_or_default() + per * 2,
            "the aura lends Solarius's Spell Damage, radiant {radiant}"
        );
    }
}

#[test]
fn r7998000_the_search_decides_with_no_panic_beside_a_set_trap_and_crystal_hoarder() {
    for radiant in [false, true] {
        let state = hoarding(true, radiant);
        let mut options = ai_options("r7998000-decide", TEST_BUDGET);
        let decision = decide(&state, AI, &mut options).expect("the AI acts");
        assert_eq!(decision.stats.sim_panics, 0, "{:?}", decision.first_sim_panic);
        assert_eq!(decision.first_sim_panic, None, "radiant {radiant}");
    }
}
