//! SPEC §8.12 S+ #46 Phase Fabric (§6.1; R81, R1420, R3535000, R3543002, R3547000, R3547002, R4353001,
//! R4353002, R5382007, R767000, R5113001, R5113000, R781001). A declared target, any Unit (R81, R3547000),
//! then `grant_keyword` Immutable and Immune to Spells, Radiant also Evasive ("Can't be attacked", R3543002;
//! effects still reach it but for a Spell's or Field Spell's aim, R4353002). Immune to Spells bars every
//! Spell's pick from then on, this card's own included (E35; Immutable bars no aim, R4353001), so it is given
//! last and the Spell's other grants land (R3547002). Armor stacks with every source (§6.1). Kept for replays
//! (R767000): `script_v0_6_4c` (no Divine Shield), `script_v0_6_5b` (no Armor), `script_before_5382` (Divine
//! Shield on both faces; R5382007 took it off), `script_before_balance_v` (no Disenchant). Disenchant is catalog
//! data (R7760020); Disenchanted, the same grants go to a random Unit in the deck (R7867001).

use jackioh_engine::prelude::*;

use crate::minerals::{MineralEffects, chosen, disenchant_cast};

pub const ID: &str = "stinkyscapeplus-046";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))]
}

/// The Radiant face adds Evasive. The keywords go in one `grant_keywords` (R5113001), Immune to Spells
/// last (R3547002): once Immutable stands it turns away another card's grant (R5113000), and Immune
/// to Spells bars the Spell (E35), so one grant at a time would land only the first. `shield` and
/// `armor` select the kept versions.
fn effects(radiant: bool, shield: bool, armor: bool) -> MineralEffects {
    Arc::new(move |ctx, target, _in_deck| {
        let mut keywords = vec![json!({ "kind": "Immutable" })];
        if shield {
            keywords.push(json!({ "kind": "Divine Shield" }));
        }
        if armor {
            keywords.push(json!({ "kind": "Armor", "n": param(ctx, "armor") }));
        }
        if radiant {
            keywords.push(json!({ "kind": "Evasive" }));
        }
        keywords.push(json!({ "kind": "Immune to Spells" }));
        vec![grant_keywords(json_as(json!({ "target": target, "keywords": keywords })))]
    })
}

fn phase_fabric(radiant: bool, shield: bool, armor: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| effects(radiant, shield, armor)(&*ctx, chosen(), false))),
        ..Script::default()
    }
}

/// R7867001: Disenchanted, its grants on a random Unit in the deck.
fn with_disenchant(radiant: bool) -> Script {
    Script {
        graveyard_triggers: vec![disenchant_cast("splus-046-disenchanted", effects(radiant, false, true))],
        ..phase_fabric(radiant, false, true)
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: with_disenchant(false),
        radiant: with_disenchant(true),
    }
}

/// R767000: before Stinkyscape++ Balance Changes V gave it Disenchant.
pub fn script_before_balance_v() -> CardScripts {
    CardScripts {
        base: phase_fabric(false, false, true),
        radiant: phase_fabric(true, false, true),
    }
}

/// R767000: through v0.7.0, with Divine Shield too.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: phase_fabric(false, true, true),
        radiant: phase_fabric(true, true, true),
    }
}

/// R767000: through v0.6.5b, no Armor.
pub fn script_v0_6_5b() -> CardScripts {
    CardScripts {
        base: phase_fabric(false, true, false),
        radiant: phase_fabric(true, true, false),
    }
}

