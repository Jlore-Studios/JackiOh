//! S #23 Warp Disruptor (SPEC §8.10 row 23; R1849006, R1849007, R1875003, R783005, R767000, R6510002,
//! R7167002).
//! Stack, Brittle 3 (§6.1, R638). unitsNeverDefense (R1849006); +attack aura (§10.4, R1875003). Forced
//! attack on opponent summons (C #5, R1875003, R1849007, R53). The end (REVIEW A3.6, R3800004): it answers
//! each card once a turn, so a body that resummons itself as it dies (S #112, fused) and dies to the attack
//! it answered returns once and stays. R6510002: the base face is Dormant (R1839000), the Radiant face neither
//! Dormant nor Brittle, and its aura gives no First Strike.
//! R7167002: no Warp Disruptor answers an arrival that comes later in the action and turn than any Warp
//! Disruptor's answer, so a summon a forced attack's kill brings (IA #92 Hive Overseer's Drone) ends the
//! chain; `script_before_7167` keeps the endless chain for replays (R767000).

use jackioh_engine::effects::{forced_attacks, remember};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-023";

/// R1875003: the opponent's Unit this event brings onto the field: a summon onto their side, or a played
/// one once it resolves (its play's placement, §10.5 step 4, waits for that, as C #5's does).
fn arrival(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let state: &GameState = &*ctx.state;
    match event {
        GameEvent::Summoned {
            player,
            row,
            exits_from,
            instance_id,
            ..
        } => {
            if *player == ctx.controller || exits_from.is_some() {
                return None;
            }
            // R1081000: a Unit summoned in a backrow zone is a summoned Unit too.
            let unit = find_instance(state, instance_id)?;
            (*row == Row::Units || stands_in_backrow(state, unit)).then(|| instance_id.clone())
        }
        GameEvent::CardResolved {
            permanent,
            instance_id,
            ..
        } => {
            // R783005: the play as counted, so a Unit set by its Cloaked is the Trap it was set as.
            if !*permanent || played_type_of(state, event) != Some(CardType::Unit) {
                return None;
            }
            let unit = find_instance(state, instance_id)?;
            (unit.zone.z() == ZoneName::Field && unit.controller != ctx.controller)
                .then(|| instance_id.clone())
        }
        _ => None,
    }
}

fn disruptor_aura(radiant: bool) -> AuraHook {
    aura_hook(move |a| {
        let amount = param(&a, "attack");
        let controller = a.self_.controller;
        let mut entries = vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| in_units_row_or_standing(a.state, unit)),
            mod_: StatMod {
                attack: Some(amount),
                ..StatMod::default()
            },
        }];
        if radiant {
            entries.push(AuraEntry {
                applies: Box::new(move |unit: &CardInstance| {
                    unit.controller == controller && in_units_row_or_standing(a.state, unit)
                }),
                mod_: StatMod {
                    keywords: Some(vec![Keyword::FirstStrike]),
                    ..StatMod::default()
                },
            });
        }
        entries
    })
}

/// R3800004: what it keeps of answered cards: `{ "turn", "ids" }`, this turn's alone (R78 forgets the rest).
const ANSWERED: &str = "answered";

pub fn answered_this_turn(ctx: &EffectContext<'_>) -> Vec<String> {
    let Some(memory) = recalled(ctx, ANSWERED) else {
        return Vec::new();
    };
    if memory.get("turn").and_then(Value::as_i64) != Some(i64::from(ctx.state.turn)) {
        return Vec::new();
    }
    memory
        .get("ids")
        .and_then(Value::as_array)
        .map(|ids| ids.iter().filter_map(Value::as_str).map(String::from).collect())
        .unwrap_or_default()
}

pub fn unanswered(ctx: &EffectContext<'_>, arrival: Option<String>) -> Option<String> {
    arrival.filter(|id| !answered_this_turn(ctx).contains(id))
}

