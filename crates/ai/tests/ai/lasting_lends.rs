//! R9091000: rest-of-game effects counted on the Units still in the seat's hand (`lent_hand_worth`), and
//! infinite luck (`AI_INFINITE_LUCK_POINTS`).

use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, close, register_cards};

const MANDATE: &str = "felinorsvshumans-004";
const CRUSADER: &str = "felinorsvshumans-073";
const PLATEBREAKER: &str = "felinorsvshumans-095";
const LAND: &str = "stinkyscape-137-1";
const LAST_LAP: &str = "infiniteassault-220";
const DEVIL: &str = "vainglorious-190";
/// A (1) 4/4 Human with no text.
const HUMAN_UNIT: &str = "core-008";
/// A (2) 5/6, Dormant for 1 turn.
const DORMANT: &str = "infiniteassault-199";
const SMALL: &str = "stand-in (1) 2/3";
const LARGE: &str = "stand-in (6) 9/9";
const TRAMPLER: &str = "stand-in (1) 2/3 Trample";
const SPELL: &str = "stand-in (0) Spell";
const LIB: &str = "stand-in (3) 3/3";
const CURSORS: u32 = 4;

const UNREAD: EvalWeights = EvalWeights {
    lasting_player_mods_read: false,
    ..AI_EVAL
};

fn scene(p1: Value, p2_hand: &[&str]) -> Scenario {
    register_cards();
    let mut p1 = p1;
    p1["library"] = json!([LIB, LIB, LIB, LIB]);
    let mut s = scenario(json!({
        "seed": "ai-lasting-lends",
        "active": "p1",
        "turn": 7,
        "p1": p1,
        "p2": { "hand": p2_hand, "library": [LIB, LIB, LIB, LIB] },
    }));
    for player in PLAYER_IDS {
        s.state_mut().players[player].auto_end_turn = Some(false);
    }
    s
}

/// The AI's turn with `cards` played, one after the other, and `rest` left in hand.
fn after(cards: &[Value], rest: &[Value]) -> Scenario {
    let hand: Vec<Value> = cards.iter().chain(rest).cloned().collect();
    let mut s = scene(json!({ "hand": hand, "mana": 10 }), &[LIB]);
    for _ in cards {
        let first = s.hand(AI)[0].id.clone();
        s.play(first.as_str(), json!({}));
    }
    s
}

fn radiant(def: &str) -> Value {
    json!({ "def": def, "radiant": true })
}

fn read_adds(state: &GameState, seat: PlayerId) -> f64 {
    let score = |weights| evaluate(state, seat, NextSwing::Enemy, weights);
    score(&AI_EVAL) - score(&UNREAD)
}

fn body(attack: i32, health: i32) -> f64 {
    AI_EVAL.attack * f64::from(attack) + AI_EVAL.health * f64::from(health)
}

/// What a hand Unit going from the first stats to the second counts.
fn gain(from: (i32, i32), to: (i32, i32)) -> f64 {
    AI_EVAL.radiant_face_share * (body(to.0, to.1) - body(from.0, from.1))
}

fn hand_mut<'a>(s: &'a mut Scenario, def: &str) -> &'a mut CardInstance {
    s.state_mut().players[AI]
        .hand
        .iter_mut()
        .find(|card| card.def_id == def)
        .expect("in hand")
}

#[test]
fn r9091000_a_side_with_none_of_these_modifiers_scores_the_same_to_the_bit() {
    for hand in [json!([SMALL, SMALL, HUMAN_UNIT]), json!([LARGE, DORMANT, SPELL])] {
        let s = scene(
            json!({ "hand": hand, "field": [LIB], "mana": 5 }),
            &[SMALL, LARGE],
        );
        for seat in PLAYER_IDS {
            let score = |weights| evaluate(s.state(), seat, NextSwing::Enemy, weights).to_bits();
            assert_eq!(score(&AI_EVAL), score(&UNREAD), "{seat}");
        }
    }
}

