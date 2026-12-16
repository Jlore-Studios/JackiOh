//! SPEC §8.16 VS #A13.1 Your Idol, an Artifact (R6063408, R6063203, R963, R5238008, §6.3 Allure).
//! A trigger on every `attackDeclared` at its seat's hero, forced ones included: it counts them on itself for the
//! game (`attacks`) and Allures the attacker (`allure_unit`, R5238008) on the 2nd, 4th and every even one, every
//! one on the Radiant face (R6063408). An Allured Unit is stolen at the start of its seat's next turn, or
//! destroyed with no room (§6.3).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-a13-1";

/// The attacks at its seat's hero so far.
const ATTACKS: &str = "attacks";
/// "Every other": the attacks it Allures are the multiples of this.
const EVERY_OTHER: i32 = 2;

fn at_your_hero(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    matches!(event, GameEvent::AttackDeclared { target_id, .. } if hero_seat_of(target_id) == Some(ctx.controller))
}

fn idol(radiant: bool) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("idol", &[GameEventType::AttackDeclared], move |ctx, event| {
                let GameEvent::AttackDeclared { attacker_id, .. } = event else {
                    return vec![];
                };
                let seen = recalled(ctx, ATTACKS)
                    .and_then(|seen| seen.as_i64())
                    .map_or(0, |n| n as i32)
                    + 1;
                let mut effects = vec![remember(RememberArgs {
                    key: ATTACKS.to_string(),
                    value: json!(seen),
                })];
                if radiant || seen % EVERY_OTHER == 0 {
                    effects.push(allure_unit(AllureUnitArgs {
                        instance_id: Some(attacker_id.clone()),
                        random_enemy: None,
                    }));
                }
                effects
            })
            .with_when(at_your_hero),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: idol(false),
        radiant: idol(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const GRUNT: &str = "stand-in (1) 1/3";
    /// A Unit the attacks on a Unit hit, never killed.
    const WALL: &str = "stand-in (1) 0/9";

    /// p2's three Units attack p1's hero one after another, then p1's turn comes; who controls each after.
    fn idolized(radiant: bool, at_hero: bool) -> Vec<PlayerId> {
        let mut s = scenario(json!({
            "active": "p2",
            "p1": {
                "library": crate::filler(4),
                "artifacts": [{ "def": ID, "radiant": radiant }],
                "field": [{ "def": WALL, "lane": 5 }],
                "health": 30,
            },
            "p2": { "library": crate::filler(4), "field": [GRUNT, GRUNT, GRUNT] },
        }));
        s.state_mut().players[P2].auto_end_turn = Some(false);
        let attackers: Vec<String> = (1..=3).map(|lane| s.unit_at(P2, lane).id).collect();
        let blocker = s.unit_at(P1, 5).id;
        for attacker in &attackers {
            if at_hero {
                s.attack(attacker.as_str(), "hero");
            } else {
                s.attack(attacker.as_str(), blocker.as_str());
            }
        }
        crate::next_turn_of(&mut s, P1);
        attackers.iter().map(|id| s.card(id.as_str()).controller).collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r6063408_every_other_unit_that_attacks_your_hero_is_allured() {
            assert_eq!(idolized(false, true), vec![P2, P1, P2]);
        }

        #[test]
        fn r6063408_an_attack_on_a_unit_is_not_counted() {
            assert_eq!(idolized(false, false), vec![P2, P2, P2]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063408_every_unit_that_attacks_your_hero_is_allured() {
            assert_eq!(idolized(true, true), vec![P1, P1, P1]);
        }
    }
}
