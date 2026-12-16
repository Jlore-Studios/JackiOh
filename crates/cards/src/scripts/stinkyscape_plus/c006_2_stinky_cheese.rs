//! SPEC §8.12 S+ #6.2 Stinky Cheese (R1420, R3535000, R637, R2179001, R783012, R7619000).
//! R3566004: Temporary discards it (the base face at the end of its controller's second turn holding
//! it, the Radiant's plain Temporary at the first) and says so on the `Discarded` event (R3536001),
//! which the card answers in its graveyard: it gains Flashback and Animated, then a 0/0 stat line
//! (`give_stat_line`: a buff never makes one, R2280000) and the buff on it. Another discard (a hand attack,
//! a Discard effect) gives nothing. R7619005: it marks the gains `PILE_GAINS_KEY` first, so the pile keeps
//! them for its Flashback and a hand or library it reaches gets the printed card (R3920000).
//! Row: R767000.

use jackioh_engine::prelude::*;
use jackioh_engine::zones::PILE_GAINS_KEY;

pub const ID: &str = "stinkyscapeplus-006-2";

const BARE: i32 = 0;

fn cheese(buff_key: &'static str) -> Script {
    Script {
        graveyard_triggers: vec![TriggerDef::new(
            "stinky-cheese-ripens",
            &[GameEventType::Discarded],
            move |ctx, event| {
                let GameEvent::Discarded {
                    instance_id,
                    by_temporary,
                    ..
                } = event
                else {
                    return vec![];
                };
                let own = ctx.self_.as_ref().is_some_and(|card| card.id == *instance_id);
                if !own || *by_temporary != Some(true) {
                    return vec![];
                }
                let target = json!({ "of": "self" });
                let n = param(ctx, buff_key);
                vec![
                    remember(RememberArgs {
                        key: PILE_GAINS_KEY.to_string(),
                        value: Value::Bool(true),
                    }),
                    grant_keyword(json_as(
                        json!({ "target": target, "keyword": { "kind": "Flashback" } }),
                    )),
                    grant_keyword(json_as(
                        json!({ "target": target, "keyword": { "kind": "Animated" } }),
                    )),
                    give_stat_line(json_as(json!({ "target": target, "attack": BARE, "health": BARE }))),
                    buff(json_as(json!({ "target": target, "attack": n, "health": n }))),
                ]
            },
        )],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: cheese("buff"),
        radiant: cheese("buff2"),
    }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::prelude::*;

    const BARE: i32 = 0;

    fn cheese(buff_key: &'static str) -> Script {
        Script {
            graveyard_triggers: vec![TriggerDef::new(
                "stinky-cheese-evolves",
                &[GameEventType::Discarded],
                |ctx, event| {
                    let GameEvent::Discarded {
                        instance_id,
                        by_temporary,
                        ..
                    } = event
                    else {
                        return vec![];
                    };
                    let own = ctx.self_.as_ref().is_some_and(|card| card.id == *instance_id);
                    if own && *by_temporary == Some(true) {
                        vec![evolve(json_as(json!({ "target": { "of": "self" } })))]
                    } else {
                        vec![]
                    }
                },
            )],
            evolve: Some(hook(move |ctx| {
                let own = json!({ "of": "self" });
                let n = param(ctx, buff_key);
                vec![
                    grant_keyword(json_as(
                        json!({ "target": own, "keyword": { "kind": "Flashback" } }),
                    )),
                    grant_keyword(json_as(
                        json!({ "target": own, "keyword": { "kind": "Animated" } }),
                    )),
                    give_stat_line(json_as(json!({ "target": own, "attack": BARE, "health": BARE }))),
                    buff(json_as(json!({ "target": own, "attack": n, "health": n }))),
                ]
            })),
            ..Script::default()
        }
    }

    pub fn script() -> CardScripts {
        CardScripts {
            base: cheese("buff"),
            radiant: cheese("buff2"),
        }
    }
}

