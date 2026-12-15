//! SPEC §8.12 S+ #124 Sei (R1420, R3535000, R101, R3560008, R1862000, R346, R384, R767000, R5382005, R386,
//! R5691005). Tribute 1 is the script's `tribute` (R101); `script_before_5382` replays Tribute 2 (R767000).
//! R3560008: the Activate aims at one declared enemy Unit (R1862000); Pierce is `ignoreArmor`, Cleave the
//! same hit on each Unit beside it (R346). Once a turn on the base face, twice on Radiant (R384).

use jackioh_engine::effects::{
    BoardScope, DamageEffectArgs, DamageFlagArgs, TargetSpec, adjacent_to_aimed, damage,
};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-124";

const TRIBUTE: i32 = 1;
/// "Tribute 2", through v0.7.0.
const TRIBUTE_BEFORE_5382: i32 = 2;

const USES: i32 = 1;
const RADIANT_USES: i32 = 2;

/// R1862000: the chosen enemy Unit's hit, then the same on each Unit beside it; Pierce is `ignoreArmor` (R346).
fn shot(ctx: &EffectContext<'_>) -> Vec<Effect> {
    let amount = param(ctx, "damage");
    let hit = |to: TargetSpec| {
        damage(DamageEffectArgs {
            to,
            amount,
            flags: DamageFlagArgs {
                ignore_armor: Some(true),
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

fn sei(uses: i32, tribute: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(tribute),
            ..StaticFlags::default()
        }),
        activations: vec![ActivationDecl {
            id: "sei".into(),
            label: "Deal damage to an enemy Unit, with Pierce and Cleave".into(),
            uses: ActivationUses::Count(uses),
            cost: None,
            // R703: needs its Unit, never offered with no enemy Unit to aim at.
            targets: vec![TargetDecl {
                required: Some(true),
                ..TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))
            }],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(|ctx| shot(ctx)),
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: sei(USES, TRIBUTE),
        radiant: sei(RADIANT_USES, TRIBUTE),
    }
}

/// R767000: the scripts through v0.7.0 (Tribute 2).
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: sei(USES, TRIBUTE_BEFORE_5382),
        radiant: sei(RADIANT_USES, TRIBUTE_BEFORE_5382),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::subsystems::activate::activate_actions_for;
    use crate::testing::*;

    /// R5382005: Tribute 1 since #5382 on both faces: refused a Unit short, paid by its fodder.
    #[test]
    fn r5382005_tribute_1_is_paid() {
        const FODDER: &str = "stand-in (0) 1/1";
        for radiant in [false, true] {
            let mut s = weapon_board(
                "s124-tribute",
                json!({ "hand": [{ "def": ID, "radiant": radiant }], "field": vec![FODDER; TRIBUTE as usize] }),
                json!({}),
            );
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE, "radiant {radiant}");
            s.expect_refused(|s| s.play(ID, json!({ "zone": 1 })));
            let fodder: Vec<String> = (1..=TRIBUTE).map(|lane| s.unit_at(P1, lane).id).collect();
            s.play(ID, json!({ "zone": 1, "tributes": fodder }));
            for id in &fodder {
                s.expect_in_zone(id.as_str(), "graveyard");
            }
            assert_eq!(s.unit_at(P1, 1).def_id, ID, "radiant {radiant}");
        }
    }

    const ARMORED: &str = "stand-in (0) 40/60 Armor 5";

    const DAMAGE: i32 = 2;

    fn at(target: &str) -> Value {
        json!({ "ability": "sei", "targets": pick::id(target) })
    }

    fn sei_on(radiant: bool, p2: Value) -> Scenario {
        weapon_board(
            "s124",
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            p2,
        )
    }

    fn offers(s: &Scenario) -> usize {
        activate_actions_for(s.state(), P1, s.card(ID)).len()
    }

    fn cleaves(radiant: bool, amount: i32) {
        let mut s = sei_on(radiant, json!({ "field": [MENACE, MENACE, MENACE, VANILLA] }));
        let lanes = [1, 2, 3, 4].map(|lane| s.unit_at(P2, lane).id);
        s.activate(ID, at(&lanes[1]));
        let expected: Vec<(String, i32)> = [&lanes[1], &lanes[0], &lanes[2]]
            .iter()
            .map(|id| ((*id).clone(), amount))
            .collect();
        assert_eq!(hits(s.last_events()), expected, "radiant {radiant}");
        s.expect_stats(lanes[3].as_str(), json!({ "health": 4 }));
    }

    /// R3560008: the Activate aims at an enemy Unit only; its own side, itself included, is refused.
    #[test]
    fn r3560008_a_friendly_target_is_refused() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = weapon_board(
                "s124-friendly",
                json!({ "field": [{ "def": ID, "radiant": radiant }, VANILLA] }),
                json!({ "field": [MENACE] }),
            );
            let own = [s.unit_at(P1, 1).id, s.unit_at(P1, 2).id];
            for friend in &own {
                s.expect_refused(|s| s.activate(ID, at(friend)));
                assert_eq!(s.card(friend).damage, 0, "radiant {radiant}");
            }
            // The enemy Unit is still a legal aim.
            let enemy = s.unit_at(P2, 1).id;
            s.activate(ID, at(&enemy));
            assert_eq!(hits(s.last_events()), vec![(enemy, DAMAGE)], "radiant {radiant}");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r3560008_it_hits_an_enemy_unit_and_its_neighbours_piercing_armor() {
            cleaves(false, DAMAGE);
            let mut s = sei_on(false, json!({ "field": [ARMORED] }));
            let wall = s.unit_at(P2, 1).id;
            s.activate(ID, at(&wall));
            assert_eq!(s.stats(wall.as_str()).health, 60 - DAMAGE);
        }

        #[test]
        fn r3560008_not_offered_without_an_enemy_unit() {
            let mut s = sei_on(false, json!({}));
            assert_eq!(offers(&s), 0);
            s.expect_refused(|s| s.activate(ID, at("hero")));
        }

        #[test]
        fn once_a_turn_then_back() {
            let mut s = sei_on(false, json!({ "field": [MENACE, VANILLA] }));
            let first = s.unit_at(P2, 1).id;
            let second = s.unit_at(P2, 2).id;
            s.activate(ID, at(&first));
            s.expect_refused(|s| s.activate(ID, at(&second)));
            next_turn_of(&mut s, P1);
            s.activate(ID, at(&second));
            assert_eq!(hits(s.last_events()), vec![(second, DAMAGE), (first, DAMAGE)]);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3560008_it_hits_an_enemy_unit_and_its_neighbours_piercing_armor() {
            cleaves(true, DAMAGE);
        }

        #[test]
        fn radiant_activates_twice_a_turn() {
            let mut s = sei_on(true, json!({ "field": [MENACE, MENACE, VANILLA] }));
            let lanes = [1, 2, 3].map(|lane| s.unit_at(P2, lane).id);
            s.activate(ID, at(&lanes[0]));
            s.activate(ID, at(&lanes[2]));
            assert_eq!(offers(&s), 0);
            s.expect_refused(|s| s.activate(ID, at(&lanes[1])));
            next_turn_of(&mut s, P1);
            s.activate(ID, at(&lanes[1]));
        }
    }
}
