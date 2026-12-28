//! SPEC §8.16 VG #18 Celeste (R5865707, R384, R12, R1081000, R5048000).
//! Activate (Radiant: Activate 2) declares an enemy-side pick (R81): an open zone of either row, where an
//! enemy Fallen Star, a Flexible Field Spell (R10014000, R10014001), is summoned; or a Fallen Star there, Tributed to deal `DAMAGE` to the Units beside it.
//! R3546001, R5865215: a GIGA or wide card is met in each of its lanes, once.
//! R767000: games before issue #8820 fold under `history::celeste_before_8820`.

use jackioh_engine::effects::{SacrificeArgs, instance_of, sacrifice};
use jackioh_engine::prelude::*;

use super::c018_1_fallen_star::ID as STAR;

pub const ID: &str = "vainglorious-018";

/// R5865707: "deal 4 damage to the zones beside it".
pub const DAMAGE: i32 = 4;
const BASE_USES: i32 = 1;
const RADIANT_USES: i32 = 2;
const ZONE_OR_STAR: &str = "celesteZoneOrStar";

fn zone_or_star() -> TargetCheck {
    target_check(|args| match args.selection {
        Selection::Zone { .. } => true,
        _ => args.candidate.is_some_and(|card| identity_of(&card.def_id) == STAR),
    })
}

/// The Units in the zones beside `star` in its row, by lane.
fn units_beside(state: &GameState, star: &CardInstance) -> Vec<String> {
    permanents_beside(state, star)
        .into_iter()
        .filter(|card| current_stats(state, card).is_some())
        .map(|card| card.id)
        .collect()
}

pub(crate) type Beside = fn(&GameState, &CardInstance) -> Vec<String>;

fn fall(ctx: &mut EffectContext<'_>, beside: Beside) -> Vec<Effect> {
    match ctx.targets.first().cloned() {
        Some(Selection::Zone { row, lane, .. }) => vec![summon(json_as(json!({
            "defId": STAR,
            "player": "enemy",
            "lane": lane,
            "backrow": row == Row::Backrow,
        })))],
        Some(_) => {
            let Some(star) = instance_of(ctx, &TargetSpec::Chosen { index: None }) else {
                return Vec::new();
            };
            let amount = param_or(&*ctx, "damage", DAMAGE);
            let mut effects = vec![sacrifice(SacrificeArgs {
                target: TargetSpec::Instance {
                    instance_id: star.id.clone(),
                },
                allow_enemy: Some(true),
            })];
            for id in beside(&*ctx.state, &star) {
                effects.push(damage(json_as(json!({
                    "to": { "of": "instance", "instanceId": id },
                    "amount": amount,
                }))));
            }
            effects
        }
        None => Vec::new(),
    }
}

fn celeste(uses: i32, beside: Beside) -> Script {
    Script {
        activations: vec![ActivationDecl {
            id: "fallenStar".to_string(),
            label: "Summon a Fallen Star, or Tribute one".to_string(),
            uses: ActivationUses::Count(uses),
            cost: None,
            targets: vec![TargetDecl::target(
                1,
                1,
                json!({ "side": "enemy", "of": ["unit", "backrow", "zone"], "check": ZONE_OR_STAR }),
            )],
            modes: Vec::new(),
            can_activate: None,
            has: None,
            run: hook(move |ctx| fall(ctx, beside)),
        }],
        target_checks: IndexMap::from([(ZONE_OR_STAR, zone_or_star())]),
        ..Script::default()
    }
}

pub(crate) fn both_faces(beside: Beside) -> CardScripts {
    CardScripts {
        base: celeste(BASE_USES, beside),
        radiant: celeste(RADIANT_USES, beside),
    }
}

pub fn script() -> CardScripts {
    both_faces(units_beside)
}

#[cfg(test)]
mod tests {
    use super::{DAMAGE, ID, STAR};
    use crate::testing::*;

    const WALL: &str = "stand-in (1) 0/20";
    const WALL_HEALTH: i32 = 20;
    const FLIER: &str = "stand-in (1) 0/20 Flying";

    fn board(radiant: bool, enemy: Value) -> Scenario {
        crate::weapon_board(
            "vg-018",
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            enemy,
        )
    }

    fn zone(row: &str, lane: i32) -> Value {
        json!({ "targets": [{ "pick": "zone", "player": "p2", "row": row, "lane": lane }] })
    }

