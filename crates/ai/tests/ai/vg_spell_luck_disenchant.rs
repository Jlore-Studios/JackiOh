//! #7998, wave 1 slice VG-U's Spell Damage, luck and Disenchant in the AI: a side's rest-of-game Spell Damage
//! (VG #104 Spell Casting Initiate, R7998002), Lucky (VG #105 High Rolling Initiate, R7998003) and own
//! Disenchant watch (VG #133 Disenchant Button, R7998004) are worth what `lasting_mods_worth` prices, a
//! "this turn" Spell Damage (Meditative+ #11) nothing; Hard spends VG #202 Paper Weights' plain Activate
//! unlisted (R7998001).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, register_cards};

const SPELL_CASTER: &str = "vainglorious-104";
const HIGH_ROLLER: &str = "vainglorious-105";
const DISENCHANT_BUTTON: &str = "vainglorious-133";
const PAPER_WEIGHTS: &str = "vainglorious-202";
/// Meditative+ #11 Living Mana Potion: Activate, Spell Damage +N this turn.
const MANA_POTION: &str = "meditativeplus-011";
const VANILLA: &str = "core-008";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA];

/// `AI_EVAL` with the rest-of-game player modifiers unread, as before #7998.
const UNREAD: EvalWeights = EvalWeights {
    lasting_player_mods_read: false,
    ..AI_EVAL
};

/// p1 (the AI) on its turn with `p1`'s zones and `mana`, p2 idle; no turn ends by itself.
fn scene(seed: &str, p1: Value) -> Scenario {
    register_cards();
    let mut p1 = p1;
    p1["library"] = json!(LIBRARY);
    let mut s = scenario(json!({
        "seed": seed,
        "active": "p1",
        "turn": 7,
        "p1": p1,
        "p2": { "hand": [VANILLA], "library": LIBRARY },
    }));
    for player in [PlayerId::P1, PlayerId::P2] {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// What the read adds to `seat`'s evaluation of `state`.
fn read_adds(state: &GameState, seat: PlayerId) -> f64 {
    evaluate(state, seat, NextSwing::Enemy, &AI_EVAL) - evaluate(state, seat, NextSwing::Enemy, &UNREAD)
}

fn close(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() < 1e-9, "{what}: {got}, want {want}");
}

/// The state after p1 plays `def_id` (its face `radiant`) from its hand with 10 mana.
fn played(seed: &str, def_id: &str, radiant: bool) -> GameState {
    let mut s = scene(
        seed,
        json!({ "hand": [{ "def": def_id, "radiant": radiant }, VANILLA], "mana": 10 }),
    );
    s.play(def_id, json!({}));
    s.state().clone()
}

/// Whether the AI's decided line on `state` holds an action `matches` accepts.
fn line_has(state: &GameState, seed: &str, matches: impl Fn(&ActionBody) -> bool) -> bool {
    decide(state, AI, &mut AiOptions::new(create_rng(seed, 0)))
        .expect("the AI acts")
        .line
        .iter()
        .any(matches)
}

fn hand_id(state: &GameState, def_id: &str) -> String {
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .expect("in hand")
}

mod r7998001_paper_weights_activate_is_spent_unlisted {
    use super::*;

    #[test]
    fn r7998001_hard_uses_paper_weights_activate_the_turn_it_stands() {
        assert!(!AI_SEARCH.activation_line_def_ids.contains(&PAPER_WEIGHTS));
        for radiant in [false, true] {
            let seed = "r7998001-paper-weights";
            let s = scene(
                seed,
                json!({
                    "hand": [VANILLA],
                    "backrow": [{ "def": PAPER_WEIGHTS, "radiant": radiant, "faceUp": true }],
                    "mana": 6,
                }),
            );
            let state = s.state();
            let weights = state.players[AI]
                .backrow
                .iter()
                .flatten()
                .find(|card| card.def_id == PAPER_WEIGHTS)
                .map(|card| card.id.clone())
                .expect("Paper Weights stands");
            assert!(
                line_has(
                    state,
                    seed,
                    |action| matches!(action, ActionBody::Activate { instance_id, .. } if *instance_id == weights)
                ),
                "a free luck-based card, radiant {radiant}"
            );
        }
    }
}

mod r7998002_a_rest_of_game_spell_damage_is_priced {
    use super::*;

    #[test]
    fn r7998002_a_permanent_player_spell_damage_is_worth_its_points_a_this_turn_one_nothing() {
        for (radiant, points) in [(false, 2.0), (true, 3.0)] {
            let state = played("r7998002-caster", SPELL_CASTER, radiant);
            close(
                read_adds(&state, AI),
                points * AI_EVAL.spell_damage,
                "the Initiate's Cry, the AI's own",
            );
            close(
                read_adds(&state, HUMAN),
                -points * AI_EVAL.spell_damage,
                "the Initiate's Cry, the opponent's",
            );
        }
        // Meditative+ #11's Spell Damage lasts this turn only: spent by the reply, it adds nothing.
        let mut s = scene(
            "r7998002-potion",
            json!({ "field": [MANA_POTION], "hand": [VANILLA], "mana": 10 }),
        );
        s.activate(MANA_POTION, json!({}));
        assert!(
            jackioh_engine::damage::spell_damage_of(s.state(), AI) > 0,
            "the Potion's Spell Damage is live"
        );
        close(read_adds(s.state(), AI), 0.0, "a this-turn Spell Damage");
    }

    #[test]
    fn r7998002_the_greedy_baseline_reads_none() {
        const { assert!(AI_EVAL.lasting_player_mods_read) };
        const { assert!(!GREEDY_EVAL.lasting_player_mods_read) };
    }

    #[test]
    fn r7998002_hard_plays_spell_casting_initiate_on_an_open_turn() {
        let seed = "r7998002-hard-caster";
        let s = scene(seed, json!({ "hand": [SPELL_CASTER], "mana": 3 }));
        let caster = hand_id(s.state(), SPELL_CASTER);
        assert!(line_has(
            s.state(),
            seed,
            |action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == caster)
        ));
    }
}

