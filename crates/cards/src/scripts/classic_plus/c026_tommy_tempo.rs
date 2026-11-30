//! C+ #26 Tommy Tempo (SPEC §8.7 row 26): (3) Unit, Human, Common, 2/2 → 4/4 (3/3 → 6/6 until issue #5482, 4/4 → 8/8 until issue #4154, 5/5 → 10/10 until issue #3138). Taunt, cast on draw;
//! that cast ends your turn (Radiant: after {actions} more action, R415). No open zone: to the hand
//! uncast (R560). "Cry: Lose all your mana. Gain +{per}/+{per} per mana lost" (#831, issue #4440): played
//! or cast on draw (R1), it loses the mana left once its price is paid, all of it on a free cast, and
//! gains that much Attack and Health times `per` (R831010, R4440054; +3/+3 a mana, Radiant +6/+6, since issue
//! #5482, card data; +1/+1 and +2/+2 before). After v0.6.5b
//! through v0.6.9n it gained +{per} Health alone a mana (issue #3996, R3996202), which `script_v0_6_9n`
//! keeps for those replays (R767000); through v0.6.5b it gained +{per}/+{per}, as it does again, which
//! `script_v0_6_5b` keeps.

use jackioh_engine::effects::{buff, gain_mana};
use jackioh_engine::prelude::*;

pub const ID: &str = "classicplus-026";

/// The Cry: the mana left once the play's price is paid, on a cast on draw too (R831010), lost for
/// `per` Health a mana; `attack` also gives as much Attack, as the Cry does since issue #4440 (R4440054)
/// and did through v0.6.5b, not after it through v0.6.9n (R3996202).
fn tempo(ctx: &EffectContext<'_>, attack: bool) -> Vec<Effect> {
    let lost = unspent_mana_of(&*ctx.state, ctx.controller);
    if lost <= 0 {
        return vec![];
    }
    let gain = lost * param(ctx, "per");
    let mut grow = json!({ "target": { "of": "self" }, "health": gain });
    if attack {
        grow["attack"] = json!(gain);
    }
    vec![gain_mana(json_as(json!({ "amount": -lost }))), buff(json_as(grow))]
}

fn cast_on_draw(ctx: &EffectContext<'_>) -> bool {
    ctx.self_.as_ref().is_some_and(|me| is_cast_on_draw(&*ctx.state, me))
}

/// `attack`: the Cry also gives Attack, as it does since issue #4440 and did through v0.6.5b.
fn tommy(attack: bool) -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            cast_on_draw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            let mut effects = tempo(ctx, attack);
            if cast_on_draw(ctx) {
                effects.push(end_turn(json_as(json!({}))));
            }
            effects
        })),
        ..Script::default()
    };

    let radiant = Script {
        static_flags: Some(StaticFlags {
            cast_on_draw: Some(true),
            ..StaticFlags::default()
        }),
        cry: Some(hook(move |ctx| {
            let mut effects = tempo(ctx, attack);
            if cast_on_draw(ctx) {
                effects.push(end_turn_after_actions(json_as(json!({ "actions": param(&*ctx, "actions") }))));
            }
            effects
        })),
        ..Script::default()
    };

    CardScripts { base, radiant }
}

pub fn script() -> CardScripts {
    tommy(true)
}

/// R767000: after v0.6.5b through v0.6.9n the Cry gave +{per} Health alone a mana lost (issue #4440,
/// R3996202); `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_6_9n() -> CardScripts {
    tommy(false)
}

/// R767000: through v0.6.5b the Cry gave +{per}/+{per} a mana lost (issue #3996, R3996202), as it does again
/// since issue #4440; `KEPT_SCRIPTS` folds those replays under it, so the kept row between them
/// (`script_v0_6_9n`) never reaches them.
pub fn script_v0_6_5b() -> CardScripts {
    tommy(true)
}

