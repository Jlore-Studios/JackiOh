//! SPEC §8.16 VG #123 Commander of the Guard (R5865100, R7758000, R9652001, R9652006; §6.3, R53, R9652007, R767000).
//! Disciple of #44 Catherine (`disciple_cry`). Cry: the declared `guards` of #123.1 Guard Protector (Radiant:
//! Radiant). A watcher on `attackDeclared`: as a friendly Catherine attacks, forced or not, this makes a forced
//! attack (R53) on her target, the enemy hero included.

use jackioh_engine::combat::attack_target_of;
use jackioh_engine::damage::DamageTarget;
use jackioh_engine::prelude::*;

use crate::disciples::disciple_cry;

pub const ID: &str = "vainglorious-123";

const CATHERINE: &str = "vainglorious-044";
const PROTECTOR: &str = super::c123_1_guard_protector::ID;

/// R9652006: what a friendly Catherine, never this card itself, attacks.
fn catherines_target(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<TargetSpec> {
    let GameEvent::AttackDeclared { attacker_id, target_id, .. } = event else {
        return None;
    };
    if ctx.self_.as_ref().is_some_and(|me| me.id == *attacker_id) {
        return None;
    }
    let catherine = find_instance(ctx.state, attacker_id)?;
    if identity_of(&catherine.def_id) != CATHERINE || catherine.controller != ctx.controller {
        return None;
    }
    match attack_target_of(ctx.state, target_id)? {
        DamageTarget::Hero { player } => (player != ctx.controller).then_some(TargetSpec::EnemyHero),
        DamageTarget::Unit { instance } => Some(TargetSpec::Instance { instance_id: instance.id }),
    }
}

fn joins_catherine() -> TriggerDef {
    TriggerDef::new("commander-joins-catherine", &[GameEventType::AttackDeclared], |ctx, event| {
        let Some(target) = catherines_target(ctx, event) else {
            return vec![];
        };
        vec![forced_attack(ForcedAttackArgs {
            attacker: TargetSpec::SelfCard,
            target,
            allies: None,
        })]
    })
    .with_when(|ctx, event| catherines_target(ctx, event).is_some())
}

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(disciple_cry(CATHERINE, radiant, |ctx, radiant| {
            (0..param(&*ctx, "guards"))
                .map(|_| summon(json_as(json!({ "defId": PROTECTOR, "radiant": radiant }))))
                .collect()
        })),
        triggers: vec![joins_catherine()],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{CATHERINE, ID, PROTECTOR};

    const TARGET: &str = "stand-in (1) 0/30";
    const OTHER: &str = "stand-in (1) 1/3";

    fn adds_catherine_and_summons(radiant: bool, guards: usize) {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "mana": 10, "library": filler(4) },
            "p2": { "library": filler(4) },
        }));
        s.play(ID, json!({}));
        let hand = s.hand(P1);
        assert_eq!(def_ids(&hand), vec![CATHERINE.to_string()]);
        assert_eq!(hand[0].radiant, radiant);
        let summoned: Vec<CardInstance> =
            (1..=5).filter_map(|lane| s.unit(P1, lane)).filter(|card| card.def_id == PROTECTOR).collect();
        assert_eq!(summoned.len(), guards);
        assert!(summoned.iter().all(|card| card.radiant == radiant));
    }

    fn beside_catherine(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "field": [{ "def": CATHERINE, "lane": 2 }, { "def": ID, "lane": 3, "radiant": radiant }, { "def": OTHER, "lane": 4 }],
                "library": filler(4),
            },
            "p2": { "field": [{ "def": TARGET, "lane": 2 }], "library": filler(4) },
        }))
    }

    /// The combat hits the Commander dealt, by target.
    fn commander_hits(s: &Scenario) -> Vec<Value> {
        let commander = s.card(ID).id.clone();
        s.events_of("damage")
            .iter()
            .map(js)
            .filter(|event| event["sourceId"] == commander.as_str() && event["combat"] == true)
            .map(|event| event["targetId"].clone())
            .collect()
    }

    fn joins_her_attack_on_a_unit(radiant: bool) {
        let mut s = beside_catherine(radiant);
        let target = s.unit_at(P2, 2).id.clone();
        let catherine = s.unit_at(P1, 2).id.clone();
        s.attack(&catherine, &target);
        assert_eq!(commander_hits(&s), [json!(target)]);
    }

    mod base {
        use super::*;

        #[test]
        fn r9652006_adds_catherine_and_summons_two_guard_protectors() {
            adds_catherine_and_summons(false, 2);
        }

        #[test]
        fn r9652006_it_attacks_the_unit_catherine_attacks() {
            joins_her_attack_on_a_unit(false);
        }

        #[test]
        fn r9652006_it_attacks_the_enemy_hero_with_her() {
            let mut s = scenario(json!({
                "p1": { "field": [{ "def": CATHERINE, "lane": 2 }, { "def": ID, "lane": 3 }], "library": filler(4) },
                "p2": { "library": filler(4) },
            }));
            let catherine = s.unit_at(P1, 2).id.clone();
            let hero = format!("hero-{}", P2.as_str());
            s.attack(&catherine, "hero");
            assert_eq!(commander_hits(&s), [json!(hero)]);
        }

        #[test]
        fn r9652006_another_allys_attack_or_its_own_brings_no_second() {
            for lane in [3, 4] {
                let mut s = beside_catherine(false);
                let target = s.unit_at(P2, 2).id.clone();
                let attacker = s.unit_at(P1, lane).id.clone();
                s.attack(&attacker, &target);
                assert_eq!(commander_hits(&s).len(), usize::from(lane == 3), "lane {lane}");
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r9652006_adds_a_radiant_catherine_and_three_radiant_guard_protectors() {
            adds_catherine_and_summons(true, 3);
        }

        #[test]
        fn r9652006_it_attacks_the_unit_catherine_attacks() {
            joins_her_attack_on_a_unit(true);
        }
    }
}