/// R767000: through v0.6.4c, no Divine Shield.
pub fn script_v0_6_4c() -> CardScripts {
    CardScripts {
        base: phase_fabric(false, false, false),
        radiant: phase_fabric(true, false, false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const FABRIC: &str = "stinkyscapeplus-046";
    const CRYO: &str = "stinkyscapeplus-022"; // Cryofluid: a Spell that declares one Unit.
    const WALL: &str = "stand-in (1) 1/30";
    const ARMORED: &str = "stand-in (4) 7/7 Armor 7";
    const BIG: &str = "stand-in (1) 9/9";

    fn board(radiant: bool, mine: Value, theirs: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(FABRIC, radiant), CRYO, FILLER], "field": mine, "mana": 8 },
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
            let offered = s.play_targets(FABRIC);
            for unit in [s.unit_at(P1, 1), s.unit_at(P2, 1)] {
                assert!(offered.contains(&Selection::Instance { instance_id: unit.id }));
            }
            assert!(!offered.iter().any(|pick| matches!(pick, Selection::Hero { .. })));
        }

        #[test]
        fn r5382007_immutable_immune_to_spells_and_armor_2_and_no_divine_shield_or_evasive() {
            let mut s = board(false, json!([VANILLA]), json!([]));
            let unit = s.unit_at(P1, 1);
            s.play(FABRIC, pick::targets(pick::instance(&unit)));
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Immutable), 1);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::ImmuneToSpells), 1);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::DivineShield), 0);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Armor), 1);
            assert_eq!(s.stats(&unit).armor, 2);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Evasive), 0);
            s.expect_stats(&unit, json!({ "attack": 4, "health": 4 }));
        }

        #[test]
        fn r767000_the_script_kept_for_v0_7_0_gives_divine_shield_too() {
            crate::under_kept(FABRIC, super::super::script_before_5382(), || {
                for radiant in [false, true] {
                    let mut s = board(radiant, json!([VANILLA]), json!([]));
                    let unit = s.unit_at(P1, 1);
                    s.play(FABRIC, pick::targets(pick::instance(&unit)));
                    assert_eq!(keyword_count(&s, &unit, KeywordKind::DivineShield), 1, "radiant {radiant}");
                    assert_eq!(keyword_count(&s, &unit, KeywordKind::Armor), 1, "radiant {radiant}");
                }
            });
        }

        /// §6.1: the granted Armor stacks with the Armor the Unit prints.
        #[test]
        fn its_armor_stacks_with_printed_armor() {
            let mut s = board(false, json!([ARMORED]), json!([]));
            let unit = s.unit_at(P1, 1);
            s.play(FABRIC, pick::targets(pick::instance(&unit)));
            assert_eq!(s.stats(&unit).armor, 9);
        }

        /// The Armor takes the first hit (no Divine Shield): a 9-attack hit deals 9 less 2.
        #[test]
        fn r5382007_the_armor_softens_the_first_hit() {
            let mut s = scenario(json!({
                "p1": { "hand": [FABRIC, FILLER], "field": [WALL], "library": crate::filler(4) },
                "p2": { "hand": [FILLER], "field": [BIG], "library": crate::filler(4) },
            }));
            let (mine, theirs) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
            s.play(FABRIC, pick::targets(pick::instance(&mine)));
            s.end_turn();
            s.attack(&theirs, &mine);
            assert_eq!(s.card(&mine).damage, 7, "Armor 2 took 2 of the 9");
        }

        #[test]
        fn its_armor_reads_through_param() {
            let mut s = board(false, json!([VANILLA]), json!([]));
            let unit = s.unit_at(P1, 1);
            let moved = crate::upgrade_number(&mut s, FABRIC, "armor");
            assert_eq!(moved, 3);
            s.play(FABRIC, pick::targets(pick::instance(&unit)));
            assert_eq!(s.stats(&unit).armor, 3);
        }

        #[test]
        fn no_spell_may_pick_the_unit_afterwards() {
            let mut s = board(false, json!([VANILLA, VANILLA]), json!([]));
            let (fabric, other) = (s.unit_at(P1, 1), s.unit_at(P1, 2));
            assert!(s.play_targets(CRYO).contains(&Selection::Instance { instance_id: fabric.id.clone() }));
            s.play(FABRIC, pick::targets(pick::instance(&fabric)));
            let offered = s.play_targets(CRYO);
            assert!(!offered.contains(&Selection::Instance { instance_id: fabric.id }));
            assert!(offered.contains(&Selection::Instance { instance_id: other.id }));
        }

        #[test]
        fn an_attack_still_reaches_the_unit() {
            let mut s = board(false, json!([VANILLA]), json!([WALL]));
            let (mine, theirs) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
            s.play(FABRIC, pick::targets(pick::instance(&theirs)));
            s.attack(&mine, &theirs);
            assert_eq!(s.card(&theirs).damage, 4 - 2, "the attack reached it, Armor 2 taking 2");
        }

        /// R767000: through v0.6.4c it gave no Divine Shield nor Armor.
        #[test]
        fn r767000_the_script_kept_for_v0_6_4c_gives_no_divine_shield() {
            crate::under_kept(FABRIC, super::super::script_v0_6_4c(), || {
                let mut s = board(false, json!([VANILLA]), json!([]));
                let unit = s.unit_at(P1, 1);
                s.play(FABRIC, pick::targets(pick::instance(&unit)));
                assert_eq!(keyword_count(&s, &unit, KeywordKind::Immutable), 1);
                assert_eq!(keyword_count(&s, &unit, KeywordKind::DivineShield), 0);
                assert_eq!(s.stats(&unit).armor, 0);
            });
        }

        /// R767000: through v0.6.5b it gave Divine Shield and no Armor, on both faces.
        #[test]
        fn r767000_the_script_kept_for_v0_6_5b_gives_divine_shield_and_no_armor() {
            crate::under_kept(FABRIC, super::super::script_v0_6_5b(), || {
                for radiant in [false, true] {
                    let mut s = board(radiant, json!([VANILLA]), json!([]));
                    let unit = s.unit_at(P1, 1);
                    s.play(FABRIC, pick::targets(pick::instance(&unit)));
                    assert_eq!(keyword_count(&s, &unit, KeywordKind::DivineShield), 1);
                    assert_eq!(keyword_count(&s, &unit, KeywordKind::ImmuneToSpells), 1);
                    assert_eq!(keyword_count(&s, &unit, KeywordKind::Armor), 0);
                    assert_eq!(s.stats(&unit).armor, 0);
                    assert_eq!(keyword_count(&s, &unit, KeywordKind::Evasive), usize::from(radiant));
                }
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3547002_r5382007_immutable_immune_to_spells_armor_4_and_evasive_all_land() {
            let mut s = board(true, json!([VANILLA]), json!([]));
            let unit = s.unit_at(P1, 1);
            s.play(FABRIC, pick::targets(pick::instance(&unit)));
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Immutable), 1);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::ImmuneToSpells), 1);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::DivineShield), 0);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Armor), 1);
            assert_eq!(s.stats(&unit).armor, 4);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Evasive), 1);
            assert_eq!(keyword_count(&s, &unit, KeywordKind::CantDefend), 0, "R3543002: implied, never added");
        }

        #[test]
        fn r3543002_no_attack_may_target_it_afterwards() {
            let mut s = board(true, json!([VANILLA]), json!([WALL]));
            let (mine, theirs) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
            s.play(FABRIC, pick::targets(pick::instance(&theirs)));
            s.expect_refused_with(|s| s.attack(&mine, &theirs), "cannot be attacked");
            assert_eq!(s.card(&theirs).damage, 0);
        }

        #[test]
        fn no_spell_may_pick_the_unit_afterwards() {
            let mut s = board(true, json!([VANILLA]), json!([]));
            let unit = s.unit_at(P1, 1);
            s.play(FABRIC, pick::targets(pick::instance(&unit)));
            assert!(!s.play_targets(CRYO).contains(&Selection::Instance { instance_id: unit.id }));
        }
    }

    mod disenchant {
        use super::*;
        use crate::minerals::testing::{disenchanted, granted_kinds, no_unit_changes_nothing, one_unit_deck, the_deck_unit};

        fn armor_of(card: &CardInstance) -> Option<i32> {
            card.granted_keywords.iter().find_map(|keyword| match keyword {
                Keyword::Armor { n } => Some(*n),
                _ => None,
            })
        }

        #[test]
        fn r7867001_base_a_random_unit_in_the_deck_gains_immutable_armor_2_and_immune_to_spells() {
            let s = disenchanted(super::super::ID, false, one_unit_deck());
            let unit = the_deck_unit(&s);
            assert_eq!(granted_kinds(&unit), [KeywordKind::Immutable, KeywordKind::Armor, KeywordKind::ImmuneToSpells]);
            assert_eq!(armor_of(&unit), Some(2));
        }

        #[test]
        fn r7867001_radiant_a_random_unit_in_the_deck_gains_armor_4_and_evasive_too() {
            let s = disenchanted(super::super::ID, true, one_unit_deck());
            let unit = the_deck_unit(&s);
            assert_eq!(
                granted_kinds(&unit),
                [KeywordKind::Immutable, KeywordKind::Armor, KeywordKind::Evasive, KeywordKind::ImmuneToSpells]
            );
            assert_eq!(armor_of(&unit), Some(4));
        }

        #[test]
        fn r7867001_with_no_unit_in_the_deck_nothing_happens() {
            no_unit_changes_nothing(super::super::ID, false);
            no_unit_changes_nothing(super::super::ID, true);
        }
    }
}
