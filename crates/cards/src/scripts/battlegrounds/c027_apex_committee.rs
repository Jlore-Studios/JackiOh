//! SPEC §8.18 BG #27 Apex Committee (R9249052, R9253003, R42).
//! A card new to the mode. A killer that fell in the same fight counts.

use jackioh_engine::prelude::*;

use crate::battlegrounds_monsters::{is_monster, monsters_of};

pub const ID: &str = "battlegrounds-027";

fn on_a_kill() -> TriggerDef {
    TriggerDef::new("apex-committee", &[GameEventType::Destroyed], |ctx, event| {
        let GameEvent::Destroyed { killer_id: Some(killer_id), killer_controller, .. } = event else {
            return Vec::new();
        };
        let ours = find_instance(&*ctx.state, killer_id).is_some_and(|killer| {
            killer_controller.unwrap_or(killer.controller) == ctx.controller && is_monster(&killer.def_id)
        });
        if !ours {
            return Vec::new();
        }
        let (attack, health) = (param(&*ctx, "attack"), param(&*ctx, "health"));
        monsters_of(&*ctx.state, ctx.controller)
            .into_iter()
            .map(|unit| {
                let target = json!({ "of": "instance", "instanceId": unit.id });
                buff(json_as(json!({ "target": target, "attack": attack, "health": health })))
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

    const MONSTER: &str = "traininggrounds-004"; // Boulder Fist Ogre
    const HUMAN: &str = "traininggrounds-001"; // Spikey Steven

    /// What it, the Ogre and Steven gained as the Unit on `lane` killed one.
    fn gains(radiant: bool, lane: i32) -> Vec<(i32, i32)> {
        let mut s = scenario(json!({
            "p1": { "field": [card_spec(ID, radiant), MONSTER, HUMAN], "library": crate::filler(4) },
            "p2": { "field": ["stand-in (1) 0/1"], "library": crate::filler(4) },
        }));
        let (killer, prey) = (s.unit_at(P1, lane).id, s.unit_at(P2, 1).id);
        s.attack(killer.as_str(), prey.as_str());
        s.expect_in_zone(prey.as_str(), "graveyard");
        units_of(&s, P1).iter().map(|unit| (unit.buffs.attack, unit.buffs.health)).collect()
    }

    #[test]
    fn base_a_monsters_kill_gives_your_monsters_2_1() {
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
}