    /// p2's Fallen Stars lying on its unit zones.
    fn stars(s: &Scenario) -> Vec<CardInstance> {
        zones::lying_on_unit_zones_of(s.state(), P2)
            .into_iter()
            .filter(|card| card.def_id == STAR)
            .cloned()
            .collect()
    }

    #[test]
    fn r5865707_it_summons_a_fallen_star_into_the_named_enemy_zone() {
        let mut s = board(false, json!({}));
        s.activate(ID, zone("units", 2));
        let star = s.unit_at(P2, 2);
        assert_eq!(star.def_id, STAR);
        assert_eq!(star.controller, P2);
        assert!(!star.radiant);
        assert!(zones::lies_on_unit_zone(s.state(), &star), "a Field Spell there (R10014001)");
    }

    #[test]
    fn r5865707_a_backrow_zone_takes_the_flexible_star() {
        let mut s = board(false, json!({}));
        s.activate(ID, zone("backrow", 3));
        assert_eq!(s.backrow(P2, 3).map(|card| card.def_id), Some(STAR.to_string()));
    }

    #[test]
    fn r5865707_tributing_a_star_hits_the_units_beside_it() {
        let mut s = board(
            false,
            json!({ "field": [WALL, { "def": STAR, "row": "units", "lane": 2 }, WALL, WALL] }),
        );
        let left = s.unit_at(P2, 1);
        let star = s.unit_at(P2, 2);
        let right = s.unit_at(P2, 3);
        let far = s.unit_at(P2, 4);
        s.activate(ID, pick::targets(pick::instance(&star)));
        assert!(stars(&s).is_empty());
        s.expect_stats(&left, json!({ "health": WALL_HEALTH - DAMAGE }));
        s.expect_stats(&right, json!({ "health": WALL_HEALTH - DAMAGE }));
        s.expect_stats(&far, json!({ "health": WALL_HEALTH }));
    }

    #[test]
    fn r10014001_a_radiant_star_is_immutable_and_tributed_all_the_same() {
        let mut s = board(
            false,
            json!({ "field": [WALL, { "def": STAR, "radiant": true, "row": "units", "lane": 2 }] }),
        );
        let wall = s.unit_at(P2, 1);
        let star = s.unit_at(P2, 2);
        assert!(unit_has(s.state(), &star, KeywordKind::Immutable));
        s.activate(ID, pick::targets(pick::instance(&star)));
        assert!(stars(&s).is_empty());
        s.expect_stats(&wall, json!({ "health": WALL_HEALTH - DAMAGE }));
    }

