//! The AI's model of a position caught up with the engine's state (#898): `search_signature` signs every
//! public axis a line can move, each only when not the default (R1224's encoding) and free of move order,
//! so positions differing on them stop merging in the beam's duplicate check and the lethal solver's
//! visited set. The cards: Mr. Vanilla 4/4, Tempo Timmy 3/3, Pointmaster 7/1, Midrange Menace 9/9 Taunt.

use indexmap::IndexMap;
use jackioh_ai::*;
use jackioh_engine::testkit::*;

use super::support::{AI, HUMAN, budget_counter, register_cards};

fn board(setup: Value) -> GameState {
    register_cards();
    scenario(setup).state().clone()
}

mod signature {
    use super::*;

    fn base() -> GameState {
        board(json!({
            "seed": "ai-signature-axes",
            "p1": { "hand": ["core-008", "core-011"], "field": ["core-020"], "library": ["core-008"] },
            "p2": { "field": ["core-019"], "library": ["core-008"] },
        }))
    }

    #[track_caller]
    fn assert_signed(change: impl FnOnce(&mut GameState)) {
        let before = base();
        let mut after = before.clone();
        change(&mut after);
        assert_ne!(search_signature(&before, AI), search_signature(&after, AI));
    }

    fn modifier(id: &str, amount: i32) -> PlayerModifier {
        PlayerModifier {
            id: id.to_string(),
            expiry: ModifierExpiry::Never,
            kind: ModifierKind::ComboDraw { amount },
        }
    }

    fn field_unit(state: &mut GameState, player: PlayerId) -> &mut CardInstance {
        let id = active_units_of(state, player)[0].id.clone();
        find_instance_mut(state, &id).expect("the unit stands on the field")
    }

    #[test]
    fn the_mana_maximum_is_signed() {
        assert_signed(|state| state.players[AI].mana.max += 1);
    }

    #[test]
    fn next_turns_mana_is_signed() {
        assert_signed(|state| state.players[HUMAN].mana.next_turn_mod = -1);
    }

    #[test]
    fn permanent_mana_is_signed() {
        assert_signed(|state| state.players[AI].mana.perm_mod = 1);
    }

    #[test]
    fn a_locked_zone_is_signed() {
        assert_signed(|state| state.players[HUMAN].locks.units[0] = true);
    }

    #[test]
    fn player_modifiers_are_signed() {
        assert_signed(|state| state.players[AI].mods.push(modifier("m1", 1)));
    }

    #[test]
    fn each_turn_log_count_is_signed() {
        assert_signed(|state| state.players[AI].turn_log.cards_played = 1);
        assert_signed(|state| {
            let id = state.players[AI].hand[0].id.clone();
            state.players[AI].turn_log.played_ids = vec![id];
        });
        assert_signed(|state| state.players[AI].turn_log.costs_paid = Some(vec![1]));
        assert_signed(|state| {
            state.players[AI].turn_log.played_by_type = Some(IndexMap::from([(CardType::Spell, 1)]));
        });
        assert_signed(|state| state.players[AI].turn_log.mana_borrowed = Some(1));
        assert_signed(|state| state.players[AI].turn_log.borrowed_parts = Some(1));
        assert_signed(|state| state.players[AI].turn_log.mana_locked = Some(1));
    }

    #[test]
    fn the_unspent_mana_the_enemys_last_turn_closed_on_is_left_out() {
        let mut closed = base();
        closed.players[HUMAN].turn_log.unspent_at_end = Some(2);
        assert_eq!(search_signature(&base(), AI), search_signature(&closed, AI));
    }

    #[test]
    fn fatigue_is_signed() {
        assert_signed(|state| state.players[AI].fatigue_count = 1);
    }

    #[test]
    fn the_jade_count_is_signed() {
        assert_signed(|state| state.players[AI].jade = Some(1));
    }

    #[test]
    fn extra_turns_are_signed() {
        assert_signed(|state| state.players[AI].extra_turns = Some(1));
    }

