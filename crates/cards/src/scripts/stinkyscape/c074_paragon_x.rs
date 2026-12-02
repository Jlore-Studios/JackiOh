//! S #74 Paragon-X (SPEC §8.10 row 74, §6.1, §6.3, R23, R4353001, E35, R101, R1849000, R767000).
//! Keywords are catalog data. Immune to Spells (`restrictions::spell_cannot_reach`): no Spell may
//! target it, and a Spell's sweep passes it by, damage and destroys alike, its Divine Shield kept; a
//! Unit's or a Trap's lands. Tribute 3 is its play's cost (`StaticFlags.tribute`), Tribute 2 until issue
//! #5691 (R5691002); Evasive since then is catalog data. It prints Immune to
//! Spells in place of the old Immune to Spell Damage flag, which `script_v0_5_11` keeps.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-074";

/// §6.3 "Tribute 3" since issue #5691 (R5691002): three of your Units, or a Sheep Token, which is worth 2
/// (§3.2), and one more.
const TRIBUTE_COST: i32 = 3;
/// "Tribute 2", before issue #5691.
const TRIBUTE_BEFORE_5691: i32 = 2;

/// Both faces, played for `tribute` Units; `immune_to_spell_damage`: the old flag (R1849000). The Radiant face
/// adds Pierce, catalog data, and keeps the Tribute.
fn paragon(tribute: i32, immune_to_spell_damage: Option<bool>) -> CardScripts {
    let base = Script {
        static_flags: Some(StaticFlags {
            tribute: Some(tribute),
            immune_to_spell_damage,
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

pub fn script() -> CardScripts {
    paragon(TRIBUTE_COST, None)
}

/// R767000: before issue #5691, Tribute 2 (R5691002); `KEPT_SCRIPTS` folds those replays under it.
pub fn script_before_5691() -> CardScripts {
    paragon(TRIBUTE_BEFORE_5691, None)
}

/// R767000: through v0.5.11 it carried Immune to Spell Damage as a flag (R1849000: a Spell's hit on it
/// was no damage instance; its destroy still reached it); `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_5_11() -> CardScripts {
    paragon(TRIBUTE_BEFORE_5691, Some(true))
}

#[cfg(test)]
mod tests {
    use jackioh_engine::play_choices::tribute_cost_of;
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;

    const FILLER: &str = "core-005"; // Stockpile
    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const POWDER_SPRAY: &str = "classicplus-012-4"; // Powder Spray
    const SORCERER: &str = "core-068"; // Twisted Sorcerer
    const HIT_JOB: &str = "core-016"; // Hit Job
    const ARMAGEDDON: &str = "core-088"; // Twisting Nether

    fn holding(radiant: bool, p2_hand: Value) -> Scenario {
        crate::scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "field": [VANILLA, VANILLA, VANILLA],
                "library": crate::filler(4),
            },
            "p2": { "hand": p2_hand, "library": crate::filler(4) },
        }))
    }

    fn on_the_field(radiant: bool, p2_hand: Value) -> Scenario {
        let mut s = holding(radiant, p2_hand);
        // The Tribute the script in force asks: 3, or a kept script's 2 (R5691002).
        let tribute = tribute_cost_of(s.state(), s.card(ID));
        let tributes: Vec<String> = (1..=tribute).map(|lane| s.unit_at(P1, lane).id).collect();
        s.play(ID, json!({ "zone": 1, "tributes": tributes }));
        s.end_turn();
        s
    }

    fn has(s: &Scenario, card: &CardInstance, kind: KeywordKind) -> bool {
        has_keyword(&s.stats(card).keywords, kind)
    }

    fn hit(s: &Scenario, card: &CardInstance) -> bool {
        s.last_events().iter().any(|event| matches!(
            event,
            GameEvent::Damage { target_id, .. } if *target_id == card.id
        ))
    }

    mod base {
        use super::*;

        #[test]
        fn r5691002_refused_without_three_tributes() {
            let mut s = holding(false, json!([]));
            let two: Vec<String> = [1, 2].map(|lane| s.unit_at(P1, lane).id).to_vec();
            s.expect_refused_with(|s| s.play(ID, json!({ "zone": 4 })), "needs Tribute 3");
            s.expect_refused_with(|s| s.play(ID, json!({ "zone": 4, "tributes": two })), "needs Tribute 3");
            let tributes: Vec<String> = [1, 2, 3].map(|lane| s.unit_at(P1, lane).id).to_vec();
            s.play(ID, json!({ "zone": 4, "tributes": tributes }));
            let paragon = s.unit_at(P1, 4);
            assert_eq!(paragon.def_id, ID);
            assert!((1..=3).all(|lane| s.unit(P1, lane).is_none()), "the three tributes went");
            s.attack(&paragon, "hero");
            s.expect_health(P2, HERO_HEALTH - 10);
        }

        /// R5691002: both faces print Evasive since issue #5691, catalog data.
        #[test]
        fn r5691002_both_faces_are_evasive() {
            for radiant in [false, true] {
                let s = on_the_field(radiant, json!([]));
                let paragon = s.unit_at(P1, 1);
                assert!(has(&s, &paragon, KeywordKind::Evasive), "radiant {radiant}");
            }
        }

        /// R767000, R5691002: the script kept before issue #5691 asks Tribute 2.
        #[test]
        fn r5691002_the_script_kept_before_issue_5691_needs_tribute_2() {
            crate::under_kept(ID, super::super::script_before_5691(), || {
                let s = holding(false, json!([]));
                assert_eq!(tribute_cost_of(s.state(), s.card(ID)), 2);
            });
        }

        #[test]
        fn immune_to_spells_no_spell_may_target_it() {
            let mut s = on_the_field(false, json!([HIT_JOB, FILLER]));
            let paragon = s.unit_at(P1, 1);
            assert!(has(&s, &paragon, KeywordKind::ImmuneToSpells));
            assert!(immune_to_spells(s.state(), &paragon));
            let spell = s.card(HIT_JOB).clone();
            assert!(spell_cannot_reach(s.state(), Some(&spell), &paragon));
            s.expect_refused(|s| s.play(HIT_JOB, json!({ "targets": pick::instance(&paragon) })));
            s.expect_in_zone(&paragon, "field");
        }

        #[test]
        fn a_damaging_spells_sweep_skips_it_and_keeps_divine_shield() {
            let mut s = on_the_field(false, json!([POWDER_SPRAY]));
            let paragon = s.unit_at(P1, 1);
            assert!(has(&s, &paragon, KeywordKind::DivineShield));
            s.play(POWDER_SPRAY, json!({}));
            // The hero takes the sweep's 3; the Paragon is passed by.
            s.expect_health(P1, HERO_HEALTH - 3);
            s.expect_stats(&paragon, json!({ "attack": 10, "health": 1 }));
            assert!(has(&s, &paragon, KeywordKind::DivineShield), "no instance, so no shield spent");
            assert!(!hit(&s, &paragon));
        }

        #[test]
        fn a_spells_destroy_all_passes_it_by() {
            let mut s = on_the_field(false, json!([ARMAGEDDON]));
            let paragon = s.unit_at(P1, 1);
            s.play(ARMAGEDDON, json!({}));
            s.expect_in_zone(&paragon, "field");
        }

        #[test]
        fn a_units_hit_lands() {
            let mut s = on_the_field(false, json!([SORCERER]));
            let paragon = s.unit_at(P1, 1);
            s.play(SORCERER, json!({ "zone": 1, "targets": pick::instance(&paragon) }));
            assert!(!has(&s, &paragon, KeywordKind::DivineShield), "the Cry's hit took the shield");
            s.expect_stats(&paragon, json!({ "health": 1 }));
        }

        #[test]
        fn its_death_fuses_nothing_it_is_no_starship_piece() {
            // Two Units' Cries: the first takes the Divine Shield, the second kills it.
            let mut s = on_the_field(false, json!([SORCERER, SORCERER]));
            let paragon = s.unit_at(P1, 1);
            assert!(!has(&s, &paragon, KeywordKind::StarshipPiece));
            s.play(SORCERER, json!({ "zone": 1, "targets": pick::instance(&paragon) }));
            s.play(SORCERER, json!({ "zone": 2, "targets": pick::instance(&paragon) }));
            s.expect_in_zone(&paragon, "graveyard");
            assert!(dormant_starship_of(s.state(), P1).is_none(), "no piece died, so no Dormant Starship");
            assert!(!s.events().iter().any(|event| matches!(event, GameEvent::StarshipFused { .. })));
        }

        #[test]
        fn r767000_the_script_kept_for_v0_5_11_spares_it_a_spells_damage_by_its_flag() {
            // As v0.5.11 printed it: the flag alone (R1849000).
            let old = |def: &mut CardDef| {
                for face in [&mut def.base, &mut def.radiant] {
                    face.keywords.retain(|keyword| keyword.kind() != KeywordKind::ImmuneToSpells);
                }
            };
            crate::under_kept_as(ID, super::super::script_v0_5_11(), old, || {
                let mut s = on_the_field(false, json!([POWDER_SPRAY]));
                let paragon = s.unit_at(P1, 1);
                assert!(!immune_to_spells(s.state(), &paragon));
                s.play(POWDER_SPRAY, json!({}));
                s.expect_stats(&paragon, json!({ "health": 1 }));
                assert!(has(&s, &paragon, KeywordKind::DivineShield));
                assert!(!hit(&s, &paragon));
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn is_20_2_with_pierce_and_immune_to_spells() {
            let mut s = on_the_field(true, json!([POWDER_SPRAY]));
            let paragon = s.unit_at(P1, 1);
            s.expect_stats(&paragon, json!({ "attack": 20, "health": 2 }));
            assert!(has(&s, &paragon, KeywordKind::Pierce));
            assert!(has(&s, &paragon, KeywordKind::ImmuneToSpells));
            // A Spell's sweep passes it by.
            s.play(POWDER_SPRAY, json!({}));
            s.expect_stats(&paragon, json!({ "health": 2 }));
            assert!(has(&s, &paragon, KeywordKind::DivineShield));
            assert!(!hit(&s, &paragon));
        }

        #[test]
        fn its_death_fuses_nothing() {
            let mut s = on_the_field(true, json!([SORCERER, SORCERER]));
            let paragon = s.unit_at(P1, 1);
            s.play(SORCERER, json!({ "zone": 1, "targets": pick::instance(&paragon) }));
            s.play(SORCERER, json!({ "zone": 2, "targets": pick::instance(&paragon) }));
            s.expect_in_zone(&paragon, "graveyard");
            assert!(dormant_starship_of(s.state(), P1).is_none());
        }
    }
}
