//! SPEC §8.16 VG #40 Alpha (R5865703, R384, R1839001, R3541002, R1860004, R78).
//! Activate (R384): Tribute it (C #84) to hit one random enemy. Death, any death: a fresh Alpha of its face
//! is summoned Dormant 2 (R3541002) into R64's zone, a new card (R78).

use jackioh_engine::effects::{DamageRandomEnemiesArgs, damage_random_enemies, summon};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-040";

/// R5865703: "Go Dormant for 2 turns".
pub const DORMANT_TURNS: i32 = 2;
const TARGETS: i32 = 1;

fn alpha() -> Script {
    Script {
        activations: vec![ActivationDecl {
            id: "pounce".to_string(),
            label: "Tribute this and hit a random enemy".to_string(),
            uses: ActivationUses::Count(1),
            cost: Some(ActivationCost {
                tribute_self: Some(true),
                ..ActivationCost::default()
            }),
            targets: Vec::new(),
            modes: Vec::new(),
            can_activate: None,
            has: None,
            run: hook(|ctx| {
                vec![damage_random_enemies(DamageRandomEnemiesArgs {
                    count: TARGETS,
                    amount: param(&*ctx, "damage"),
                })]
            }),
        }],
        death: Some(hook(|ctx| {
            vec![summon(json_as(json!({
                "defId": ID,
                "radiant": ctx.radiant,
                "dormantTurns": param_or(&*ctx, "turns", DORMANT_TURNS),
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // The faces differ in the declared `damage` and the Radiant face's Rush, catalog data.
    CardScripts {
        base: alpha(),
        radiant: alpha(),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const TOUGH: &str = "stand-in (1) 0/40";
    /// Strikes back for Alpha's 3 health.
    const STRIKER: &str = "stand-in (1) 3/9";

    fn board(radiant: bool, enemy: Value) -> Scenario {
        crate::weapon_board(
            "vg-040",
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            enemy,
        )
    }

    fn alphas(s: &Scenario) -> Vec<CardInstance> {
        active_units_of(s.state(), P1)
            .into_iter()
            .filter(|unit| unit.def_id == ID)
            .cloned()
            .collect()
    }

    fn dormant_alphas(s: &Scenario) -> Vec<CardInstance> {
        units_on_field_of(s.state(), P1)
            .into_iter()
            .filter(|card| card.def_id == ID && card.slumber.is_some())
            .cloned()
            .collect()
    }

    fn pounce(radiant: bool, damage: i32) {
        let mut s = board(radiant, json!({}));
        let first = s.unit_at(P1, 1);
        assert_eq!(has_keyword(&s.stats(&first).keywords, KeywordKind::Rush), radiant);
        s.activate(ID, json!({}));
        s.expect_in_zone(&first, "graveyard");
        s.expect_health(P2, HERO_HEALTH - damage);
        let copies = nonempty(dormant_alphas(&s), "a Dormant Alpha");
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].radiant, radiant);
        assert_ne!(copies[0].id, first.id, "a new card (R78)");
    }

    #[test]
    fn r5865703_tribute_hits_the_lone_enemy_and_a_dormant_copy_waits() {
        pounce(false, 3);
    }

    #[test]
    fn r5865703_radiant_hits_for_6_and_its_copy_is_radiant() {
        pounce(true, 6);
    }

    #[test]
    fn r5865703_the_copy_awakens_after_two_of_its_controllers_turns() {
        let mut s = board(false, json!({}));
        s.activate(ID, json!({}));
        s.end_turn();
        s.end_turn();
        assert_eq!(
            dormant_alphas(&s).len(),
            1,
            "asleep at its controller's first turn after"
        );
        s.end_turn();
        s.end_turn();
        let awake = nonempty(alphas(&s), "an awake Alpha");
        assert!(awake.iter().all(|alpha| alpha.slumber.is_none()));
    }

    #[test]
    fn r5865703_a_death_in_combat_also_goes_dormant() {
        let mut s = board(false, json!({ "field": [STRIKER] }));
        let alpha = s.unit_at(P1, 1);
        let enemy = s.unit_at(P2, 1);
        s.attack(&alpha, &enemy);
        s.expect_in_zone(&alpha, "graveyard");
        assert_eq!(dormant_alphas(&s).len(), 1);
    }

    #[test]
    fn the_hit_may_land_on_an_enemy_unit() {
        let seed = seed_where("vg-040-unit", |seed| {
            let mut s = crate::weapon_board(seed, json!({ "field": [ID] }), json!({ "field": [TOUGH] }));
            s.activate(ID, json!({}));
            s.state().players[P2].hero.health == HERO_HEALTH
        });
        let mut s = crate::weapon_board(&seed, json!({ "field": [ID] }), json!({ "field": [TOUGH] }));
        let wall = s.unit_at(P2, 1);
        s.activate(ID, json!({}));
        s.expect_stats(&wall, json!({ "health": 37 }));
    }
}
