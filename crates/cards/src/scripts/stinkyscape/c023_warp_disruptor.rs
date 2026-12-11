//! S #23 Warp Disruptor (SPEC §8.10 row 23; R1849006, R1849007, R1875003, R783005, R767000, R6510002).
//! Stack, Brittle 3 (§6.1, R638). unitsNeverDefense (R1849006); +attack aura (§10.4, R1875003). Forced
//! attack on opponent summons (C #5, R1875003, R1849007, R53). The end (REVIEW A3.6, R3800004): it answers
//! each card once a turn, so a body that resummons itself as it dies (S #112, fused) and dies to the attack
//! it answered returns once and stays. R6510002: since issue #6510 the base face enters Dormant for its declared
//! `dormant` turns (R1839000), and the Radiant face is the base face without Dormant and Brittle, its First
//! Strike gone; `script_before_6510` keeps both faces as they were (R767000).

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

/// R6510002: "Dormant for 1 turn", the printed countdown its declared `dormant` tunes (R386).
const DORMANT_TURNS: i32 = 1;

/// `first_strike`, the Radiant aura before #6510; `once`, R3800004; `dormant`, the base face's countdown.
fn disruptor_with(first_strike: bool, once: bool, dormant: Option<i32>) -> Script {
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
        base: disruptor_with(false, true, Some(DORMANT_TURNS)),
        radiant: disruptor_with(false, true, None),
    }
}

/// R767000, R6510002: before issue #6510 neither face slept and the Radiant one gave First Strike.
pub fn script_before_6510() -> CardScripts {
    CardScripts {
        base: disruptor_with(false, true, None),
        radiant: disruptor_with(true, true, None),
    }
}

/// R767000, R3800004: through v0.6.3 it answered every arrival, repeats included.
pub fn script_v0_6_3() -> CardScripts {
    CardScripts {
        base: disruptor_with(false, false, None),
        radiant: disruptor_with(true, false, None),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_before_6510};

    const STRATOS: &str = "stinkyscape-068";
    const GREASER: &str = "stand-in (2) 7/7 R21/21";
    /// R3800004: outlives two trades with a Vanilla under the aura, First Strike gone (R6510002).
    const TANK: &str = "stand-in (2) 7/30";
    const ATTACK: i32 = 2;
    const NO_DEFENSE: &str = "cannot be in Defense Position";

    /// Played and awake: the base face's Dormant (R6510002) is woken, so its aura and answer are on.
    fn played(radiant: bool, mine: Value, theirs: Value, hand: Value) -> Scenario {
        let mut s = arrived(radiant, mine, theirs, hand);
        let disruptor = s.backrow(P1, 1).expect("played").id;
        let live = s.card_mut(disruptor.as_str());
        live.slumber = None;
        live.awakened = Some(true);
        s
    }

    /// Played as it arrives, the base face Dormant (R6510002).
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

        #[test]
        fn r1849006_a_unit_in_defense_switches_to_attack_as_it_arrives() {
            let s = played(
                false,
                json!([{ "def": MOTHS, "position": "DEF" }]),
                json!([{ "def": MOTHS, "position": "DEF" }]),
                json!([FILLER]),
            );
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
            // Two blows back from the 4/4 under the aura: no First Strike since #6510 (R6510002).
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
}
