//! M #3 Jlockwork Machine (SPEC §8.8 row 3, §10.5 step 4, §6.3, R70, R117, R386, R2179002).
//! A trigger on `cardPlayed` by the opponent (a cast is a play, R70; a cast on draw none, R2179002; a
//! countered card never played, §6.3), exiling the top cards of its controller's library as C+ #12.6
//! Frozen Wastes does. A short or empty deck exiles what it has and causes no fatigue. It answers at
//! step 4, before the played card resolves. Rush is catalog data: both faces share the script.

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-003";

fn after_opponent_plays() -> TriggerDef {
    TriggerDef::new("jlockwork-machine-exile", &[GameEventType::CardPlayed], |ctx, event| {
        let GameEvent::CardPlayed { player, .. } = event else {
            return vec![];
        };
        if *player == ctx.controller {
            return vec![];
        }
        let me = ctx.controller;
        let count = param(&*ctx, "exiles").max(0) as usize;
        vec![for_each_card(ForEachCardArgs {
            cards: Arc::new(move |at: &mut EffectContext<'_>| {
                zone_cards(at.state, me, OffFieldZone::Library)
                    .into_iter()
                    .take(count)
                    .map(|card| card.id)
                    .collect()
            }),
            each: Arc::new(|instance_id: &str| {
                exile(json_as(json!({ "target": { "of": "instance", "instanceId": instance_id } })))
            }),
        })]
    })
}

fn jlockwork_machine() -> Script {
    Script {
        triggers: vec![after_opponent_plays()],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: jlockwork_machine(),
        radiant: jlockwork_machine(),
    }
}

