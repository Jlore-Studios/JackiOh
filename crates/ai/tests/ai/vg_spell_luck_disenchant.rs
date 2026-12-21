//! #7998: VG-U's rest-of-game Spell Damage, Lucky and own Disenchant watch priced (R7998002 to R7998004);
//! VG #170, #200, #201 and #202's Activates spent unlisted (R7998001); Hard casting VG #133 when its
//! Disenchants' Credits buy at the Marketplace, and holding it otherwise (R7998004, #8507).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, register_cards};

const SPELL_CASTER: &str = "vainglorious-104";
const HIGH_ROLLER: &str = "vainglorious-105";
const DISENCHANT_BUTTON: &str = "vainglorious-133";
const GACHAHOLICS: &str = "vainglorious-170";
const PURSUIT: &str = "vainglorious-200";
const LEARNING_TO_SPELL: &str = "vainglorious-201";
const PAPER_WEIGHTS: &str = "vainglorious-202";
/// Meditative+ #11: Spell Damage this turn.
const MANA_POTION: &str = "meditativeplus-011";
const VANILLA: &str = "core-008";
/// A Legendary (Cost 4): its Disenchant pays the Button's most-but-one Credits.
const LEGENDARY: &str = "core-052";
const LIBRARY: &[&str] = &[VANILLA, VANILLA, VANILLA, VANILLA, VANILLA, VANILLA];

const UNREAD: EvalWeights = EvalWeights {
    lasting_player_mods_read: false,
    ..AI_EVAL
};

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

fn read_adds(state: &GameState, seat: PlayerId) -> f64 {
    evaluate(state, seat, NextSwing::Enemy, &AI_EVAL) - evaluate(state, seat, NextSwing::Enemy, &UNREAD)
}

fn close(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() < 1e-9, "{what}: {got}, want {want}");
}

fn played(seed: &str, def_id: &str, radiant: bool) -> GameState {
    let mut s = scene(
        seed,
        json!({ "hand": [{ "def": def_id, "radiant": radiant }, VANILLA], "mana": 10 }),
    );
    s.play(def_id, json!({}));
    s.state().clone()
}

fn line_has(state: &GameState, seed: &str, matches: impl Fn(&ActionBody) -> bool) -> bool {
    decide(state, AI, &mut AiOptions::new(create_rng(seed, 0)))
        .expect("the AI acts")
        .line
        .iter()
        .any(matches)
}

fn line_of(state: &GameState, seed: &str) -> Vec<ActionBody> {
    decide(state, AI, &mut AiOptions::new(create_rng(seed, 0)))
        .expect("the AI acts")
        .line
}

/// Where in `line` the first action `matches`, if any.
fn step(line: &[ActionBody], matches: impl Fn(&ActionBody) -> bool) -> Option<usize> {
    line.iter().position(matches)
}

fn is_activate_of(action: &ActionBody, id: &str) -> bool {
    matches!(action, ActionBody::Activate { instance_id, .. } if instance_id == id)
}

