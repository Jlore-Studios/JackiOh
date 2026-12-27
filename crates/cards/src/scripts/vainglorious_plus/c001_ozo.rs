//! SPEC §8.19 VG+ #1 Ozo (R9663000, R9663012, R384, R7774000).

use jackioh_engine::effects::{MoveToAnyZoneArgs, move_to_any_zone, move_zones_for};
use jackioh_engine::prelude::*;
use jackioh_engine::targeting::may_target;

pub const ID: &str = "vaingloriousplus-001";

const STRIKE: &str = "strike";
const DASH: &str = "dash";
const STRIKE_USES: i32 = 2;
const DASH_DURABILITY: i32 = 2;
/// "Adjacent" and "next to": across, or this many lanes beside it.
const NEAR: i32 = 1;

/// R9663012: the line in quarters of a lane, which holds each half it is cut at.
const LANE: i32 = 4;
const HALF_LANE: i32 = LANE / 2;
/// The quarters of its way to the enemy unit row at which the line enters that row, from each row of its own.
const ENTERS_FROM_UNITS: i32 = 2;
const ENTERS_FROM_BACKROW: i32 = 3;

/// How many lanes `lane` is from the nearest of `unit`'s (a GIGA's two, R3546001).
fn lanes_away(unit: &CardInstance, lane: i32) -> i32 {
    lanes_of(unit)
        .into_iter()
        .map(|theirs| (theirs - lane).abs())
        .min()
        .unwrap_or(i32::MAX)
}

fn in_units_row(state: &GameState, unit: &CardInstance) -> bool {
    slot_of(state, unit).is_some_and(|slot| slot.row == Row::Units)
}

type Reach = fn(&GameState, &CardInstance, &CardInstance) -> bool;

fn is_adjacent(state: &GameState, ozo: &CardInstance, unit: &CardInstance) -> bool {
    in_units_row(state, ozo)
        && in_units_row(state, unit)
        && lanes_of(ozo).into_iter().any(|lane| lanes_away(unit, lane) <= NEAR)
}

fn has_landing(state: &GameState, ozo: &CardInstance, unit: &CardInstance) -> bool {
    in_units_row(state, unit) && landing(state, ozo, unit).is_some()
}

/// R9663012: the open unit zone Ozo dashes to beside `target`: across first, then the nearer to him, then the left.
fn landing(state: &GameState, ozo: &CardInstance, target: &CardInstance) -> Option<ZoneRef> {
    let from = slot_of(state, ozo)?;
    let reachable = move_zones_for(state, ozo);
    open_zones(state, ozo.controller, Row::Units)
        .into_iter()
        .map(|slot| ZoneRef {
            player: slot.player,
            row: slot.row,
            lane: slot.lane,
        })
        .filter(|zone| reachable.contains(zone) && lanes_away(target, zone.lane) <= NEAR)
        .min_by_key(|zone| (lanes_away(target, zone.lane), (zone.lane - from.lane).abs(), zone.lane))
}

/// R9663012: the enemy Units in their unit row whose lane the line from Ozo to `target` crosses there, along it.
fn in_the_way(state: &GameState, ozo: &CardInstance, target: &CardInstance) -> Vec<String> {
    let (Some(from), Some(to)) = (slot_of(state, ozo), slot_of(state, target)) else {
        return vec![];
    };
    let enters = match from.row {
        Row::Units => ENTERS_FROM_UNITS,
        Row::Backrow => ENTERS_FROM_BACKROW,
    };
    let end = to.lane * LANE;
    let start = from.lane * LANE + (to.lane - from.lane) * enters;
    let (left, right) = (start.min(end), start.max(end));
    let crossed = |lane: i32| {
        let center = lane * LANE;
        left < center + HALF_LANE && right > center - HALF_LANE
    };
    let mut met: Vec<String> = active_units_of(state, target.controller)
        .into_iter()
        .filter(|unit| in_units_row(state, unit))
        .filter(|unit| unit.id == target.id || lanes_of(unit).into_iter().any(crossed))
        .map(|unit| unit.id.clone())
        .collect();
    if to.lane < from.lane {
        met.reverse();
    }
    met
}

fn dash(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let Some(ozo) = ctx.live_self().cloned() else {
        return vec![];
    };
    let target = ctx.targets.iter().find_map(|selection| match selection {
        Selection::Instance { instance_id } => find_instance(ctx.state, instance_id).cloned(),
        _ => None,
    });
    let Some(target) = target else {
        return vec![];
    };
    let Some(zone) = landing(ctx.state, &ozo, &target) else {
        return vec![];
    };
    let mut effects = vec![move_to_any_zone(MoveToAnyZoneArgs {
        target: TargetSpec::SelfCard,
        zone: Some(zone),
    })];
    let amount = param(&*ctx, "damage");
    for id in in_the_way(ctx.state, &ozo, &target) {
        let unit = json!({ "of": "instance", "instanceId": id });
        effects.push(damage(json_as(json!({ "to": unit, "amount": amount }))));
        effects.push(freeze(json_as(json!({ "target": unit }))));
    }
    effects
}