// Every game keeps a spare #10 Rapid Replenish in the acting side's hand and cards in both libraries,
// so no turn ends by itself (R82).
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::ids;
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const VANILLA: &str = "core-008";
    const STOCKPILE: &str = "core-005";
    const HINDER: &str = "core-021";
    const FILLER: &str = "core-010";
    const COUNTERSPELL: &str = "classic-017";
    /// Five different cards, so the top three can be told apart from the rest.
    const DECK: [&str; 5] = ["core-008", "core-061", "core-004", "core-013", "core-019"];

    fn board(radiant: bool, deck: usize) -> Scenario {
        crate::scenario(json!({
            "active": "p2",
            "p1": {
                "field": [{ "def": ID, "radiant": radiant }],
                "hand": [FILLER],
                "library": DECK[..deck].to_vec(),
            },
            "p2": { "hand": [STOCKPILE, STOCKPILE, FILLER], "library": [VANILLA, VANILLA, VANILLA], "mana": 4 },
        }))
    }

    fn position(s: &Scenario, matches: impl Fn(&GameEvent) -> bool) -> usize {
        match s.last_events().iter().position(matches) {
            Some(at) => at,
            None => panic!("the last step holds no such event: {:?}", s.last_events()),
        }
    }

    fn exiled_events(s: &Scenario, owner: PlayerId) -> usize {
        s.events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Exiled { owner: who, .. } if *who == owner))
            .count()
    }

    mod base {
        use super::*;

        #[test]
        fn each_opponent_play_exiles_the_top_3_of_your_deck() {
            let mut s = board(false, 5);
            let deck = ids(&s.pile(P1, "library"));
            s.play(STOCKPILE, json!({}));
            assert_eq!(ids(&s.pile(P1, "exile")).len(), 3);
            assert_eq!(ids(&s.pile(P1, "exile")), deck[..3].to_vec());
            assert_eq!(ids(&s.pile(P1, "library")), deck[3..].to_vec());
            assert!(s.pile(P2, "exile").is_empty());
            s.play(STOCKPILE, json!({}));
            assert_eq!(ids(&s.pile(P1, "exile")).len(), 5);
            assert!(s.pile(P1, "library").is_empty());
        }

        #[test]
        fn r2179002_an_opponents_cast_on_draw_is_no_play_and_exiles_nothing() {
            // Hinder is on top of p2's deck: p1 ends its turn, p2 draws it and it is cast on the draw.
            let mut s = crate::scenario(json!({
                "p1": { "field": [ID], "hand": [FILLER], "library": DECK.to_vec() },
                "p2": { "hand": [FILLER], "library": [HINDER, VANILLA, VANILLA] },
            }));
            s.end_turn();
            assert!(s.events().iter().any(|event| matches!(event, GameEvent::CardPlayed { def_id, .. } if def_id == HINDER)));
            assert_eq!(exiled_events(&s, P1), 0);
            assert!(s.pile(P1, "exile").is_empty());
        }

        #[test]
        fn a_face_down_trap_the_opponent_sets_counts() {
            let mut s = crate::scenario(json!({
                "active": "p2",
                "p1": { "field": [ID], "hand": [FILLER], "library": DECK.to_vec() },
                "p2": { "hand": [COUNTERSPELL, FILLER], "library": [VANILLA, VANILLA], "mana": 4 },
            }));
            s.play(COUNTERSPELL, json!({}));
            assert!(s.backrow(P2, 1).is_some());
            assert_eq!(s.pile(P1, "exile").len(), 3);
        }

        #[test]
        fn it_answers_before_the_played_card_resolves() {
            let mut s = board(false, 5);
            s.play(STOCKPILE, json!({}));
            let resolved = position(&s, |event| {
                matches!(event, GameEvent::CardResolved { def_id, .. } if def_id == STOCKPILE)
            });
            let exiles: Vec<usize> = s
                .last_events()
                .iter()
                .enumerate()
                .filter(|(_, event)| matches!(event, GameEvent::Exiled { owner, .. } if *owner == P1))
                .map(|(at, _)| at)
                .collect();
            assert_eq!(exiles.len(), 3);
            assert!(exiles.iter().all(|at| *at < resolved), "{:?}", s.last_events());
        }

        #[test]
        fn a_countered_card_exiles_nothing() {
            let mut s = crate::scenario(json!({
                "active": "p2",
                "p1": {
                    "field": [ID],
                    "backrow": [{ "def": COUNTERSPELL, "faceUp": false }],
                    "hand": [FILLER],
                    "library": DECK.to_vec(),
                },
                "p2": { "hand": [STOCKPILE, FILLER], "library": [VANILLA, VANILLA], "mana": 4 },
            }));
            s.play(STOCKPILE, json!({}));
            assert!(s.events().iter().any(|event| event.event_type() == GameEventType::TrapFired));
            assert_eq!(exiled_events(&s, P1), 0);
            assert_eq!(s.pile(P1, "library").len(), 5);
        }

        #[test]
        fn your_own_plays_exile_nothing() {
            let mut s = crate::scenario(json!({
                "p1": { "field": [ID], "hand": [STOCKPILE, FILLER], "library": DECK.to_vec(), "mana": 4 },
                "p2": { "hand": [FILLER], "library": [VANILLA, VANILLA] },
            }));
            s.play(STOCKPILE, json!({}));
            assert_eq!(exiled_events(&s, P1), 0);
            assert!(s.pile(P1, "exile").is_empty());
        }

        #[test]
        fn a_short_deck_exiles_what_it_has_with_no_fatigue() {
            let mut s = board(false, 2);
            let health = s.state().players.p1.hero.health;
            s.play(STOCKPILE, json!({}));
            assert_eq!(s.pile(P1, "exile").len(), 2);
            assert!(s.pile(P1, "library").is_empty());
            assert_eq!(s.state().players.p1.hero.health, health);
        }

        #[test]
        fn an_empty_deck_exiles_nothing() {
            let mut s = board(false, 0);
            let health = s.state().players.p1.hero.health;
            s.play(STOCKPILE, json!({}));
            assert_eq!(exiled_events(&s, P1), 0);
            assert!(s.pile(P1, "exile").is_empty());
            assert_eq!(s.state().players.p1.hero.health, health);
        }

        #[test]
        fn r386_a_nerf_exiles_4() {
            let mut s = board(false, 5);
            assert_eq!(crate::degrade_number(&mut s, ID, "exiles"), 4);
            s.play(STOCKPILE, json!({}));
            assert_eq!(s.pile(P1, "exile").len(), 4);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn is_20_20_with_rush_and_attacks_a_unit_the_turn_it_lands() {
            let mut s = crate::scenario(json!({
                "p1": { "hand": [{ "def": ID, "radiant": true }, FILLER], "library": DECK.to_vec() },
                "p2": { "field": [VANILLA], "hand": [FILLER], "library": [VANILLA, VANILLA] },
            }));
            s.play(ID, json!({}));
            s.expect_stats(ID, json!({ "attack": 20, "health": 20, "maxHealth": 20 }));
            let kinds: Vec<String> = s
                .view(P1)
                .you
                .units
                .first()
                .cloned()
                .flatten()
                .map(|unit| unit.keywords.iter().map(|keyword| keyword.kind().to_string()).collect())
                .unwrap_or_default();
            assert_eq!(kinds, vec!["Rush".to_string()]);
            s.expect_refused(|s| s.attack(ID, "hero"));
            s.attack(ID, VANILLA);
            assert!(s.unit(P2, 1).is_none());
        }

        #[test]
        fn still_exiles_3() {
            let mut s = board(true, 5);
            s.play(STOCKPILE, json!({}));
            assert_eq!(s.pile(P1, "exile").len(), 3);
        }
    }
}