// S+ #6.2 Stinky Cheese — SPEC §8.12 row 6.2 (R3566004).
#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    fn holding(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(12) },
            "p2": { "hand": [FILLER], "library": filler(12) },
        }))
    }

    fn id_in_hand(s: &Scenario) -> String {
        s.hand(P1)[0].id.clone()
    }

    fn flashed_back(s: &mut Scenario, id: &str) {
        let action = json_as::<Action>(json!({
            "type": "play",
            "playerId": "p1",
            "instanceId": id,
            "nonce": format!("cheese-flashback-{id}"),
        }));
        let result = reduce(s.state(), &action);
        assert_eq!(result.error, None, "the Flashback play was refused");
        *s.state_mut() = result.state;
    }

    fn ripened_in_the_graveyard(s: &Scenario, id: &str) -> bool {
        s.card(id).zone.z() == ZoneName::Graveyard
            && has_keyword(&s.stats(id).keywords, KeywordKind::Flashback)
    }

    #[test]
    fn r3566004_base_is_discarded_after_two_turns_and_ripens() {
        let mut s = holding(false);
        let id = id_in_hand(&s);
        s.end_turn().end_turn();
        assert_eq!(s.card(&id).zone.z(), ZoneName::Hand, "one turn held: still there");
        s.end_turn();
        assert!(
            ripened_in_the_graveyard(&s, &id),
            "the second turn's end discards it and it ripens"
        );
        let keywords = s.stats(&id).keywords;
        assert!(has_keyword(&keywords, KeywordKind::Flashback));
        assert!(has_keyword(&keywords, KeywordKind::Animated));
        assert_eq!(
            s.card(&id).stats_override,
            Some(AttackHealth { attack: 0, health: 0 })
        );
        assert_eq!(
            s.card(&id).buffs,
            AttackHealth { attack: 5, health: 5 },
            "the buff is on it"
        );
    }

    #[test]
    fn r3566004_flashed_back_it_is_a_5_5_unit() {
        let mut s = holding(false);
        let id = id_in_hand(&s);
        s.end_turn().end_turn().end_turn().end_turn();
        assert!(ripened_in_the_graveyard(&s, &id));
        flashed_back(&mut s, &id);
        assert_ne!(s.card(&id).zone.z(), ZoneName::Graveyard, "it left the graveyard");
        s.expect_stats(id.as_str(), json!({ "attack": 5, "health": 5 }));
    }

    #[test]
    fn r3566004_radiant_goes_after_one_turn_with_plus_10() {
        let mut s = holding(true);
        let id = id_in_hand(&s);
        s.end_turn();
        assert!(
            ripened_in_the_graveyard(&s, &id),
            "Temporary 1: the first turn's end"
        );
        s.end_turn();
        flashed_back(&mut s, &id);
        s.expect_stats(id.as_str(), json!({ "attack": 10, "health": 10 }));
    }

    /// R7619005: the ripening marks its gains, so its graveyard holds them lawfully (I16), and a hand it
    /// reaches from there gets the printed card (R3920000).
    #[test]
    fn r7619005_the_ripening_is_marked_and_a_hand_gets_the_printed_card() {
        let mut s = holding(false);
        let id = id_in_hand(&s);
        s.end_turn().end_turn().end_turn();
        assert!(ripened_in_the_graveyard(&s, &id));
        assert_eq!(
            s.card(&id).memory.get(jackioh_engine::zones::PILE_GAINS_KEY),
            Some(&json!(true))
        );
        let mut card = s.card(&id).clone();
        jackioh_engine::zones::move_to_zone(
            s.state_mut(),
            &mut card,
            OffFieldZone::Hand,
            MoveToZoneOptions::default(),
        );
        let back = s.card(&id);
        assert_eq!(back.zone.z(), ZoneName::Hand);
        assert_eq!(back.buffs, AttackHealth { attack: 0, health: 0 });
        assert!(back.granted_keywords.is_empty());
        assert_eq!(back.stats_override, None);
    }

    #[test]
    fn r3566004_another_discard_gives_it_nothing() {
        // Core #21 Hinder discards a random card of its controller's hand: the Cheese, alone in it.
        let mut s = scenario(json!({
            "p1": { "hand": [HINDER, ID], "library": filler(4) },
            "p2": idle(),
        }));
        let id = s
            .hand(P1)
            .iter()
            .find(|card| card.def_id == ID)
            .expect("the Cheese")
            .id
            .clone();
        s.play(HINDER, json!({}));
        assert_eq!(s.card(&id).zone.z(), ZoneName::Graveyard, "Hinder discarded it");
        assert!(!ripened_in_the_graveyard(&s, &id));
    }
}
