//! SPEC §8.16 VG #162 Joule (R5865100, R5865990, R7772002, R7777002, R8389004, R767000).
//! Jump: `move_to_lane` to a declared open zone of its row, or since issue #8389 an empty Locked one (`lockedOk`,
//! R8389004); the base face goes to Attack Position until its turn ends (R7777002). Blast: Pierce damage to
//! each Unit in its lane, itself included. `script_before_balance_vg_i` keeps the open zones alone for replays.
//! R3546001, R5865215: Blast meets a GIGA or wide Unit once from any of its lanes; a GIGA Joule Blasts both.

use jackioh_engine::giga::{lanes_of, occupant_at};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-162";

const JUMP: &str = "jump";
const BLAST: &str = "blast";
const BACK_STEP: &str = "jouleBack";
const CARD_KEY: &str = "card";
/// The check `target_checks` reads: only an open zone is offered, so it keeps the unit row's.
const UNIT_ZONE: &str = "unitZone";
const BLAST_DAMAGE: i32 = 4;
const RADIANT_BLAST_DAMAGE: i32 = 8;
const NEAR_ARMOR: i32 = 5;
const RADIANT_NEAR_ARMOR: i32 = 10;

fn instance(id: &str) -> Value {
    json!({ "of": "instance", "instanceId": id })
}

fn jump(ctx: &mut EffectContext<'_>, to_attack: bool) -> Vec<Effect> {
    let Some(me) = ctx.live_self().cloned() else {
        return vec![];
    };
    let Some(lane) = ctx.targets.iter().find_map(|selection| match selection {
        Selection::Zone {
            row: Row::Units,
            lane,
            ..
        } => Some(*lane),
        _ => None,
    }) else {
        return vec![];
    };
    let mut effects = vec![move_to_lane(MoveToLaneArgs {
        target: json_as(instance(&me.id)),
        lane,
    })];
    if !to_attack {
        return effects;
    }
    let was_defending = unit_view(ctx.state, &me).position == Position::Def;
    effects.push(switch_position_of(SwitchPositionOfArgs {
        to: Some(Position::Atk),
        target: json_as(instance(&me.id)),
    }));
    if was_defending {
        effects.push(delay(json_as(json!({
            "at": { "phase": "end", "player": "self" },
            "step": BACK_STEP,
            "hook": RESUME_HOOK,
            "data": { CARD_KEY: me.id },
            "watch": me.id,
        }))));
    }
    effects
}

/// R7777002: back to Defense Position as the turn it jumped ends.
fn back_step(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let Some(card) = ctx.data.get(CARD_KEY).and_then(Value::as_str).map(str::to_string) else {
        return vec![];
    };
    vec![switch_position_of(SwitchPositionOfArgs {
        to: Some(Position::Def),
        target: json_as(instance(&card)),
    })]
}

/// The cards Blast meets, the active player's first.
type Struck = fn(&GameState, &CardInstance) -> Vec<CardInstance>;

fn in_its_lanes(state: &GameState, me: &CardInstance) -> Vec<CardInstance> {
    let mut met: Vec<CardInstance> = Vec::new();
    for player in [state.active, opponent_of(state.active)] {
        for lane in lanes_of(me) {
            let slot = ZoneSlot {
                player,
                row: Row::Units,
                lane,
            };
            if let Some(card) = occupant_at(state, slot)
                && met.iter().all(|other| other.id != card.id)
            {
                met.push(card.clone());
            }
        }
    }
    met
}

/// R767000: before #8820.
fn in_first_lane(state: &GameState, me: &CardInstance) -> Vec<CardInstance> {
    let Some(lane) = slot_of(state, me).map(|slot| slot.lane) else {
        return vec![];
    };
    [state.active, opponent_of(state.active)]
        .into_iter()
        .filter_map(|player| {
            card_at(
                state,
                ZoneSlot {
                    player,
                    row: Row::Units,
                    lane,
                },
            )
        })
        .cloned()
        .collect()
}

