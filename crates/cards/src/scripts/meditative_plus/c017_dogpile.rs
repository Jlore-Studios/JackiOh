//! Meditative+ #17 Dogpile (SPEC §8.9 row 17, R81, R1180005, R1180006, R381, R1178002, R386). The designer's "Pile On",
//! renamed because Classic #60 holds the name.
//! Played: damage to a declared enemy Unit or hero (R81). Hand/deck trigger on cardResolved (R1180005,
//! §10.5 step 7, R464): casts at the targeted enemy (§6.3 Cast, R70); read via param.

use jackioh_engine::effects::damage;
use jackioh_engine::prelude::*;

pub const ID: &str = "meditativeplus-017";

fn answer() -> TriggerDef {
    // The condition is read in `run`, as a `when` would be for a trigger that is no trap (R2271000).
    TriggerDef::new("dogpile", &[GameEventType::CardResolved], |ctx, event| {
        let GameEvent::CardResolved {
            answer: Some(answer), ..
        } = event
        else {
            return vec![];
        };
        if ctx.self_.as_ref().map(|card| card.id.as_str()) != Some(answer.by.as_str()) {
            return vec![];
        }
        vec![cast(json_as(json!({
            "target": { "of": "self" },
            "aimAt": option_key(&answer.at),
            "aimOnly": true,
        })))]
    })
}