mod r7998003_a_rest_of_game_lucky_is_priced {
    use super::*;

    #[test]
    fn r7998003_a_player_lucky_is_worth_its_points() {
        for (radiant, points) in [(false, 2.0), (true, 3.0)] {
            let state = played("r7998003-roller", HIGH_ROLLER, radiant);
            close(
                read_adds(&state, AI),
                points * AI_EVAL.keyword.lucky,
                "the Initiate's Cry, the AI's own",
            );
            close(
                read_adds(&state, HUMAN),
                -points * AI_EVAL.keyword.lucky,
                "the Initiate's Cry, the opponent's",
            );
        }
    }

    #[test]
    fn r7998003_hard_plays_high_rolling_initiate_on_an_open_turn() {
        let seed = "r7998003-hard-roller";
        let s = scene(seed, json!({ "hand": [HIGH_ROLLER], "mana": 3 }));
        let roller = hand_id(s.state(), HIGH_ROLLER);
        assert!(line_has(
            s.state(),
            seed,
            |action| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == roller)
        ));
    }
}

mod r7998004_an_own_disenchant_watch_is_priced {
    use super::*;

    #[test]
    fn r7998004_disenchant_buttons_watch_is_worth_its_credits() {
        // The mean of its Credits by rarity: 5, 10, 15, 20 and 25 (Radiant twice that), its catalog params.
        for (radiant, mean) in [(false, 15.0), (true, 30.0)] {
            let state = played("r7998004-button", DISENCHANT_BUTTON, radiant);
            close(
                read_adds(&state, AI),
                AI_EVAL.market_credit * mean * AI_DISENCHANT_WATCH_DISENCHANTS,
                "the AI's own watch",
            );
            // The opponent's Credits are not the seat's to spend (R1853002): its watch prices nothing.
            close(read_adds(&state, HUMAN), 0.0, "the opponent's watch");
        }
    }

    /// R7998004 prices the watch, not the cast: the cast's evaluate change rises by the watch's worth and
    /// no more, and stays below 0, since one Disenchant's Credits are worth less than a 1-mana card in hand.
    #[test]
    fn r7998004_casting_the_button_gains_its_watch_and_still_scores_below_holding_it() {
        for (radiant, mean) in [(false, 15.0), (true, 30.0)] {
            let seed = "r7998004-button-cast";
            let held = scene(
                seed,
                json!({ "hand": [{ "def": DISENCHANT_BUTTON, "radiant": radiant }, VANILLA], "mana": 10 }),
            );
            let cast = played(seed, DISENCHANT_BUTTON, radiant);
            let change = |w: &EvalWeights| {
                evaluate(&cast, AI, NextSwing::Enemy, w) - evaluate(held.state(), AI, NextSwing::Enemy, w)
            };
            let watch = AI_EVAL.market_credit * mean * AI_DISENCHANT_WATCH_DISENCHANTS;
            close(
                change(&AI_EVAL) - change(&UNREAD),
                watch,
                "the cast's change, read less unread",
            );
            assert!(change(&AI_EVAL) < 0.0, "the cast's change: {}", change(&AI_EVAL));
        }
    }
}