pub fn remember_answered(ctx: &EffectContext<'_>, target: &str) -> Effect {
    let mut ids = answered_this_turn(ctx);
    ids.push(target.to_string());
    remember(json_as(json!({
        "key": ANSWERED,
        "value": { "turn": ctx.state.turn, "ids": ids },
    })))
}

/// R7167002: Warp Disruptor and Warp Disruptor II, whose answers end a chain.
const DISRUPTORS: [&str; 2] = [ID, "stinkyscape-024"];

fn is_disruptor(def_id: &str) -> bool {
    def_id
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .any(|part| DISRUPTORS.contains(&part))
}

/// R7167002: whether `event` came later in this action, and this turn, than any Warp Disruptor's answer.
pub fn after_a_disruptor_answer(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {
    let events: &[GameEvent] = ctx.sink.events;
    let Some(at) = events.iter().rposition(|seen| seen == event) else {
        return false;
    };
    events[..at]
        .iter()
        .rev()
        .take_while(|seen| !matches!(seen, GameEvent::TurnStarted { .. }))
        .any(|seen| {
            matches!(seen, GameEvent::HookResolving { def_id, hook: HookKind::Whenever, .. } if is_disruptor(def_id))
        })
}

/// R6510002, R386: the base face's Dormant turns.
const DORMANT_TURNS: i32 = 1;

/// `first_strike`: before #6510; `once`: R3800004; `ends_chains`: R7167002.
fn disruptor_with(first_strike: bool, once: bool, dormant: Option<i32>, ends_chains: bool) -> Script {
    let arrival = move |ctx: &EffectContext<'_>, event: &GameEvent| {
        arrival(ctx, event).filter(|_| !(ends_chains && after_a_disruptor_answer(ctx, event)))
    };
    let answer = TriggerDef::new(
        "warp-disruptor",
        &[GameEventType::Summoned, GameEventType::CardResolved],
        move |ctx, event| {
            let found = arrival(ctx, event);
            let Some(target) = (if once { unanswered(ctx, found) } else { found }) else {
                return Vec::new();
            };
            let attack = forced_attacks(json_as(json!({
                "attackers": { "side": "self", "random": true },
                "target": { "instanceId": target },
            })));
            if once {
                vec![remember_answered(ctx, &target), attack]
            } else {
                vec![attack]
            }
        },
    )
    .with_when(move |ctx, event| {
        let found = arrival(ctx, event);
        if once { unanswered(ctx, found) } else { found }.is_some()
    });
    Script {
        static_flags: Some(StaticFlags {
            units_never_defense: Some(true),
            slumber: dormant.map(|turns| SlumberText {
                turns: Some(turns),
                wakes_by: None,
            }),
            ..StaticFlags::default()
        }),
        aura: Some(disruptor_aura(first_strike)),
        triggers: vec![answer],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: disruptor_with(false, true, Some(DORMANT_TURNS), true),
        radiant: disruptor_with(false, true, None, true),
    }
}

/// R767000, R7167002: as before #7167.
pub fn script_before_7167() -> CardScripts {
    CardScripts {
        base: disruptor_with(false, true, Some(DORMANT_TURNS), false),
        radiant: disruptor_with(false, true, None, false),
    }
}

/// R767000, R6510002: as before #6510.
pub fn script_before_6510() -> CardScripts {
    CardScripts {
        base: disruptor_with(false, true, None, false),
        radiant: disruptor_with(true, true, None, false),
    }
}