    #[test]
    fn a_lost_refresh_is_signed() {
        assert_signed(|state| {
            let through = state.players[HUMAN].turns_started + 1;
            state.players[HUMAN].lost_refresh_through = Some(through);
        });
        let mut one = base();
        let through = one.players[AI].turns_started + 1;
        one.players[AI].lost_refresh_through = Some(through);
        let mut two = one.clone();
        two.players[AI].lost_refresh_through = Some(through + 1);
        assert_ne!(search_signature(&one, AI), search_signature(&two, AI));
    }

    #[test]
    fn a_hand_cap_is_signed() {
        assert_signed(|state| state.players[AI].hand_cap = Some(5));
    }

    #[test]
    fn the_graveyard_is_signed() {
        assert_signed(|state| {
            let card = state.players[AI].hand[0].clone();
            state.players[AI].graveyard.push(card);
        });
    }

    #[test]
    fn the_exile_is_signed() {
        assert_signed(|state| {
            let card = state.players[AI].hand[0].clone();
            state.players[AI].exile.push(card);
        });
    }

    #[test]
    fn a_backrow_pile_is_signed() {
        assert_signed(|state| {
            let card = state.players[AI].hand[0].clone();
            state.players[AI].backrow_piles = Some(vec![vec![card], vec![], vec![], vec![], vec![]]);
        });
    }

    #[test]
    fn a_delayed_effect_is_signed() {
        assert_signed(|state| {
            state.delayed.push(DelayedEffect {
                id: "d1".to_string(),
                seq: 1,
                owner: AI,
                at: DelayedAt {
                    phase: Phase::End,
                    player: AI,
                },
                not_before: None,
                resume: Resume {
                    def_id: "core-008".to_string(),
                    hook: "cry".to_string(),
                    step: "later".to_string(),
                    radiant: false,
                    instance_id: None,
                    data: IndexMap::new(),
                },
                watch: None,
                hand_watch: None,
                due_own_turn: None,
                label: None,
            });
        });
    }

    #[test]
    fn a_mark_is_signed() {
        assert_signed(|state| {
            let instance_id = active_units_of(state, HUMAN)[0].id.clone();
            state.marks = Some(vec![MarkRecord {
                instance_id,
                mark: "target".to_string(),
                color: "purple".to_string(),
                delayed_id: "d1".to_string(),
            }]);
        });
    }

    #[test]
    fn a_cards_memory_is_signed_in_hand_and_on_the_field() {
        assert_signed(|state| {
            state.players[AI].hand[0]
                .memory
                .insert("count".to_string(), json!(1));
        });
        assert_signed(|state| {
            field_unit(state, AI).memory.insert("count".to_string(), json!(1));
        });
    }

    #[test]
    fn a_cards_tuning_is_signed_in_hand_and_on_the_field() {
        let tuning = Tuning {
            attack: Some(1),
            ..Tuning::default()
        };
        assert_signed(|state| state.players[AI].hand[0].tuning = Some(tuning.clone()));
        assert_signed(|state| field_unit(state, AI).tuning = Some(tuning.clone()));
    }

    fn secret(
        id: &str,
        owner: PlayerId,
        choice: Option<SecretChoice>,
        revealed: Option<bool>,
    ) -> SecretRecord {
        SecretRecord {
            id: id.to_string(),
            owner,
            choice,
            revealed,
        }
    }

    fn keeping(id: &str, choice: SecretChoice) -> GameState {
        let mut state = base();
        state.secrets = Some(vec![secret(id, AI, Some(choice), None)]);
        state
    }

    #[test]
    fn r3772000_the_seats_own_secret_choice_is_signed() {
        let signed = |choice| search_signature(&keeping("secret-1", choice), AI);
        let (greed, attack, defend) = (
            signed(SecretChoice::Greed),
            signed(SecretChoice::Attack),
            signed(SecretChoice::Defend),
        );
        assert_ne!(greed, attack);
        assert_ne!(greed, defend);
        assert_ne!(attack, defend);
        assert_ne!(search_signature(&base(), AI), greed);
    }

    #[test]
    fn r3772000_a_secrets_minted_id_is_not_signed() {
        assert_eq!(
            search_signature(&keeping("secret-1", SecretChoice::Attack), AI),
            search_signature(&keeping("secret-9", SecretChoice::Attack), AI)
        );
    }

