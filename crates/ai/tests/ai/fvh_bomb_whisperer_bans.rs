//! #8680: Bomb (once banned at Easy) and Whisperer of KY (once banned at Hard) play with no `ai:hidden` panic
//! (R7985001). R8927000's sweep of record bans neither.

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, is_legal, register_cards};

const BOMB: &str = "felinorsvshumans-020";
const WHISPERER: &str = "felinorsvshumans-039";
const SHEEPISH: &str = "core-041";
const VANILLA: &str = "core-008";
/// VG #103 Crystal Hoarder, whose aura read `ai:hidden` in the record.
const CRYSTAL_HOARDER: &str = "vainglorious-103";
const LIBRARY: [&str; 4] = [VANILLA, VANILLA, VANILLA, VANILLA];
const EASY_CRYSTALS: i32 = 4;
const HARD_CRYSTALS: i32 = AI_DIFFICULTY.hard.mana_cap;
const CURSORS: u32 = 4;

fn spells(count: usize) -> Vec<String> {
    register_cards();
    registered_catalog()
        .values()
        .filter(|def| !def.token && def.type_ == CardType::Spell && def.id.starts_with("core-"))
        .take(count)
        .map(|def| def.id.clone())
        .collect()
}

/// The AI (p1) on its turn facing a Hoarder and hidden Traps; `hard` seats it on Hard's handicap.
fn facing_hidden_cards(seed: &str, hand: Value, field: Value, library: Value, hard: bool) -> GameState {
    register_cards();
    let handicap = AI_DIFFICULTY.hard;
    let crystals = if hard { HARD_CRYSTALS } else { EASY_CRYSTALS };
    let turns_started = if hard {
        crystals - handicap.mana_bonus
    } else {
        crystals
    };
    let mut s = scenario(json!({
        "seed": seed, "active": AI, "turn": 2 * turns_started - 1,
        "p1": { "hand": hand, "mana": crystals, "field": field, "library": library },
        "p2": {
            "hand": [VANILLA],
            "field": [{ "def": CRYSTAL_HOARDER, "lane": 3 }],
            "backrow": [SHEEPISH, { "def": SHEEPISH, "stack": true }],
            "library": LIBRARY,
        },
    }));
    if hard {
        s.state_mut().players[AI].handicap = Some(handicap);
    }
    s.state().clone()
}

/// A decision and a whole turn, no panic caught, and `reaches` finds the card played or activated.
fn plays_clean(state: &GameState, seed: &str, label: &str, reaches: impl Fn(&ActionBody) -> bool) {
    for cursor in 0..CURSORS {
        let decision = decide(state, AI, &mut AiOptions::new(create_rng(seed, cursor))).expect("the AI acts");
        assert_eq!(decision.first_sim_panic, None, "{label}, cursor {cursor}");
        assert_eq!(decision.stats.sim_panics, 0, "{label}, cursor {cursor}");
        assert!(is_legal(state, AI, &decision.action), "{label}, cursor {cursor}");

        let turn = play_ai_turn(
            state,
            AI,
            &mut AiOptions::with_budget(create_rng(seed, cursor), AI_GATE_BUDGET),
        );
        assert!(
            !turn.actions.is_empty(),
            "{label}, cursor {cursor}: the AI took no action"
        );
        assert!(
            turn.actions.iter().any(|action| reaches(&action.body)),
            "{label}, cursor {cursor}: the turn never played or activated the card: {:?}",
            turn.actions.iter().map(|action| &action.body).collect::<Vec<_>>()
        );
        for decision in &turn.decisions {
            assert_eq!(decision.first_sim_panic, None, "{label}, cursor {cursor}, turn");
            assert_eq!(decision.stats.sim_panics, 0, "{label}, cursor {cursor}, turn");
        }
    }
}

fn activates_bomb(body: &ActionBody) -> bool {
    matches!(body, ActionBody::Activate { ability: Some(ability), .. } if ability == "bomb")
}

#[test]
fn bomb_plays_and_activates_with_no_search_panic_at_easy_on_both_faces() {
    for radiant in [false, true] {
        let seed = format!("r8680-bomb-hand-{radiant}");
        let hand = json!([{ "def": BOMB, "radiant": radiant }]);
        let state = facing_hidden_cards(&seed, hand, json!([]), json!(LIBRARY), false);
        plays_clean(
            &state,
            &seed,
            &format!("Bomb in hand, radiant {radiant}"),
            activates_bomb,
        );

        let seed = format!("r8680-bomb-standing-{radiant}");
        let field = json!([{ "def": BOMB, "faceUp": true, "radiant": radiant }]);
        let state = facing_hidden_cards(&seed, json!([VANILLA]), field, json!(LIBRARY), false);
        plays_clean(
            &state,
            &seed,
            &format!("Bomb standing, radiant {radiant}"),
            activates_bomb,
        );
    }
}

#[test]
fn whisperer_of_ky_plays_with_no_search_panic_at_hard_on_both_faces() {
    let library: Vec<String> = spells(3).into_iter().chain(LIBRARY.map(String::from)).collect();
    assert!(
        library.len() > LIBRARY.len(),
        "the catalog gave no Spells to copy"
    );
    for radiant in [false, true] {
        let seed = format!("r8680-whisperer-{radiant}");
        let hand = json!([{ "def": WHISPERER, "radiant": radiant }]);
        let state = facing_hidden_cards(&seed, hand, json!([]), json!(library), true);
        let whisperer = state.players[AI].hand[0].id.clone();
        let label = format!("Whisperer of KY, radiant {radiant}");
        plays_clean(
            &state,
            &seed,
            &label,
            |body| matches!(body, ActionBody::Play { instance_id, .. } if instance_id == &whisperer),
        );
    }
}
