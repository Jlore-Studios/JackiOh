//! SPEC §8.16 VG #153 Rona (R5865100, R42, R121, R7777000).
//! Its `whenAttacks` and `allyAttacked` hooks note the foe's lane before each fight (R7777000); a `destroyed`
//! whose R42 killer is Rona summons #153.1 into that lane of the foe's side: a Flexible Field Spell, it takes the
//! zone of the row the foe stood in (R10014001).
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-153";
pub const RUPTURED_GROUND: &str = "vainglorious-153-1";

const FOE_KEY: &str = "ronaFoe";
const FOE_LANE_KEY: &str = "ronaFoeLane";
/// Whether the foe stood in its backrow (R1081000).
const FOE_BACKROW_KEY: &str = "ronaFoeBackrow";

/// R7777000: the other Unit of the latest fight declared with Rona on either side, with its lane, read before
/// combat from the action's `attackDeclared`.
fn foe_of(ctx: &EffectContext<'_>) -> Option<(String, ZoneSlot)> {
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
    Some((foe, slot))
}

fn note_foe() -> Hook {
    hook(|ctx| {
        let Some((foe, slot)) = foe_of(ctx) else {
            return vec![];
        };
        let mut notes = vec![
            remember(json_as(json!({ "key": FOE_KEY, "value": foe }))),
            remember(json_as(json!({ "key": FOE_LANE_KEY, "value": slot.lane }))),
        ];
        // R767000: only where the Ground is a Field Spell, so older games keep their memory.
        if def_of(Some(&*ctx.state), RUPTURED_GROUND).type_ == CardType::FieldSpell {
            let backrow = slot.row == Row::Backrow;
            notes.push(remember(json_as(json!({ "key": FOE_BACKROW_KEY, "value": backrow }))));
        }
        notes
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
            "backrow": me.memory.get(FOE_BACKROW_KEY).and_then(Value::as_bool) == Some(true),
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
        s.unit(player, lane)
            .filter(|card| card.def_id == RUPTURED_GROUND && zones::lies_on_unit_zone(s.state(), card))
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

    #[test]
    fn r10014001_a_unit_killed_in_the_backrow_leaves_ground_in_that_backrow_zone() {
        const FLIER: &str = "stand-in (1) 2/2 Flying";
        let mut s = crate::scenario(json!({
            "seed": "rona-backrow",
            "p1": { "field": [{ "def": ID, "lane": 2, "grantedKeywords": [{ "kind": "Ranged" }] }], "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "backrow": [{ "def": FLIER, "row": "backrow", "lane": 4 }], "hand": [FILLER], "library": crate::filler(4) },
        }));
        let rona = s.card(ID).id.clone();
        let foe = s.backrow(P2, 4).expect("the flier").id;
        s.attack(rona.as_str(), foe.as_str());
        assert!(s.backrow(P2, 4).is_some_and(|card| card.def_id == RUPTURED_GROUND));
        assert!(s.unit(P2, 4).is_none());
    }
}
