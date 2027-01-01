//! The moments the Traps and Field Traps of a Battlegrounds combat share (SPEC §8.18, R9254001). Each is a
//! `when`, since a run that gives nothing still spends its Trap (R61).
//! Other sets' ambush cards share `enemy_attacks` and the Aerelret family's reveal chance.

use jackioh_engine::prelude::*;

/// The enemy Unit whose own attack `event` declares; a forced attack opens no window (R121).
pub(crate) fn enemy_attacker(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let GameEvent::AttackDeclared {
        attacker_id,
        forced: false,
        ..
    } = event
    else {
        return None;
    };
    find_instance(&*ctx.state, attacker_id)
        .filter(|attacker| attacker.controller != ctx.controller)
        .map(|attacker| attacker.id.clone())
}

pub(crate) fn enemy_attacks(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    enemy_attacker(ctx, event).is_some()
}

/// The catalog's declared chance; the engine reads the card's own `chance` over it as it rolls (R386).
pub(crate) fn declared_chance(id: &str, radiant: bool) -> i32 {
    let def = crate::card_def(id);
    match def.params.iter().flatten().find(|entry| entry.key == "chance") {
        Some(param) if radiant => param.radiant,
        Some(param) => param.base,
        None => panic!("{id} declares chance (catalog params)"),
    }
}

