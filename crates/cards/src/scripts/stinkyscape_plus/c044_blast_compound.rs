//! SPEC §8.12 S+ #44 Blast Compound (§3.2, §6.1, §6.3; R81, R1420, R3535000, R3547000, R3547001, R7760020,
//! R7867001, R767000, R9386000).
//! A declared target, any Unit (R81, R3547000), then `buff` of attack alone, `grant_keyword` Cleave and
//! `lock` on the target's zones (§6.3 Lock; R3547001, R9386000), as Meteor does. The Lock refuses summons into
//! the zone; its occupant keeps its Cleave. Disenchant is catalog data (R7760020); Disenchanted, the buff
//! and Cleave go to a random Unit in the deck, which has no zone to Lock (R7867001).

use jackioh_engine::prelude::*;

use crate::minerals::{MineralEffects, chosen, disenchant_cast};

pub const ID: &str = "stinkyscapeplus-044";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))]
}

fn effects() -> MineralEffects {
    Arc::new(|ctx, target, in_deck| {
        let mut effects = vec![
            buff(json_as(json!({ "target": target, "attack": param(ctx, "attack") }))),
            grant_keyword(json_as(json!({ "target": target, "keyword": { "kind": "Cleave" } }))),
        ];
        if !in_deck {
            effects.push(lock(json_as(json!({ "zone": target }))));
        }
        effects
    })
}