    #[test]
    fn r5865707_an_enemy_unit_that_is_no_star_is_refused() {
        let mut s = board(false, json!({ "field": [WALL] }));
        let wall = s.unit_at(P2, 1);
        s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&wall))));
        s.expect_refused(|s| {
            s.activate(
                ID,
                json!({ "targets": [{ "pick": "zone", "player": "p1", "row": "units", "lane": 3 }] }),
            )
        });
    }

    #[test]
    fn r384_base_once_a_turn() {
        let mut s = board(false, json!({}));
        s.activate(ID, zone("units", 2));
        s.expect_refused(|s| s.activate(ID, zone("units", 3)));
    }

    #[test]
    fn r384_radiant_twice_a_turn_places_then_pops_a_star() {
        let mut s = board(true, json!({ "field": [WALL, WALL, WALL] }));
        s.activate(ID, zone("units", 4));
        let star = s.unit_at(P2, 4);
        let beside = s.unit_at(P2, 3);
        s.activate(ID, pick::targets(pick::instance(&star)));
        s.expect_stats(&beside, json!({ "health": WALL_HEALTH - DAMAGE }));
        s.expect_refused(|s| s.activate(ID, zone("units", 4)));
    }

    #[test]
    fn r10014001_a_backrow_star_hits_the_units_standing_beside_it_alone() {
        let mut s = board(
            false,
            json!({
                "field": [{ "def": WALL, "lane": 3 }],
                "backrow": [
                    { "def": FLIER, "row": "backrow", "lane": 2 },
                    { "def": STAR, "row": "backrow", "lane": 3 },
                    { "def": "stand-in (2) Field Spell", "lane": 4, "faceUp": true },
                ],
            }),
        );
        let left = s.backrow(P2, 2).expect("a Flying Unit in backrow lane 2");
        let star = s.backrow(P2, 3).expect("a Star in backrow lane 3");
        let field_spell = s.backrow(P2, 4).expect("a Field Spell in backrow lane 4");
        let wall = s.unit_at(P2, 3);
        s.activate(ID, pick::targets(pick::instance(&star)));
        s.expect_stats(&left, json!({ "health": WALL_HEALTH - DAMAGE }));
        s.expect_in_zone(&field_spell, "field");
        s.expect_stats(&wall, json!({ "health": WALL_HEALTH }));
    }

    #[test]
    fn r5865707_an_occupied_zone_is_no_pick() {
        let mut s = board(false, json!({ "field": [WALL] }));
        s.expect_refused(|s| s.activate(ID, zone("units", 1)));
        assert!(stars(&s).is_empty());
    }

    const WIDE: &str = "vainglorious-071";
    const GIGA_BODY: &str = "stand-in (1) 0/30 GIGA";

    /// Tributes p2's Star in `lane`; how often and how hard that hits `target`.
    fn pop(s: &mut Scenario, lane: i32, target: &str) -> (usize, i32) {
        let star = s.unit_at(P2, lane);
        let health = s.stats(target).health;
        s.activate(ID, pick::targets(pick::instance(&star)));
        (crate::hits_on(s, target), health - s.stats(target).health)
    }

    /// p2's Mr. Wide from `anchor` and a Star in `star`: what Tributing the Star does to him.
    fn pop_beside_wide(radiant: bool, anchor: i32, star: i32) -> (usize, i32) {
        let mut s = board(
            radiant,
            json!({ "field": [{ "def": WIDE, "lane": anchor }, { "def": STAR, "row": "units", "lane": star }] }),
        );
        let wide = s.unit_at(P2, anchor).id;
        crate::stamp_wide(&mut s, &wide);
        pop(&mut s, star, &wide)
    }

    #[test]
    fn r5865215_a_star_on_either_side_of_a_wide_unit_hits_it_once() {
        for radiant in [false, true] {
            for star in [1, 5] {
                assert_eq!(pop_beside_wide(radiant, 2, star), (1, DAMAGE), "radiant {radiant}, star {star}");
            }
        }
    }

    #[test]
    fn r3546001_a_star_on_either_side_of_a_giga_unit_hits_it_once() {
        for radiant in [false, true] {
            for star in [1, 4] {
                let mut s = board(
                    radiant,
                    json!({ "field": [{ "def": GIGA_BODY, "lane": 2 }, { "def": STAR, "row": "units", "lane": star }] }),
                );
                let giga = s.unit_at(P2, 2).id;
                assert_eq!(pop(&mut s, star, &giga), (1, DAMAGE), "radiant {radiant}, star {star}");
            }
        }
    }

    #[test]
    fn r3546001_a_giga_star_hits_the_units_beside_its_two_lanes() {
        for radiant in [false, true] {
            let mut s = board(
                radiant,
                json!({ "field": [
                    { "def": WALL, "lane": 1 },
                    { "def": STAR, "row": "units", "lane": 2 },
                    { "def": WALL, "lane": 4 },
                    { "def": WALL, "lane": 5 },
                ] }),
            );
            let star = s.unit_at(P2, 2);
            crate::stamp_giga(&mut s, &star.id);
            let walls = [1, 4, 5].map(|lane| s.unit_at(P2, lane).id);
            s.activate(ID, pick::targets(pick::instance(&star)));
            assert_eq!(walls.map(|id| crate::hits_on(&s, &id)), [1, 1, 0], "radiant {radiant}");
        }
    }

    #[test]
    fn r1081000_a_backrow_star_spares_a_giga_unit_anchored_in_the_unit_row() {
        for radiant in [false, true] {
            let mut s = board(
                radiant,
                json!({
                    "field": [{ "def": GIGA_BODY, "lane": 2 }],
                    "backrow": [{ "def": STAR, "row": "backrow", "lane": 4 }],
                }),
            );
            let giga = s.unit_at(P2, 2).id;
            let star = s.backrow(P2, 4).expect("a Star in backrow lane 4");
            s.activate(ID, pick::targets(pick::instance(&star)));
            s.expect_in_zone(&star, "graveyard");
            assert_eq!(crate::hits_on(&s, &giga), 0, "radiant {radiant}");
        }
    }

    #[test]
    fn r767000_the_kept_star_misses_a_big_unit_on_its_left() {
        crate::under_kept(ID, crate::history::celeste_before_8820(), || {
            for radiant in [false, true] {
                assert_eq!(pop_beside_wide(radiant, 1, 4), (0, 0), "radiant {radiant}: on its left");
                assert_eq!(pop_beside_wide(radiant, 2, 1), (1, DAMAGE), "radiant {radiant}: on its right");
            }
        });
    }
}
