//! SPEC §8.18 BG #55 Tesla (R9249052, R9249053, R9254001, R1081000).
//! C #5 as a Field Trap alone: no body, no Lifesteal. It answers the first Unit to arrive on the enemy's side,
//! a Token or a Starship too, and nothing it steals.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{instance, once_a_combat, sprung};

pub const ID: &str = "battlegrounds-055";

fn arrived(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let GameEvent::Summoned {
        player, instance_id, ..
    } = event
    else {
        return None;
    };
    let unit = find_instance(&*ctx.state, instance_id).filter(|_| *player != ctx.controller)?;
    let stands = active_units_of(&*ctx.state, *player)
        .iter()
        .any(|active| active.id == unit.id);
    stands.then(|| unit.id.clone())
}

fn zap() -> TriggerDef {
    TriggerDef::new("tesla", &[GameEventType::Summoned], |ctx, event| {
        match arrived(ctx, event) {
            Some(id) if !sprung(ctx) => {
                let amount = param(&*ctx, "damage");
                once_a_combat(damage(json_as(json!({ "to": instance(&id), "amount": amount }))))
            }
            _ => Vec::new(),
        }
    })
    .with_when(|ctx, event| !sprung(ctx) && arrived(ctx, event).is_some())
}

pub fn script() -> CardScripts {
    let base = Script {
        triggers: vec![zap()],
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    const COMER: &str = "stand-in (1) 1/30";

    /// p1's Tesla while `player` plays two Units: the damage on each.
    fn after_two(radiant: bool, player: PlayerId) -> Vec<i32> {
        let side = |mine: bool| {
            let hand = if mine { vec![COMER; 3] } else { vec![] };
            json!({ "field": [WALL], "hand": hand, "mana": 9, "library": crate::filler(4) })
        };
        let mut p1 = side(player == P1);
        p1["backrow"] = json!([card_spec(ID, radiant)]);
        let mut s = scenario(json!({ "active": player, "p1": p1, "p2": side(player == P2) }));
        for _ in 0..2 {
            let comer = s.hand(player)[0].clone();
            s.play(&comer, json!({}));
        }
        assert_eq!(springs(&s), usize::from(player == P2));
        units_of(&s, player)
            .iter()
            .skip(1)
            .map(|unit| unit.damage)
            .collect()
    }

    #[test]
    fn r9254001_base_deals_4_to_the_first_enemy_summoned_and_no_other() {
        assert_eq!(after_two(false, P2), [4, 0]);
    }

    #[test]
    fn radiant_deals_8() {
        assert_eq!(after_two(true, P2), [8, 0]);
    }

    #[test]
    fn a_friendly_summon_leaves_it_set() {
        assert_eq!(after_two(false, P1), [0, 0]);
    }
}
