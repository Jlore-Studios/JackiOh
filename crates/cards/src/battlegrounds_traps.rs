//! The moments the Traps and Field Traps of a Battlegrounds combat share (SPEC §8.18, R9254001). Each is a
//! `when`, since a run that gives nothing still spends its Trap (R61).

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

/// R9254001: "once each combat", the mark a Field Trap keeps in its own memory.
const SPRUNG: &str = "sprung";

pub(crate) fn sprung(ctx: &EffectContext<'_>) -> bool {
    recalled(ctx, SPRUNG) == Some(Value::Bool(true))
}

/// `effect`, once.
pub(crate) fn once_a_combat(effect: Effect) -> Vec<Effect> {
    let mark = remember(RememberArgs {
        key: SPRUNG.to_string(),
        value: Value::Bool(true),
    });
    vec![mark, effect]
}

pub(crate) fn instance(id: &str) -> Value {
    json!({ "of": "instance", "instanceId": id })
}

#[cfg(test)]
pub(crate) mod stage {
    use crate::testing::*;

    pub(crate) const PREY: &str = "stand-in (1) 0/1";
    pub(crate) const WALL: &str = "stand-in (1) 0/40";

    /// p1's `trap` face-down beside `mine`; p2's `theirs`, to attack.
    pub(crate) fn staged(trap: &str, radiant: bool, mine: &[&str], theirs: &[&str]) -> Scenario {
        scenario(json!({
            "active": "p2",
            "p1": { "field": mine, "backrow": [card_spec(trap, radiant)], "library": crate::filler(4) },
            "p2": { "field": theirs, "hand": [FILLER], "library": crate::filler(4) },
        }))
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
