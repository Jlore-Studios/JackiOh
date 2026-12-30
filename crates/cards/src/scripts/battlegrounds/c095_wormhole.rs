//! SPEC §8.18 BG #95 Wormhole (R9249052, R9249053, R9254001, R9966006).
//! In the window of the declared attack (§4.2 step 4): two Attack Buffs by the difference as shown, which the blow then
//! reads. It stays set while the two are equal. The Radiant face's Divine Shield is there for that blow.

use jackioh_engine::prelude::*;

use crate::battlegrounds_traps::{attack_of, enemy_attacker, instance};

pub const ID: &str = "battlegrounds-095";

fn uneven(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<(String, String, i32)> {
    let attacker = enemy_attacker(ctx, event)?;
    let GameEvent::AttackDeclared { target_id, .. } = event else {
        return None;
    };
    let target = find_instance(&*ctx.state, target_id)?.id.clone();
    let more = attack_of(&*ctx.state, &attacker) - attack_of(&*ctx.state, &target);
    (more != 0).then_some((attacker, target, more))
}

fn wormhole(shields: bool) -> Script {
    let swap = TriggerDef::new("wormhole", &[GameEventType::AttackDeclared], move |ctx, event| {
        let Some((attacker, target, more)) = uneven(ctx, event) else {
            return Vec::new();
        };
        let mut effects = vec![
            buff(json_as(json!({ "target": instance(&attacker), "attack": -more }))),
            buff(json_as(json!({ "target": instance(&target), "attack": more }))),
        ];
        if shields {
            let shield = json!({ "target": instance(&target), "keyword": { "kind": "Divine Shield" } });
            effects.push(grant_keyword(json_as(shield)));
        }
        effects
    })
    .with_when(|ctx, event| uneven(ctx, event).is_some());
    Script {
        triggers: vec![swap],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: wormhole(false),
        radiant: wormhole(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::battlegrounds_traps::stage::*;
    use crate::testing::*;

    type Stats = Vec<(i32, i32)>;

    fn swapped(radiant: bool, mine: &str, attacker: &str) -> (usize, Stats, Stats) {
        let mut s = staged(ID, radiant, &[mine], &[attacker]);
        strike(&mut s, 1, 1);
        (springs(&s), stats(&s, P1), stats(&s, P2))
    }

    #[test]
    fn base_the_two_swap_attack_before_the_blow() {
        let (mine, foe) = ("stand-in (1) 2/9", "stand-in (1) 40/50");
        assert_eq!(swapped(false, mine, foe), (1, vec![(40, 7)], vec![(2, 10)]));
    }

    #[test]
    fn radiant_yours_has_divine_shield_for_it() {
        let (mine, foe) = ("stand-in (1) 2/9", "stand-in (1) 40/50");
        assert_eq!(swapped(true, mine, foe), (1, vec![(40, 9)], vec![(2, 10)]));
    }

    #[test]
    fn r9966006_it_swaps_a_weaker_attacker_too_and_waits_for_a_difference() {
        let (mine, token) = ("stand-in (1) 9/9", "stand-in (1) 1/40");
        assert_eq!(swapped(false, mine, token), (1, vec![], vec![(9, 39)]));
        assert_eq!(swapped(false, mine, "stand-in (1) 9/40").0, 0);
    }
}