/// `disenchant` false: through Stinkyscape++ Balance Changes V (R767000).
fn blast_compound(disenchant: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(|ctx| effects()(&*ctx, chosen(), false))),
        graveyard_triggers: if disenchant {
            vec![disenchant_cast("splus-044-disenchanted", effects())]
        } else {
            Vec::new()
        },
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = blast_compound(true);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: before Stinkyscape++ Balance Changes V gave it Disenchant.
pub fn script_before_balance_v() -> CardScripts {
    let base = blast_compound(false);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const BLAST: &str = "stinkyscapeplus-044";
    const FLEXIBLE: &str = "stand-in (1) 4/4 Flexible";

    fn board(radiant: bool, mine: Value, theirs: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(BLAST, radiant), FILLER], "field": mine },
            "p2": { "hand": [FILLER], "field": theirs },
        }))
    }

    fn keyword_count(s: &Scenario, card: &CardInstance, kind: KeywordKind) -> usize {
        s.stats(card).keywords.iter().filter(|keyword| keyword.kind() == kind).count()
    }

    fn locked(s: &Scenario, player: PlayerId, row: Row, lane: i32) -> bool {
        is_locked(s.state(), ZoneSlot { player, row, lane })
    }

    fn locked_zones(s: &Scenario) -> usize {
        [P1, P2]
            .into_iter()
            .flat_map(|player| (1..=UNIT_ZONES).map(move |lane| (player, lane)))
            .filter(|(player, lane)| locked(s, *player, Row::Units, *lane))
            .count()
    }

    mod base {
        use super::*;

        #[test]
        fn r3547000_it_offers_any_unit_on_either_side_and_no_hero() {
            let s = board(false, json!([VANILLA]), json!([VANILLA]));
            let offered = s.play_targets(BLAST);
            for unit in [s.unit_at(P1, 1), s.unit_at(P2, 1)] {
                assert!(offered.contains(&Selection::Instance { instance_id: unit.id }));
            }
            assert!(!offered.iter().any(|pick| matches!(pick, Selection::Hero { .. })));
        }

        #[test]
        fn attack_up_2_cleave_and_the_zone_locked() {
            let mut s = board(false, json!([]), json!([{ "def": VANILLA, "lane": 2 }]));
            let target = s.unit_at(P2, 2);
            s.play(BLAST, pick::targets(pick::instance(&target)));
            s.expect_stats(&target, json!({ "attack": 6, "health": 4 }));
            assert_eq!(s.stats(&target).max_health, 4);
            assert_eq!(keyword_count(&s, &target, KeywordKind::Cleave), 1);
            s.expect_in_zone(&target, "field");
            assert!(locked(&s, P2, Row::Units, 2));
        }

        #[test]
        fn r3547001_the_lock_is_the_zone_the_unit_stands_in_and_no_other() {
            let mut s = board(
                false,
                json!([{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 3 }]),
                json!([{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 3 }]),
            );
            let target = s.unit_at(P1, 3);
            s.play(BLAST, pick::targets(pick::instance(&target)));
            assert!(locked(&s, P1, Row::Units, 3), "its own zone");
            assert_eq!(locked_zones(&s), 1, "the zone beside it, the same lane across and the other side's stay open");
            assert!(s.last_events().iter().any(|event| {
                matches!(event, GameEvent::Locked { player: P1, row: Row::Units, lane: 3 })
            }));
            assert_eq!(s.unit_at(P1, 3).id, target.id, "the occupant is unaffected and stays");
        }

        #[test]
        fn r3547001_a_unit_in_the_backrow_locks_its_backrow_zone() {
            let mut s = board(
                false,
                json!([{ "def": FLEXIBLE, "lane": 2, "row": "backrow" }]),
                json!([]),
            );
            let target = s.backrow(P1, 2).expect("the Flexible Unit stands in the backrow");
            s.play(BLAST, pick::targets(pick::instance(&target)));
            assert!(locked(&s, P1, Row::Backrow, 2));
            assert_eq!(locked_zones(&s), 0, "no unit zone is locked");
            assert_eq!(keyword_count(&s, &target, KeywordKind::Cleave), 1);
        }

        #[test]
        fn r9386000_a_giga_locks_both_its_unit_zones() {
            let mut s = board(false, json!([]), json!([{ "def": VANILLA, "lane": 2 }]));
            let target = s.unit_at(P2, 2);
            crate::stamp_giga(&mut s, &target.id);
            s.play(BLAST, pick::targets(pick::instance(&target)));
            s.expect_stats(&target, json!({ "attack": 6, "health": 4 }));
            assert_eq!(crate::lock_events(&s), ["p2 units 2", "p2 units 3"]);
            assert_eq!(crate::locked_zones(&s), ["p2 units 2", "p2 units 3"], "no backrow zone");
        }

        #[test]
        fn an_enemy_unit_takes_the_attack_and_its_zone_locks_on_their_side() {
            let mut s = board(false, json!([VANILLA]), json!([VANILLA]));
            let (mine, theirs) = (s.unit_at(P1, 1), s.unit_at(P2, 1));
            s.play(BLAST, pick::targets(pick::instance(&theirs)));
            s.expect_stats(&theirs, json!({ "attack": 6, "health": 4 }));
            s.expect_stats(&mine, json!({ "attack": 4, "health": 4 }));
            assert!(locked(&s, P2, Row::Units, 1));
            assert!(!locked(&s, P1, Row::Units, 1));
        }

        #[test]
        fn cleave_once_on_a_unit_that_has_it() {
            let mut s = board(false, json!(["stand-in (1) 4/4 Cleave"]), json!([]));
            let unit = s.unit_at(P1, 1);
            s.play(BLAST, pick::targets(pick::instance(&unit)));
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Cleave), 1);
        }

        #[test]
        fn attack_reads_through_param() {
            let mut s = board(false, json!([VANILLA]), json!([]));
            assert_eq!(upgrade_number(&mut s, BLAST, "attack"), 3);
            let unit = s.unit_at(P1, 1);
            s.play(BLAST, pick::targets(pick::instance(&unit)));
            s.expect_stats(&unit, json!({ "attack": 7, "health": 4 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn attack_up_6_cleave_and_the_zone_locked() {
            let mut s = board(true, json!([{ "def": VANILLA, "lane": 4 }]), json!([]));
            let target = s.unit_at(P1, 4);
            s.play(BLAST, pick::targets(pick::instance(&target)));
            s.expect_stats(&target, json!({ "attack": 10, "health": 4 }));
            assert_eq!(s.stats(&target).max_health, 4);
            assert_eq!(keyword_count(&s, &target, KeywordKind::Cleave), 1);
            assert!(locked(&s, P1, Row::Units, 4));
            assert_eq!(locked_zones(&s), 1);
        }

        #[test]
        fn attack_reads_through_param_on_its_own_face() {
            let mut s = board(true, json!([VANILLA]), json!([]));
            assert_eq!(upgrade_number(&mut s, BLAST, "attack"), 7);
            let unit = s.unit_at(P1, 1);
            s.play(BLAST, pick::targets(pick::instance(&unit)));
            s.expect_stats(&unit, json!({ "attack": 11, "health": 4 }));
        }
    }

    mod disenchant {
        use super::*;
        use crate::minerals::testing::{disenchanted, no_unit_changes_nothing, one_unit_deck, the_deck_unit};

        fn r7867001_a_deck_unit_gains_the_attack_and_cleave_and_no_zone_locks(radiant: bool, attack: i32) {
            let s = disenchanted(BLAST, radiant, one_unit_deck());
            let unit = the_deck_unit(&s);
            assert_eq!((unit.buffs.attack, unit.buffs.health), (attack, 0), "radiant {radiant}");
            assert_eq!(keyword_count(&s, &unit, KeywordKind::Cleave), 1, "radiant {radiant}");
            assert_eq!(locked_zones(&s), 0, "radiant {radiant}: a deck card has no zone to Lock");
        }

        #[test]
        fn r7867001_base_a_random_unit_in_the_deck_gains_2_attack_and_cleave() {
            r7867001_a_deck_unit_gains_the_attack_and_cleave_and_no_zone_locks(false, 2);
        }

        #[test]
        fn r7867001_radiant_a_random_unit_in_the_deck_gains_6_attack_and_cleave() {
            r7867001_a_deck_unit_gains_the_attack_and_cleave_and_no_zone_locks(true, 6);
        }

        #[test]
        fn r7867001_with_no_unit_in_the_deck_nothing_happens() {
            no_unit_changes_nothing(BLAST, false);
            no_unit_changes_nothing(BLAST, true);
        }
    }
}
