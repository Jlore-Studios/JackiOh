//! SPEC §8.16 VG #43 Shiversteel (R5865658, R1174000, R1848000).
//! When a Unit its controller controls attacks a Unit, forced ones included, the defender is Frozen (Radiant:
//! forever, R1848000) before the fight; it still strikes back (R1174000). Aura since #9686: Armor `armor` on
//! its controller's Units (§10.4 layer 5, R12), summing with any other; `script_before_9686` has none
//! (R767000).

use jackioh_engine::effects::freeze;
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-043";

/// The defender of an attack one of the controller's Units declared on a Unit.
fn chilled(ctx: &EffectContext<'_>, event: &GameEvent) -> Option<String> {
    let GameEvent::AttackDeclared {
        attacker_id, target_id, ..
    } = event
    else {
        return None;
    };
    let attacker = find_instance(&*ctx.state, attacker_id)?;
    if attacker.controller != ctx.controller {
        return None;
    }
    let defender = find_instance(&*ctx.state, target_id)?;
    (defender.zone.z() == ZoneName::Field).then(|| target_id.clone())
}

fn armor() -> AuraHook {
    aura_hook(|a| {
        vec![AuraEntry {
            applies: your_units(&a),
            mod_: StatMod {
                keywords: Some(vec![Keyword::Armor { n: param(&a, "armor") }]),
                ..StatMod::default()
            },
        }]
    })
}

fn face(forever: bool) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("shiversteel", &[GameEventType::AttackDeclared], move |ctx, event| {
                let Some(defender) = chilled(ctx, event) else {
                    return vec![];
                };
                let mut args = json!({ "target": { "of": "instance", "instanceId": defender } });
                if forever {
                    args["forever"] = json!(true);
                }
                vec![freeze(json_as(args))]
            })
            .with_when(|ctx, event| chilled(ctx, event).is_some()),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let CardScripts { base, radiant } = script_before_9686();
    CardScripts {
        base: Script { aura: Some(armor()), ..base },
        radiant: Script { aura: Some(armor()), ..radiant },
    }
}

/// R767000: no Armor.
pub fn script_before_9686() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const BIG: &str = "stand-in (3) 6/8 R12/16";
    const BODY: &str = "stand-in (1) 4/4";

    fn steel(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [FILLER],
                "backrow": [{ "def": super::ID, "radiant": radiant, "faceUp": true }],
                "field": [BIG],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "field": [BIG, BODY], "library": filler(6) },
        }))
    }

    fn frozen_forever(s: &Scenario, id: &str) -> bool {
        jackioh_engine::freeze::frozen_forever(s.card(id))
    }

    /// The printed `armor`: 1, Radiant 2.
    fn gives_its_controllers_units_armor(radiant: bool, armor: i32) {
        let s = steel(radiant);
        let mine = s.unit_at(P1, 1).id;
        let theirs = s.unit_at(P2, 1).id;
        assert_eq!((s.stats(&mine).armor, s.stats(&theirs).armor), (armor, 0));
        crate::under_kept(super::ID, super::script_before_9686(), || {
            let s = steel(radiant);
            let mine = s.unit_at(P1, 1).id;
            assert_eq!(s.stats(&mine).armor, 0, "R767000: none before #9686");
        });
    }

    mod base {
        use super::*;

        #[test]
        fn its_controllers_units_have_armor_1() {
            gives_its_controllers_units_armor(false, 1);
        }

        #[test]
        fn r5865658_the_unit_its_unit_attacks_is_frozen_and_still_strikes_back() {
            let mut s = steel(false);
            let mine = s.unit_at(P1, 1);
            let theirs = s.unit_at(P2, 1);
            s.attack(&mine.id, &theirs.id);
            assert!(s.card(&theirs.id).frozen.is_some());
            assert!(!frozen_forever(&s, &theirs.id));
            s.expect_stats(&mine.id, json!({ "health": 3 }));
            s.end_turn();
            assert!(s.attacks_of(&theirs.id).is_empty(), "frozen through its controller's next turn");
        }

        #[test]
        fn r5865658_an_enemy_units_attack_freezes_nothing() {
            let mut s = steel(false);
            s.end_turn();
            let theirs = s.unit_at(P2, 1);
            let mine = s.unit_at(P1, 1);
            s.attack(&theirs.id, &mine.id);
            assert!(s.card(&mine.id).frozen.is_none());
        }

        #[test]
        fn r5865658_an_attack_on_the_hero_freezes_nothing() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [FILLER],
                    "backrow": [{ "def": super::super::ID, "faceUp": true }],
                    "field": [BIG],
                    "library": filler(6),
                },
                "p2": { "hand": [FILLER], "library": filler(6) },
            }));
            let mine = s.unit_at(P1, 1);
            s.attack(&mine.id, "hero");
            assert_eq!(s.count("marked"), 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn its_controllers_units_have_armor_2() {
            gives_its_controllers_units_armor(true, 2);
        }

        #[test]
        fn r5865658_r1848000_the_unit_its_unit_attacks_is_frozen_forever() {
            let mut s = steel(true);
            let mine = s.unit_at(P1, 1);
            let theirs = s.unit_at(P2, 1);
            s.attack(&mine.id, &theirs.id);
            assert!(frozen_forever(&s, &theirs.id));
            for _ in 0..2 {
                s.end_turn();
                s.end_turn();
            }
            assert!(frozen_forever(&s, &theirs.id));
        }
    }
}
