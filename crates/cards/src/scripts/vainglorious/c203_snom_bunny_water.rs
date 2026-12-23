//! SPEC §8.16 VG #203 Snom Bunny Water (R5865100, R59, R174, R7773000, R8817000).
//! IA #8's kill check (`left_field_after`, R174), then a fresh copy for its caster (R7773000).

use jackioh_engine::effects::after_state_check;
use jackioh_engine::prelude::*;
use jackioh_engine::stays::{exit_mark, left_field_after};

pub const ID: &str = "vainglorious-203";

pub fn script() -> CardScripts {
    let base = Script {
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Harm),
            ..TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit", "hero"] }))
        }],
        cry: Some(hook(|ctx| {
            let unit = instance_of(ctx, &TargetSpec::Chosen { index: None });
            let mark = ctx.exits_from.unwrap_or_else(|| exit_mark(ctx.state));
            let hit = damage(json_as(json!({ "to": { "of": "chosen" }, "amount": param(&*ctx, "damage") })));
            let Some(unit) = unit else {
                return vec![hit];
            };
            // R8817000: read before the hit, as a dead card is reset (R78).
            let copy = DeadCopy::of_card(ctx.state, &unit);
            vec![
                hit,
                after_state_check(move |after| {
                    if !left_field_after(after.state, mark, &unit.id) {
                        return vec![];
                    }
                    vec![summon(copy.summon_args())]
                }),
            ]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn board(radiant: bool, enemy: Value) -> Scenario {
        scenario(json!({
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "field": [enemy], "library": filler(4) },
        }))
    }

    fn splash(s: &mut Scenario) -> CardInstance {
        let enemy = s.unit_at(P2, 1);
        s.play(ID, pick::targets(pick::instance(&enemy)));
        enemy
    }

    fn a_kill_summons_a_fresh_copy(radiant: bool, health: i32, enemy_radiant: bool) {
        let def = format!("stand-in (1) 3/{health} R3/{health}");
        let mut s = board(radiant, json!({ "def": def, "radiant": enemy_radiant }));
        let enemy = s.unit_at(P2, 1).id;
        s.card_mut(&enemy).buffs.attack = 5;
        splash(&mut s);
        s.expect_in_zone(&enemy, "graveyard");
        let mine = active_units_of(s.state(), P1);
        assert_eq!(mine.len(), 1, "a copy on its caster's side");
        let copy = mine[0].clone();
        assert_ne!(copy.id, enemy, "a new card");
        assert_eq!(copy.def_id, def);
        assert_eq!(copy.radiant, enemy_radiant, "Radiant as it was");
        s.expect_stats(&copy.id, json!({ "attack": 3, "health": health }));
        assert!(active_units_of(s.state(), P2).is_empty());
    }

    fn a_survivor_summons_nothing(radiant: bool, amount: i32) {
        let mut s = board(radiant, json!("stand-in (1) 3/40"));
        let enemy = splash(&mut s);
        s.expect_stats(&enemy, json!({ "health": 40 - amount }));
        assert!(active_units_of(s.state(), P1).is_empty());
    }

    fn a_hero_hit_summons_nothing(radiant: bool, amount: i32) {
        let mut s = board(radiant, json!("stand-in (1) 3/40"));
        let before = s.state().players.p2.hero.health;
        s.play(ID, pick::targets(pick::hero("p2")));
        s.expect_health(P2, before - amount);
        assert!(active_units_of(s.state(), P1).is_empty());
    }

    mod base {
        use super::*;

        #[test]
        fn r7773000_a_unit_it_destroys_is_summoned_again_for_its_caster_fresh() {
            a_kill_summons_a_fresh_copy(false, 4, false);
            a_kill_summons_a_fresh_copy(false, 4, true);
        }

        #[test]
        fn deals_4_and_a_survivor_summons_nothing() {
            a_survivor_summons_nothing(false, 4);
        }

        #[test]
        fn a_hit_on_a_hero_summons_nothing() {
            a_hero_hit_summons_nothing(false, 4);
        }

        #[test]
        fn r174_a_reborn_unit_died_though_it_is_back() {
            let mut s = board(false, json!("stand-in (1) 3/3 Reborn"));
            splash(&mut s);
            assert_eq!(active_units_of(s.state(), P2).len(), 1, "Reborn put it back");
            assert_eq!(active_units_of(s.state(), P1).len(), 1, "and its caster has the copy");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7773000_a_unit_it_destroys_is_summoned_again_for_its_caster_fresh() {
            a_kill_summons_a_fresh_copy(true, 10, false);
        }

        #[test]
        fn deals_10_and_a_survivor_summons_nothing() {
            a_survivor_summons_nothing(true, 10);
        }

        #[test]
        fn a_hit_on_a_hero_summons_nothing() {
            a_hero_hit_summons_nothing(true, 10);
        }
    }

    #[test]
    fn r8817000_a_dead_x_x_token_s_copy_keeps_its_x_x() {
        for radiant in [false, true] {
            let mut s = board(radiant, x_x(GHOUL, 3));
            let dead = splash(&mut s).id;
            expect_x_x_copy(&s, P1, GHOUL, &dead, 3);
        }
    }
}
