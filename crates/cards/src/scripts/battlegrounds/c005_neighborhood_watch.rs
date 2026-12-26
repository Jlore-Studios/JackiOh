//! SPEC §8.18 BG #5 Neighborhood Watch (R9249052, §6.1 Divine Shield, R923).
//! A card new to the mode: each `divineShieldLost` of a Unit its controller has, its own too, gives that
//! player's Humans, tags read as it happens (R923), +`buff` Attack.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-005";

fn on_a_lost_shield() -> TriggerDef {
    TriggerDef::new("neighborhood-watch", &[GameEventType::DivineShieldLost], |ctx, event| {
        let GameEvent::DivineShieldLost { instance_id } = event else {
            return Vec::new();
        };
        if find_instance(ctx.state, instance_id).is_none_or(|unit| unit.controller != ctx.controller) {
            return Vec::new();
        }
        let gain = param(&*ctx, "buff");
        vec![for_each_card(ForEachCardArgs {
            cards: Arc::new(|ctx: &mut EffectContext<'_>| {
                active_units_of(ctx.state, ctx.controller)
                    .into_iter()
                    .filter(|unit| tags_of(ctx.state, unit).contains(&Tag::Human))
                    .map(|unit| unit.id.clone())
                    .collect()
            }),
            each: Arc::new(move |id: &str| {
                buff(json_as(json!({ "target": { "of": "instance", "instanceId": id }, "attack": gain })))
            }),
        })]
    })
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![on_a_lost_shield()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const HUMAN: &str = "traininggrounds-001"; // Spikey Steven
    const SHIELDED: &str = "stand-in (1) 0/9 Divine Shield";

    /// The Attack each of p1's Units gained when a shield broke on `side`.
    fn gains(radiant: bool, side: PlayerId) -> Vec<i32> {
        let ours = json!([card_spec(ID, radiant), HUMAN, SHIELDED]);
        let mut s = scenario(json!({
            "p1": { "field": ours, "library": crate::filler(4) },
            "p2": { "field": ["stand-in (1) 1/20", SHIELDED], "library": crate::filler(4) },
        }));
        let before: Vec<i32> = units_of(&s, P1).iter().map(|unit| s.stats(unit).attack).collect();
        if side == P1 {
            crate::next_turn_of(&mut s, P2);
            let (hits, shield) = (s.unit_at(P2, 1).id, s.unit_at(P1, 3).id);
            s.attack(hits.as_str(), shield.as_str());
        } else {
            let (hits, shield) = (s.unit_at(P1, 2).id, s.unit_at(P2, 2).id);
            s.attack(hits.as_str(), shield.as_str());
        }
        assert!(s.last_events().iter().any(|event| matches!(event, GameEvent::DivineShieldLost { .. })));
        units_of(&s, P1).iter().zip(before).map(|(unit, was)| s.stats(unit).attack - was).collect()
    }

    #[test]
    fn base_a_friendly_shield_lost_gives_your_humans_2_attack() {
        assert_eq!(gains(false, P1), [2, 2, 0]);
    }

    #[test]
    fn radiant_gives_them_4() {
        assert_eq!(gains(true, P1), [4, 4, 0]);
    }

    #[test]
    fn an_enemy_shield_lost_gives_nothing() {
        assert_eq!(gains(false, P2), [0, 0, 0]);
    }
}
