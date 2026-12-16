//! SPEC §8.12 S+ #47 Plastanium (§6.1, §6.3; R81, R1420, R3535000, R3547000, R656, R767000).
//! A declared target, any Unit (R81, R3547000), then `buff` of health alone (current and maximum, as
//! Fortify's) and `grant_keyword` Divine Shield, which restores a spent shield. Disenchant is catalog data
//! (R7760020); Disenchanted, the same go to a random Unit in the deck (R7867001).

use jackioh_engine::prelude::*;

use crate::minerals::{MineralEffects, chosen, disenchant_cast};

pub const ID: &str = "stinkyscapeplus-047";

/// R81, R3547000: any Unit on either side. R656: Health and Divine Shield help, so a random cast
/// that targets enemies aims this at friends.
fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl { aim: Some(TargetAim::Help), ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] })) }]
}

fn effects() -> MineralEffects {
    Arc::new(|ctx, target, _in_deck| {
        vec![
            buff(json_as(json!({ "target": target, "health": param(ctx, "health") }))),
            grant_keyword(json_as(json!({ "target": target, "keyword": { "kind": "Divine Shield" } }))),
        ]
    })
}

/// `disenchant` false: through Stinkyscape++ Balance Changes V (R767000).
fn plastanium(disenchant: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(|ctx| effects()(&*ctx, chosen(), false))),
        graveyard_triggers: if disenchant {
            vec![disenchant_cast("splus-047-disenchanted", effects())]
        } else {
            Vec::new()
        },
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = plastanium(true);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: before Stinkyscape++ Balance Changes V gave it Disenchant.
pub fn script_before_balance_v() -> CardScripts {
    let base = plastanium(false);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: before the help aim shipped the target declared no aim.
pub fn script_before_help_aim() -> CardScripts {
    let old = vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))];
    let now = script_before_balance_v();
    CardScripts {
        base: Script { targets: old.clone(), ..now.base },
        radiant: Script { targets: old, ..now.radiant },
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const PLASTANIUM: &str = "stinkyscapeplus-047";
    const PALANTIR: &str = "classic-004"; // Palantir: steals the play and casts it at enemies (R831001).
    const MINE: &str = "stand-in (1) 3/3";
    const THEIRS: &str = "stand-in (1) 4/4";
    const SHIELDED: &str = "stand-in (1) 4/4 Divine Shield";
    const WALL: &str = "stand-in (1) 1/30";

    fn board(radiant: bool, mine: Value, theirs: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(PLASTANIUM, radiant), FILLER], "field": mine },
            "p2": { "hand": [FILLER], "field": theirs },
        }))
    }

    fn keyword_count(s: &Scenario, card: &CardInstance, kind: KeywordKind) -> usize {
        s.stats(card).keywords.iter().filter(|keyword| keyword.kind() == kind).count()
    }

    mod base {
        use super::*;

        #[test]
        fn r3547000_it_offers_any_unit_on_either_side_and_no_hero() {
            let s = board(false, json!([VANILLA]), json!([VANILLA]));
            let offered = s.play_targets(PLASTANIUM);
            for unit in [s.unit_at(P1, 1), s.unit_at(P2, 1)] {
                assert!(offered.contains(&Selection::Instance { instance_id: unit.id }));
            }
            assert!(!offered.iter().any(|pick| matches!(pick, Selection::Hero { .. })));
        }

        #[test]
        fn max_health_up_2_keeping_the_damage_and_a_divine_shield_and_no_attack_change() {
            let mut s = board(false, json!([{ "def": VANILLA, "lane": 1, "damage": 1 }]), json!([]));
            let unit = s.unit_at(P1, 1);
            s.play(PLASTANIUM, pick::targets(pick::instance(&unit)));
            s.expect_stats(&unit, json!({ "attack": 4, "health": 5 }));
            assert_eq!(s.stats(&unit).max_health, 6);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::DivineShield), 1);
        }

        #[test]
        fn an_enemy_unit_takes_both() {
            let mut s = board(false, json!([]), json!([VANILLA]));
            let theirs = s.unit_at(P2, 1);
            s.play(PLASTANIUM, pick::targets(pick::instance(&theirs)));
            assert_eq!(s.stats(&theirs).max_health, 6);
            assert_eq!(keyword_count(&s, &theirs, KeywordKind::DivineShield), 1);
        }

        #[test]
        fn a_spent_shield_comes_back() {
            let mut s = board(false, json!([SHIELDED]), json!([]));
            let unit = s.unit_at(P1, 1);
            s.card_mut(&unit).divine_shield_spent = Some(true);
            s.play(PLASTANIUM, pick::targets(pick::instance(&unit)));
            assert_ne!(s.card(&unit).divine_shield_spent, Some(true));
            assert_eq!(keyword_count(&s, &unit, KeywordKind::DivineShield), 1);
        }

        #[test]
        fn health_reads_through_param() {
            let mut s = board(false, json!([VANILLA]), json!([]));
            assert_eq!(upgrade_number(&mut s, PLASTANIUM, "health"), 3);
            let unit = s.unit_at(P1, 1);
            s.play(PLASTANIUM, pick::targets(pick::instance(&unit)));
            assert_eq!(s.stats(&unit).max_health, 7);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn max_health_up_6_and_a_divine_shield() {
            let mut s = board(true, json!([{ "def": VANILLA, "lane": 1, "damage": 1 }]), json!([]));
            let unit = s.unit_at(P1, 1);
            s.play(PLASTANIUM, pick::targets(pick::instance(&unit)));
            s.expect_stats(&unit, json!({ "attack": 4, "health": 9 }));
            assert_eq!(s.stats(&unit).max_health, 10);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::DivineShield), 1);
        }

        #[test]
        fn the_shield_eats_the_first_hit() {
            let mut s = board(true, json!([VANILLA]), json!([WALL]));
            let (unit, wall) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
            s.play(PLASTANIUM, pick::targets(pick::instance(&unit)));
            s.attack(&unit, &wall);
            assert_eq!(s.card(&unit).damage, 0, "the wall's 1 attack is taken by the shield");
            assert_eq!(s.card(&unit).divine_shield_spent, Some(true));
            assert_eq!(s.card(&wall).damage, 4);
        }

        #[test]
        fn health_reads_through_param_on_its_own_face() {
            let mut s = board(true, json!([VANILLA]), json!([]));
            assert_eq!(upgrade_number(&mut s, PLASTANIUM, "health"), 7);
            let unit = s.unit_at(P1, 1);
            s.play(PLASTANIUM, pick::targets(pick::instance(&unit)));
            assert_eq!(s.stats(&unit).max_health, 11);
        }
    }

    /// A (1) Cost Spell, the Cost Palantir answers (R7203003): P1 plays it on their own Unit, P2's face-up
    /// Palantir steals it and casts it at enemies (R831001).
    fn stolen_rig() -> (Scenario, CardInstance, CardInstance) {
        let mut s = scenario(json!({
            "seed": "audit-aim",
            "p1": { "hand": [PLASTANIUM], "field": [{ "def": MINE, "lane": 1 }],
                    "library": [FILLER, FILLER, FILLER], "mana": 10 },
            "p2": { "hand": [FILLER], "field": [{ "def": THEIRS, "lane": 1 }],
                    "backrow": [{ "def": PALANTIR, "faceUp": true }], "library": [FILLER, FILLER, FILLER] },
        }));
        let mine = s.unit_at(P1, 1);
        let theirs = s.unit_at(P2, 1);
        let cast = s.hand(P1)[0].id.clone();
        s.play(cast.as_str(), pick::targets(pick::instance(&mine)));
        (s, mine, theirs)
    }

    #[test]
    fn r656_the_target_aims_help() {
        let scripts = super::script();
        for face in [&scripts.base, &scripts.radiant] {
            assert_eq!(
                serde_json::to_value(&face.targets).unwrap(),
                json!([{
                    "kind": "target",
                    "min": 1,
                    "max": 1,
                    "aim": "help",
                    "filter": { "side": "any", "of": ["unit"] },
                }]),
            );
        }
    }

    mod before_help_aim {
        use super::*;

        use crate::scripts::stinkyscape_plus::c047_plastanium::{ID, script_before_help_aim};

        /// R767000: a game from before the help aim plastaniums the caster's enemy with a stolen cast.
        #[test]
        fn r767000_a_game_before_the_help_aim_plastaniums_the_casters_enemy_with_a_stolen_cast() {
            crate::under_kept(ID, script_before_help_aim(), || {
                let (s, mine, theirs) = stolen_rig();
                assert!(s.pile(P2, "graveyard").iter().any(|card| card.def_id == PLASTANIUM), "P2 stole and cast it");
                assert_eq!(s.stats(&mine).max_health, 5, "the caster's enemy takes the +2 Health");
                assert_eq!(keyword_count(&s, &mine, KeywordKind::DivineShield), 1);
                assert_eq!(s.stats(&theirs).max_health, 4, "the caster's own Unit takes no buff");
                assert_eq!(keyword_count(&s, &theirs, KeywordKind::DivineShield), 0);
            });
        }
    }

    mod disenchant {
        use super::*;
        use crate::minerals::testing::{disenchanted, granted_kinds, no_unit_changes_nothing, one_unit_deck, the_deck_unit};

        fn gains(radiant: bool, health: i32) {
            let s = disenchanted(super::super::ID, radiant, one_unit_deck());
            let unit = the_deck_unit(&s);
            assert_eq!((unit.buffs.attack, unit.buffs.health), (0, health), "radiant {radiant}");
            assert_eq!(granted_kinds(&unit), [KeywordKind::DivineShield], "radiant {radiant}");
        }

        #[test]
        fn r7867001_base_a_random_unit_in_the_deck_gains_2_health_and_divine_shield() {
            gains(false, 2);
        }

        #[test]
        fn r7867001_radiant_a_random_unit_in_the_deck_gains_6_health_and_divine_shield() {
            gains(true, 6);
        }

        #[test]
        fn r7867001_with_no_unit_in_the_deck_nothing_happens() {
            no_unit_changes_nothing(super::super::ID, false);
            no_unit_changes_nothing(super::super::ID, true);
        }
    }
}