#[test]
fn r9091000_the_mandate_counts_what_it_sets_each_unit_in_hand_to() {
    let small = [json!(SMALL), json!(SMALL), json!(SPELL)];
    let base = after(&[json!(MANDATE)], &small);
    close(read_adds(base.state(), AI), 2.0 * gain((2, 3), (4, 4)));
    let shining = after(&[radiant(MANDATE)], &small);
    close(read_adds(shining.state(), AI), 2.0 * gain((2, 3), (8, 8)));

    let large = after(&[json!(MANDATE)], &[json!(LARGE)]);
    let against = read_adds(large.state(), AI);
    close(against, gain((9, 9), (4, 4)));
    assert!(against < 0.0);

    // The last one made has the last word.
    let two = after(&[radiant(MANDATE), json!(MANDATE)], &[json!(SMALL)]);
    close(read_adds(two.state(), AI), gain((2, 3), (4, 4)));

    // A tuned Mandate, over a Unit whose own buff the set takes away.
    let mut tuned = scene(json!({ "hand": [MANDATE, SMALL], "mana": 10 }), &[LIB]);
    set_param(hand_mut(&mut tuned, MANDATE), "stats", 5);
    hand_mut(&mut tuned, SMALL).buffs.attack = 7;
    tuned.play(MANDATE, json!({}));
    close(read_adds(tuned.state(), AI), gain((9, 3), (5, 5)));
}

/// The reading counts a gain exactly where the engine changes the Unit that lands.
#[test]
fn r9091000_the_hand_reading_matches_what_the_engine_does_on_landing() {
    let immune = "stand-in (1) 2/3 Immune to Spells";
    let indestructible = "stand-in (1) 2/3 Indestructible";
    // The Unit, whether it is made Vanilla, and whether the Mandate and the Doctrine each reach it.
    let cases = [
        (SMALL, false, true, true),
        (SMALL, true, true, false),
        (immune, false, false, false),
        (indestructible, false, false, false),
        (DORMANT, false, false, true),
    ];
    for (def, vanilla, set, lent) in cases {
        for (maker, reached) in [(MANDATE, set), (LAND, lent)] {
            let what = format!("{def}, vanilla {vanilla}, {maker}");
            let mut s = after(&[json!(maker)], &[json!(def)]);
            hand_mut(&mut s, def).vanilla = vanilla;
            let read = read_adds(s.state(), AI);
            let id = hand_mut(&mut s, def).id.clone();
            let before = stats_with_buffs(s.state(), &s.hand(AI)[0]);
            s.play(id.as_str(), json!({}));
            if def == DORMANT {
                assert!(s.card_mut(id.as_str()).slumber.is_some(), "{what}: lands Dormant");
                s.end_turn().end_turn();
                assert!(s.card_mut(id.as_str()).slumber.is_none(), "{what}: awake");
            }
            let view = s.stats(id.as_str());
            let changed = (view.attack, view.max_health) != (before.attack, before.max_health)
                || has_keyword(&view.keywords, KeywordKind::Trample);
            assert_eq!(changed, reached, "{what}: what the engine did");
            assert_eq!(read != 0.0, reached, "{what}: what the reading counts, {read}");
        }
    }
}

#[test]
fn r9091000_the_crusader_counts_the_humans_in_hand_and_no_other_unit() {
    for (card, more) in [(json!(CRUSADER), 2), (radiant(CRUSADER), 4)] {
        let mut s = after(&[card], &[json!(SPELL)]);
        close(read_adds(s.state(), AI), 0.0);
        let add = |s: &mut Scenario, def: &str, tags: Option<Vec<Tag>>| {
            let state = s.state_mut();
            let mut card = new_instance(state, def, AI, Zone::Hand { player: AI });
            card.granted_tags = tags;
            state.players[AI].hand.push(card);
        };
        add(&mut s, SMALL, None);
        close(read_adds(s.state(), AI), 0.0);
        add(&mut s, HUMAN_UNIT, None);
        let one = gain((4, 4), (4 + more, 4 + more));
        close(read_adds(s.state(), AI), one);
        add(&mut s, SMALL, Some(vec![Tag::Human]));
        close(read_adds(s.state(), AI), one + gain((2, 3), (2 + more, 3 + more)));
    }
}

#[test]
fn r9091000_a_doctrine_and_platebreaker_count_the_keyword_once() {
    let share = AI_EVAL.radiant_face_share;
    let hand = [json!(SMALL), json!(TRAMPLER), json!(SPELL)];
    for cards in [vec![json!(LAND)], vec![json!(LAND), json!(LAND)]] {
        let s = after(&cards, &hand);
        close(read_adds(s.state(), AI), share * AI_EVAL.keyword.trample);
    }
    let s = after(&[radiant(PLATEBREAKER)], &hand);
    close(read_adds(s.state(), AI), 2.0 * share * AI_EVAL.keyword.pierce);
    // Charge this turn is no rest-of-game lend.
    let s = after(&[json!(LAST_LAP)], &hand);
    close(read_adds(s.state(), AI), 0.0);
}