// C+ #26 Tommy Tempo — SPEC §8.7 row 26: cast on draw (R70: free, counts as played), your turn ends once
// the drawing effect's list resolves, as if you had pressed End turn; with no open zone it goes to hand
// uncast, as R58's cap sends one.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::js;
    use crate::merged;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const TOMMY: &str = "classicplus-026";
    const STOCKPILE: &str = "core-005"; // Stockpile: Draw 2. Heal your hero 2.
    const MENACE: &str = "core-019"; // Midrange Menace: Taunt; end of turn: heal this to full
    const FILLER: &str = "core-008"; // Mr. Vanilla: a plain card to play or hold
    const PANTHER: &str = "core-032"; // Prem Panther: whenever this attacks, draw 2 for each Unit it destroyed
    const MOTHS: &str = "core-009"; // Moths to the Flame: start of turn, every enemy Unit attacks this
    const NOSE: &str = "classic-015"; // Nose Hunter: "Activate: Discard a random card. …"
    const FREE: &str = "core-010"; // Rapid Replenish: an action Tommy's Cry leaves the mana for
    const THRIVE: &str = "classic-081"; // The Power to Thrive: "Activate: … or reduce the Cost of a card in
                                        // your hand", which asks for the card (a prompt)
    const DECK: [&str; 6] = [FILLER, FILLER, FILLER, FILLER, FILLER, FILLER];

    /// p2 is active; p1's library has Tommy on top, so p2 ending the turn makes p1 draw it at its start.
    fn drawn_at_start(radiant_face: bool, p1: Value) -> Scenario {
        crate::register_all();
        let mut library = vec![json!({ "def": TOMMY, "radiant": radiant_face })];
        library.extend(DECK.iter().map(|card| json!(card)));
        scenario(json!({
            "active": "p2",
            "p1": merged(json!({ "hand": [FILLER], "library": library }), p1),
            "p2": { "hand": [FILLER], "library": DECK },
        }))
    }

    fn tommy_on_field(s: &Scenario) -> Option<CardInstance> {
        (1..=5).find_map(|lane| s.unit(P1, lane).filter(|unit| unit.def_id == TOMMY))
    }

    use crate::unit_or_blank;

    fn first_in_hand(s: &Scenario, player: PlayerId) -> String {
        s.hand(player).first().map_or_else(|| FILLER.to_string(), |card| card.id.clone())
    }

    fn cut_short(s: &Scenario) -> bool {
        s.events().iter().any(|event| event.event_type() == GameEventType::TurnCutShort)
    }

    fn has_turn_ends(s: &Scenario, player: PlayerId) -> bool {
        s.state().players[player]
            .mods
            .iter()
            .any(|modifier| matches!(modifier.kind, ModifierKind::TurnEnds { .. }))
    }

    /// The `cardPlayed` event for `id`, if any.
    fn played_event<'a>(s: &'a Scenario, id: Option<&String>) -> Option<&'a GameEvent> {
        s.events().iter().find(|event| {
            matches!(event, GameEvent::CardPlayed { instance_id, .. } if Some(instance_id) == id)
        })
    }

    fn find_index(log: &[GameEvent], matches: impl Fn(&GameEvent) -> bool) -> i64 {
        log.iter()
            .position(matches)
            .map_or(-1, |at| i64::try_from(at).unwrap_or(i64::MAX))
    }

    use crate::matches_object;

    fn round_trip(state: &GameState) -> GameState {
        serde_json::from_value(js(state)).expect("a state")
    }

    mod c_n26_tommy_tempo {
        use super::*;

        #[test]
        fn r5482008_is_a_3_2_2_taunt_human_unit_radiant_4_4_that_casts_itself_on_draw_on_both_faces() {
            let def = crate::card_def(ID);
            assert_eq!(def.cost, CardCost::Fixed(3));
            assert_eq!(
                [def.base.attack, def.base.health, def.radiant.attack, def.radiant.health],
                [Some(2), Some(2), Some(4), Some(4)]
            );
            assert_eq!(def.base.keywords, vec![Keyword::Taunt]);
            let scripts = script();
            assert_eq!(scripts.base.static_flags.as_ref().and_then(|flags| flags.cast_on_draw), Some(true));
            assert_eq!(scripts.radiant.static_flags.as_ref().and_then(|flags| flags.cast_on_draw), Some(true));
        }

        mod base {
            use super::*;

            #[test]
            fn r70_drawn_at_the_start_of_your_turn_it_is_cast_for_free_into_the_leftmost_open_zone_and_that_turn_ends_before_its_main_phase(
            ) {
                let mut s = drawn_at_start(false, json!({ "field": [{ "def": MENACE, "lane": 1 }] }));
                s.end_turn();
                let tommy = tommy_on_field(&s);
                assert!(tommy.is_some());
                let tommy_id = tommy.as_ref().map(|unit| unit.id.clone());
                assert_eq!(s.unit(P1, 2).map(|unit| unit.id), tommy_id);
                let played = played_event(&s, tommy_id.as_ref());
                assert!(matches!(played, Some(GameEvent::CardPlayed { cost_paid: 0, .. })));
                let cut = s.events().iter().find(|event| event.event_type() == GameEventType::TurnCutShort);
                assert!(matches_object(
                    &js(&cut),
                    &json!({ "player": "p1", "byInstanceId": tommy_id }),
                ));
                assert_eq!(s.state().active, P2);
                let tommy = tommy_id.unwrap_or_default();
                assert!(s.stats(&tommy).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Taunt));
            }

            #[test]
            fn r831010_r4440054_cast_on_draw_at_your_start_of_turn_it_loses_the_4_refreshed_mana_and_is_a_14_14() {
                let mut s = drawn_at_start(false, json!({}));
                s.end_turn();
                let tommy = tommy_on_field(&s).map(|unit| unit.id).unwrap_or_default();
                s.expect_stats(&tommy, json!({ "attack": 14, "health": 14, "maxHealth": 14 }));
                assert_eq!(s.state().players[P1].mana.current, 0);
            }

            #[test]
            fn r831010_r4440054_played_from_a_hand_it_loses_what_its_price_left_1_and_is_a_5_5() {
                let mut s = scenario(json!({
                    "p1": { "hand": [TOMMY, FILLER], "library": DECK },
                    "p2": { "hand": [FILLER], "library": DECK },
                }));
                s.play(TOMMY, json!({}));
                s.expect_mana(P1, 0);
                s.expect_stats(TOMMY, json!({ "attack": 5, "health": 5 }));
            }

            #[test]
            fn r831010_with_no_mana_left_it_stays_a_2_2_and_nothing_is_lost() {
                let mut s = scenario(json!({
                    "p1": { "hand": [TOMMY, FILLER], "library": DECK, "mana": 3 },
                    "p2": { "hand": [FILLER], "library": DECK },
                }));
                s.play(TOMMY, json!({}));
                s.expect_mana(P1, 0);
                s.expect_stats(TOMMY, json!({ "attack": 2, "health": 2 }));
            }

            #[test]
            fn r386_its_per_reads_through_param() {
                let mut s = scenario(json!({
                    "p1": { "hand": [TOMMY, FILLER], "library": DECK },
                    "p2": { "hand": [FILLER], "library": DECK },
                }));
                step_param(s.card_mut(TOMMY), "per", 1);
                s.play(TOMMY, json!({}));
                s.expect_stats(TOMMY, json!({ "attack": 6, "health": 6 }));
            }

            #[test]
            fn s6_3_end_the_turn_a_draw_2_draws_its_second_card_and_heals_then_the_turn_ends_with_every_end_of_turn_step() {
                crate::register_all();
                let mut library = vec![json!(TOMMY), json!(FILLER)];
                library.extend(DECK.iter().map(|card| json!(card)));
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [STOCKPILE, FILLER],
                        "library": library,
                        "field": [{ "def": MENACE, "lane": 1, "damage": 4 }],
                        "health": 20,
                    },
                    "p2": { "hand": [FILLER], "library": DECK },
                }));
                let menace = s.unit(P1, 1).expect("setup");
                let second = s.state().players[P1].library.get(1).map(|card| card.id.clone());
                s.play(STOCKPILE, json!({}));
                let log = s.last_events().to_vec();
                let cut = find_index(&log, |event| event.event_type() == GameEventType::TurnCutShort);
                // The second draw and the heal resolve before the turn is cut short.
                assert_eq!(s.card(second.clone().unwrap_or_default()).zone.z(), ZoneName::Hand);
                assert!(
                    cut > find_index(&log, |event| matches!(
                        event,
                        GameEvent::Drawn { instance_id, .. } if Some(instance_id) == second.as_ref()
                    ))
                );
                assert!(
                    cut > find_index(&log, |event| matches!(
                        event,
                        GameEvent::Healed { target_id, .. } if target_id == "hero-p1"
                    ))
                );
                // Every end-of-turn step ran: the Menace healed to full at the end of p1's turn.
                assert_eq!(s.card(&menace).damage, 0);
                assert_eq!(s.state().active, P2);
                s.expect_health(P1, 22);
                // R831010, R4440054: the 3 mana Stockpile left are lost and grow it to 11/11.
                let tommy = tommy_on_field(&s).map(|unit| unit.id).unwrap_or_default();
                s.expect_stats(&tommy, json!({ "attack": 11, "health": 11 }));
            }

            #[test]
            fn r415_drawn_on_the_opponent_s_turn_only_the_summon_happens() {
                // p2's Moths to the Flame makes p1's Prem Panther attack it at p2's start of turn; the Panther kills
                // it and survives, so p1 draws 2 on p2's turn — Tommy Tempo first.
                crate::register_all();
                let mut library = vec![json!(TOMMY)];
                library.extend(DECK.iter().map(|card| json!(card)));
                let mut s = scenario(json!({
                    "p1": { "hand": [FILLER], "library": library, "field": [{ "def": PANTHER, "lane": 1 }] },
                    "p2": { "hand": [FILLER, FILLER], "library": DECK, "field": [{ "def": MOTHS, "lane": 3, "damage": 10 }] },
                }));
                s.end_turn();
                let tommy = tommy_on_field(&s);
                assert!(tommy.is_some());
                let tommy_id = tommy.map(|unit| unit.id);
                assert!(matches!(
                    played_event(&s, tommy_id.as_ref()),
                    Some(GameEvent::CardPlayed { cost_paid: 0, .. })
                ));
                assert!(!cut_short(&s));
                assert!(!has_turn_ends(&s, P1));
                assert!(!has_turn_ends(&s, P2));
                assert_eq!(s.state().active, P2);
                let card = first_in_hand(&s, P2);
                s.play(card, json!({}));
                assert_eq!(s.state().active, P2);
            }

            #[test]
            fn r560_with_no_open_unit_zone_it_goes_to_the_hand_uncast_and_ends_nothing() {
                let mut s = drawn_at_start(false, json!({ "field": [MENACE, MENACE, MENACE, MENACE, MENACE] }));
                s.end_turn();
                let tommy = s.hand(P1).into_iter().find(|card| card.def_id == TOMMY);
                assert!(tommy.is_some());
                let tommy_id = tommy.map(|card| card.id);
                assert!(played_event(&s, tommy_id.as_ref()).is_none());
                assert!(!cut_short(&s));
                assert_eq!(s.state().active, P1);
                assert_eq!(s.state().phase, Phase::Main);
                // No Cry, so no mana lost.
                s.expect_mana(P1, 4);
            }

            #[test]
            fn r560_r317_with_no_open_unit_zone_and_a_full_hand_it_burns() {
                let hand = [FILLER; 10];
                let mut s = drawn_at_start(
                    false,
                    json!({ "field": [MENACE, MENACE, MENACE, MENACE, MENACE], "hand": hand }),
                );
                s.end_turn();
                let burned = s.events().iter().find(|event| event.event_type() == GameEventType::Burned);
                assert!(matches!(burned, Some(GameEvent::Burned { def_id, .. }) if def_id == TOMMY));
                assert!(!cut_short(&s));
            }

            #[test]
            fn played_from_a_hand_it_ends_nothing() {
                let mut s = scenario(json!({
                    "p1": { "hand": [TOMMY, FREE], "library": DECK },
                    "p2": { "hand": [FILLER], "library": DECK },
                }));
                s.play(TOMMY, json!({}));
                assert!(tommy_on_field(&s).is_some());
                assert!(!cut_short(&s));
                assert!(!has_turn_ends(&s, P1));
                s.play(FREE, json!({}));
                assert_eq!(s.state().active, P1);
            }

            #[test]
            fn s9_3_the_draw_that_casts_it_and_the_turn_it_cuts_short_replay_from_a_json_copy_to_the_same_hash() {
                let s = drawn_at_start(false, json!({}));
                let action = Action::new(ActionBody::EndTurn, P2, "tommy-replay");
                let thawed = round_trip(s.state());
                let live = reduce(s.state(), &action);
                assert!(live.error.is_none());
                assert!(live.events.iter().any(|event| event.event_type() == GameEventType::TurnCutShort));
                assert_eq!(live.state.active, P2);
                assert_eq!(hash_state(&reduce(&thawed, &action).state), hash_state(&live.state));
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn r415_r831010_drawn_at_the_start_of_your_turn_you_take_one_more_action_and_the_turn_ends_once_it_resolves() {
                let mut s = drawn_at_start(true, json!({ "hand": [FREE] }));
                s.end_turn();
                assert_eq!(s.state().active, P1);
                let tommy = tommy_on_field(&s).map(|unit| unit.id).unwrap_or_default();
                s.expect_stats(&tommy, json!({ "attack": 28, "health": 28 }));
                s.expect_mana(P1, 0);
                s.play(FREE, json!({}));
                assert!(cut_short(&s));
                assert_eq!(s.state().active, P2);
            }

            #[test]
            fn r415_drawn_on_the_opponent_s_turn_only_the_summon_happens_no_action_is_counted() {
                crate::register_all();
                let mut library = vec![json!({ "def": TOMMY, "radiant": true })];
                library.extend(DECK.iter().map(|card| json!(card)));
                let mut s = scenario(json!({
                    "p1": { "hand": [FILLER], "library": library, "field": [{ "def": PANTHER, "lane": 1 }] },
                    "p2": { "hand": [FILLER, FILLER], "library": DECK, "field": [{ "def": MOTHS, "lane": 3, "damage": 10 }] },
                }));
                s.end_turn();
                let tommy = tommy_on_field(&s).map(|unit| unit.id).unwrap_or_default();
                s.expect_stats(&tommy, json!({ "attack": 28, "health": 28 }));
                assert!(!has_turn_ends(&s, P1));
                assert!(!has_turn_ends(&s, P2));
                let card = first_in_hand(&s, P2);
                s.play(card, json!({}));
                assert_eq!(s.state().active, P2);
            }

            #[test]
            fn r113_r415_the_one_action_asks_a_question_the_turn_ends_once_it_is_answered_after_a_json_round_trip() {
                // The action is a free activation, Tommy's Cry having taken the mana.
                let mut s = drawn_at_start(true, json!({ "hand": [FILLER], "backrow": [THRIVE] }));
                s.end_turn();
                s.activate(THRIVE, json!({ "modes": ["reduce"] }));
                let pending = s.state().pending.clone();
                assert_eq!(pending.as_ref().map(|prompt| prompt.player_id), Some(P1));
                assert_eq!(s.state().active, P1);
                let thawed = round_trip(s.state());
                assert_eq!(&thawed, s.state());
                let pending = pending.expect("no hand prompt");
                let choice = pending.options.first().map(|option| option.selection.clone()).expect("no hand prompt");
                let action = Action::new(
                    ActionBody::Answer { choice_id: pending.id.clone(), selection: vec![choice] },
                    P1,
                    "tommy-answer",
                );
                let live = reduce(s.state(), &action);
                let frozen = reduce(&thawed, &action);
                assert!(live.error.is_none());
                assert_eq!(live.state.active, P2);
                assert!(live.events.iter().any(|event| event.event_type() == GameEventType::TurnCutShort));
                assert_eq!(hash_state(&frozen.state), hash_state(&live.state));
            }

            #[test]
            fn r415_an_attack_is_the_action() {
                let mut s = drawn_at_start(true, json!({ "field": [{ "def": MENACE, "lane": 1 }] }));
                s.end_turn();
                let attacker = unit_or_blank(&s, P1, 1);
                s.attack(attacker, "hero");
                assert_eq!(s.state().active, P2);
            }

            #[test]
            fn r415_a_position_switch_is_the_action() {
                let mut s = drawn_at_start(true, json!({ "field": [{ "def": MENACE, "lane": 1 }] }));
                s.end_turn();
                let unit = unit_or_blank(&s, P1, 1);
                s.switch_position(unit);
                assert_eq!(s.state().active, P2);
            }

            #[test]
            fn r415_an_activation_is_the_action() {
                let mut s = drawn_at_start(true, json!({ "field": [{ "def": NOSE, "lane": 1 }], "hand": [FILLER, FILLER] }));
                s.end_turn();
                let unit = unit_or_blank(&s, P1, 1);
                s.activate(unit, json!({}));
                assert!(s.events().iter().any(|event| event.event_type() == GameEventType::Activated));
                assert_eq!(s.state().active, P2);
            }

            #[test]
            fn r415_ending_the_turn_yourself_uses_it() {
                let mut s = drawn_at_start(true, json!({}));
                s.end_turn();
                s.end_turn();
                assert_eq!(s.state().active, P2);
                assert_eq!(
                    s.events().iter().filter(|event| event.event_type() == GameEventType::TurnCutShort).count(),
                    0
                );
            }

            #[test]
            fn r386_the_action_count_reads_through_param_an_upgrade_leaves_two_actions() {
                let mut s = drawn_at_start(true, json!({ "hand": [FREE, FREE] }));
                let tommy = s.state().players[P1].library.first().map(|card| card.id.clone()).expect("setup");
                step_param(find_instance_mut(s.state_mut(), &tommy).expect("setup"), "actions", 1);
                s.end_turn();
                let first = s.hand(P1).into_iter().find(|card| card.def_id == FREE).map(|card| card.id).expect("setup");
                s.play(&first, json!({}));
                assert_eq!(s.state().active, P1);
                let second = s.hand(P1).into_iter().find(|card| card.def_id == FREE).map(|card| card.id).expect("setup");
                s.play(&second, json!({}));
                assert_eq!(s.state().active, P2);
            }

            #[test]
            fn r831010_r4440054_played_from_a_hand_it_gains_6_6_for_each_mana_lost() {
                let mut s = scenario(json!({
                    "p1": { "hand": [{ "def": TOMMY, "radiant": true }, FILLER], "library": DECK },
                    "p2": { "hand": [FILLER], "library": DECK },
                }));
                s.play(TOMMY, json!({}));
                s.expect_mana(P1, 0);
                s.expect_stats(TOMMY, json!({ "attack": 10, "health": 10, "maxHealth": 10 }));
            }

            #[test]
            fn r113_the_rider_is_state_the_turn_waiting_on_its_last_action_survives_json() {
                let mut s = drawn_at_start(true, json!({}));
                s.end_turn();
                let rider = s.state().players[P1]
                    .mods
                    .iter()
                    .find(|modifier| matches!(modifier.kind, ModifierKind::TurnEnds { .. }));
                assert!(matches!(rider.map(|modifier| &modifier.kind), Some(ModifierKind::TurnEnds { actions_left: 1, .. })));
                assert_eq!(&round_trip(s.state()), s.state());
            }
        }

        /// R767000, R3996202: after v0.6.5b through v0.6.9n the Cry gave +{per} Health alone a mana lost, on both
        /// faces; its Attack stayed as printed.
        #[test]
        fn r3996202_r767000_the_script_kept_for_v0_6_9n_gains_health_alone_for_each_mana_lost() {
            crate::under_kept(TOMMY, script_v0_6_9n(), || {
                for (radiant, attack, health) in [(false, 2, 5), (true, 4, 10)] {
                    let mut s = scenario(json!({
                        "p1": { "hand": [{ "def": TOMMY, "radiant": radiant }, FILLER], "library": DECK },
                        "p2": { "hand": [FILLER], "library": DECK },
                    }));
                    s.play(TOMMY, json!({}));
                    s.expect_mana(P1, 0);
                    s.expect_stats(TOMMY, json!({ "attack": attack, "health": health }));
                }
            });
        }

        /// R767000, R3996202: through v0.6.5b the Cry gave +{per}/+{per} a mana lost, on both faces.
        #[test]
        fn r767000_r3996202_the_script_kept_for_v0_6_5b_gains_attack_and_health_for_each_mana_lost() {
            crate::under_kept(TOMMY, script_v0_6_5b(), || {
                for (radiant, grown) in [(false, 5), (true, 10)] {
                    let mut s = scenario(json!({
                        "p1": { "hand": [{ "def": TOMMY, "radiant": radiant }, FILLER], "library": DECK },
                        "p2": { "hand": [FILLER], "library": DECK },
                    }));
                    s.play(TOMMY, json!({}));
                    s.expect_mana(P1, 0);
                    s.expect_stats(TOMMY, json!({ "attack": grown, "health": grown }));
                }
            });
        }
    }
}
