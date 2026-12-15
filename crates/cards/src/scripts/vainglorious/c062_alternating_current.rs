//! SPEC §8.16 VG #62 Alternating Current (R5865904). A Field Spell, Item and Crystal-Item; Spell Damage +1
//! (Radiant +2) is a catalog keyword. Activate (once a turn, R384): one declared Unit of its controller's is
//! Tributed (§6.3 Sacrifice: past Indestructible, a full death), and a Second Jolt (#62.1; Radiant: a Radiant
//! one) is added to their hand stamped (R5865303) with the Unit's cost, Attack and Health as it stood before
//! the Tribute; its X is fixed at that cost (R1848003), so it costs that much.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-062";
/// VG #62.1 Second Jolt.
pub const SECOND_JOLT: &str = "vainglorious-062-1";

const USES: i32 = 1;

fn tributed(ctx: &EffectContext<'_>) -> Option<CardInstance> {
    let Some(Selection::Instance { instance_id }) = ctx.targets.first() else {
        return None;
    };
    find_instance(ctx.state, instance_id).cloned()
}

fn face(radiant: bool) -> Script {
    let jolt = ActivationDecl {
        id: "jolt".to_string(),
        label: "Tribute a Unit for a Second Jolt".to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"] }))],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let Some(unit) = tributed(ctx) else {
                return vec![];
            };
            let Some(stats) = current_stats(ctx.state, &unit) else {
                return vec![];
            };
            let cost = cost_now(ctx.state, &unit);
            vec![
                sacrifice(json_as(json!({ "target": { "of": "chosen" } }))),
                add_to_hand(json_as(json!({
                    "defId": SECOND_JOLT,
                    "radiant": radiant,
                    "fixedX": cost,
                    "stamped": { "cost": cost, "damage": stats.attack, "heal": stats.health },
                }))),
            ]
        }),
    };
    Script {
        activations: vec![jolt],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: face(false), radiant: face(true) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SPELL: &str = "stand-in (1) Spell";
    const FRIEND: &str = "stand-in (3) 9/9";

    fn lit(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [SPELL],
                "field": [FRIEND],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
            },
            "p2": { "hand": [SPELL], "field": [FRIEND], "library": filler(6) },
        }))
    }

    fn jolt_in_hand(s: &Scenario) -> CardInstance {
        s.hand(P1).into_iter().find(|card| card.def_id == SECOND_JOLT).expect("a Second Jolt in hand")
    }

    mod base {
        use super::*;

        #[test]
        fn r5865904_the_unit_is_tributed_and_its_numbers_stamped_on_a_second_jolt() {
            let mut s = lit(false);
            let friend = s.unit_at(P1, 1);
            s.activate(ID, json!({ "targets": pick::instance(&friend) }));
            s.expect_in_zone(&friend, "graveyard");
            let jolt = jolt_in_hand(&s);
            assert_eq!(stamped_number(&jolt, "cost"), Some(3));
            assert_eq!(stamped_number(&jolt, "damage"), Some(9));
            assert_eq!(stamped_number(&jolt, "heal"), Some(9));
            assert_eq!(cost_now(s.state(), &jolt), 3, "it costs its Unit's cost");
            assert!(!jolt.radiant, "the base face adds a base Second Jolt");
        }

        #[test]
        fn r5865904_an_enemy_unit_is_no_target() {
            let mut s = lit(false);
            let foe = s.unit_at(P2, 1);
            s.expect_refused(|s| s.activate(ID, json!({ "targets": pick::instance(&foe) })));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865904_it_adds_a_radiant_second_jolt() {
            let mut s = lit(true);
            let friend = s.unit_at(P1, 1);
            s.activate(ID, json!({ "targets": pick::instance(&friend) }));
            assert!(jolt_in_hand(&s).radiant);
        }
    }
}