    #[test]
    fn r3772000_a_secrets_owner_and_revealed_flag_are_signed() {
        let held = keeping("secret-1", SecretChoice::Attack);
        let with = |record: SecretRecord| {
            let mut state = held.clone();
            state.secrets = Some(vec![record]);
            search_signature(&state, AI)
        };
        let signatures = [
            search_signature(&held, AI),
            with(secret("secret-1", HUMAN, Some(SecretChoice::Attack), None)),
            with(secret("secret-1", AI, Some(SecretChoice::Attack), Some(true))),
            with(secret("secret-1", AI, None, None)),
        ];
        for (at, one) in signatures.iter().enumerate() {
            for other in &signatures[at + 1..] {
                assert_ne!(one, other);
            }
        }
    }

    #[test]
    fn r3772000_two_secrets_sign_alike_in_either_order() {
        let mut first = base();
        first.secrets = Some(vec![
            secret("secret-1", AI, Some(SecretChoice::Greed), None),
            secret("secret-2", HUMAN, Some(SecretChoice::Defend), None),
        ]);
        let mut second = first.clone();
        second.secrets = Some(vec![
            secret("secret-7", HUMAN, Some(SecretChoice::Defend), None),
            secret("secret-8", AI, Some(SecretChoice::Greed), None),
        ]);
        assert_eq!(search_signature(&first, AI), search_signature(&second, AI));
    }

    #[test]
    fn r3772000_a_position_with_no_secret_signs_as_before() {
        let mut emptied = base();
        emptied.secrets = Some(Vec::new());
        assert_eq!(search_signature(&base(), AI), search_signature(&emptied, AI));
    }

    #[test]
    fn a_hand_cards_enchantments_are_signed() {
        assert_signed(|state| state.players[AI].hand[0].enchantments = Some(vec![Enchantment::CastOnDraw]));
    }

    /// R4793000: a hand card's buffs and granted keywords (S+ #100 Plesiosize, S+ #23 GIGA-ify) are signed.
    #[test]
    fn r4793000_a_hand_cards_buffs_and_granted_keywords_are_signed() {
        assert_signed(|state| state.players[AI].hand[0].buffs.attack = 8);
        assert_signed(|state| state.players[AI].hand[0].buffs.health = 8);
        assert_signed(|state| state.players[AI].hand[0].granted_keywords.push(Keyword::Giga));
        let given_to = |at: usize| {
            let mut state = base();
            state.players[AI].hand[at].buffs.attack = 8;
            state.players[AI].hand[at].buffs.health = 8;
            state.players[AI].hand[at].granted_keywords.push(Keyword::Giga);
            search_signature(&state, AI)
        };
        assert_ne!(given_to(0), given_to(1));
    }

    /// R4793000: two orders of the same grants are one position.
    #[test]
    fn r4793000_two_orders_of_the_same_grants_sign_alike() {
        let granted = |keywords: [Keyword; 2]| {
            let mut state = base();
            state.players[AI].hand[0].granted_keywords.extend(keywords);
            search_signature(&state, AI)
        };
        assert_eq!(
            granted([Keyword::Giga, Keyword::Indestructible]),
            granted([Keyword::Indestructible, Keyword::Giga])
        );
    }

    /// R4793000: a position with no buff or keyword on a hand card signs neither part.
    #[test]
    fn r4793000_a_plain_position_signs_no_grant() {
        let signature = search_signature(&base(), AI);
        assert!(
            !signature.contains(";b") && !signature.contains(";k"),
            "{signature}"
        );
    }

    const PLESIOSIZE: &str = "stinkyscapeplus-100";
    const SEVEN_DROP: &str = "stand-in (7) 7/7";
    const TWO_DROP: &str = "stand-in (2) 2/2";

