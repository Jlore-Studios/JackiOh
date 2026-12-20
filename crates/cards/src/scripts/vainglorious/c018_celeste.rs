//! SPEC §8.16 VG #18 Celeste (R5865707, R384, R12, R1081000, R5048000).
//! Activate (Radiant: Activate 2) declares an enemy-side pick (R81): an open zone of either row, where an
//! enemy Fallen Star is summoned; or a Fallen Star there, Tributed to deal `DAMAGE` to the Units beside it.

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
        _ => args.candidate.is_some_and(|card| card.def_id == STAR),
    })
}

/// The Units in the zones beside `star` in its row, by lane.
fn units_beside(state: &GameState, star: &CardInstance) -> Vec<String> {
    let Zone::Field { player, row, lane } = star.zone else {
        return Vec::new();
    };
    [lane - 1, lane + 1]
        .into_iter()
        .filter(|beside| (1..=row_size(row)).contains(beside))
        .filter_map(|beside| {
            card_at(
                state,
                ZoneSlot {
                    player,
                    row,
                    lane: beside,
                },
            )
        })
        .filter(|card| current_stats(state, card).is_some())
        .map(|card| card.id.clone())
        .collect()
}

fn fall(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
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
            for id in units_beside(&*ctx.state, &star) {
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

fn celeste(uses: i32) -> Script {
    Script {
        activations: vec![ActivationDecl {
            id: "fallenStar".to_string(),
            label: "Summon a Fallen Star, or Tribute one".to_string(),
            uses: ActivationUses::Count(uses),
            cost: None,
            targets: vec![TargetDecl::target(
                1,
                1,
                json!({ "side": "enemy", "of": ["unit", "zone"], "check": ZONE_OR_STAR }),
            )],
            modes: Vec::new(),
            can_activate: None,
            has: None,
            run: hook(fall),
        }],
        target_checks: IndexMap::from([(ZONE_OR_STAR, zone_or_star())]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: celeste(BASE_USES),
        radiant: celeste(RADIANT_USES),
    }
}

#[cfg(test)]
mod tests {
    use super::{DAMAGE, ID, STAR};
    use crate::testing::*;

    const WALL: &str = "stand-in (1) 0/20";
    const WALL_HEALTH: i32 = 20;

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

    fn stars(s: &Scenario) -> Vec<CardInstance> {
        units_on_field_of(s.state(), P2)
            .into_iter()
            .filter(|unit| unit.def_id == STAR)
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
            json!({ "field": [WALL, { "def": STAR, "lane": 2 }, WALL, WALL] }),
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
    fn r5865707_a_backrow_star_hits_the_units_beside_it_in_the_backrow_alone() {
        let mut s = board(
            false,
            json!({
                "field": [{ "def": WALL, "lane": 3 }],
                "backrow": [
                    { "def": STAR, "row": "backrow", "lane": 2 },
                    { "def": STAR, "row": "backrow", "lane": 3 },
                    { "def": "stand-in (2) Field Spell", "lane": 4, "faceUp": true },
                ],
            }),
        );
        let left = s.backrow(P2, 2).expect("a Star in backrow lane 2");
        let star = s.backrow(P2, 3).expect("a Star in backrow lane 3");
        let field_spell = s.backrow(P2, 4).expect("a Field Spell in backrow lane 4");
        let wall = s.unit_at(P2, 3);
        s.activate(ID, pick::targets(pick::instance(&star)));
        s.expect_in_zone(&left, "gone");
        s.expect_in_zone(&field_spell, "field");
        s.expect_stats(&wall, json!({ "health": WALL_HEALTH }));
    }

    #[test]
    fn r5865707_an_occupied_zone_is_no_pick() {
        let mut s = board(false, json!({ "field": [WALL] }));
        s.expect_refused(|s| s.activate(ID, zone("units", 1)));
        assert!(stars(&s).is_empty());
    }
}