/// R767000, R3800004: through v0.6.3 it answered every arrival, repeats included.
pub fn script_v0_6_3() -> CardScripts {
    CardScripts {
        base: disruptor_with(false, false, None, false),
        radiant: disruptor_with(true, false, None, false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_before_6510};

    const STRATOS: &str = "stinkyscape-068";
    const GREASER: &str = "stand-in (2) 7/7 R21/21";
    /// R3800004: outlives two trades with a Vanilla under the aura (R6510002).
    const TANK: &str = "stand-in (2) 7/30";
    const ATTACK: i32 = 2;
    const NO_DEFENSE: &str = "cannot be in Defense Position";

    /// Played and woken (R6510002).
    fn played(radiant: bool, mine: Value, theirs: Value, hand: Value) -> Scenario {
        let mut s = arrived(radiant, mine, theirs, hand);
        let disruptor = s.backrow(P1, 1).expect("played").id;
        let live = s.card_mut(disruptor.as_str());
        live.slumber = None;
        live.awakened = Some(true);
        s
    }

    /// Played, Dormant (R6510002).
    fn arrived(radiant: bool, mine: Value, theirs: Value, hand: Value) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "warp-disruptor",
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "field": mine,
                "library": crate::filler(6),
                "mana": 10,
            },
            "p2": { "hand": hand, "field": theirs, "library": crate::filler(6), "mana": 10 },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn forced(s: &Scenario) -> Vec<(String, String)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AttackDeclared {
                    attacker_id,
                    target_id,
                    forced: true,
                    ..
                } => Some((attacker_id.clone(), target_id.clone())),
                _ => None,
            })
            .collect()
    }

    fn their_turn(s: &mut Scenario) {
        s.end_turn();
        s.state_mut().players[P2].mana.current = 10;
    }

    mod base {
        use super::*;

        #[test]
        fn r1849006_no_unit_of_either_side_switches_to_defense() {
            let mut s = played(false, json!([VANILLA]), json!([VANILLA]), json!([FILLER]));
            let mine = s.unit_at(P1, 1);
            s.expect_refused_with(|s| s.switch_position(&mine), NO_DEFENSE);
            their_turn(&mut s);
            let theirs = s.unit_at(P2, 1);
            s.expect_refused_with(|s| s.switch_position(&theirs), NO_DEFENSE);
        }

        /// The switch waits out its Dormant turn (R6510002): it comes as the aura wakes.
        #[test]
        fn r1849006_a_unit_in_defense_switches_to_attack_as_its_aura_wakes() {
            let mut s = arrived(
                false,
                json!([{ "def": MOTHS, "position": "DEF" }]),
                json!([{ "def": MOTHS, "position": "DEF" }]),
                json!([FILLER]),
            );
            assert_eq!(
                s.unit_at(P1, 1).position,
                Some(Position::Def),
                "no aura while Dormant"
            );
            their_turn(&mut s);
            s.end_turn();
            assert_eq!(s.unit_at(P1, 1).position, Some(Position::Atk));
            assert_eq!(s.unit_at(P2, 1).position, Some(Position::Atk));
        }

        #[test]
        fn r1875003_every_unit_of_both_sides_has_2_more_attack() {
            let s = played(false, json!([VANILLA]), json!([VANILLA]), json!([FILLER]));
            assert_eq!(s.stats(s.unit_at(P1, 1).id.as_str()).attack, 4 + ATTACK);
            assert_eq!(s.stats(s.unit_at(P2, 1).id.as_str()).attack, 4 + ATTACK);
        }

        /// R783005: a Unit set face-down by its Cloaked is a Trap play.
        #[test]
        fn r783005_a_unit_set_face_down_by_its_cloaked_is_not_attacked() {
            let mut s = played(
                false,
                json!([{ "def": MOTHS, "lane": 1 }, { "def": MOTHS, "lane": 2 }]),
                json!([]),
                json!([crate::CLOAKED_UNIT, FILLER]),
            );
            their_turn(&mut s);
            crate::set_cloaked(&mut s, P2, crate::CLOAKED_UNIT, 3);
            assert!(forced(&s).is_empty(), "{:?}", forced(&s));
        }

        #[test]
        fn r1875003_a_played_enemy_unit_is_attacked_once_it_resolves_by_one_random_unit() {
            let mut s = played(
                false,
                json!([{ "def": MOTHS, "lane": 1 }, { "def": MOTHS, "lane": 2 }]),
                json!([]),
                json!([VANILLA, FILLER]),
            );
            let mine = [s.unit_at(P1, 1).id, s.unit_at(P1, 2).id];
            their_turn(&mut s);
            let cursor = s.state().rng_cursor;
            s.play(VANILLA, json!({ "zone": 3 }));
            let attacks = forced(&s);
            assert_eq!(attacks.len(), 1, "one of them attacks");
            assert!(mine.contains(&attacks[0].0));
            assert_eq!(attacks[0].1, s.card(VANILLA).id);
            let types: Vec<GameEventType> = s.last_events().iter().map(GameEvent::event_type).collect();
            let resolved = types.iter().position(|t| *t == GameEventType::CardResolved);
            let declared = types.iter().position(|t| *t == GameEventType::AttackDeclared);
            assert!(resolved < declared, "{types:?}");
            assert_eq!(s.state().rng_cursor, cursor + 1);
        }

        #[test]
        fn r1849007_a_flying_arrival_draws_only_a_flying_attacker() {
            let mut s = played(
                false,
                json!([{ "def": VANILLA, "lane": 1 }, { "def": STRATOS, "lane": 2 }, { "def": VANILLA, "lane": 3 }]),
                json!([]),
                json!([STRATOS, FILLER]),
            );
            let flyer = s.unit_at(P1, 2).id;
            their_turn(&mut s);
            s.play(STRATOS, json!({ "zone": 1 }));
            assert_eq!(
                forced(&s)
                    .into_iter()
                    .map(|(attacker, _)| attacker)
                    .collect::<Vec<_>>(),
                vec![flyer]
            );
        }

        #[test]
        fn r1849007_with_none_able_nothing_happens_and_the_rng_does_not_move() {
            let mut s = played(false, json!([VANILLA]), json!([]), json!([STRATOS, FILLER]));
            their_turn(&mut s);
            let cursor = s.state().rng_cursor;
            s.play(STRATOS, json!({ "zone": 1 }));
            assert!(forced(&s).is_empty());
            assert_eq!(s.state().rng_cursor, cursor);
        }

        #[test]
        fn its_own_sides_play_is_not_answered() {
            let mut s = crate::scenario(json!({
                "p1": {
                    "hand": [ID, VANILLA, FILLER],
                    "field": [{ "def": VANILLA, "lane": 1 }],
                    "library": crate::filler(4),
                    "mana": 10,
                },
                "p2": { "field": [{ "def": VANILLA, "lane": 1 }], "library": crate::filler(4) },
            }));
            s.play(ID, json!({ "zone": 1 }));
            s.play(VANILLA, json!({ "zone": 2 }));
            assert!(forced(&s).is_empty());
        }

        #[test]
        fn r638_brittle_3_destroys_it_in_time() {
            let mut s = played(false, json!([]), json!([]), json!([FILLER]));
            for _ in 0..3 {
                crate::next_turn_of(&mut s, P1);
            }
            s.expect_in_zone(ID, "graveyard");
        }

        #[test]
        fn r6510002_it_enters_dormant_its_aura_and_answer_off_until_its_controllers_next_turn() {
            let mut s = arrived(false, json!([MOTHS]), json!([VANILLA]), json!([VANILLA, FILLER]));
            let disruptor = s.backrow(P1, 1).expect("played").id;
            assert!(s.card(disruptor.as_str()).slumber.is_some(), "Dormant");
            assert_eq!(
                s.stats(s.unit_at(P2, 1).id.as_str()).attack,
                4,
                "no aura while Dormant"
            );
            their_turn(&mut s);
            s.play(VANILLA, json!({ "zone": 3 }));
            assert!(forced(&s).is_empty(), "no answer while Dormant");
            s.end_turn();
            assert!(
                s.card(disruptor.as_str()).slumber.is_none(),
                "awake at its controller's next turn"
            );
            assert_eq!(s.stats(s.unit_at(P2, 1).id.as_str()).attack, 4 + ATTACK);
        }

        #[test]
        fn r767000_r6510002_the_kept_script_enters_awake() {
            under_kept(ID, script_before_6510(), || {
                let s = arrived(false, json!([VANILLA]), json!([]), json!([FILLER]));
                assert!(s.backrow(P1, 1).expect("played").slumber.is_none());
                assert_eq!(s.stats(s.unit_at(P1, 1).id.as_str()).attack, 4 + ATTACK);
            });
        }

        #[test]
        fn attack_reads_through_param() {
            let mut s = played(false, json!([VANILLA]), json!([]), json!([FILLER]));
            let disruptor = s.backrow(P1, 1).expect("played").id;
            assert_eq!(crate::upgrade_number(&mut s, &disruptor, "attack"), ATTACK + 1);
            assert_eq!(s.stats(s.unit_at(P1, 1).id.as_str()).attack, 4 + ATTACK + 1);
        }
    }

    mod radiant {
        use super::*;

        fn first_strike(s: &Scenario, id: &str) -> bool {
            unit_has(s.state(), s.card(id), KeywordKind::FirstStrike)
        }

        #[test]
        fn r6510002_it_enters_awake_gives_no_first_strike_and_is_never_brittle() {
            let mut s = arrived(true, json!([VANILLA]), json!([VANILLA]), json!([FILLER]));
            assert!(
                s.backrow(P1, 1).expect("played").slumber.is_none(),
                "never Dormant"
            );
            assert!(!first_strike(&s, &s.unit_at(P1, 1).id));
            assert_eq!(s.stats(s.unit_at(P2, 1).id.as_str()).attack, 4 + ATTACK);
            for _ in 0..4 {
                crate::next_turn_of(&mut s, P1);
            }
            s.expect_in_zone(ID, "field");
        }

        #[test]
        fn r6510002_the_forced_attack_trades_blows() {
            let mut s = played(true, json!([GREASER]), json!([]), json!([VANILLA, FILLER]));
            let mine = s.unit_at(P1, 1).id;
            their_turn(&mut s);
            s.play(VANILLA, json!({ "zone": 1 }));
            s.expect_in_zone(VANILLA, "graveyard");
            // The 7/7's 9 Attack kills the 4/4, and the 4/4's 6 Attack strikes back.
            s.expect_stats(mine.as_str(), json!({ "health": 7 - (4 + ATTACK) }));
        }

        #[test]
        fn r767000_r1875003_the_kept_script_gives_its_controllers_units_first_strike() {
            under_kept(ID, script_before_6510(), || {
                let s = played(true, json!([VANILLA]), json!([VANILLA]), json!([FILLER]));
                assert!(first_strike(&s, &s.unit_at(P1, 1).id));
                assert!(!first_strike(&s, &s.unit_at(P2, 1).id));
            });
        }
    }

    /// R3800004: daily fuzz seed 9999's loop: S #112's "Death: Resummon this at Stage 1" fused in died to
    /// a Radiant Warp Disruptor's forced attack, which First Strike made safe; every return was answered again.
    mod r3800004_it_answers_each_card_once_a_turn {
        use super::*;

        const JOB_APPLICATION: &str = "stinkyscape-112";

        fn self_resummoning(s: &mut Scenario) -> String {
            let id = s.unit_at(P2, 1).id;
            crate::run_as(
                s,
                jackioh_engine::effects::fuse_cards(json_as(json!({
                    "instanceIds": [id],
                    "defIds": [JOB_APPLICATION],
                    "targetInstanceId": id,
                }))),
                P2,
            );
            assert!(s.card(id.as_str()).def_id.starts_with("t-"), "fused");
            id
        }

        fn deaths_of(s: &Scenario, id: &str) -> usize {
            s.last_events()
                .iter()
                .filter(
                    |event| matches!(event, GameEvent::Destroyed { instance_id, .. } if instance_id == id),
                )
                .count()
        }

        fn kill(s: &mut Scenario, mine: &str, body: &str) {
            s.attack(mine, body);
            assert_eq!(
                deaths_of(s, body),
                2,
                "it died to the attack and to the one answer"
            );
            assert_eq!(forced(s), vec![(mine.to_string(), body.to_string())]);
            s.expect_in_zone(body, "field");
            assert!(s.state().result.is_none());
        }

        #[test]
        fn r3800004_a_self_resummoning_unit_it_kills_is_answered_once_and_stays() {
            let mut s = played(true, json!([TANK]), json!([VANILLA]), json!([FILLER]));
            let mine = s.unit_at(P1, 1).id;
            let body = self_resummoning(&mut s);
            kill(&mut s, &mine, &body);
            // Two blows back from the 4/4 (R6510002).
            s.expect_stats(mine.as_str(), json!({ "health": 30 - 2 * (4 + ATTACK) }));
        }

        #[test]
        fn r3800004_a_card_answered_on_an_earlier_turn_is_answered_again() {
            let mut s = played(true, json!([TANK]), json!([VANILLA]), json!([FILLER]));
            let mine = s.unit_at(P1, 1).id;
            let body = self_resummoning(&mut s);
            kill(&mut s, &mine, &body);
            s.end_turn();
            s.end_turn();
            kill(&mut s, &mine, &body);
        }
    }
    /// R7167002: seed 14788's chain, IA #92 Hive Overseer summoning a Drone for each Unit the answer kills.
    mod r7167002_no_disruptor_answers_what_an_answer_brings {
        use super::*;

        const OVERSEER: &str = "infiniteassault-092";
        const DRONE: &str = "infiniteassault-004-1";
        const ONE: &str = "stand-in (1) 1/1";

        fn drones(s: &Scenario) -> usize {
            active_units_of(s.state(), P2)
                .into_iter()
                .filter(|unit| unit.def_id == DRONE)
                .count()
        }

        fn drone_attacked(s: &Scenario) -> bool {
            let summoned: Vec<String> = s
                .last_events()
                .iter()
                .filter_map(|event| match event {
                    GameEvent::Summoned {
                        instance_id, def_id, ..
                    } if def_id == DRONE => Some(instance_id.clone()),
                    _ => None,
                })
                .collect();
            forced(s).iter().any(|(_, target)| summoned.contains(target))
        }

        fn chain_ends(radiant: bool, mine: Value) -> Scenario {
            let mut s = played(radiant, mine, json!([OVERSEER]), json!([ONE, ONE]));
            their_turn(&mut s);
            s.play(ONE, json!({ "zone": 2 }));
            assert!(!forced(&s).is_empty(), "the played Unit is answered");
            assert!(!drone_attacked(&s), "the Drone its kill brought is not");
            assert_eq!(drones(&s), 1, "one Drone stands");
            s
        }

        #[test]
        fn r7167002_base_a_drone_its_kill_brings_is_not_answered() {
            chain_ends(false, json!([TANK]));
        }

        #[test]
        fn r7167002_radiant_a_drone_its_kill_brings_is_not_answered() {
            chain_ends(true, json!([TANK]));
        }

        #[test]
        fn r7167002_with_two_disruptors_neither_answers_it() {
            chain_ends(true, json!([TANK, { "def": "stinkyscape-024", "radiant": true }]));
        }

        #[test]
        fn r7167002_an_arrival_in_a_later_action_is_still_answered() {
            let mut s = chain_ends(true, json!([TANK]));
            s.play(ONE, json!({ "zone": 3 }));
            assert!(!forced(&s).is_empty(), "a new action's arrival is answered");
        }

        #[test]
        fn r767000_r7167002_the_kept_script_answers_the_drone_too() {
            under_kept(ID, super::super::script_before_7167(), || {
                let mut s = played(true, json!([TANK]), json!([OVERSEER]), json!([ONE]));
                their_turn(&mut s);
                s.play(ONE, json!({ "zone": 2 }));
                assert!(drone_attacked(&s), "before R7167002 the Drone is answered too");
            });
        }
    }
}