    /// R4793000: with 4 mana, Plesiosize on the 2-drop then the 2-drop played as a 10/10 GIGA is a line the
    /// beam searches; Plesiosize on the 7-drop, listed first, signs differently, so it is kept.
    #[test]
    fn r4793000_the_beam_tries_plesiosize_on_the_second_hand_unit() {
        register_cards();
        let library = ["core-008", "core-011", "core-020"];
        let state = board(json!({
            "seed": "r4793000-plesiosize",
            "p1": { "hand": [PLESIOSIZE, SEVEN_DROP, TWO_DROP], "mana": 4, "library": library },
            "p2": { "hand": ["core-011"], "library": library },
        }));
        let held = |def: &str| {
            state.players[AI]
                .hand
                .iter()
                .find(|card| card.def_id == def)
                .map(|card| card.id.clone())
                .expect("in hand")
        };
        let (plesiosize, two_drop) = (held(PLESIOSIZE), held(TWO_DROP));
        let on_two_drop = |action: &ActionBody| {
            matches!(action, ActionBody::Play { instance_id, targets: Some(targets), .. }
                if *instance_id == plesiosize
                    && targets.iter().any(|picked| matches!(picked,
                        Selection::Instance { instance_id } if *instance_id == two_drop)))
        };
        let lines = beam_search(&state, AI, &budget_counter(), AI_BUDGET, Prices::NONE);
        let keys = || {
            lines
                .iter()
                .map(|line| line.actions.iter().map(action_key).collect::<Vec<_>>().join(" "))
                .collect::<Vec<_>>()
                .join(" | ")
        };
        let plays_two_drop = |action: &ActionBody| matches!(action, ActionBody::Play { instance_id, .. } if *instance_id == two_drop);
        assert!(
            lines
                .iter()
                .any(|line| line.actions.first().is_some_and(on_two_drop)
                    && line.actions.iter().any(plays_two_drop)),
            "no line plays the 2-drop after Plesiosize on it: {}",
            keys()
        );
    }

    #[test]
    fn a_plain_position_signs_none_of_the_new_parts() {
        let signature = search_signature(&base(), AI);
        let new_parts = [
            "Mp", "Lp", "Xp", "Tp", "Fp", "Jp", "Ep", "Cp", "Gp", "Yp", "Pp", "D", "K", "S", "Ip", "Ap",
            "Bp", "U",
        ];
        for part in signature.split('|') {
            assert!(
                !new_parts.iter().any(|prefix| part.starts_with(prefix)),
                "{part} in {signature}"
            );
            assert!(
                [";m", ";t", ";e", ";u", ";g", ";a", ";o", ";v", ";n"]
                    .iter()
                    .all(|rider| !part.contains(rider)),
                "{part} in {signature}"
            );
        }
    }

    #[test]
    fn r8786000_a_position_with_none_of_the_fields_signs_as_before() {
        assert_eq!(
            search_signature(&base(), AI),
            "h30/0|m30/0|$4|n0|q-|l1/1\
             |c3:0:0/0:00:ATK:core-020:6/1/1/0:[Rush, FirstStrike]:None/None:0:Counters { plague: None, grade: None, burn: None, toxic: None }:None\
             |b-,-,-,-,-\
             |c5:0:0/0:00:ATK:core-019:9/9/9/0:[Taunt]:None/None:0:Counters { plague: None, grade: None, burn: None, toxic: None }:None\
             |b-,-,-,-,-|Hc1=core-0080/None,c2=core-0110/None"
        );
    }

    #[test]
    fn r8786000_a_bulwark_is_signed() {
        assert_signed(|state| {
            let anchor = active_units_of(state, AI)[0].id.clone();
            state.players[AI].bulwarks = Some(json_as(json!([{ "anchorId": anchor, "turnsLeft": 3 }])));
        });
    }

    #[test]
    fn r8786000_an_expired_containment_is_not_signed() {
        let until = |turns: i32| {
            let mut state = base();
            let until_turn = state.turn + turns;
            field_unit(&mut state, HUMAN).contained = Some(json_as(json!({ "untilTurn": until_turn })));
            search_signature(&state, AI)
        };
        let plain = search_signature(&base(), AI);
        assert_eq!(until(0), plain);
        assert_ne!(until(1), plain);
        assert_ne!(until(1), until(2));
    }

