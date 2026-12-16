//! The Vainglorious mechanics the engine has (E2, E3) in the AI, on test-only Boss-set cards no pool deals.
//! Cast on Discard (E2, R5865010): the beam plays a discard of its own hand for the cast it sets off, and
//! (R5865502) such a card keeps its worth while Temporary or under a waiting discard. Heroic (E3, R5865020):
//! each option and Mighty are legal plays, so the search declares the option the position wants and pays for
//! Mighty when every option is worth the premium.

use jackioh_ai::*;
use jackioh_engine::heroic::{MIGHTY, heroic_modes, heroic_options};
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, ai_options, register_cards};

/// (9) Spell, Cast on Discard: `BLAST_HIT` to the enemy hero.
const BLAST: &str = "ai-test-vg-blast";
/// `BLAST` without Cast on Discard.
const DUD: &str = "ai-test-vg-dud";
/// Heroic Spell, (2) or Mighty (5): its options `STRIKE`, `MEND` and `DRAW`.
const HEROIC: &str = "ai-test-vg-heroic";
/// FvH #134 Plagiarized: Second Draft, (1): discard your hand, draw that many plus one.
const SECOND_DRAFT: &str = "felinorsvshumans-134";
const VANILLA: &str = "core-008";

const BLAST_HIT: i32 = 6;
const STRIKE: &str = "strike";
const STRIKE_HIT: i32 = 3;
const MEND: &str = "mend";
const MEND_HEAL: i32 = 8;
const DRAW: &str = "draw";
const DRAW_COUNT: i32 = 2;
const OPTIONS: [&str; 3] = [STRIKE, MEND, DRAW];
const PRICE: i32 = 2;
const MIGHTY_PRICE: i32 = 5;

const LIBRARY: &[&str] = &[
    "core-008", "core-011", "core-008", "core-011", "core-008", "core-011",
];

fn spell(id: &str, cost: Value) -> CardDef {
    let face = json!({ "keywords": [], "text": id });
    json_as(json!({
        "id": id,
        "index": id,
        "name": format!("{id} (AI test)"),
        "set": "Boss",
        "type": "Spell",
        "tags": [],
        "rarity": "Common",
        "token": false,
        "cost": cost,
        "base": face,
        "radiant": face,
    }))
}

fn hit_enemy_hero(amount: i32) -> Effect {
    effects::damage(json_as(json!({ "to": { "of": "enemyHero" }, "amount": amount })))
}

fn blast(on_discard: bool) -> Script {
    Script {
        cry: Some(hook(|_ctx| vec![hit_enemy_hero(BLAST_HIT)])),
        static_flags: on_discard.then(|| json_as(json!({ "castOnDiscard": true }))),
        ..Script::default()
    }
}

fn heroic() -> Script {
    Script {
        modes: vec![heroic_modes(&OPTIONS)],
        cry: Some(hook(|ctx| {
            heroic_options(ctx, &OPTIONS)
                .iter()
                .map(|option| match option.as_str() {
                    STRIKE => hit_enemy_hero(STRIKE_HIT),
                    MEND => effects::heal(json_as(
                        json!({ "target": { "of": "selfHero" }, "amount": MEND_HEAL }),
                    )),
                    _ => effects::draw(json_as(json!({ "count": DRAW_COUNT }))),
                })
                .collect()
        })),
        ..Script::default()
    }
}

fn install() {
    register_cards();
    let mut catalog = (*jackioh_cards::CATALOG).clone();
    for def in [
        spell(BLAST, json!(9)),
        spell(DUD, json!(9)),
        spell(HEROIC, json!({ "base": PRICE, "embiggen": MIGHTY_PRICE })),
    ] {
        catalog.insert(def.id.clone(), def);
    }
    register_catalog_as(catalog, jackioh_cards::catalog_version());
    let mut scripts = jackioh_cards::scripts_of();
    for (id, script) in [(BLAST, blast(true)), (DUD, blast(false)), (HEROIC, heroic())] {
        scripts.insert(
            id.to_string(),
            CardScripts {
                base: script.clone(),
                radiant: script,
            },
        );
    }
    register_scripts(scripts);
}

fn board(seed: &str, p1: Value, p2: Value) -> GameState {
    install();
    scenario(json!({ "seed": seed, "p1": p1, "p2": p2 }))
        .state()
        .clone()
}

fn decided(state: &GameState, seed: &str) -> Decision {
    decide(state, AI, &mut ai_options(seed, AI_BUDGET)).expect("a decision")
}

fn played(decision: &Decision) -> Option<(String, bool, Vec<String>)> {
    let ActionBody::Play {
        instance_id,
        embiggen,
        modes,
        ..
    } = &decision.action
    else {
        return None;
    };
    Some((
        instance_id.clone(),
        *embiggen == Some(true),
        modes.clone().unwrap_or_default(),
    ))
}

fn hand_id(state: &GameState, def_id: &str) -> String {
    state.players[AI]
        .hand
        .iter()
        .find(|card| card.def_id == def_id)
        .map(|card| card.id.clone())
        .expect("in hand")
}

mod r5865502_cast_on_discard {
    use super::*;