#[test]
fn r9091000_infinite_luck_is_worth_its_lucky_points_on_either_side() {
    let mut s = scene(json!({ "hand": [SMALL], "mana": 5 }), &[SMALL]);
    let worth = AI_INFINITE_LUCK_POINTS * AI_EVAL.keyword.lucky;
    s.state_mut().players[AI].mods.push(PlayerModifier {
        id: "luck".to_string(),
        expiry: ModifierExpiry::Never,
        kind: ModifierKind::InfiniteLuck,
    });
    close(read_adds(s.state(), AI), worth);
    close(read_adds(s.state(), HUMAN), -worth);
    let greedy = |state: &GameState| evaluate(state, AI, NextSwing::Enemy, &GREEDY_EVAL).to_bits();
    let lucky = greedy(s.state());
    s.state_mut().players[AI].mods.clear();
    assert_eq!(lucky, greedy(s.state()), "the greedy baseline reads none");
}

#[test]
fn r9091000_midas_touch_and_an_unknown_card_add_nothing() {
    let mut s = scene(json!({ "hand": [DEVIL, SMALL], "mana": 5 }), &[LIB]);
    s.play(DEVIL, json!({ "modes": ["Midas's Touch"] }));
    let watches = |s: &Scenario| {
        let mods = &s.state().players[AI].mods;
        mods.iter()
            .filter(|held| matches!(held.kind, ModifierKind::SummonWatch { .. }))
            .count()
    };
    assert_eq!(watches(&s), 1);
    close(read_adds(s.state(), AI), 0.0);

    // With the dead Tradable reading off, which asks the placeholder's cost.
    let adds = |state: &GameState| {
        let score = |lasting_player_mods_read| {
            let weights = EvalWeights {
                lasting_player_mods_read,
                dead_tradable_discount: 0.0,
                ..AI_EVAL
            };
            evaluate(state, AI, NextSwing::Enemy, &weights)
        };
        score(true) - score(false)
    };
    let mut s = after(&[json!(MANDATE), json!(LAND)], &[json!(SMALL), json!(SMALL)]);
    let both = adds(s.state());
    assert!(both > 0.0);
    s.state_mut().players[AI].hand[0].def_id = HIDDEN_DEF_ID.to_string();
    close(adds(s.state()), both / 2.0);
}

#[test]
fn r9091000_the_enemys_hidden_hand_changes_no_score() {
    let mut s = scene(json!({ "hand": [SMALL], "mana": 5 }), &[SMALL, HUMAN_UNIT]);
    let lends = after(&[json!(CRUSADER), json!(MANDATE)], &[]).state().players[AI]
        .mods
        .clone();
    assert_eq!(lends.len(), 2);
    s.state_mut().players[HUMAN].mods = lends;
    let score = |s: &Scenario| evaluate(s.state(), AI, NextSwing::Enemy, &AI_EVAL).to_bits();
    let before = score(&s);
    for def in [LARGE, SPELL, CRUSADER] {
        for card in &mut s.state_mut().players[HUMAN].hand {
            card.def_id = def.to_string();
        }
        assert_eq!(score(&s), before, "{def}");
    }
    close(read_adds(s.state(), AI), 0.0);
}

/// The first card each cursor's decision plays.
fn first_plays(state: &GameState) -> Vec<Option<String>> {
    (0..CURSORS)
        .map(|cursor| {
            let mut options = AiOptions::new(create_rng("ai-lasting-lends", cursor));
            let decision = decide(state, AI, &mut options).expect("the AI acts");
            let ActionBody::Play { instance_id, .. } = &decision.action else {
                return None;
            };
            let hand = &state.players[AI].hand;
            hand.iter()
                .find(|card| card.id == *instance_id)
                .map(|card| card.def_id.clone())
        })
        .collect()
}

#[test]
fn r9091000_hard_plays_the_mandate_with_small_units_in_hand_and_not_with_large_ones() {
    const RIVAL: &str = "stand-in (4) 4/5";
    const DEAR_SMALL: &str = "stand-in (5) 1/1";
    for (held, plays) in [(DEAR_SMALL, MANDATE), (LARGE, RIVAL)] {
        let s = scene(
            json!({ "hand": [MANDATE, RIVAL, held, held, held, held], "mana": 4 }),
            &[LIB, LIB, LIB],
        );
        assert_eq!(
            first_plays(s.state()),
            vec![Some(plays.to_string()); CURSORS as usize],
            "{held} in hand"
        );
    }
}