    #[test]
    fn r8786000_two_orders_of_the_same_grants_tripwires_and_sigils_sign_alike() {
        let held = |reversed: bool| {
            let order = |mut items: Vec<Value>| {
                if reversed {
                    items.reverse();
                }
                Value::Array(items)
            };
            let mut state = base();
            let unit = field_unit(&mut state, AI);
            unit.grants = Some(json_as(order(vec![
                json!({ "grant": "core-001#death", "radiant": false }),
                json!({ "grant": "felinorsvshumans-079#endOfTurn", "radiant": true, "on": "endOfTurn" }),
            ])));
            unit.granted_tags = Some(json_as(order(vec![json!("CN"), json!("Felinor")])));
            let side = &mut state.players[HUMAN];
            side.tripwires = Some(json_as(order(vec![json!("units"), json!("backrow")])));
            side.lane_sigils = Some(json_as(order(vec![
                json!({ "lane": 2, "damage": 4, "heal": 4, "turnsLeft": 3 }),
                json!({ "lane": 4, "damage": 4, "heal": 4, "turnsLeft": 1 }),
            ])));
            side.bulwarks = Some(json_as(order(vec![
                json!({ "anchorId": "a", "turnsLeft": 3 }),
                json!({ "anchorId": "b", "turnsLeft": 1 }),
            ])));
            state
        };
        assert_eq!(
            search_signature(&held(false), AI),
            search_signature(&held(true), AI)
        );
        assert_ne!(search_signature(&held(false), AI), search_signature(&base(), AI));
    }

    /// `base` with a card in two backrow zones and one beneath the first, `change` made to one card.
    fn off_the_unit_zones(change: impl FnOnce(&mut PlayerState)) -> GameState {
        let mut state = base();
        let side = &mut state.players[HUMAN];
        let mut card = side.library[0].clone();
        for (id, lane) in [("b1", 1), ("b2", 2), ("p1", 1)] {
            card.id = id.to_string();
            card.zone = Zone::Field {
                player: HUMAN,
                row: Row::Backrow,
                lane,
            };
            match id {
                "b1" => side.backrow[0] = Some(card.clone()),
                "b2" => side.backrow[1] = Some(card.clone()),
                _ => side.backrow_piles = Some(vec![vec![card.clone()], vec![], vec![], vec![], vec![]]),
            }
        }
        side.hand = vec![card.clone()];
        change(side);
        // The AI's hand is the one the signature reads.
        state.players[AI].hand = std::mem::take(&mut state.players[HUMAN].hand);
        state
    }

    /// The four cards `off_the_unit_zones` can change: two backrow cards, one in a pile, one in hand.
    const PLACES: [fn(&mut PlayerState) -> &mut CardInstance; 4] = [
        |side| side.backrow[0].as_mut().expect("lane 1"),
        |side| side.backrow[1].as_mut().expect("lane 2"),
        |side| &mut side.backrow_piles.as_mut().expect("piles")[0][0],
        |side| &mut side.hand[0],
    ];

    #[track_caller]
    fn assert_each_signs_apart(states: &[GameState]) {
        for (at, one) in states.iter().enumerate() {
            for (other_at, other) in states.iter().enumerate().skip(at + 1) {
                assert_ne!(
                    search_signature(one, AI),
                    search_signature(other, AI),
                    "{at} and {other_at}"
                );
                assert_ne!(
                    lane_free_signature(one, AI),
                    lane_free_signature(other, AI),
                    "{at} and {other_at}"
                );
            }
        }
    }

    #[test]
    fn r8786000_a_vanilla_card_off_the_unit_zones_is_signed() {
        let mut states: Vec<GameState> = PLACES
            .iter()
            .map(|place| off_the_unit_zones(|side| place(side).vanilla = true))
            .collect();
        states.push(off_the_unit_zones(|_| ()));
        // A revealed card's mark is not a Vanilla one's.
        states.push(off_the_unit_zones(|side| PLACES[0](side).revealed = Some(true)));
        assert_each_signs_apart(&states);
    }