    /// One mana and a Second Draft beside a (9) Blast, the enemy hero at the Blast's hit: discarding the hand
    /// casts the Blast for free, a lethal; the same hand with a Blast that does not cast on discard has none.
    #[test]
    fn r5865502_the_ai_discards_its_hand_to_cast_a_cast_on_discard_card() {
        for (held, lethal) in [(BLAST, true), (DUD, false)] {
            let state = board(
                "ai-vg-cod-draft",
                json!({ "hand": [SECOND_DRAFT, held], "mana": 1, "library": LIBRARY }),
                json!({ "health": BLAST_HIT, "library": LIBRARY }),
            );
            let decision = decided(&state, "ai-vg-cod-draft");
            assert_eq!(
                decision.reason == DecisionReason::Lethal,
                lethal,
                "{held}: {decision:?}"
            );
            if lethal {
                assert_eq!(
                    played(&decision).map(|(id, ..)| id),
                    Some(hand_id(&state, SECOND_DRAFT))
                );
            }
        }
    }

    /// A Temporary card loses `temporary_discount` of its worth to the discard coming at the turn's end; a
    /// Cast on Discard one loses nothing, the discard casting it.
    #[test]
    fn r5865502_a_temporary_cast_on_discard_card_keeps_its_worth() {
        let eval = |state: &GameState| evaluate(state, AI, NextSwing::Enemy, &AI_EVAL);
        for (held, discounted) in [(BLAST, false), (DUD, true)] {
            let kept = board(
                "ai-vg-cod-temporary",
                json!({ "hand": [held], "library": LIBRARY }),
                json!({ "hand": [VANILLA], "library": LIBRARY }),
            );
            let mut temporary = kept.clone();
            temporary.players[AI].hand[0]
                .granted_keywords
                .push(Keyword::TEMPORARY);
            assert_eq!(eval(&temporary) < eval(&kept), discounted, "{held}");
        }
    }
}

mod heroic {
    use super::*;

    /// The enemy hero at the Strike's 3, two mana: the Strike option is the lethal.
    #[test]
    fn heroic_the_ai_declares_the_option_that_wins() {
        let state = board(
            "ai-vg-heroic-strike",
            json!({ "hand": [HEROIC], "mana": PRICE, "library": LIBRARY }),
            json!({ "health": STRIKE_HIT, "library": LIBRARY }),
        );
        let decision = decided(&state, "ai-vg-heroic-strike");
        assert_eq!(decision.reason, DecisionReason::Lethal);
        assert_eq!(
            played(&decision),
            Some((hand_id(&state, HEROIC), false, vec![STRIKE.to_string()]))
        );
    }

    /// At 4 health before an enemy board that swings for 8, two mana: the Mend option keeps the AI alive.
    #[test]
    fn heroic_the_ai_declares_the_option_that_survives() {
        let state = board(
            "ai-vg-heroic-mend",
            json!({ "health": 4, "hand": [HEROIC], "mana": PRICE, "library": LIBRARY }),
            json!({ "field": [VANILLA, VANILLA], "library": LIBRARY }),
        );
        let decision = decided(&state, "ai-vg-heroic-mend");
        assert_eq!(
            played(&decision),
            Some((hand_id(&state, HEROIC), false, vec![MEND.to_string()]))
        );
    }

    /// At 8 health before an enemy board that swings for 8, five mana and nothing else in hand, a library of
    /// (9) Spells it cannot cast this turn: Mend alone leaves three mana idle, Mighty heals as much and strikes
    /// and draws too, so it pays the premium. (With cheap Units to draw, Draw and two blockers is the better
    /// use of the mana, and the AI plays that.)
    #[test]
    fn heroic_the_ai_plays_mighty_when_its_mana_has_no_better_use() {
        let state = board(
            "ai-vg-heroic-mighty",
            json!({ "health": 8, "hand": [HEROIC], "mana": MIGHTY_PRICE, "library": [DUD, DUD, DUD, DUD, DUD, DUD] }),
            json!({ "field": [VANILLA, VANILLA], "library": LIBRARY }),
        );
        let decision = decided(&state, "ai-vg-heroic-mighty");
        assert_eq!(
            played(&decision),
            Some((hand_id(&state, HEROIC), true, vec![MIGHTY.to_string()])),
            "{decision:?}"
        );
    }

    /// Enemy hero at 3, five mana: the cheap Strike wins as surely as Mighty, so either is a lethal; the
    /// AI plays a win this turn whatever its price.
    #[test]
    fn heroic_a_win_is_played_at_either_price() {
        let state = board(
            "ai-vg-heroic-either",
            json!({ "hand": [HEROIC], "mana": MIGHTY_PRICE, "library": LIBRARY }),
            json!({ "health": STRIKE_HIT, "library": LIBRARY }),
        );
        let decision = decided(&state, "ai-vg-heroic-either");
        assert_eq!(decision.reason, DecisionReason::Lethal);
        let (id, mighty, modes) = played(&decision).expect("a play");
        assert_eq!(id, hand_id(&state, HEROIC));
        assert!(
            (!mighty && modes == [STRIKE]) || (mighty && modes == [MIGHTY]),
            "{mighty} {modes:?}"
        );
        assert!(state.players[HUMAN].hero.health == STRIKE_HIT);
    }
}
