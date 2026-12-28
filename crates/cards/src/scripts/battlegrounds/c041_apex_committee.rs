//! SPEC §8.18 BG #41 Apex Committee (R9249052, R9253003, R42, R8974001).
//! A card new to the mode. A killer that fell in the same fight counts, a token too.

use jackioh_engine::market_auras::destroyer_of;
use jackioh_engine::prelude::*;

use crate::battlegrounds_beasts::{beasts_of, is_beast};

pub const ID: &str = "battlegrounds-041";

/// The killer's card, off its own `destroyed` if it was a token that died too (R11).
fn killer_def(ctx: &EffectContext<'_>, killer_id: &str) -> Option<String> {
    let standing = find_instance(ctx.state, killer_id).map(|killer| killer.def_id.clone());
    standing.or_else(|| {
        ctx.events.iter().rev().find_map(|event| match event {
            GameEvent::Destroyed {
                instance_id, def_id, ..
            } if instance_id == killer_id => Some(def_id.clone()),
            _ => None,
        })
    })
}

fn on_a_kill() -> TriggerDef {
    TriggerDef::new("apex-committee", &[GameEventType::Destroyed], |ctx, event| {
        let GameEvent::Destroyed {
            killer_id: Some(killer_id),
            ..
        } = event
        else {
            return Vec::new();
        };
        let ours = destroyer_of(ctx.state, event) == Some(ctx.controller)
            && killer_def(ctx, killer_id).is_some_and(|def_id| is_beast(ctx.state, killer_id, &def_id));
        if !ours {
            return Vec::new();
        }
        let (attack, health) = (param(&*ctx, "attack"), param(&*ctx, "health"));
        beasts_of(&*ctx.state, ctx.controller)
            .into_iter()
            .map(|unit| {
                let target = json!({ "of": "instance", "instanceId": unit.id });
                buff(json_as(
                    json!({ "target": target, "attack": attack, "health": health }),
                ))
            })
            .collect()
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![on_a_kill()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const BEAST: &str = "traininggrounds-004"; // Boulder Fist Ogre
    const HUMAN: &str = "traininggrounds-001"; // Spikey Steven

    /// What it, the Ogre and Steven gained as the Unit on `lane` killed one.
    fn gains(radiant: bool, lane: i32) -> Vec<(i32, i32)> {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant), BEAST, HUMAN], "library": crate::filler(4) },
            "p2": { "field": ["stand-in (1) 0/1"], "library": crate::filler(4) },
        }));
        let (killer, prey) = (s.unit_at(P1, lane).id, s.unit_at(P2, 1).id);
        s.attack(killer.as_str(), prey.as_str());
        s.expect_in_zone(prey.as_str(), "graveyard");
        units_of(&s, P1)
            .iter()
            .map(|unit| (unit.buffs.attack, unit.buffs.health))
            .collect()
    }

    #[test]
    fn base_a_beasts_kill_gives_your_beasts_2_1() {
        assert_eq!(gains(false, 2), [(2, 1), (2, 1), (0, 0)]);
    }

    #[test]
    fn radiant_gives_them_4_2() {
        assert_eq!(gains(true, 1), [(4, 2), (4, 2), (0, 0)]);
    }

    #[test]
    fn r9253003_a_humans_kill_gives_nothing() {
        assert_eq!(gains(false, 3), [(0, 0); 3]);
    }

    /// What it gained as the token `mine` traded with a 1/1.
    fn traded(radiant: bool, mine: &str) -> (i32, i32) {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant), mine], "library": crate::filler(4) },
            "p2": { "field": ["stand-in (1) 1/1"], "library": crate::filler(4) },
        }));
        let (killer, prey) = (s.unit_at(P1, 2).id, s.unit_at(P2, 1).id);
        s.attack(killer.as_str(), prey.as_str());
        s.expect_in_zone(prey.as_str(), "graveyard");
        assert_eq!(units_of(&s, P1).len(), 1);
        let apex = s.unit_at(P1, 1);
        (apex.buffs.attack, apex.buffs.health)
    }

    #[test]
    fn r8974001_a_beast_token_that_dies_killing_counts() {
        for token in ["battlegrounds-039-1", "core-t-sheep"] {
            assert_eq!(traded(false, token), (2, 1), "{token}");
            assert_eq!(traded(true, token), (4, 2), "{token}");
        }
    }
}