    #[test]
    fn r8786000_a_brittle_count_off_the_unit_zones_is_signed() {
        let held = |lowered: Option<usize>, since: i32| {
            off_the_unit_zones(|side| {
                for (at, place) in PLACES.iter().enumerate() {
                    let count = if lowered == Some(at) { 2 } else { 3 };
                    place(side).brittle = Some(json_as(json!({ "count": count, "since": since })));
                }
            })
        };
        let mut states: Vec<GameState> = (0..PLACES.len()).map(|at| held(Some(at), 1)).collect();
        states.push(held(None, 1));
        states.push(off_the_unit_zones(|_| ()));
        assert_each_signs_apart(&states);
        assert_eq!(
            search_signature(&held(None, 1), AI),
            search_signature(&held(None, 2), AI),
            "only the count is signed"
        );
    }

    /// `base`, then `base` with the AI's Unit given each of `values` by `set`.
    fn unit_holding(values: &[Value], set: impl Fn(&mut CardInstance, Value)) -> Vec<GameState> {
        let mut states = vec![base()];
        for value in values {
            let mut state = base();
            set(field_unit(&mut state, AI), value.clone());
            states.push(state);
        }
        states
    }

    #[test]
    fn r8786000_an_attack_ramp_is_signed() {
        let ramps = [
            json!({ "attacks": 3, "percent": 15 }),
            json!({ "attacks": 2, "percent": 15 }),
            json!({ "attacks": 3, "percent": 20 }),
            json!({ "attacks": 3, "percent": 15, "endsOnHero": true }),
        ];
        assert_each_signs_apart(&unit_holding(&ramps, |unit, ramp| {
            unit.attack_ramp = Some(json_as(ramp));
        }));
    }

    #[test]
    fn r8786000_a_waiting_attack_rider_is_signed() {
        let riders = [
            json!({ "damage": 2, "keywords": [] }),
            json!({ "damage": 3, "keywords": [] }),
            json!({ "damage": 2, "crit": true, "keywords": [] }),
            json!({ "damage": 2, "keywords": [{ "kind": "Trample" }] }),
        ];
        assert_each_signs_apart(&unit_holding(&riders, |unit, rider| {
            unit.attack_rider = Some(json_as(rider));
        }));
    }

    #[test]
    fn r9243000_a_longer_freezes_count_is_signed() {
        let counts = [json!(null), json!(2), json!(3)];
        assert_each_signs_apart(&unit_holding(&counts, |unit, turns| {
            unit.frozen = Some(9);
            unit.frozen_turns = json_as(turns);
        }));
    }

    #[test]
    fn two_orders_of_the_same_moves_still_sign_alike() {
        let mut first = base();
        let a = first.players[AI].hand[0].clone();
        let b = first.players[AI].hand[1].clone();
        let mut second = first.clone();

        let side = &mut first.players[AI];
        side.graveyard = vec![a.clone(), b.clone()];
        side.turn_log.played_ids = vec![a.id.clone(), b.id.clone()];
        side.turn_log.costs_paid = Some(vec![0, 1]);
        side.mods = vec![modifier("m8", 1), modifier("m9", 2)];

        let side = &mut second.players[AI];
        side.graveyard = vec![b.clone(), a.clone()];
        side.turn_log.played_ids = vec![b.id, a.id];
        side.turn_log.costs_paid = Some(vec![1, 0]);
        side.mods = vec![modifier("m8", 2), modifier("m9", 1)];

        assert_eq!(search_signature(&first, AI), search_signature(&second, AI));
    }
}

mod soak {
    use super::*;
    use crate::ai::support::act;

    /// The most hero health the AI's units can take over every attack order, each the enemy's first Taunt
    /// while one stands, the hero after. R82 would end the turn after the last attack, so it is off (R345).
    fn played(state: &GameState) -> i32 {
        let mut start = state.clone();
        start.players[AI].auto_end_turn = Some(false);
        let waiting: Vec<String> = active_units_of(&start, AI)
            .iter()
            .map(|unit| unit.id.clone())
            .collect();
        best_after(&start, &waiting, state.players[HUMAN].hero.health)
    }