/// One Activate on an enemy Unit in `reach`, closed while there is none.
fn activation(
    id: &str,
    label: &str,
    uses: i32,
    durability: Option<i32>,
    reach: Reach,
    run: Hook,
) -> ActivationDecl {
    ActivationDecl {
        id: id.to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(uses),
        cost: durability.map(|durability| ActivationCost {
            durability: Some(durability),
            ..ActivationCost::default()
        }),
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit"], "check": id }),
        )],
        modes: vec![],
        can_activate: Some(condition_hook(move |c| {
            active_units_of(c.state, opponent_of(c.controller))
                .into_iter()
                .any(|unit| reach(c.state, c.self_, unit) && may_target(c.state, c.controller, Some(c.self_), unit, None))
        })),
        has: None,
        run,
    }
}

fn checked(reach: Reach) -> TargetCheck {
    target_check(move |args| args.candidate.is_some_and(|unit| reach(args.state, args.self_, unit)))
}

fn ozo() -> Script {
    Script {
        activations: vec![
            activation(
                STRIKE,
                "Deal damage to an adjacent enemy Unit",
                STRIKE_USES,
                None,
                is_adjacent,
                hook(|ctx| {
                    let amount = param(&*ctx, "damage");
                    vec![damage(json_as(json!({ "to": { "of": "chosen" }, "amount": amount })))]
                }),
            ),
            activation(
                DASH,
                "Dash next to an enemy Unit (2 Durability)",
                1,
                Some(DASH_DURABILITY),
                has_landing,
                hook(dash),
            ),
        ],
        target_checks: IndexMap::from([
            (STRIKE, checked(is_adjacent)),
            (DASH, checked(has_landing)),
        ]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: ozo(),
        radiant: ozo(),
    }
}

#[cfg(test)]
mod tests {
    use super::{DASH, ID, STRIKE};
    use crate::testing::*;
    use jackioh_engine::prelude::durability_left;

    const WALL: &str = "stand-in (1) 0/30";

    /// Ozo in `lane` of `row`, his side's `blocked` unit zones filled, an enemy wall in each lane of `walls`.
    fn table(radiant: bool, row: &str, lane: i32, blocked: &[i32], walls: &[i32]) -> Scenario {
        let mut mine = vec![json!({ "def": ID, "radiant": radiant, "row": row, "lane": lane })];
        mine.extend(blocked.iter().map(|lane| json!({ "def": VANILLA, "lane": lane })));
        let theirs: Vec<Value> = walls.iter().map(|lane| json!({ "def": WALL, "lane": lane })).collect();
        let mut s = scenario(json!({
            "p1": { "field": mine, "hand": [FILLER], "library": filler(6) },
            "p2": { "field": theirs, "hand": [FILLER], "library": filler(6) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        s
    }

    fn on(s: &Scenario, ability: &str, lane: i32) -> Value {
        json!({ "ability": ability, "targets": [{ "pick": "instance", "instanceId": s.unit_at(P2, lane).id }] })
    }

    fn hurt(s: &Scenario) -> Vec<(i32, i32, bool)> {
        (1..=UNIT_ZONES)
            .filter_map(|lane| s.unit(P2, lane).map(|unit| (lane, unit.damage, unit.frozen.is_some())))
            .collect()
    }

    fn zone_of(s: &Scenario) -> (Row, i32) {
        match s.card(ID).zone {
            Zone::Field { row, lane, .. } => (row, lane),
            _ => panic!("Ozo left the field"),
        }
    }

    fn strikes_twice(radiant: bool, amount: i32, durability: i32) {
        let mut s = table(radiant, "units", 3, &[], &[1, 2, 3, 4, 5]);
        for lane in [1, 5] {
            let far = on(&s, STRIKE, lane);
            s.expect_refused(|s| s.activate(ID, far));
        }
        for lane in [2, 3] {
            let near = on(&s, STRIKE, lane);
            s.activate(ID, near);
        }
        assert_eq!(
            hurt(&s),
            [(1, 0, false), (2, amount, false), (3, amount, false), (4, 0, false), (5, 0, false)]
        );
        assert_eq!(durability_left(s.state(), s.card(ID)), Some(durability - 2));
        let third = on(&s, STRIKE, 4);
        s.expect_refused(|s| s.activate(ID, third));
    }

    /// From lane 1's unit zone to lane 4: the line is halfway, between lanes 2 and 3, as it enters their row.
    fn dashes_through(radiant: bool, amount: i32, durability: i32) {
        let mut s = table(radiant, "units", 1, &[], &[1, 2, 3, 4, 5]);
        let dash = on(&s, DASH, 4);
        s.activate(ID, dash);
        assert_eq!(zone_of(&s), (Row::Units, 4), "across from the target");
        assert_eq!(
            hurt(&s),
            [(1, 0, false), (2, 0, false), (3, amount, true), (4, amount, true), (5, 0, false)]
        );
        assert_eq!(durability_left(s.state(), s.card(ID)), Some(durability - 2));
        assert!(s.last_events().iter().any(|event| matches!(
            event,
            GameEvent::UnitMoved { row: Row::Units, from_lane: 1, to_lane: 4, .. }
        )));
    }

    #[test]
    fn r9663012_base_it_strikes_twice_across_or_one_lane_beside() {
        strikes_twice(false, 4, 3);
    }

    #[test]
    fn r9663012_radiant_it_strikes_twice_across_or_one_lane_beside() {
        strikes_twice(true, 8, 5);
    }

    #[test]
    fn r9663012_base_it_dashes_through_the_units_on_its_line_and_freezes_them() {
        dashes_through(false, 4, 3);
    }

    #[test]
    fn r9663012_radiant_it_dashes_through_the_units_on_its_line_and_freezes_them() {
        dashes_through(true, 8, 5);
    }

    #[test]
    fn r9663012_from_the_backrow_the_line_enters_later_and_strike_reaches_no_one() {
        let mut s = table(false, "backrow", 1, &[], &[1, 2, 3, 4, 5]);
        let near = on(&s, STRIKE, 1);
        s.expect_refused(|s| s.activate(ID, near));
        // From lane 1 to lane 3 it enters at 2.5: lane 2 is behind it.
        let dash = on(&s, DASH, 3);
        s.activate(ID, dash);
        assert_eq!(zone_of(&s), (Row::Units, 3), "out of the backrow");
        assert_eq!(hurt(&s).into_iter().filter(|(_, damage, _)| *damage > 0).collect::<Vec<_>>(), [(3, 4, true)]);
        assert!(s.last_events().iter().any(|event| matches!(
            event,
            GameEvent::UnitMoved { row: Row::Units, from_lane: 1, to_lane: 3, .. }
        )));
    }

    #[test]
    fn r9663012_the_line_runs_leftward_the_same_and_hits_the_nearer_first() {
        let mut s = table(false, "units", 5, &[], &[1, 2, 3]);
        let dash = on(&s, DASH, 1);
        let order = [3, 2, 1].map(|lane| s.unit_at(P2, lane).id);
        s.activate(ID, dash);
        assert_eq!(zone_of(&s), (Row::Units, 1));
        // From 5 to 1 it enters at lane 3's middle.
        assert_eq!(hurt(&s), [(1, 4, true), (2, 4, true), (3, 4, true)]);
        let struck: Vec<String> =
            collect_events!(s.last_events(), GameEvent::Damage { target_id, .. } => target_id.clone());
        assert_eq!(struck, order);
    }

    #[test]
    fn r9663012_with_the_zone_across_taken_it_lands_beside_the_nearer_to_him_first() {
        let mut s = table(false, "units", 1, &[4], &[4]);
        let dash = on(&s, DASH, 4);
        s.activate(ID, dash);
        assert_eq!(zone_of(&s), (Row::Units, 3));

        // Across from it already: his own zone is no open one, and the left breaks the tie.
        let mut s = table(false, "units", 3, &[], &[3]);
        let dash = on(&s, DASH, 3);
        s.activate(ID, dash);
        assert_eq!(zone_of(&s), (Row::Units, 2));
        assert_eq!(hurt(&s), [(3, 4, true)]);
    }

    #[test]
    fn r9663012_a_unit_with_no_open_zone_beside_it_cannot_be_chosen() {
        let mut s = table(false, "units", 1, &[4, 5], &[3, 5]);
        let sealed = on(&s, DASH, 5);
        s.expect_refused(|s| s.activate(ID, sealed));
        let open = on(&s, DASH, 3);
        s.activate(ID, open);
        assert_eq!(zone_of(&s), (Row::Units, 3));
    }

    #[test]
    fn r7774000_a_strike_leaves_the_base_face_a_dash_and_two_do_not() {
        let mut s = table(false, "units", 3, &[], &[3]);
        for _ in 0..2 {
            let strike = on(&s, STRIKE, 3);
            s.activate(ID, strike);
        }
        let dash = on(&s, DASH, 3);
        s.expect_refused(|s| s.activate(ID, dash));
    }

    #[test]
    fn with_no_enemy_unit_it_has_nothing_to_activate() {
        let s = table(false, "units", 3, &[], &[]);
        assert!(s.activations_of(ID).is_empty());
    }
}
