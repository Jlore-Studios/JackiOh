//! SPEC §8.16 VG #24 Breaking Point (R5865100, R2199000, R5865602).
//! The aura is §10.4 layer 5: Frenzy on its controller's Units (R12). The gain is a `buff` of the declared
//! `gain` Attack and a granted Armor of `gain`, which sums with any other (§6.1); both stay while the Unit
//! does (R78). Base, "after one attacks": the `allyAttack` hook (R2199000), after each combat's closing check,
//! to a survivor only. Radiant, "when one attacks": an `attackDeclared` trigger (R5865602), answered once
//! the attack's step is done, so the gain raises its later attacks, not that combat.

use jackioh_engine::combat::ally_attack_of;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-024";

fn aura() -> AuraHook {
    aura_hook(|a| {
        let controller = a.self_.controller;
        vec![AuraEntry {
            applies: Box::new(move |unit: &CardInstance| unit.controller == controller),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Frenzy]),
                ..StatMod::default()
            },
        }]
    })
}

fn gain(ctx: &EffectContext<'_>, attacker_id: &str) -> Vec<Effect> {
    let Some(attacker) = find_instance(ctx.state, attacker_id) else {
        return vec![];
    };
    if attacker.controller != ctx.controller || attacker.zone.z() != ZoneName::Field {
        return vec![];
    }
    let amount = param(ctx, "gain");
    let target = json!({ "of": "instance", "instanceId": attacker_id });
    vec![
        buff(json_as(json!({ "target": target.clone(), "attack": amount }))),
        grant_keyword(json_as(json!({ "target": target, "keyword": { "kind": "Armor", "n": amount } }))),
    ]
}

/// R5865602: the attacker of an `attackDeclared`, when its controller is this card's.
fn ally_attacker(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let GameEvent::AttackDeclared { attacker_id, .. } = event else {
        return None;
    };
    find_instance(ctx.state, attacker_id)
        .filter(|attacker| attacker.controller == ctx.controller)
        .map(|attacker| attacker.id.clone())
}

pub fn script() -> CardScripts {
    let base = Script {
        aura: Some(aura()),
        ally_attack: Some(hook(|ctx| {
            let Some(facts) = ally_attack_of(ctx) else {
                return vec![];
            };
            if !facts.survived {
                return vec![];
            }
            gain(ctx, &facts.attacker_id)
        })),
        ..Script::default()
    };
    let radiant = Script {
        aura: Some(aura()),
        triggers: vec![
            TriggerDef::new("breaking-point", &[GameEventType::AttackDeclared], |ctx, event| {
                ally_attacker(ctx, event).map(|id| gain(ctx, &id)).unwrap_or_default()
            })
            .with_when(|ctx, event| ally_attacker(ctx, event).is_some()),
        ],
        ..Script::default()
    };
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const WALL: &str = "stand-in (0) 0/30";
    const BODY: &str = "stand-in (0) 2/9 Rush";

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true, "lane": 1 }],
                "field": [{ "def": BODY, "lane": 1 }],
                "hand": [FILLER],
                "library": filler(4),
            },
            "p2": { "field": [{ "def": WALL, "lane": 1 }, { "def": BODY, "lane": 2 }], "hand": [FILLER], "library": filler(4) },
        }))
    }

    fn armor_of(s: &Scenario, id: &str) -> i32 {
        s.stats(id)
            .keywords
            .iter()
            .map(|keyword| match keyword {
                Keyword::Armor { n } => *n,
                _ => 0,
            })
            .sum()
    }

    fn check(radiant: bool, gain: i32, hit_with_gain: bool) {
        // `hit_with_gain`: whether the attack's own combat already deals the gain.
        let mut s = board(radiant);
        let mine = s.unit_at(P1, 1).id;
        let theirs = s.unit_at(P2, 2).id;
        assert!(has_keyword(&s.stats(&mine).keywords, KeywordKind::Frenzy), "its controller's Units");
        assert!(!has_keyword(&s.stats(&theirs).keywords, KeywordKind::Frenzy), "not the enemy's");
        let wall = s.unit_at(P2, 1).id;
        s.attack(&mine, &wall);
        assert_eq!(s.stats(&mine).attack, 2 + gain);
        assert_eq!(armor_of(&s, &mine), gain);
        let dealt = if hit_with_gain { 2 + gain } else { 2 };
        assert_eq!(s.stats(&wall).health, 30 - dealt);
        s.end_turn();
        s.end_turn();
        assert_eq!(s.stats(&mine).attack, 2 + gain, "for good");
    }

    #[test]
    fn base_after_one_attacks_it_gains_1_attack_and_1_armor() {
        check(false, 1, false);
    }

    #[test]
    fn r5865602_radiant_when_one_attacks_it_gains_2_attack_and_2_armor_as_its_attack_is_answered() {
        check(true, 2, false);
    }

    #[test]
    fn r5865602_an_enemy_attack_gains_nothing() {
        let mut s = board(true);
        s.end_turn();
        let theirs = s.unit_at(P2, 2).id;
        s.attack(&theirs, "hero");
        assert_eq!(s.stats(&theirs).attack, 2);
    }
}