    fn best_after(after: &GameState, waiting: &[String], before: i32) -> i32 {
        let mut best = before - after.players[HUMAN].hero.health;
        for attacker_id in waiting {
            if !active_units_of(after, AI)
                .iter()
                .any(|unit| unit.id == *attacker_id)
            {
                continue;
            }
            let target_id = active_units_of(after, HUMAN)
                .into_iter()
                .find(|unit| has_keyword(&unit_view(after, unit).keywords, KeywordKind::Taunt))
                .map_or_else(|| format!("hero-{HUMAN}"), |unit| unit.id.clone());
            let next = act(
                after,
                AI,
                ActionBody::Attack {
                    attacker_id: attacker_id.clone(),
                    target_id,
                },
            );
            let rest: Vec<String> = waiting.iter().filter(|id| *id != attacker_id).cloned().collect();
            best = best.max(best_after(&next, &rest, before));
        }
        best
    }

    #[track_caller]
    fn assert_soaks(setup: Value, expected: i32) {
        let state = board(setup);
        assert_eq!(face_threat(&state, AI), expected, "face_threat");
        assert_eq!(played(&state), expected, "the attacks played out");
    }

    fn armored_guard() -> Value {
        json!({
            "seed": "ai-soak-armor",
            "p1": { "field": [
                { "def": "core-008", "statsOverride": { "attack": 1, "health": 4 } },
                { "def": "core-008", "statsOverride": { "attack": 1, "health": 4 } },
                "core-008",
            ] },
            "p2": { "field": [{ "def": "core-008", "position": "DEF", "damage": 3 }] },
        })
    }

    fn guard_vs_3_3_4() -> Value {
        json!({
            "seed": "ai-soak-lone-breaker",
            "p1": { "field": [
                { "def": "core-008", "statsOverride": { "attack": 3, "health": 4 } },
                { "def": "core-008", "statsOverride": { "attack": 3, "health": 4 } },
                "core-008",
            ] },
            "p2": { "field": [{ "def": "core-008", "position": "DEF", "damage": 1 }] },
        })
    }

    #[test]
    fn r3937000_armor_stops_the_one_attack_units_so_the_four_breaks_the_taunt_first_and_they_go_face() {
        assert_soaks(armored_guard(), 2);
        assert_eq!(face_threat_with(&board(armored_guard()), AI, &GREEDY_EVAL), 0);
    }

    #[test]
    fn a_poisonous_attacker_destroys_the_taunt_with_one_point_and_the_rest_go_face() {
        assert_soaks(
            json!({
                "seed": "ai-soak-poisonous",
                "p1": { "field": ["classicplus-006", "core-008"] },
                "p2": { "field": ["core-019"] },
            }),
            4,
        );
    }

    #[test]
    fn a_trample_attacker_sends_what_lands_beyond_the_taunts_health_to_the_hero() {
        assert_soaks(
            json!({
                "seed": "ai-soak-trample",
                "p1": { "field": ["classic-061"] },
                "p2": { "field": [{ "def": "core-019", "damage": 7 }] },
            }),
            5,
        );
    }

    #[test]
    fn a_first_strike_taunt_destroys_the_attackers_it_outstrikes_before_they_land_a_blow() {
        assert_soaks(
            json!({
                "seed": "ai-soak-first-strike",
                "p1": { "field": ["core-008", "core-008"] },
                "p2": { "field": [{ "def": "core-020", "position": "DEF" }] },
            }),
            0,
        );
    }

    #[test]
    fn a_reborn_taunt_comes_back_with_its_printed_shield_and_binds_again() {
        assert_soaks(
            json!({
                "seed": "ai-soak-reborn",
                "p1": { "field": ["core-008", "core-008", "core-008", "core-008", "core-008"] },
                "p2": { "field": ["core-003"] },
            }),
            4,
        );
    }

    #[test]
    fn r3937000_a_lone_breaker_goes_at_the_guard_first_and_the_rest_go_face() {
        assert_soaks(guard_vs_3_3_4(), 6);
        assert_eq!(face_threat_with(&board(guard_vs_3_3_4()), AI, &GREEDY_EVAL), 4);
    }