fn dogpile() -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit", "hero"] }))],
        cry: Some(hook(|ctx| {
            vec![damage(json_as(json!({
                "to": { "of": "chosen" },
                "amount": param(&*ctx, "damage"),
            })))]
        })),
        static_flags: Some(StaticFlags {
            answers_targeted_spells: Some(true),
            ..StaticFlags::default()
        }),
        hand_triggers: vec![answer()],
        deck_triggers: vec![answer()],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = dogpile();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const TWINSPELL: &str = "core-079";
    const BOOK_OF_HEAL: &str = "classic-003";
    const TOKEN_MAN: &str = "core-015";
    const FILLER: &str = "core-008";
    const CLONE_MACHINE: &str = "core-033";

    fn game(seed: &str, p1: Value, p2: Value) -> Scenario {
        let mut sides = json!({
            "seed": seed,
            "p1": { "library": [FILLER, FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER] },
        });
        for (seat, extra) in [("p1", p1), ("p2", p2)] {
            if let Value::Object(entries) = extra {
                for (key, value) in entries {
                    sides[seat][key.as_str()] = value;
                }
            }
        }
        crate::scenario(sides)
    }

    fn health(s: &Scenario, player: PlayerId) -> i32 {
        s.state().players[player].hero.health
    }

    fn dogpiles_in(s: &Scenario, player: PlayerId, zone: &str) -> usize {
        s.pile(player, zone).into_iter().filter(|card| card.def_id == ID).count()
    }

    fn hits_on(s: &Scenario, target_id: &str) -> Vec<i32> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Damage {
                    target_id: hit, amount, ..
                } if hit == target_id => Some(*amount),
                _ => None,
            })
            .collect()
    }

    mod base {
        use super::*;

    #[test]
    fn r1180005_played_it_deals_2_to_a_declared_enemy_unit() {
        let mut s = game("m+017-unit", json!({ "hand": [ID] }), json!({ "field": [MENACE] }));
        let menace = s.unit(P2, 1).expect("the menace");
        s.play(ID, json!({ "targets": pick::instance(&menace) }));
        assert_eq!(s.card(&menace.id).damage, 2);
    }

    #[test]
    fn r1180005_played_it_deals_2_to_the_enemy_hero() {
        let mut s = game("m+017-hero", json!({ "hand": [ID] }), json!({}));
        s.play(ID, json!({ "targets": pick::hero(P2) }));
        assert_eq!(health(&s, P2), 28);
    }

    #[test]
    fn r1180005_from_your_hand_it_is_cast_at_the_enemy_your_spell_targeted() {
        // A card left in hand keeps the turn alive (§2.5).
        let mut s = game("m+017-hand", json!({ "hand": [TRUE_STRIKE, ID, FILLER] }), json!({}));
        let dogpile = s.card(ID).id.clone();
        s.play(TRUE_STRIKE, json!({ "targets": pick::hero(P2) }));
        assert_eq!(hits_on(&s, "hero-p2"), vec![4, 2]);
        assert_eq!(dogpiles_in(&s, P1, "hand"), 0);
        assert_eq!(dogpiles_in(&s, P1, "graveyard"), 1);
        assert!(was_played_this_turn(s.state(), P1, dogpile.as_str()));
        assert_eq!(s.state().players.p1.mana.current, MAX_MANA - 1, "the cast was free");
    }

    #[test]
    fn r1180005_an_enemy_chosen_in_a_prompt_calls_it_too() {
        let mut s = game(
            "m+017-prompt",
            json!({ "hand": [TWINSPELL, TRUE_STRIKE, ID], "field": [MENACE], "mana": 9 }),
            json!({}),
        );
        s.play(TWINSPELL, json!({}));
        s.activate(TWINSPELL, json!({}));
        let menace = s.unit(P1, 1).expect("the menace");
        s.play(TRUE_STRIKE, json!({ "targets": pick::instance(&menace) }));
        s.answer(pick::hero(P2));
        assert_eq!(hits_on(&s, "hero-p2"), vec![4, 2]);
        assert_eq!(dogpiles_in(&s, P1, "graveyard"), 1);
    }

    #[test]
    fn r1180005_from_your_deck_too() {
        let mut s = game(
            "m+017-deck",
            json!({ "hand": [TRUE_STRIKE], "library": [ID, FILLER, FILLER] }),
            json!({}),
        );
        s.play(TRUE_STRIKE, json!({ "targets": pick::hero(P2) }));
        assert_eq!(hits_on(&s, "hero-p2"), vec![4, 2]);
        assert_eq!(dogpiles_in(&s, P1, "library"), 0);
        assert_eq!(dogpiles_in(&s, P1, "graveyard"), 1);
    }

    #[test]
    fn r1180005_the_hand_answers_first_and_the_deck_answers_its_cast() {
        let mut s = game(
            "m+017-hand-first",
            json!({ "hand": [TRUE_STRIKE, ID], "library": [FILLER, ID, FILLER] }),
            json!({}),
        );
        let in_hand = s.hand(P1)[1].id.clone();
        s.play(TRUE_STRIKE, json!({ "targets": pick::hero(P2) }));
        let first_answer = s.events().iter().find_map(|event| match event {
            GameEvent::CardResolved {
                answer: Some(answer), ..
            } => Some(answer.by.clone()),
            _ => None,
        });
        assert_eq!(first_answer, Some(in_hand));
        assert_eq!(hits_on(&s, "hero-p2"), vec![4, 2, 2]);
        assert_eq!(dogpiles_in(&s, P1, "graveyard"), 2);
    }

    #[test]
    fn r1180005_one_answers_each_spell_and_a_second_answers_the_firsts_cast() {
        let mut s = game("m+017-chain", json!({ "hand": [TRUE_STRIKE, ID, ID] }), json!({}));
        let first = s.hand(P1)[1].id.clone();
        let second = s.hand(P1)[2].id.clone();
        s.play(TRUE_STRIKE, json!({ "targets": pick::hero(P2) }));
        let answered: Vec<(String, String)> = s
            .events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::CardResolved {
                    instance_id,
                    answer: Some(answer),
                    ..
                } => Some((instance_id.clone(), answer.by.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(answered.len(), 2);
        assert_eq!(answered[0].1, first);
        assert_eq!(answered[1], (first, second));
        assert_eq!(hits_on(&s, "hero-p2"), vec![4, 2, 2]);
    }

    #[test]
    fn r1180005_an_untargeted_spell_calls_nothing() {
        let mut s = game("m+017-untargeted", json!({ "hand": [SPELL, ID] }), json!({}));
        s.play(SPELL, json!({}));
        assert_eq!(dogpiles_in(&s, P1, "hand"), 1);
    }

    #[test]
    fn r1180005_a_spell_at_your_own_unit_calls_nothing() {
        let mut s = game(
            "m+017-own",
            json!({ "hand": [BOOK_OF_HEAL, ID], "field": [{ "def": MENACE, "damage": 3 }] }),
            json!({}),
        );
        let menace = s.unit(P1, 1).expect("the menace");
        s.play(BOOK_OF_HEAL, json!({ "targets": pick::instance(&menace) }));
        assert_eq!(dogpiles_in(&s, P1, "hand"), 1);
    }

    #[test]
    fn r1180005_the_opponents_spells_call_nothing() {
        let mut s = game(
            "m+017-theirs",
            json!({ "hand": [ID] }),
            json!({ "hand": [TRUE_STRIKE, FILLER] }),
        );
        s.end_turn();
        s.play(TRUE_STRIKE, json!({ "targets": pick::hero(P1) }));
        assert_eq!(dogpiles_in(&s, P1, "hand"), 1);
        assert_eq!(health(&s, P2), 30);
    }

    #[test]
    fn r1180005_a_target_gone_calls_nothing() {
        let mut s = game(
            "m+017-gone",
            json!({ "hand": [TRUE_STRIKE, ID] }),
            json!({ "field": [TOKEN_MAN] }),
        );
        let victim = s.unit(P2, 1).expect("the 1/1");
        s.play(TRUE_STRIKE, json!({ "targets": pick::instance(&victim) }));
        s.expect_in_zone(victim.id.as_str(), "graveyard");
        assert_eq!(dogpiles_in(&s, P1, "hand"), 1);
    }

    #[test]
    fn r386_damage_reads_through_param() {
        let mut s = game("m+017-param", json!({ "hand": [TRUE_STRIKE, ID] }), json!({}));
        let dogpile = s.card(ID).id.clone();
        set_param(s.card_mut(&dogpile), "damage", 3);
        s.play(TRUE_STRIKE, json!({ "targets": pick::hero(P2) }));
        assert_eq!(hits_on(&s, "hero-p2"), vec![4, 3]);
    }

    /// R1180006, fuzz seeds 934, 2632, 2995, 5204: Core #33 Unstable Clone Machine shuffles 3 copies of
    /// every answered cast into the library, so each answer mints its successor; the chain ends at its cap.
    #[test]
    fn r1180006_clone_machine_answers_end_at_the_chain_cap() {
        let mut s = game(
            "m+017-clone-machine",
            json!({ "hand": [FILLER, FILLER], "armor": 1000 }),
            json!({
                "hand": [TRUE_STRIKE, ID, FILLER],
                "library": [ID, FILLER, FILLER],
                "field": [CLONE_MACHINE],
            }),
        );
        s.end_turn();
        s.play(TRUE_STRIKE, json!({ "targets": pick::hero(P1) }));
        let cast = s
            .events()
            .iter()
            .filter(|event| matches!(event, GameEvent::CardPlayed { def_id, .. } if def_id == ID))
            .count();
        let cap = usize::try_from(jackioh_engine::config::SPELL_ANSWER_CHAIN_CAP).unwrap_or(0);
        assert_eq!(cast, cap);
        assert!(s.state().result.is_none());
        s.end_turn();
    }
    }

    mod radiant {
        use super::*;

    #[test]
    fn r1180005_radiant_answered_it_deals_4() {
        let mut s = game(
            "m+017-radiant",
            json!({ "hand": [TRUE_STRIKE, { "def": ID, "radiant": true }] }),
            json!({}),
        );
        s.play(TRUE_STRIKE, json!({ "targets": pick::hero(P2) }));
        assert_eq!(hits_on(&s, "hero-p2"), vec![4, 4]);
    }

    #[test]
    fn r1180005_radiant_answered_from_your_deck_it_deals_4() {
        let mut s = game(
            "m+017-radiant-deck",
            json!({ "hand": [TRUE_STRIKE], "library": [{ "def": ID, "radiant": true }, FILLER, FILLER] }),
            json!({}),
        );
        s.play(TRUE_STRIKE, json!({ "targets": pick::hero(P2) }));
        assert_eq!(hits_on(&s, "hero-p2"), vec![4, 4]);
        assert_eq!(dogpiles_in(&s, P1, "library"), 0);
        assert_eq!(dogpiles_in(&s, P1, "graveyard"), 1);
    }

    #[test]
    fn r1180005_radiant_played_it_deals_4() {
        let radiant = json!({ "hand": [{ "def": ID, "radiant": true }] });
        let mut s = game("m+017-radiant-played", radiant, json!({}));
        s.play(ID, json!({ "targets": pick::hero(P2) }));
        assert_eq!(health(&s, P2), 26);
    }

    #[test]
    fn r1180005_radiant_played_it_deals_4_to_a_declared_enemy_unit() {
        let mut s = game(
            "m+017-radiant-unit",
            json!({ "hand": [{ "def": ID, "radiant": true }] }),
            json!({ "field": [MENACE] }),
        );
        let menace = s.unit(P2, 1).expect("the menace");
        s.play(ID, json!({ "targets": pick::instance(&menace) }));
        assert_eq!(s.card(&menace.id).damage, 4);
    }
    }
}