fn standing_id(state: &GameState, def_id: &str) -> String {
    state.players[AI]
        .backrow
        .iter()
        .flatten()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .expect("it stands")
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

/// #8507: the waiver reasons' "Hard plays it", scene by scene.
mod r7998001_the_waived_field_spells_are_played_and_activated {
    use super::*;

    /// Hard plays the Field Spell from hand and uses its Activate later in the same line, then uses the
    /// Activate of one already standing.
    fn played_and_activated(def_id: &str, seed: &str) {
        assert!(!AI_SEARCH.activation_line_def_ids.contains(&def_id));
        for radiant in [false, true] {
            let s = scene(
                seed,
                json!({ "hand": [{ "def": def_id, "radiant": radiant }, VANILLA], "mana": 6 }),
            );
            let id = hand_id(s.state(), def_id);
            let line = line_of(s.state(), seed);
            let play = step(&line, |action| is_play_of(action, &id));
            let activate = step(&line, |action| is_activate_of(action, &id));
            assert!(
                play.is_some() && activate > play,
                "{def_id} in hand, radiant {radiant}: {line:?}"
            );
            let s = scene(
                seed,
                json!({
                    "hand": [VANILLA],
                    "backrow": [{ "def": def_id, "radiant": radiant, "faceUp": true }],
                    "mana": 6,
                }),
            );
            let id = standing_id(s.state(), def_id);
            assert!(
                line_has(s.state(), seed, |action| is_activate_of(action, &id)),
                "{def_id} standing, radiant {radiant}"
            );
        }
    }

    #[test]
    fn r7998001_hard_plays_gachaholics_anonymous_and_uses_its_activate() {
        played_and_activated(GACHAHOLICS, "r7998001-gachaholics");
    }

    #[test]
    fn r7998001_hard_plays_learning_to_spell_and_uses_its_activate() {
        played_and_activated(LEARNING_TO_SPELL, "r7998001-learning-to-spell");
    }

    #[test]
    fn r7998001_hard_plays_in_pursuit_of_arcane_dust() {
        assert!(!AI_SEARCH.activation_line_def_ids.contains(&PURSUIT));
        let seed = "r7998001-pursuit";
        for radiant in [false, true] {
            for mana in [2, 6] {
                let s = scene(
                    seed,
                    json!({ "hand": [{ "def": PURSUIT, "radiant": radiant }, VANILLA], "mana": mana }),
                );
                let id = hand_id(s.state(), PURSUIT);
                assert!(
                    line_has(s.state(), seed, |action| is_play_of(action, &id)),
                    "radiant {radiant}, mana {mana}"
                );
            }
        }
    }

    /// R8566014: In Pursuit of Arcane Dust's Disenchants a turn.
    const DUSTS_A_TURN: usize = 5;

    /// The quest done (12 Disenchants, Radiant 8) through the leftmost card's Disenchant, five a turn, Hard
    /// uses the reward's Activate.
    #[test]
    fn r7998001_hard_uses_in_pursuit_of_arcane_dusts_reward() {
        assert!(!AI_SEARCH.activation_line_def_ids.contains(&PURSUIT));
        let seed = "r7998001-pursuit-reward";
        for (radiant, disenchants) in [(false, 12), (true, 8)] {
            let hand = vec![VANILLA; disenchants];
            let mut s = scene(
                seed,
                json!({
                    "hand": hand,
                    "backrow": [{ "def": PURSUIT, "radiant": radiant, "faceUp": true }],
                    "mana": 6,
                }),
            );
            // R8566014: at most `DUSTS_A_TURN` of its Disenchants a turn, so the quest runs over turns.
            for done in 0..disenchants {
                if done > 0 && done % DUSTS_A_TURN == 0 {
                    s.end_turn();
                    s.end_turn();
                }
                let leftmost = s.state().players[AI].hand[0].id.clone();
                s.disenchant(leftmost.as_str());
            }
            let id = standing_id(s.state(), PURSUIT);
            assert!(
                !s.activations_of(id.as_str()).is_empty(),
                "the reward's Activate, radiant {radiant}"
            );
            // The Rush Tokens its Unit Disenchants summoned go, so no swing stands in for the Activate.
            let mut state = s.state().clone();
            for zone in &mut state.players[AI].units {
                *zone = None;
            }
            assert!(
                line_has(&state, seed, |action| is_activate_of(action, &id)),
                "radiant {radiant}: {:?}",
                line_of(&state, seed)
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
        // Credits 5 to 25 by rarity (Radiant twice that).
        for (radiant, mean) in [(false, 15.0), (true, 30.0)] {
            let state = played("r7998004-button", DISENCHANT_BUTTON, radiant);
            close(
                read_adds(&state, AI),
                AI_EVAL.market_credit * mean * AI_DISENCHANT_WATCH_DISENCHANTS,
                "the AI's own watch",
            );
            close(read_adds(&state, HUMAN), 0.0, "the opponent's watch");
        }
    }

    /// The cast gains the watch's worth and no more.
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

    /// The Button pays through the Credits its Disenchants buy with at the Marketplace, which the
    /// simulation spends: three Legendaries in hand, the Button cast and then a Disenchant.
    #[test]
    fn r7998004_hard_casts_the_button_when_its_disenchants_buy_at_the_marketplace() {
        let seed = "r7998004-button-market";
        for (radiant, mana) in [(false, 2), (true, 1)] {
            let s = scene(
                seed,
                json!({
                    "hand": [{ "def": DISENCHANT_BUTTON, "radiant": radiant }, LEGENDARY, LEGENDARY, LEGENDARY],
                    "mana": mana,
                }),
            );
            let button = hand_id(s.state(), DISENCHANT_BUTTON);
            let line = line_of(s.state(), seed);
            let cast = step(&line, |action| is_play_of(action, &button));
            let disenchant = step(&line, |action| matches!(action, ActionBody::Disenchant { .. }));
            assert!(
                cast.is_some() && disenchant > cast,
                "radiant {radiant}, mana {mana}: {line:?}"
            );
        }
    }

    /// With nothing its Credits buy, the cast alone scores below holding the Button (the test above it),
    /// and Hard holds it.
    #[test]
    fn r7998004_hard_holds_the_button_with_nothing_its_credits_buy() {
        let seed = "r7998004-button-held";
        for radiant in [false, true] {
            let s = scene(
                seed,
                json!({ "hand": [{ "def": DISENCHANT_BUTTON, "radiant": radiant }, VANILLA], "mana": 10 }),
            );
            let button = hand_id(s.state(), DISENCHANT_BUTTON);
            assert!(s.can_play(button.as_str()), "the Button is playable");
            assert!(
                !line_has(s.state(), seed, |action| is_play_of(action, &button)),
                "radiant {radiant}"
            );
        }
    }
}