    #[test]
    fn r3937000_a_taunt_no_attacker_breaks_alone_is_still_soaked_smallest_first() {
        assert_soaks(
            json!({
                "seed": "ai-soak-no-breaker",
                "p1": { "field": [
                    { "def": "core-008", "statsOverride": { "attack": 3, "health": 4 } },
                    { "def": "core-008", "statsOverride": { "attack": 3, "health": 4 } },
                    "core-008",
                    "core-008",
                ] },
                "p2": { "field": ["core-019"] },
            }),
            4,
        );
    }

    #[test]
    fn r3937000_the_better_of_two_orders_counts_when_the_lone_breaker_is_worth_more_at_the_face() {
        // Four 2s and a 9 against Vanilla (4 health, Armor 1): the 9 breaks it alone, or the 2s do (1 each
        // past the Armor) and the 9 goes face; smallest first counts.
        let two = json!({ "def": "core-008", "statsOverride": { "attack": 2, "health": 4 } });
        assert_soaks(
            json!({
                "seed": "ai-soak-two-orders",
                "p1": { "field": [
                    two.clone(),
                    two.clone(),
                    two.clone(),
                    two,
                    { "def": "core-008", "statsOverride": { "attack": 9, "health": 4 } },
                ] },
                "p2": { "field": [{ "def": "core-008", "position": "DEF" }] },
            }),
            9,
        );
    }

    #[test]
    fn r3937000_attackers_a_first_strike_taunt_would_destroy_wait_for_the_one_that_breaks_it() {
        // Pointmaster (6/1 First Strike) would strike each Vanilla down, so they wait for the 7/7, whose
        // Armor 7 takes its strike and whose 7 destroys it.
        let setup = json!({
            "seed": "ai-soak-first-strike-wait",
            "p1": { "field": ["core-008", "core-008", "core-025"] },
            "p2": { "field": [{ "def": "core-020", "position": "DEF" }] },
        });
        assert_eq!(face_threat_with(&board(setup.clone()), AI, &GREEDY_EVAL), 0);
        assert_soaks(setup, 8);
    }

    #[test]
    fn r3937000_attackers_that_may_not_hit_the_hero_soak_the_guard_before_one_that_may() {
        // The 3s may not hit the hero: the 4 alone breaks the guard but sent first leaves them nothing to
        // hit, so they soak it first.
        let state = board(json!({
            "seed": "ai-soak-hero-ineligible",
            "p1": { "field": [{ "def": "core-008", "position": "DEF", "damage": 1 }] },
            "p2": { "field": [
                { "def": "core-008", "statsOverride": { "attack": 3, "health": 4 } },
                { "def": "core-008", "statsOverride": { "attack": 3, "health": 4 } },
                "core-008",
            ] },
        }));
        let units = active_units_of(&state, HUMAN);
        let attacks = [(units[0], 3, false), (units[1], 3, false), (units[2], 4, true)];
        assert_eq!(damage_past_taunts_with(&state, AI, &attacks, &AI_EVAL), 4);
        assert_eq!(damage_past_taunts_with(&state, AI, &attacks, &GREEDY_EVAL), 4);
    }

    #[test]
    fn r2179005_anime_armor_on_guard_takes_one_from_each_hit_so_three_four_fours_spend_themselves_on_it() {
        assert_soaks(
            json!({
                "seed": "ai-soak-anime-armor",
                "p1": { "field": ["core-008", "core-008", "core-008"] },
                "p2": { "field": [{ "def": "classicplus-011", "position": "DEF" }] },
            }),
            0,
        );
    }

    #[test]
    fn r2179005_anime_armor_outlasts_a_first_strike_taunt_and_frees_mr_vanilla_for_the_face() {
        assert_soaks(
            json!({
                "seed": "ai-soak-anime-armor-first-strike",
                "p1": { "field": ["classicplus-011", "core-008"] },
                "p2": { "field": [{ "def": "core-020", "position": "DEF" }] },
            }),
            4,
        );
    }

    #[test]
    fn r3937000_greedy_eval_keeps_the_old_order() {
        const { assert!(AI_EVAL.best_attack_order_past_taunts) };
        const { assert!(!GREEDY_EVAL.best_attack_order_past_taunts) };
    }
}