/// Whether `event` is the death of a Unit its controller had (R4423000).
pub(crate) fn mine_died(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {
    matches!(event, GameEvent::Destroyed { controller, .. } if *controller == ctx.controller)
        && is_unit_death(&*ctx.state, event)
}

/// `mine_died` for a card that is no Token: its instance id.
pub(crate) fn my_card_died(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let GameEvent::Destroyed {
        instance_id, def_id, ..
    } = event
    else {
        return None;
    };
    let is_card = mine_died(ctx, event) && !def_of(Some(&*ctx.state), def_id).is_token();
    is_card.then(|| instance_id.clone())
}

/// Whether `event` took the last Unit its controller had, and nothing has stood up since.
pub(crate) fn my_last_unit_died(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    mine_died(ctx, event) && active_units_of(&*ctx.state, ctx.controller).is_empty()
}

/// R9254001: "once each combat".
const SPRUNG: &str = "sprung";
/// R9947000: what the mode sets a Field Trap with.
const TAVERN_TIER: &str = "tavernTier";

/// R9947000: a Field Trap that springs once a combat, at the first of `on` that `answer` has effects for.
pub(crate) fn field_trap(
    id: &'static str,
    on: GameEventType,
    answer: fn(&mut EffectContext<'_>, &GameEvent) -> Vec<Effect>,
) -> Script {
    let sprung = |ctx: &EffectContext<'_>| recalled(ctx, SPRUNG) == Some(Value::Bool(true));
    let spring = TriggerDef::new(id, &[on], move |ctx, event| {
        if sprung(ctx) {
            return Vec::new();
        }
        let mut effects = answer(ctx, event);
        if !effects.is_empty() {
            let mark = RememberArgs {
                key: SPRUNG.to_string(),
                value: Value::Bool(true),
            };
            effects.insert(0, remember(mark));
        }
        effects
    })
    .with_when(move |ctx, event| !sprung(ctx) && !answer(ctx, event).is_empty());
    Script {
        triggers: vec![spring],
        ..Script::default()
    }
}

/// R9947000: the tavern tier of the side that set it, 1 where nobody said.
pub(crate) fn tavern_tier(ctx: &EffectContext<'_>) -> i32 {
    let tier = recalled(ctx, TAVERN_TIER).and_then(|tier| tier.as_i64());
    tier.map_or(1, |tier| tier as i32)
}

/// The X of a Field Trap's text.
pub(crate) fn times_tier(ctx: &EffectContext<'_>) -> i32 {
    param(ctx, "multiplier") * tavern_tier(ctx)
}

pub(crate) fn hit_random_enemy(ctx: &EffectContext<'_>, amount: i32) -> Vec<Effect> {
    if enemy_units(ctx).is_empty() {
        return Vec::new();
    }
    let hit = json!({ "amount": amount, "perHit": amount, "among": "enemyUnits" });
    vec![damage_split(json_as(hit))]
}

pub(crate) fn has_open_lane(ctx: &EffectContext<'_>) -> bool {
    !open_zones(&*ctx.state, ctx.controller, Row::Units).is_empty()
}

/// The damage `event` did to a Unit its controller has or, if that hit killed it, had.
pub(crate) fn my_unit_hurt(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<i32> {
    let GameEvent::Damage {
        target_id, amount, ..
    } = event
    else {
        return None;
    };
    (*amount > 0 && controller_when_hit(ctx, target_id)? == ctx.controller).then_some(*amount)
}

/// Whose `id` was. A combat's deaths come before its hits are answered, and a dead Token is nowhere to be
/// found (R11), so a death names its controller: in this action's events, or in those a prompt left owed.
fn controller_when_hit(ctx: &EffectContext<'_>, id: &str) -> Option<PlayerId> {
    let owed = ctx.state.dispatch.iter().map(|item| &item.event);
    let died = owed.chain(ctx.events.iter()).rev().find_map(|event| match event {
        GameEvent::Destroyed {
            instance_id,
            controller,
            ..
        } if instance_id == id => Some(*controller),
        _ => None,
    });
    died.or_else(|| find_instance(&*ctx.state, id).map(|unit| unit.controller))
}

pub(crate) fn instance(id: &str) -> Value {
    json!({ "of": "instance", "instanceId": id })
}

/// The ids of the Units beside `id`.
pub(crate) fn beside(ctx: &mut EffectContext<'_>, id: &str) -> Vec<String> {
    let units = adjacent_to(ctx, &json_as(instance(id)), &BoardScope::default());
    units.into_iter().map(|unit| unit.id).collect()
}

pub(crate) fn enemy_units(ctx: &EffectContext<'_>) -> Vec<String> {
    let enemies = active_units_of(&*ctx.state, opponent_of(ctx.controller));
    enemies.into_iter().map(|unit| unit.id.clone()).collect()
}

pub(crate) fn attack_of(state: &GameState, id: &str) -> i32 {
    find_instance(state, id).map_or(0, |unit| unit_view(state, unit).attack)
}

/// The `n` of `units` with the most Attack as shown, of two as strong the one listed first.
pub(crate) fn strongest(state: &GameState, mut units: Vec<String>, n: i32) -> Vec<String> {
    units.sort_by_cached_key(|id| std::cmp::Reverse(attack_of(state, id)));
    units.truncate(n.max(0) as usize);
    units
}

#[cfg(test)]
pub(crate) mod stage {
    use crate::testing::*;

    pub(crate) const PREY: &str = "stand-in (1) 0/1";
    pub(crate) const WALL: &str = "stand-in (1) 0/40";
    /// Rush Token, a 3/3.
    pub(crate) const TOKEN: &str = "core-t-rush";

    /// p1's `trap` face-down beside `mine`; p2's `theirs`, to attack.
    pub(crate) fn staged(trap: &str, radiant: bool, mine: &[&str], theirs: &[&str]) -> Scenario {
        scenario(json!({
            "active": "p2",
            "p1": { "field": mine, "backrow": [card_spec(trap, radiant)], "library": crate::filler(4) },
            "p2": { "field": theirs, "hand": [FILLER], "library": crate::filler(4) },
        }))
    }

    pub(crate) fn staged_at(
        tier: i32,
        trap: &str,
        radiant: bool,
        mine: &[&str],
        theirs: &[&str],
    ) -> Scenario {
        let mut s = staged(trap, radiant, mine, theirs);
        let set = s.backrow(P1, 1).expect("the Field Trap").id.clone();
        s.card_mut(&set)
            .memory
            .insert(super::TAVERN_TIER.into(), json!(tier));
        s
    }

    pub(crate) fn hurt(s: &Scenario, player: PlayerId) -> Vec<i32> {
        units_of(s, player).iter().map(|unit| unit.damage).collect()
    }

    /// p2's Unit in `from` attacks p1's in `to`.
    pub(crate) fn strike(s: &mut Scenario, from: i32, to: i32) {
        let (from, to) = (s.unit_at(P2, from), s.unit_at(P1, to));
        s.attack(from, to);
        assert_no_prompt(s);
    }

    pub(crate) fn springs(s: &Scenario) -> usize {
        s.count("trapFired")
    }

    /// `player`'s Units as `(def, attack, health)`, by lane.
    pub(crate) fn board(s: &Scenario, player: PlayerId) -> Vec<(String, i32, i32)> {
        let units = units_of(s, player).into_iter();
        units
            .map(|unit| {
                let view = s.stats(&unit);
                (unit.def_id, view.attack, view.health)
            })
            .collect()
    }

    pub(crate) fn stats(s: &Scenario, player: PlayerId) -> Vec<(i32, i32)> {
        let units = board(s, player).into_iter();
        units.map(|(_, attack, health)| (attack, health)).collect()
    }
}
