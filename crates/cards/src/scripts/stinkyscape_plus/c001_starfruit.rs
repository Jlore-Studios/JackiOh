//! SPEC §8.12 S+ #1 Starfruit (R1420, R3535000, R5382015, R399).
//! R3566000: the declared target is any Unit (R81). A Spell's Cleave hits the Units beside the target
//! in its row and side too (R2198003), all read before the first hit; Pierce is `ignoreArmor` (R346)
//! on every hit, the Radiant face's Lifesteal too (R85). The number is the declared `damage` (R386).

use jackioh_engine::effects::{
    BoardScope, DamageEffectArgs, DamageFlagArgs, TargetSpec, adjacent_to_aimed, damage,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-001";

/// "a Unit": a Unit of either side, never a hero.
fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))]
}

fn shot(ctx: &EffectContext<'_>, radiant: bool) -> Vec<Effect> {
    let amount = param(ctx, "damage");
    let hit = |to: TargetSpec| {
        damage(DamageEffectArgs {
            to,
            amount,
            flags: DamageFlagArgs {
                ignore_armor: Some(true),
                lifesteal: radiant.then_some(true),
                ..DamageFlagArgs::default()
            },
        })
    };
    let chosen = TargetSpec::Chosen { index: None };
    let beside = adjacent_to_aimed(ctx, &chosen, &BoardScope::default(), TargetAim::Harm);
    let mut hits = vec![hit(chosen)];
    hits.extend(
        beside
            .into_iter()
            .map(|unit| hit(TargetSpec::Instance { instance_id: unit.id })),
    );
    hits
}

fn starfruit(radiant: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| shot(ctx, radiant))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: starfruit(false),
        radiant: starfruit(true),
    }
}

// S+ #1 Starfruit — SPEC §8.12 row 1 (R3566000).
#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    const ARMORED: &str = "stand-in (1) 4/4 Armor 3";

    fn board(radiant: bool, hero_health: i32) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "health": hero_health },
            "p2": { "hand": [FILLER], "field": [ARMORED, ARMORED, ARMORED, ARMORED] },
        }))
    }

    #[test]
    fn r3566000_base_hits_the_pick_and_its_neighbours_for_1_through_armor() {
        let mut s = board(false, HERO_HEALTH);
        let (first, second, third, fourth) = (
            s.unit_at(P2, 1),
            s.unit_at(P2, 2),
            s.unit_at(P2, 3),
            s.unit_at(P2, 4),
        );

        s.play(ID, json!({ "targets": pick::instance(&second) }));

        for hit in [&first, &second, &third] {
            s.expect_stats(hit, json!({ "health": 3 }));
        }
        s.expect_stats(&fourth, json!({ "health": 4 }));
        s.expect_health(P1, HERO_HEALTH);
    }

    #[test]
    fn r3566000_radiant_hits_for_2_and_heals_the_hero_for_every_hit() {
        let mut s = board(true, 10);
        let (first, second, third, fourth) = (
            s.unit_at(P2, 1),
            s.unit_at(P2, 2),
            s.unit_at(P2, 3),
            s.unit_at(P2, 4),
        );

        s.play(ID, json!({ "targets": pick::instance(&second) }));

        for hit in [&first, &second, &third] {
            s.expect_stats(hit, json!({ "health": 2 }));
        }
        s.expect_stats(&fourth, json!({ "health": 4 }));
        s.expect_health(P1, 10 + 3 * 2);
    }

    #[test]
    fn r3566000_the_pick_at_the_edge_hits_one_neighbour() {
        let mut s = board(false, HERO_HEALTH);
        let (first, second, third) = (s.unit_at(P2, 1), s.unit_at(P2, 2), s.unit_at(P2, 3));

        s.play(ID, json!({ "targets": pick::instance(&first) }));

        s.expect_stats(&first, json!({ "health": 3 }));
        s.expect_stats(&second, json!({ "health": 3 }));
        s.expect_stats(&third, json!({ "health": 4 }));
    }

    /// p1's three Vanillas face p2's three armoured Units, lane for lane.
    fn both_sides(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "field": [VANILLA, VANILLA, VANILLA],
                "health": 10,
            },
            "p2": { "hand": [FILLER], "field": [ARMORED, ARMORED, ARMORED] },
        }))
    }

    #[test]
    fn r3566000_its_targets_are_the_units_of_both_sides_and_never_a_hero() {
        crate::register_all();
        for radiant in [false, true] {
            let s = both_sides(radiant);
            let targets = s.play_targets(ID);
            let mut offered = pick::instance_ids(&targets);
            offered.sort();
            offered.dedup();
            let mut want: Vec<String> = [P1, P2]
                .into_iter()
                .flat_map(|player| (1..=3).map(move |lane| (player, lane)))
                .map(|(player, lane)| s.unit_at(player, lane).id)
                .collect();
            want.sort();
            assert_eq!(offered, want, "radiant {radiant}: every Unit of either side");
            assert!(
                !targets.iter().any(|selection| matches!(selection, Selection::Hero { .. })),
                "radiant {radiant}: no hero is offered"
            );
        }
    }

    #[test]
    fn r2198003_on_an_own_unit_the_cleave_stays_on_its_controllers_side() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = both_sides(radiant);
            let damage = if radiant { 2 } else { 1 };
            let own: Vec<CardInstance> = (1..=3).map(|lane| s.unit_at(P1, lane)).collect();
            let enemy: Vec<CardInstance> = (1..=3).map(|lane| s.unit_at(P2, lane)).collect();

            s.play(ID, json!({ "targets": pick::instance(&own[1]) }));

            for hit in &own {
                s.expect_stats(hit, json!({ "health": 4 - damage }));
            }
            for spared in &enemy {
                s.expect_stats(spared, json!({ "health": 4 }));
            }
        }
    }

    /// R399: Echo copies the last Spell played, here a Starfruit with its keywords; p1 plays it at lane 1,
    /// then Echo at lane 4 of p2's four armoured Units.
    fn echoed(radiant: bool) -> Scenario {
        const ECHO: &str = "classic-057";
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, ECHO, FILLER], "health": 10 },
            "p2": { "hand": [FILLER], "field": [ARMORED, ARMORED, ARMORED, ARMORED] },
        }));
        let (first, fourth) = (s.unit_at(P2, 1), s.unit_at(P2, 4));
        s.play(ID, json!({ "targets": pick::instance(&first) }));
        s.play(ECHO, json!({ "targets": pick::instance(&fourth) }));
        s
    }

    #[test]
    fn r399_r346_an_echo_with_its_text_pierces_the_armour_of_the_pick_and_its_neighbour() {
        let mut s = echoed(false);
        let (third, fourth) = (s.unit_at(P2, 3), s.unit_at(P2, 4));

        s.expect_stats(&third, json!({ "health": 3 }));
        s.expect_stats(&fourth, json!({ "health": 3 }));
    }

    #[test]
    fn r399_r85_an_echo_with_the_radiant_text_heals_for_every_hit() {
        let mut s = echoed(true);
        let (third, fourth) = (s.unit_at(P2, 3), s.unit_at(P2, 4));

        s.expect_stats(&third, json!({ "health": 2 }));
        s.expect_stats(&fourth, json!({ "health": 2 }));
        // The Starfruit's two hits and Echo's two, 2 each, every one healing p1.
        s.expect_health(P1, 10 + 4 * 2);
    }
}