fn blast(ctx: &mut EffectContext<'_>, amount: i32, struck: Struck) -> Vec<Effect> {
    let Some(me) = ctx.live_self() else {
        return vec![];
    };
    struck(ctx.state, me)
        .into_iter()
        .filter(|card| card_type_of(ctx.state, card) == CardType::Unit)
        .map(|card| {
            damage(json_as(
                json!({ "to": instance(&card.id), "amount": amount, "ignoreArmor": true }),
            ))
        })
        .collect()
}

fn activation(id: &str, label: &str, targets: Vec<TargetDecl>, run: Hook) -> ActivationDecl {
    ActivationDecl {
        id: id.to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(1),
        cost: None,
        targets,
        modes: vec![],
        can_activate: None,
        has: None,
        run,
    }
}

fn joule(radiant: bool, locked_ok: bool, struck: Struck) -> Script {
    let amount = if radiant {
        RADIANT_BLAST_DAMAGE
    } else {
        BLAST_DAMAGE
    };
    let near_armor = if radiant { RADIANT_NEAR_ARMOR } else { NEAR_ARMOR };
    let jump_label = if radiant {
        "Jump to another lane"
    } else {
        "Jump to another lane and switch to Attack Position for the rest of your turn"
    };
    Script {
        static_flags: Some(json_as(json!({ "nearAttackArmor": near_armor }))),
        activations: vec![
            activation(
                JUMP,
                jump_label,
                vec![TargetDecl::zone(1, 1, {
                    let mut filter = json!({ "side": "ally", "of": ["zone"], "check": UNIT_ZONE });
                    if locked_ok {
                        filter["lockedOk"] = json!(true);
                    }
                    filter
                })],
                hook(move |ctx| jump(ctx, !radiant)),
            ),
            activation(
                BLAST,
                "Deal damage with Pierce to every Unit in this lane",
                vec![],
                hook(move |ctx| {
                    let amount = param_or(&*ctx, "damage", amount);
                    blast(ctx, amount, struck)
                }),
            ),
        ],
        target_checks: IndexMap::from([(
            UNIT_ZONE,
            target_check(|args| matches!(args.selection, Selection::Zone { row: Row::Units, .. })),
        )]),
        resume: IndexMap::from([(BACK_STEP, hook(back_step))]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: joule(false, true, in_its_lanes),
        radiant: joule(true, true, in_its_lanes),
    }
}

pub fn script_before_8820() -> CardScripts {
    CardScripts {
        base: joule(false, true, in_first_lane),
        radiant: joule(true, true, in_first_lane),
    }
}

pub fn script_before_balance_vg_i() -> CardScripts {
    CardScripts {
        base: joule(false, false, in_first_lane),
        radiant: joule(true, false, in_first_lane),
    }
}

#[cfg(test)]
mod tests {
    use super::{BLAST_DAMAGE, ID, NEAR_ARMOR, RADIANT_BLAST_DAMAGE, RADIANT_NEAR_ARMOR};
    use crate::testing::*;

    const ARMORED: &str = "stand-in (1) 1/30 Armor 9";

    /// p1's Joule (`radiant` its face) in lane 2 in `position`, p2's armored Unit across it.
    fn board(radiant: bool, position: &str) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "joule",
            "p1": {
                "field": [
                    { "def": ID, "radiant": radiant, "lane": 2, "position": position },
                    { "def": ARMORED, "lane": 3 },
                ],
                "hand": [FILLER],
                "library": crate::filler(6),
            },
            "p2": {
                "field": [{ "def": ARMORED, "lane": 2 }, { "def": ARMORED, "lane": 3 }],
                "hand": [FILLER],
                "library": crate::filler(6),
            },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn joule(s: &Scenario) -> CardInstance {
        s.card(ID).clone()
    }

    fn jump_to(s: &mut Scenario, lane: i32) {
        s.activate(
            ID,
            json!({ "ability": "jump", "targets": [{ "pick": "zone", "player": "p1", "row": "units", "lane": lane }] }),
        );
    }

    #[test]
    fn base_jump_moves_it_into_attack_position_until_its_turn_ends() {
        let mut s = board(false, "DEF");
        jump_to(&mut s, 5);
        let me = joule(&s);
        assert_eq!(s.unit(P1, 5).map(|card| card.id), Some(me.id.clone()));
        assert_eq!(s.stats(&me.id).position, Position::Atk);
        s.end_turn();
        assert_eq!(s.stats(&me.id).position, Position::Def);
    }

    #[test]
    fn radiant_jump_moves_it_and_keeps_its_position() {
        let mut s = board(true, "DEF");
        jump_to(&mut s, 5);
        let me = joule(&s);
        assert_eq!(s.unit(P1, 5).map(|card| card.id), Some(me.id.clone()));
        assert_eq!(s.stats(&me.id).position, Position::Def);
    }

    /// R7777002: a Joule already in Attack Position stays there after its turn ends.
    #[test]
    fn r7777002_an_attacking_joule_stays_in_attack_position() {
        let mut s = board(false, "ATK");
        jump_to(&mut s, 5);
        let me = joule(&s);
        s.end_turn();
        assert_eq!(s.stats(&me.id).position, Position::Atk);
    }

    #[test]
    fn jump_takes_only_an_open_zone_of_its_own_unit_row() {
        let mut s = board(false, "DEF");
        s.expect_refused(|s| {
            jump_to(s, 3);
            s
        });
        s.expect_refused(|s| {
            s.activate(
                ID,
                json!({ "ability": "jump", "targets": [{ "pick": "zone", "player": "p2", "row": "units", "lane": 5 }] }),
            )
        });
    }

    #[test]
    fn r8389004_jump_may_land_in_an_empty_locked_zone_which_stays_locked() {
        for radiant in [false, true] {
            let mut s = board(radiant, "ATK");
            s.state_mut().players.p1.locks.units[4] = true;
            jump_to(&mut s, 5);
            assert_eq!(s.unit_at(P1, 5).def_id, ID, "radiant {radiant}: it jumped into the Locked zone");
            assert!(s.state().players.p1.locks.units[4], "radiant {radiant}: the zone stays Locked");
        }
    }

    /// R5865990, R3554001 (#8559): a wide Unit beneath Joule cannot land in a lane its three zones do not fit, so
    /// the pile stays whole where it was, as a taken zone leaves it, and nothing panics.
    #[test]
    fn r5865990_a_pile_whose_wide_unit_beneath_cannot_land_stays_whole() {
        const MR_WIDE: &str = "vainglorious-071";
        for radiant in [false, true] {
            let mut s = crate::scenario(json!({
                "seed": "joule-wide",
                "p1": {
                    "field": [
                        { "def": MR_WIDE, "lane": 2 },
                        { "def": ARMORED, "lane": 4 },
                        { "def": ID, "radiant": radiant, "lane": 5, "position": "DEF" },
                    ],
                    "hand": [FILLER],
                    "library": crate::filler(6),
                },
                "p2": { "hand": [FILLER], "library": crate::filler(6) },
            }));
            // Joule set atop Mr. Wide's zone, as a stack puts a Unit on a pile.
            let side = &mut s.state_mut().players.p1;
            let mut pile = side.units[4].take().expect("Joule in lane 5");
            let mut beneath = side.units[1].take().expect("Mr. Wide in lane 2");
            // Stamped as entering the field stamps it (R5865215); the scenario sets the card down unstamped.
            beneath[0].wide = Some(true);
            pile[0].zone = beneath[0].zone.clone();
            pile.extend(beneath);
            side.units[1] = Some(pile);
            let ids = |s: &Scenario| -> Vec<Option<Vec<String>>> {
                s.state().players.p1.units.iter()
                    .map(|pile| pile.as_ref().map(|pile| pile.iter().map(|card| card.def_id.clone()).collect()))
                    .collect()
            };
            let before = ids(&s);
            // Lane 3 is open, but Mr. Wide would stand in lanes 3 to 5, and lane 4 is taken.
            jump_to(&mut s, 3);
            assert_eq!(ids(&s), before, "radiant {radiant}: the pile stays whole in lane 2");
            assert!(
                !s.last_events().iter().any(|event| matches!(event, GameEvent::UnitMoved { .. })),
                "radiant {radiant}: no unitMoved"
            );
        }
    }

    fn blast_pierces_every_unit_in_its_lane(radiant: bool, amount: i32) {
        let mut s = board(radiant, "DEF");
        let me = joule(&s);
        let health = s.stats(&me.id).health;
        let across = s.unit_at(P2, 2).id;
        let beside = s.unit_at(P2, 3).id;
        s.activate(ID, json!({ "ability": "blast" }));
        assert_eq!(s.stats(&across).health, 30 - amount, "Armor 9 does not stop it");
        assert_eq!(s.stats(&beside).health, 30);
        assert_eq!(s.stats(&me.id).health, health - amount);
    }

    #[test]
    fn base_blast_deals_4_with_pierce_to_every_unit_in_its_lane() {
        blast_pierces_every_unit_in_its_lane(false, BLAST_DAMAGE);
    }

    #[test]
    fn radiant_blast_deals_8_with_pierce_to_every_unit_in_its_lane() {
        blast_pierces_every_unit_in_its_lane(true, RADIANT_BLAST_DAMAGE);
    }

    #[test]
    fn each_activate_runs_once_a_turn() {
        let mut s = board(false, "DEF");
        s.activate(ID, json!({ "ability": "blast" }));
        s.expect_refused(|s| s.activate(ID, json!({ "ability": "blast" })));
    }

    const STRIKER: &str = "stand-in (1) 10/40";
    const STRIKE: i32 = 10;

    fn struck_from(radiant: bool, lane: i32) -> i32 {
        let mut s = crate::scenario(json!({
            "seed": "joule-armor",
            "p1": {
                "field": [{ "def": ID, "radiant": radiant, "lane": 2 }],
                "hand": [FILLER],
                "library": crate::filler(4),
            },
            "p2": { "field": [{ "def": STRIKER, "lane": lane }], "hand": [FILLER], "library": crate::filler(4) },
        }));
        s.end_turn();
        let me = s.card(ID).id.clone();
        let health = s.stats(&me).health;
        let striker = s.unit_at(P2, lane).id;
        s.attack(striker.as_str(), me.as_str());
        health - s.stats(&me).health
    }

    #[test]
    fn r7772002_base_has_armor_5_against_attackers_from_its_own_and_adjacent_lanes() {
        assert_eq!(struck_from(false, 2), STRIKE - NEAR_ARMOR);
        assert_eq!(struck_from(false, 3), STRIKE - NEAR_ARMOR);
        assert_eq!(struck_from(false, 5), STRIKE);
    }

    #[test]
    fn r7772002_radiant_has_armor_10_against_attackers_from_its_own_and_adjacent_lanes() {
        assert_eq!(struck_from(true, 1), STRIKE - RADIANT_NEAR_ARMOR);
        assert_eq!(struck_from(true, 4), STRIKE);
    }

    #[test]
    fn r7772002_the_forecast_reads_its_armor_against_a_cleave_beside_it() {
        let mut s = crate::scenario(json!({
            "seed": "joule-cleave",
            "p1": {
                "field": [{ "def": ID, "lane": 2 }, { "def": ARMORED, "lane": 3 }],
                "hand": [FILLER],
                "library": crate::filler(4),
            },
            "p2": {
                "field": [{ "def": "stand-in (1) 10/40 Cleave", "lane": 3 }],
                "hand": [FILLER],
                "library": crate::filler(4),
            },
        }));
        s.end_turn();
        let me = s.card(ID).id.clone();
        let wall = s.unit_at(P1, 3).id;
        let cleaver = s.unit_at(P2, 3).id;
        let forecast = jackioh_engine::query::combat_forecast(s.state(), P2);
        let entry = must(
            forecast.attacks.into_iter().find(|entry| entry.attacker_id == cleaver && entry.target_id == wall),
            "the attack's forecast",
        );
        let splash = must(entry.splash.into_iter().find(|hit| hit.instance_id == me), "the splash on Joule");
        let health = s.stats(&me).health;
        s.attack(cleaver.as_str(), wall.as_str());
        assert_eq!(health - s.stats(&me).health, STRIKE - NEAR_ARMOR);
        assert_eq!(splash.dealt, STRIKE - NEAR_ARMOR);
    }

    const WIDE: &str = "vainglorious-071";
    const GIGA_BODY: &str = "stand-in (1) 0/30 GIGA";

    /// p1's Joule (`radiant` its face) in `lane`, p2's side `enemy`.
    fn blast_board(radiant: bool, lane: i32, enemy: Value) -> Scenario {
        crate::weapon_board(
            "joule-lanes",
            json!({ "field": [{ "def": ID, "radiant": radiant, "lane": lane, "position": "DEF" }] }),
            json!({ "field": enemy }),
        )
    }

    fn amount(radiant: bool) -> i32 {
        if radiant { RADIANT_BLAST_DAMAGE } else { BLAST_DAMAGE }
    }

    /// p2's Mr. Wide in lanes 1 to 3; how often and how hard Blast from `lane` hits him.
    fn blast_at_wide(radiant: bool, lane: i32) -> (usize, i32) {
        let mut s = blast_board(radiant, lane, json!([{ "def": WIDE, "lane": 1 }]));
        let wide = s.unit_at(P2, 1).id;
        crate::stamp_wide(&mut s, &wide);
        let health = s.stats(&wide).health;
        s.activate(ID, json!({ "ability": "blast" }));
        (crate::hits_on(&s, &wide), health - s.stats(&wide).health)
    }

    #[test]
    fn r5865215_blast_hits_a_wide_unit_from_each_lane_it_fills_once() {
        for radiant in [false, true] {
            for lane in [1, 2, 3] {
                assert_eq!(blast_at_wide(radiant, lane), (1, amount(radiant)), "radiant {radiant}, lane {lane}");
            }
            assert_eq!(blast_at_wide(radiant, 5), (0, 0), "radiant {radiant}");
        }
    }

    #[test]
    fn r3546001_blast_hits_a_giga_unit_from_both_its_lanes() {
        for radiant in [false, true] {
            for (lane, hits) in [(2, 1), (3, 1), (4, 0)] {
                let mut s = blast_board(radiant, lane, json!([{ "def": GIGA_BODY, "lane": 2 }]));
                let giga = s.unit_at(P2, 2).id;
                s.activate(ID, json!({ "ability": "blast" }));
                assert_eq!(crate::hits_on(&s, &giga), hits, "radiant {radiant}, lane {lane}");
            }
        }
    }

    #[test]
    fn r3546001_a_giga_joule_blasts_both_its_lanes_and_each_unit_once() {
        for radiant in [false, true] {
            let mut s = blast_board(radiant, 2, json!([{ "def": GIGA_BODY, "lane": 2 }]));
            let me = joule(&s).id;
            crate::stamp_giga(&mut s, &me);
            let giga = s.unit_at(P2, 2).id;
            s.activate(ID, json!({ "ability": "blast" }));
            assert_eq!(crate::hits_on(&s, &me), 1, "radiant {radiant}: itself");
            assert_eq!(crate::hits_on(&s, &giga), 1, "radiant {radiant}: the GIGA across both lanes");

            let enemy = json!([
                { "def": ARMORED, "lane": 2 },
                { "def": ARMORED, "lane": 3 },
                { "def": ARMORED, "lane": 4 },
            ]);
            let mut s = blast_board(radiant, 2, enemy);
            let me = joule(&s).id;
            crate::stamp_giga(&mut s, &me);
            let across = [2, 3, 4].map(|lane| s.unit_at(P2, lane).id);
            s.activate(ID, json!({ "ability": "blast" }));
            assert_eq!(across.map(|id| crate::hits_on(&s, &id)), [1, 1, 0], "radiant {radiant}");
        }
    }

    #[test]
    fn r767000_the_kept_scripts_blast_a_big_unit_only_in_its_first_lane() {
        for kept in [super::script_before_8820(), super::script_before_balance_vg_i()] {
            crate::under_kept(ID, kept, || {
                for radiant in [false, true] {
                    assert_eq!(blast_at_wide(radiant, 1), (1, amount(radiant)), "radiant {radiant}");
                    assert_eq!(blast_at_wide(radiant, 2), (0, 0), "radiant {radiant}");
                }
            });
        }
    }
}
