//! SPEC §8.15 S++ #3 Starpiece Assembler mk5 (R1852000, R384, R380, R64, R5682000, R688, R53, R5966000, R10742015,
//! R767000). A random (1) piece, the highest Attack of its Lucky rolls, attacks an enemy Unit.

use crate::scripts::series::starpiece_assembler;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-003";

const USES: i32 = 1;

/// The printed price of the piece the Activate summons.
const PIECE_COST: i32 = 1;
/// R767000: before #10742.
const EARLIER_PIECE_COST: i32 = 2;

pub fn script() -> CardScripts {
    starpiece_assembler::script(USES, PIECE_COST, true)
}

/// R767000: before #10742, a (2) piece and one roll.
pub fn script_before_10742() -> CardScripts {
    starpiece_assembler::script(USES, EARLIER_PIECE_COST, false)
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_before_10742};

    /// Strikes back for 0, so the piece outlives its attack.
    const TOUGH: &str = "stand-in (1) 0/30";
    const TOUGH_HEALTH: i32 = 30;
    const BODY: &str = "stand-in (2) 2/2";
    use super::PIECE_COST;
    const SEEDS: usize = 8;
    /// Enough for more than one piece.
    const POOL_SEEDS: usize = 24;

    fn assembler(radiant: bool) -> Value {
        json!(card_spec(ID, radiant))
    }

    fn board(seed: &str, p1_field: Value, p2_field: Value) -> Scenario {
        crate::weapon_board(seed, json!({ "field": p1_field }), json!({ "field": p2_field }))
    }

    fn summoned(s: &Scenario) -> Vec<(String, String, i32)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned {
                    player,
                    instance_id,
                    def_id,
                    row,
                    lane,
                    ..
                } if *player == P1 && *row == Row::Units => {
                    Some((instance_id.clone(), def_id.clone(), *lane))
                }
                _ => None,
            })
            .collect()
    }

    fn attacks_by(s: &Scenario, attacker: &str) -> Vec<(String, bool)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AttackDeclared {
                    attacker_id,
                    target_id,
                    forced,
                    ..
                } if attacker_id == attacker => Some((target_id.clone(), *forced)),
                _ => None,
            })
            .collect()
    }

    /// The one piece the last step summoned, held to B4's pool: its id, lane and card.
    fn the_piece(s: &Scenario, seed: &str) -> (String, i32, CardDef) {
        let made = summoned(s);
        let [(piece, def_id, lane)] = made.as_slice() else {
            panic!("{seed}: one piece summoned, got {made:?}");
        };
        let def = crate::card_def(def_id);
        assert_eq!(def.type_, CardType::Unit, "{seed}: {def_id}");
        assert_eq!(query_cost(&def), PIECE_COST, "{seed}: {def_id}");
        assert!(
            has_keyword(&def.base.keywords, KeywordKind::StarshipPiece),
            "{seed}: {def_id}"
        );
        assert!(!def.token, "{seed}: {def_id} is a token");
        assert!(!def.tags.contains(&Tag::Weapon), "{seed}: {def_id} is a Weapon");
        (piece.clone(), *lane, def)
    }

    fn fragile(s: &Scenario, piece: &str) -> bool {
        has_keyword(&s.stats(piece).keywords, KeywordKind::Fragile)
    }

    fn activate_once(seed: &str, radiant: bool) -> (Scenario, String, CardInstance) {
        let mut s = board(seed, json!([assembler(radiant)]), json!([TOUGH, TOUGH]));
        let target = s.unit_at(P2, 2);
        s.activate(ID, pick::targets(pick::instance(&target)));
        let (piece, lane, _) = the_piece(&s, seed);
        assert_eq!(lane, 2, "{seed}: lane 2 is the leftmost open");
        (s, piece, target)
    }

    mod base {
        use super::*;

        #[test]
        fn r53_summons_a_1_cost_non_weapon_piece_that_attacks_the_declared_unit_at_once() {
            for n in 0..SEEDS {
                let seed = format!("spp-003-summon-{n}");
                let (mut s, piece, target) = activate_once(&seed, false);
                assert_eq!(s.unit_at(P1, 2).id, piece, "{seed}");
                assert!(!s.card(piece.as_str()).radiant, "{seed}");
                assert_eq!(attacks_by(&s, &piece), vec![(target.id.clone(), true)], "{seed}");
                let other = s.unit_at(P2, 1);
                s.expect_stats(&other, json!({ "health": TOUGH_HEALTH }));
            }
        }

        /// The mean printed Attack of the piece over `seeds` Activates.
        fn attack_total(seeds: usize, cost: i32) -> i32 {
            (0..seeds)
                .map(|n| {
                    let seed = format!("spp-003-lucky-{n}");
                    let mut s = board(&seed, json!([assembler(false)]), json!([TOUGH]));
                    let target = s.unit_at(P2, 1);
                    s.activate(ID, pick::targets(pick::instance(&target)));
                    let made = summoned(&s);
                    let def = crate::card_def(&made[0].1);
                    assert_eq!(query_cost(&def), cost, "{seed}");
                    def.base.attack.unwrap_or(0)
                })
                .sum()
        }

        /// R10742015: what Lucky 2 keeps is the highest Attack of three, so its pieces hit harder than the pool's mean.
        #[test]
        fn r10742015_lucky_keeps_the_piece_with_the_highest_attack() {
            let pool: Vec<i32> = registered_catalog()
                .values()
                .filter(|def| {
                    def.type_ == CardType::Unit
                        && !def.token
                        && query_cost(def) == PIECE_COST
                        && has_keyword(&def.base.keywords, KeywordKind::StarshipPiece)
                        && !def.tags.contains(&Tag::Weapon)
                })
                .map(|def| def.base.attack.unwrap_or(0))
                .collect();
            let seeds = POOL_SEEDS as i32;
            let total = attack_total(POOL_SEEDS, PIECE_COST);
            assert!(
                total * pool.len() as i32 > pool.iter().sum::<i32>() * seeds,
                "{total} over {seeds} rolls, the pool {pool:?}"
            );
            crate::under_kept(ID, script_before_10742(), || {
                attack_total(1, PIECE_COST);
            });
        }

        #[test]
        fn the_piece_is_given_no_fragile() {
            for n in 0..SEEDS {
                let seed = format!("spp-003-fragile-{n}");
                let (s, piece, _) = activate_once(&seed, false);
                assert!(!fragile(&s, &piece), "{seed}: {}", s.card(piece.as_str()).def_id);
            }
        }

        #[test]
        fn r64_the_leftmost_open_zone_may_lie_left_of_the_assembler() {
            let mut s = board(
                "spp-003-leftmost",
                json!([{ "def": ID, "lane": 4 }]),
                json!([TOUGH]),
            );
            let target = s.unit_at(P2, 1);
            s.activate(ID, pick::targets(pick::instance(&target)));
            let (piece, lane, _) = the_piece(&s, "spp-003-leftmost");
            assert_eq!(lane, 1);
            assert_eq!(s.unit_at(P1, 1).id, piece);
        }

        #[test]
        fn r384_a_second_activate_in_the_turn_is_refused() {
            let (mut s, _, target) = activate_once("spp-003-once", false);
            s.expect_refused_with(
                |s| s.activate(ID, pick::targets(pick::instance(&target))),
                "already been used",
            );
            assert_eq!(s.count("summoned"), 1);
        }

        #[test]
        fn r5682000_with_no_open_unit_zone_it_cannot_activate() {
            let mut s = board(
                "spp-003-full",
                json!([assembler(false), BODY, BODY, BODY, BODY]),
                json!([TOUGH]),
            );
            let target = s.unit_at(P2, 1);
            assert!(s.activations_of(ID).is_empty());
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&target))));
            assert_eq!(s.count("summoned"), 0);
            s.expect_stats(&target, json!({ "health": TOUGH_HEALTH }));
        }

        #[test]
        fn r5682000_with_no_enemy_unit_it_cannot_activate() {
            let mut s = board("spp-003-no-enemy", json!([assembler(false)]), json!([]));
            assert!(s.activations_of(ID).is_empty());
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P2))));
            assert_eq!(s.count("summoned"), 0);
        }

        #[test]
        fn r5682000_a_hero_or_a_friendly_unit_is_refused() {
            let mut s = board("spp-003-wrong", json!([assembler(false), BODY]), json!([TOUGH]));
            let own = s.unit_at(P1, 2);
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P2))));
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P1))));
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&own))));
            assert_eq!(s.count("summoned"), 0);
        }

        #[test]
        fn r380_it_never_summons_a_weapon_tagged_or_token_piece() {
            let mut seen = IndexSet::new();
            for n in 0..POOL_SEEDS {
                let seed = format!("spp-003-pool-{n}");
                let mut s = board(&seed, json!([assembler(false)]), json!([TOUGH]));
                let target = s.unit_at(P2, 1);
                s.activate(ID, pick::targets(pick::instance(&target)));
                let (_, _, def) = the_piece(&s, &seed);
                seen.insert(def.id);
            }
            assert!(seen.len() > 1, "the piece is random: {seen:?}");
        }

        #[test]
        fn r5682000_with_only_a_locked_zone_empty_the_piece_lands_there() {
            let mut s = board("spp-003-locked", json!([assembler(false), BODY, BODY, BODY]), json!([TOUGH]));
            let locked = ZoneSlot { player: P1, row: Row::Units, lane: 5 };
            lock_zone(s.state_mut(), locked);
            assert!(!s.activations_of(ID).is_empty());
            let target = s.unit_at(P2, 1);
            s.activate(ID, pick::targets(pick::instance(&target)));
            let (piece, lane, _) = the_piece(&s, "spp-003-locked");
            assert_eq!(lane, 5);
            assert_eq!(s.unit_at(P1, 5).id, piece);
            assert!(is_locked(s.state(), locked), "the Lock outlasts the summon");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r53_the_piece_is_radiant_and_attacks_at_once() {
            for n in 0..SEEDS {
                let seed = format!("spp-003-radiant-{n}");
                let (s, piece, target) = activate_once(&seed, true);
                assert!(s.card(piece.as_str()).radiant, "{seed}");
                assert_eq!(attacks_by(&s, &piece), vec![(target.id.clone(), true)], "{seed}");
            }
        }

        #[test]
        fn radiant_the_piece_is_given_no_fragile() {
            for n in 0..SEEDS {
                let seed = format!("spp-003-radiant-fragile-{n}");
                let (s, piece, _) = activate_once(&seed, true);
                assert!(!fragile(&s, &piece), "{seed}: {}", s.card(piece.as_str()).def_id);
            }
        }

        #[test]
        fn r5682000_radiant_with_no_open_zone_or_no_enemy_unit_it_cannot_activate() {
            let full = board(
                "spp-003-radiant-full",
                json!([assembler(true), BODY, BODY, BODY, BODY]),
                json!([TOUGH]),
            );
            assert!(full.activations_of(ID).is_empty());
            let mut empty = board("spp-003-radiant-no-enemy", json!([assembler(true)]), json!([]));
            assert!(empty.activations_of(ID).is_empty());
            empty.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P2))));
            assert_eq!(empty.count("summoned"), 0);
        }

        #[test]
        fn r380_radiant_it_never_summons_a_weapon_tagged_or_token_piece() {
            for n in 0..POOL_SEEDS {
                let seed = format!("spp-003-radiant-pool-{n}");
                let mut s = board(&seed, json!([assembler(true)]), json!([TOUGH]));
                let target = s.unit_at(P2, 1);
                s.activate(ID, pick::targets(pick::instance(&target)));
                let (piece, _, _) = the_piece(&s, &seed);
                assert!(s.card(piece.as_str()).radiant, "{seed}");
            }
        }
    }

    #[test]
    fn r5682000_a_taunt_binds_no_pick_and_only_the_piece_attacks() {
        let taunt = "stand-in (1) 0/30 Taunt";
        let mut s = board(
            "spp-003-r5682000",
            json!([assembler(false), BODY]),
            json!([taunt, TOUGH]),
        );
        let launcher = s.unit_at(P1, 1).id;
        let ally = s.unit_at(P1, 2).id;
        let target = s.unit_at(P2, 2);
        s.activate(ID, pick::targets(pick::instance(&target)));
        let (piece, _, _) = the_piece(&s, "spp-003-r5682000");
        assert_eq!(attacks_by(&s, &piece), vec![(target.id.clone(), true)]);
        assert!(attacks_by(&s, &launcher).is_empty() && attacks_by(&s, &ally).is_empty());
    }

    #[test]
    fn r5966000_under_the_lasting_giga_with_no_fit_it_is_not_offered_and_with_one_its_unit_lands_giga() {
        for radiant in [false, true] {
            let seed = format!("spp-003-r5966000-no-fit-{radiant}");
            let mut s = board(&seed, json!([assembler(radiant), BODY, BODY, BODY]), json!([TOUGH]));
            crate::hold_lasting_giga(&mut s, P1);
            let target = s.unit_at(P2, 1);
            assert!(s.activations_of(ID).is_empty(), "{seed}");
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&target))));
            assert_eq!(s.count("summoned"), 0, "{seed}");

            let seed = format!("spp-003-r5966000-fit-{radiant}");
            let mut s = board(&seed, json!([assembler(radiant), BODY, BODY]), json!([TOUGH]));
            crate::hold_lasting_giga(&mut s, P1);
            let target = s.unit_at(P2, 1);
            assert!(!s.activations_of(ID).is_empty(), "{seed}");
            s.activate(ID, pick::targets(pick::instance(&target)));
            let (piece, lane, _) = the_piece(&s, &seed);
            assert_eq!(lane, 4, "{seed}");
            assert_eq!(s.card(piece.as_str()).giga, Some(true), "{seed}");
        }
    }

    #[test]
    fn r5966000_r767000_the_script_kept_before_5966_offers_it_with_one_open_zone() {
        crate::under_kept(ID, crate::history::starpiece_assembler_mk5_before_5966(), || {
            for radiant in [false, true] {
                let seed = format!("spp-003-r5966000-kept-{radiant}");
                let mut s = board(&seed, json!([assembler(radiant), BODY, BODY, BODY]), json!([TOUGH]));
                crate::hold_lasting_giga(&mut s, P1);
                assert!(!s.activations_of(ID).is_empty(), "{seed}");
            }
        });
    }
}
