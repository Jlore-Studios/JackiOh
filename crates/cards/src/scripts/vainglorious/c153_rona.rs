//! SPEC §8.16 VG #153 Rona (R5865100, R42, R121, R7777000).
//! "After this destroys a Unit": a `destroyed` whose R42 killer is Rona, a field trigger as TG #9 Ravager's.
//! The `destroyed` event names no zone, so its `whenAttacks` and `allyAttacked` hooks note the foe's lane
//! before each fight with Rona, off the action's `attackDeclared` (R7777000); a kill there summons a #153.1
//! Ruptured Ground into that lane of the side the foe died on, Radiant on the Radiant face. A kill with no
//! fight noted (a forced attack on Rona runs no `allyAttacked`, R121), or one whose zone was taken since,
//! summons none.
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-153";
pub const RUPTURED_GROUND: &str = "vainglorious-153-1";

/// The memory keys of the last foe a fight with Rona was declared on, and its lane then.
const FOE_KEY: &str = "ronaFoe";
const FOE_LANE_KEY: &str = "ronaFoeLane";

/// R7777000: the other Unit of the latest fight declared with Rona on either side, with its lane, read before
/// combat from the action's `attackDeclared`.
fn foe_of(ctx: &EffectContext<'_>) -> Option<(String, i32)> {
    let me = ctx.self_.as_ref()?;
    let foe = ctx.events.iter().rev().find_map(|event| match event {
        GameEvent::AttackDeclared {
            attacker_id,
            target_id,
            ..
        } if *attacker_id == me.id => Some(target_id.clone()),
        GameEvent::AttackDeclared {
            attacker_id,
            target_id,
            ..
        } if *target_id == me.id => Some(attacker_id.clone()),
        _ => None,
    })?;
    let card = find_instance(ctx.state, &foe)?;
    if card_type_of(ctx.state, card) != CardType::Unit {
        return None;
    }
    let slot = slot_of(ctx.state, card)?;
    Some((foe, slot.lane))
}

/// `whenAttacks` (Rona attacking) and `allyAttacked` (Rona attacked) both run before the fight's damage.
fn note_foe() -> Hook {
    hook(|ctx| {
        let Some((foe, lane)) = foe_of(ctx) else {
            return vec![];
        };
        vec![
            remember(json_as(json!({ "key": FOE_KEY, "value": foe }))),
            remember(json_as(json!({ "key": FOE_LANE_KEY, "value": lane }))),
        ]
    })
}

fn on_kill(radiant: bool) -> TriggerDef {
    TriggerDef::new("rona-kill", &[GameEventType::Destroyed], move |ctx, event| {
        let (
            GameEvent::Destroyed {
                instance_id,
                killer_id: Some(killer),
                controller,
                ..
            },
            Some(me),
        ) = (event, ctx.self_.as_ref())
        else {
            return vec![];
        };
        if *killer != me.id || me.memory.get(FOE_KEY).and_then(Value::as_str) != Some(instance_id.as_str()) {
            return vec![];
        }
        let Some(lane) = me.memory.get(FOE_LANE_KEY).and_then(Value::as_i64) else {
            return vec![];
        };
        let side = if *controller == ctx.controller {
            "self"
        } else {
            "enemy"
        };
        vec![summon(json_as(json!({
            "defId": RUPTURED_GROUND,
            "player": side,
            "lane": lane,
            "radiant": radiant,
        })))]
    })
}

fn rona(radiant: bool) -> Script {
    Script {
        when_attacks: Some(note_foe()),
        ally_attacked: Some(note_foe()),
        triggers: vec![on_kill(radiant)],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: rona(false),
        radiant: rona(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, RUPTURED_GROUND};
    use crate::testing::*;

    const FRAIL: &str = "stand-in (1) 2/2";
    const BRUISER: &str = "stand-in (1) 2/30";

    /// p1's Rona (`radiant` its face) in lane 2, awake; p2's `theirs`.
    fn board(radiant: bool, theirs: Value) -> Scenario {
        crate::scenario(json!({
            "seed": "rona",
            "p1": {
                "field": [{ "def": ID, "radiant": radiant, "lane": 2 }],
                "hand": [FILLER],
                "library": crate::filler(4),
            },
            "p2": { "field": theirs, "hand": [FILLER, HIT_JOB], "library": crate::filler(4), "mana": 10 },
        }))
    }

    fn ground_at(s: &Scenario, player: PlayerId, lane: i32) -> Option<CardInstance> {
        s.unit(player, lane).filter(|card| card.def_id == RUPTURED_GROUND)
    }

    fn killing_an_attacked_unit_leaves_ground_in_its_zone(radiant: bool) {
        let mut s = board(radiant, json!([{ "def": FRAIL, "lane": 4 }]));
        let rona = s.card(ID).id.clone();
        let foe = s.unit_at(P2, 4).id;
        s.attack(rona.as_str(), foe.as_str());
        s.expect_in_zone(foe.as_str(), "graveyard");
        let ground = ground_at(&s, P2, 4).expect("a Ruptured Ground where the foe stood");
        assert_eq!(ground.radiant, radiant);
        assert_eq!(ground.controller, P2);
    }

    #[test]
    fn base_a_kill_summons_ruptured_ground_where_the_unit_stood() {
        killing_an_attacked_unit_leaves_ground_in_its_zone(false);
    }

    #[test]
    fn radiant_a_kill_summons_radiant_ruptured_ground_where_the_unit_stood() {
        killing_an_attacked_unit_leaves_ground_in_its_zone(true);
    }

    #[test]
    fn a_fight_it_does_not_win_summons_nothing() {
        let mut s = board(false, json!([{ "def": BRUISER, "lane": 4 }]));
        let rona = s.card(ID).id.clone();
        let foe = s.unit_at(P2, 4).id;
        s.attack(rona.as_str(), foe.as_str());
        s.expect_in_zone(foe.as_str(), "field");
        assert!(ground_at(&s, P2, 4).is_none());
    }

    /// R7777000: a Unit that attacks Rona and dies to its strike back leaves the ground in its own zone.
    #[test]
    fn r7777000_a_unit_that_attacks_rona_and_dies_leaves_ground_in_its_zone() {
        let mut s = board(false, json!([{ "def": FRAIL, "lane": 5 }]));
        s.end_turn();
        let rona = s.card(ID).id.clone();
        let foe = s.unit_at(P2, 5).id;
        s.attack(foe.as_str(), rona.as_str());
        s.expect_in_zone(foe.as_str(), "graveyard");
        assert!(ground_at(&s, P2, 5).is_some());
    }
}
