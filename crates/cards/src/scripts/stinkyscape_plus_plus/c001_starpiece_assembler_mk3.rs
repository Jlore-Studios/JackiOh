//! SPEC §8.15 S++ #1 Starpiece Assembler mk3 (R1852000, R384, R380, R64, R5236010, R5682000, R688,
//! R53, R5966000, R767000).
//! A Fragile (1) piece attacks.

use jackioh_engine::effects::{forced_attacks, summon_random_with};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-001";

const USES: i32 = 1;

/// The printed price of the piece the Activate summons.
const PIECE_COST: i32 = 1;

fn assemble(radiant: bool) -> Script {
    let label = if radiant {
        "Summon a random Radiant Starship Piece with Fragile to attack an enemy Unit"
    } else {
        "Summon a random Starship Piece with Fragile to attack an enemy Unit"
    };
    let activation = ActivationDecl {
        id: "assemble".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "enemy", "of": ["unit"] }),
        )],
        modes: Vec::new(),
        can_activate: Some(condition_hook(|c| {
            // R430, R5966000: the piece's whole fit, read for the whole pool before any draw.
            pool_summon_lands(c.state, c.controller)
                && !active_units_of(c.state, opponent_of(c.controller)).is_empty()
        })),
        has: None,
        run: hook(move |ctx| {
            if ctx.targets.is_empty() {
                return Vec::new();
            }
            vec![
                summon_random_with(json_as(json!({
                    "query": {
                        "type": "Unit",
                        "cost": param_or(&*ctx, "cost", PIECE_COST),
                        "keywords": [KeywordKind::StarshipPiece],
                        "notTags": [Tag::Weapon],
                    },
                    "player": "self",
                    "radiant": radiant,
                    "keywords": [{ "kind": "Fragile" }],
                }))),
                forced_attacks(json_as(json!({
                    "attackers": { "side": "self", "summonedThisScript": true },
                    "target": { "spec": { "of": "chosen" } },
                }))),
            ]
        }),
    };
    Script {
        activations: vec![activation],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: assemble(false),
        radiant: assemble(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    /// Strikes back for 0, so the piece outlives its attack.
    const TOUGH: &str = "stand-in (1) 0/30";
    const TOUGH_HEALTH: i32 = 30;
    const BODY: &str = "stand-in (2) 2/2";
    const PIECE_COST: i32 = 1;
    const SEEDS: usize = 8;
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

    /// The one piece the last step summoned, held to B1's pool: its id, lane and card.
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

    fn has(s: &Scenario, piece: &str, kind: KeywordKind) -> bool {
        has_keyword(&s.stats(piece).keywords, kind)
    }

    mod base {
        use super::*;

        #[test]
        fn r64_summons_a_1_cost_non_weapon_piece_into_the_leftmost_open_unit_zone() {
            for n in 0..SEEDS {
                let seed = format!("spp-001-summon-{n}");
                let mut s = board(&seed, json!([assembler(false)]), json!([TOUGH]));
                let target = s.unit_at(P2, 1);
                s.activate(ID, pick::targets(pick::instance(&target)));
                let (piece, lane, _) = the_piece(&s, &seed);
                assert_eq!(lane, 2, "{seed}");
                assert_eq!(s.unit_at(P1, 2).id, piece, "{seed}");
                assert_eq!(s.card(piece.as_str()).controller, P1, "{seed}");
                assert!(!s.card(piece.as_str()).radiant, "{seed}");
            }
        }

        #[test]
        fn r5236010_the_piece_arrives_with_fragile() {
            let mut checked = 0;
            for n in 0..SEEDS {
                let seed = format!("spp-001-fragile-{n}");
                let mut s = board(&seed, json!([assembler(false)]), json!([TOUGH]));
                let target = s.unit_at(P2, 1);
                s.activate(ID, pick::targets(pick::instance(&target)));
                let (piece, _, def) = the_piece(&s, &seed);
                if has(&s, &piece, KeywordKind::Immutable) {
                    continue;
                }
                assert!(has(&s, &piece, KeywordKind::Fragile), "{seed}: {}", def.id);
                checked += 1;
            }
            assert!(checked > 0, "every piece drawn was Immutable");
        }

        #[test]
        fn r53_the_piece_attacks_the_declared_enemy_unit_at_once() {
            for n in 0..SEEDS {
                let seed = format!("spp-001-attack-{n}");
                let mut s = board(&seed, json!([assembler(false)]), json!([TOUGH, TOUGH]));
                let other = s.unit_at(P2, 1);
                let target = s.unit_at(P2, 2);
                s.activate(ID, pick::targets(pick::instance(&target)));
                let (piece, _, _) = the_piece(&s, &seed);
                assert_eq!(attacks_by(&s, &piece), vec![(target.id.clone(), true)], "{seed}");
                s.expect_stats(&other, json!({ "health": TOUGH_HEALTH }));
            }
        }

        #[test]
        fn r64_the_leftmost_open_zone_may_lie_left_of_the_assembler() {
            let mut s = board(
                "spp-001-leftmost",
                json!([{ "def": ID, "lane": 3 }, { "def": BODY, "lane": 2 }]),
                json!([TOUGH]),
            );
            let target = s.unit_at(P2, 1);
            s.activate(ID, pick::targets(pick::instance(&target)));
            let (piece, lane, _) = the_piece(&s, "spp-001-leftmost");
            assert_eq!(lane, 1);
            assert_eq!(s.unit_at(P1, 1).id, piece);
        }

        #[test]
        fn r384_a_second_activate_in_the_turn_is_refused() {
            let mut s = board("spp-001-once", json!([assembler(false)]), json!([TOUGH]));
            let target = s.unit_at(P2, 1);
            s.activate(ID, pick::targets(pick::instance(&target)));
            s.expect_refused_with(
                |s| s.activate(ID, pick::targets(pick::instance(&target))),
                "already been used",
            );
            assert_eq!(s.count("summoned"), 1);
        }

        #[test]
        fn r5682000_with_no_open_unit_zone_it_cannot_activate() {
            let mut s = board(
                "spp-001-full",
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
            let mut s = board("spp-001-no-enemy", json!([assembler(false)]), json!([]));
            assert!(s.activations_of(ID).is_empty());
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P2))));
            assert_eq!(s.count("summoned"), 0);
        }

        #[test]
        fn r5682000_a_hero_or_a_friendly_unit_is_refused() {
            let mut s = board("spp-001-wrong", json!([assembler(false), BODY]), json!([TOUGH]));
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
                let seed = format!("spp-001-pool-{n}");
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
            let mut s = board("spp-001-locked", json!([assembler(false), BODY, BODY, BODY]), json!([TOUGH]));
            let locked = ZoneSlot { player: P1, row: Row::Units, lane: 5 };
            lock_zone(s.state_mut(), locked);
            assert!(!s.activations_of(ID).is_empty());
            let target = s.unit_at(P2, 1);
            s.activate(ID, pick::targets(pick::instance(&target)));
            let (piece, lane, _) = the_piece(&s, "spp-001-locked");
            assert_eq!(lane, 5);
            assert_eq!(s.unit_at(P1, 5).id, piece);
            assert!(is_locked(s.state(), locked), "the Lock outlasts the summon");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r53_the_piece_is_radiant_and_fragile_and_attacks_at_once() {
            let mut checked = 0;
            for n in 0..SEEDS {
                let seed = format!("spp-001-radiant-{n}");
                let mut s = board(&seed, json!([assembler(true)]), json!([TOUGH]));
                let target = s.unit_at(P2, 1);
                s.activate(ID, pick::targets(pick::instance(&target)));
                let (piece, lane, def) = the_piece(&s, &seed);
                assert_eq!(lane, 2, "{seed}");
                assert!(s.card(piece.as_str()).radiant, "{seed}: {}", def.id);
                assert_eq!(attacks_by(&s, &piece), vec![(target.id.clone(), true)], "{seed}");
                if !has(&s, &piece, KeywordKind::Immutable) {
                    assert!(has(&s, &piece, KeywordKind::Fragile), "{seed}: {}", def.id);
                    checked += 1;
                }
            }
            assert!(checked > 0, "every piece drawn was Immutable");
        }

        #[test]
        fn r5682000_radiant_with_no_open_zone_or_no_enemy_unit_it_cannot_activate() {
            let full = board(
                "spp-001-radiant-full",
                json!([assembler(true), BODY, BODY, BODY, BODY]),
                json!([TOUGH]),
            );
            assert!(full.activations_of(ID).is_empty());
            let mut empty = board("spp-001-radiant-no-enemy", json!([assembler(true)]), json!([]));
            assert!(empty.activations_of(ID).is_empty());
            empty.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P2))));
            assert_eq!(empty.count("summoned"), 0);
        }

        #[test]
        fn r380_radiant_it_never_summons_a_weapon_tagged_or_token_piece() {
            for n in 0..POOL_SEEDS {
                let seed = format!("spp-001-radiant-pool-{n}");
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
            "spp-001-r5682000",
            json!([assembler(false), BODY]),
            json!([taunt, TOUGH]),
        );
        let launcher = s.unit_at(P1, 1).id;
        let ally = s.unit_at(P1, 2).id;
        let target = s.unit_at(P2, 2);
        s.activate(ID, pick::targets(pick::instance(&target)));
        let (piece, _, _) = the_piece(&s, "spp-001-r5682000");
        assert_eq!(attacks_by(&s, &piece), vec![(target.id.clone(), true)]);
        assert!(attacks_by(&s, &launcher).is_empty() && attacks_by(&s, &ally).is_empty());
    }

    #[test]
    fn r5966000_under_the_lasting_giga_with_no_fit_it_is_not_offered_and_with_one_its_unit_lands_giga() {
        for radiant in [false, true] {
            let seed = format!("spp-001-r5966000-no-fit-{radiant}");
            let mut s = board(&seed, json!([assembler(radiant), BODY, BODY, BODY]), json!([TOUGH]));
            crate::hold_lasting_giga(&mut s, P1);
            let target = s.unit_at(P2, 1);
            assert!(s.activations_of(ID).is_empty(), "{seed}");
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&target))));
            assert_eq!(s.count("summoned"), 0, "{seed}");

            let seed = format!("spp-001-r5966000-fit-{radiant}");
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
        crate::under_kept(ID, crate::history::starpiece_assembler_mk3_before_5966(), || {
            for radiant in [false, true] {
                let seed = format!("spp-001-r5966000-kept-{radiant}");
                let mut s = board(&seed, json!([assembler(radiant), BODY, BODY, BODY]), json!([TOUGH]));
                crate::hold_lasting_giga(&mut s, P1);
                assert!(!s.activations_of(ID).is_empty(), "{seed}");
            }
        });
    }
}
