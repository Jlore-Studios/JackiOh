//! SPEC §8.16 VG #62 Alternating Current (R5865904, R8782000). A Field Spell Crystal-Item, Spell Damage +1
//! (Radiant +2). Activate, once a turn (R384): Tribute one of its controller's Units (§6.3) and add a Second
//! Jolt (#62.1, Radiant on Radiant) stamped (R5865303) with its cost, Attack and Health; its X is that cost
//! (R1848003). The pick is a required Tribute (R8782000): never an Untributable Unit (R1220), nor one the
//! Sacrifice would pass by, across the slash (R3554003) or immune to a tag of this card (R5237010).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-062";
/// VG #62.1 Second Jolt.
pub const SECOND_JOLT: &str = "vainglorious-062-1";

const USES: i32 = 1;
/// R8782000: the Tribute's check, for what the Sacrifice would pass by (R3554003, R5237010).
const IN_REACH: &str = "alternatingCurrentTribute";

fn tributed(ctx: &EffectContext<'_>) -> Option<CardInstance> {
    let Some(Selection::Instance { instance_id }) = ctx.targets.first() else {
        return None;
    };
    find_instance(ctx.state, instance_id).cloned()
}

fn face(radiant: bool, pick: TargetDecl) -> Script {
    let jolt = ActivationDecl {
        id: "jolt".to_string(),
        label: "Tribute a Unit for a Second Jolt".to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![pick],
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
    let in_reach = target_check(|args| {
        args.candidate.is_some_and(|unit| {
            let from = Some(args.self_);
            reaches(args.state, from, unit) && !spell_cannot_reach(args.state, from, unit)
        })
    });
    Script {
        activations: vec![jolt],
        target_checks: IndexMap::from([(IN_REACH, in_reach)]),
        ..Script::default()
    }
}

/// Both faces with the Activate's pick declared as `pick`; `history.rs` keeps the script before R8782000.
pub(crate) fn alternating_current(pick: TargetDecl) -> CardScripts {
    CardScripts { base: face(false, pick.clone()), radiant: face(true, pick) }
}

pub fn script() -> CardScripts {
    let mut pick = TargetDecl::tribute(1, 1, json!({ "side": "ally", "of": ["unit"], "check": IN_REACH }));
    // R703: with no Unit to Tribute the Activate is unusable, not used for nothing (R90).
    pick.required = Some(true);
    alternating_current(pick)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const SPELL: &str = "stand-in (1) Spell";
    const FRIEND: &str = "stand-in (3) 9/9";
    const OLD_GRUM: &str = "felinorsvshumans-037";
    /// FvH #100.1: immune to Humans (R5237010).
    const FELINOR_GOLEM: &str = "felinorsvshumans-100-1";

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

    /// Alternating Current on the `radiant` face in backrow lane 5, clear of a GIGA in lane 1, with `units`
    /// on p1's side.
    fn facing(radiant: bool, units: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [SPELL],
                "field": units,
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true, "lane": 5 }],
                "library": filler(6),
            },
            "p2": { "hand": [SPELL], "field": [FRIEND], "library": filler(6) },
        }))
    }

    /// The Units the listed Activates name, one per action.
    fn offered(s: &Scenario) -> Vec<String> {
        s.activations_of(ID)
            .iter()
            .flat_map(|action| match action {
                ActionBody::Activate { targets: Some(picked), .. } => pick::instance_ids(picked),
                _ => vec![String::new()],
            })
            .collect()
    }

    /// Plays the listed Activate that names `unit`, as a client sends it.
    fn tribute_listed(s: &mut Scenario, unit: &CardInstance) {
        let named = |action: &ActionBody| {
            matches!(action, ActionBody::Activate { targets: Some(picked), .. }
                if pick::instance_ids(picked) == std::slice::from_ref(&unit.id))
        };
        let action = s.activations_of(ID).into_iter().find(named).expect("a listed Activate");
        s.act(action, P1, "the listed Activate");
    }

    fn refused(s: &mut Scenario, unit: &CardInstance) {
        s.expect_refused(|s| s.activate(ID, json!({ "targets": pick::instance(unit) })));
        assert!(s.hand(P1).iter().all(|card| card.def_id != SECOND_JOLT), "no Second Jolt");
    }

    #[test]
    fn r8782000_an_untributable_unit_is_never_offered() {
        for radiant in [false, true] {
            let mut s = facing(radiant, json!([{ "def": OLD_GRUM, "lane": 1 }, { "def": FRIEND, "lane": 3 }]));
            let grum = s.unit_at(P1, 1);
            let friend = s.unit_at(P1, 3);
            assert_eq!(offered(&s), std::slice::from_ref(&friend.id));
            refused(&mut s, &grum);
            s.expect_in_zone(&grum, "field");
        }
    }

    #[test]
    fn r8782000_with_no_unit_to_tribute_the_activate_is_unusable() {
        for radiant in [false, true] {
            for units in [json!([{ "def": OLD_GRUM, "lane": 1 }]), json!([])] {
                let mut s = facing(radiant, units);
                assert!(s.activations_of(ID).is_empty(), "{:?}", s.activations_of(ID));
                s.expect_refused(|s| s.activate(ID, json!({})));
                if let Some(grum) = s.unit(P1, 1) {
                    refused(&mut s, &grum);
                }
            }
        }
    }

    #[test]
    fn r8782000_a_listed_tribute_pays_a_stamped_second_jolt() {
        for radiant in [false, true] {
            let mut s = facing(radiant, json!([FRIEND]));
            let friend = s.unit_at(P1, 1);
            tribute_listed(&mut s, &friend);
            s.expect_in_zone(&friend, "graveyard");
            let jolt = jolt_in_hand(&s);
            assert_eq!(stamped_number(&jolt, "cost"), Some(3));
            assert_eq!(stamped_number(&jolt, "damage"), Some(9));
            assert_eq!(stamped_number(&jolt, "heal"), Some(9));
            assert_eq!(jolt.radiant, radiant);
        }
    }

    #[test]
    fn r8782000_radiant_old_grum_is_tributed() {
        for radiant in [false, true] {
            let mut s = facing(radiant, json!([{ "def": OLD_GRUM, "lane": 1, "radiant": true }]));
            let grum = s.unit_at(P1, 1);
            tribute_listed(&mut s, &grum);
            let jolt = jolt_in_hand(&s);
            assert_eq!(stamped_number(&jolt, "cost"), Some(2));
            assert_eq!(stamped_number(&jolt, "damage"), Some(40));
            assert_eq!(stamped_number(&jolt, "heal"), Some(40));
            // It has Reborn, so it is back: Tributed all the same.
            assert!(jackioh_engine::prelude::returned_by_reborn(&s.unit_at(P1, 1)));
        }
    }

    #[test]
    fn r8782000_a_unit_across_the_slash_is_no_pick() {
        for radiant in [false, true] {
            // Alternating Current stands in lane 5, right of the slash.
            let mut s = facing(radiant, json!([{ "def": FRIEND, "lane": 1 }, { "def": FRIEND, "lane": 4 }]));
            s.state_mut().slashed_lane = Some(3);
            let near = s.unit_at(P1, 4);
            let far = s.unit_at(P1, 1);
            assert_eq!(offered(&s), std::slice::from_ref(&near.id));
            refused(&mut s, &far);
        }
    }

    #[test]
    fn r8782000_a_unit_immune_to_one_of_its_tags_is_no_pick() {
        for radiant in [false, true] {
            let mut s = facing(radiant, json!([FELINOR_GOLEM]));
            let golem = s.unit_at(P1, 1);
            assert_eq!(offered(&s), std::slice::from_ref(&golem.id), "it has no Human tag");
            let current = s.card(ID).id.clone();
            s.card_mut(current.as_str()).granted_tags = Some(vec![Tag::Human]);
            assert!(s.activations_of(ID).is_empty());
            refused(&mut s, &golem);
        }
    }

    #[test]
    fn r8782000_your_own_evasive_unit_can_be_tributed() {
        for radiant in [false, true] {
            let mut s = facing(radiant, json!([FRIEND]));
            let friend = s.unit_at(P1, 1);
            s.card_mut(friend.id.as_str()).granted_keywords.push(Keyword::Evasive);
            tribute_listed(&mut s, &friend);
            s.expect_in_zone(&friend, "graveyard");
            jolt_in_hand(&s);
        }
    }

    #[test]
    fn r8782000_the_kept_script_still_pays_for_old_grum() {
        for radiant in [false, true] {
            crate::under_kept(ID, crate::history::alternating_current_before_8782(), || {
                let mut s = facing(radiant, json!([{ "def": OLD_GRUM, "lane": 1 }]));
                let grum = s.unit_at(P1, 1);
                tribute_listed(&mut s, &grum);
                s.expect_in_zone(&grum, "field");
                assert_eq!(stamped_number(&jolt_in_hand(&s), "damage"), Some(20));
            });
        }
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
