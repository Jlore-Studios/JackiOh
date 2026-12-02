//! #24 Efficiency Dividend (SPEC §8.2, R65, R81, R68, §5.1).
//! The Radiant face keeps the modes, target and return (§8). X, the mode and the target travel in the
//! play action (R81); the play validator bounds X, so nothing here re-checks it (R65). The return runs
//! at end of turn (§6.2, §2.2). Since issue #5691 the damage names a Unit, never a hero (R5691009); the
//! replays before it fold under `history::efficiency_dividend_before_5691` (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "core-024";

// In the cell's order. A card file exports only `{ ID, script }` (§10.9), so the test reads them back
// off `base.modes`.
pub(crate) const MODE_DAMAGE: &str = "damage";
pub(crate) const MODE_HEAL: &str = "heal";
const MODE_MANA: &str = "mana";

fn modes() -> Vec<ModeDecl> {
    vec![ModeDecl {
        kind: PromptKind::Mode,
        options: vec![MODE_DAMAGE.to_string(), MODE_HEAL.to_string(), MODE_MANA.to_string()],
    }]
}

/// R81: one for each of the damage and heal modes (`forModes`), the damage a Unit's (R5691009), the heal a
/// Unit's or a hero's; the mana mode names none (R90). A damage play with no Unit to name is refused rather
/// than pay X for nothing.
fn targets() -> Vec<TargetDecl> {
    let decl = |mode: &str, of: Value| TargetDecl {
        for_modes: Some(vec![mode.to_string()]),
        ..TargetDecl::target(1, 1, json!({ "side": "any", "of": of }))
    };
    vec![decl(MODE_DAMAGE, json!(["unit"])), decl(MODE_HEAL, json!(["unit", "hero"]))]
}

/// Not declared: a constant of the card.
pub(crate) const DIVIDEND_RADIANT_MANA: i32 = 1;

/// `damage` and `heal` are declared (R386), both printed on both faces since issue #5691 (R749).
/// `bonus_mana` is the Radiant mana mode's difference; `targets` its declarations.
pub(crate) fn dividend(bonus_mana: i32, targets: Vec<TargetDecl>) -> Script {
    Script {
        modes: modes(),
        targets,
        cry: Some(hook(move |ctx| {
            let paid = ctx.x.max(0);
            let mode = chosen_options(ctx).into_iter().next();
            match mode.as_deref() {
                Some(MODE_DAMAGE) => {
                    let amount = param(&*ctx, "damage") * paid;
                    vec![damage(json_as(json!({ "to": { "of": "chosen" }, "amount": amount })))]
                }
                Some(MODE_HEAL) => {
                    let amount = param(&*ctx, "heal") * paid;
                    vec![heal(json_as(json!({ "target": { "of": "chosen" }, "amount": amount })))]
                }
                Some(MODE_MANA) => {
                    vec![next_turn_mana(json_as(json!({ "amount": paid + bonus_mana, "player": "self" })))]
                }
                // No mode named: the spell still counts as played.
                _ => vec![],
            }
        })),
        end_of_turn: Some(hook(|ctx| {
            let Some(self_) = ctx.live_self() else {
                return vec![];
            };
            let played = was_played_this_turn(ctx.state, self_.controller, self_);
            if self_.return_to_hand_at_end_of_turn != Some(true) && !played {
                return vec![];
            }
            vec![bounce(json_as(json!({ "target": { "of": "self" } })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: dividend(0, targets()),
        radiant: dividend(DIVIDEND_RADIANT_MANA, targets()),
    }
}

// R275. X = 0 is refused (R348). Nothing prompts (R81). Each side keeps a unit and a hand card so no
// turn auto-ends. Turn 9 refreshes to MAX_MANA 4, so a positive `mana.nextTurnMod` shows as current
// mana above 4 while max stays 4 (§2.3).
#[cfg(test)]
mod tests {
    use super::script;
    use jackioh_engine::testkit::*;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const DIVIDEND: &str = "core-024"; // Efficiency Dividend
    const TIMMY: &str = "stand-in (1) 3/3 Rush, First Strike R6/6 Charge, First Strike"; // the unit target.
    /// R5691009: p2's Unit the damage names.
    const WALL: &str = "stand-in (1) 1/30";
    const WALL_HEALTH: i32 = 30;
    const FILLER: &str = "core-005";

    fn dividend_in(seed: &str, is_radiant: bool, health: Option<i32>) -> Scenario {
        let mut p1 = json!({
            "hand": [{ "def": DIVIDEND, "radiant": is_radiant }, FILLER],
            "field": [TIMMY],
        });
        if let Some(health) = health {
            p1["health"] = json!(health);
        }
        scenario(json!({
            "seed": seed,
            "p1": p1,
            "p2": { "hand": [FILLER], "field": ["core-008", WALL] },
        }))
    }

    /// The damage mode's pick of p2's wall (R5691009).
    fn at_wall(s: &Scenario) -> Value {
        json!([{ "pick": "instance", "instanceId": s.card(WALL).id }])
    }

    fn wall_health(s: &Scenario) -> i32 {
        s.stats(WALL).health
    }

    /// p1's mana at their next refresh; max is untouched (§2.3).
    fn next_refresh(s: &mut Scenario) -> i32 {
        s.end_turn();
        s.end_turn(); // p1's refresh
        assert_eq!(s.state().players.p1.mana.max, MAX_MANA);
        s.state().players.p1.mana.current
    }

    mod n24_efficiency_dividend {
        use super::*;

        /// R81, R5691009: three modes; the damage names a Unit, the heal a Unit or a hero, the mana nothing (R90).
        #[test]
        fn r81_r5691009_declares_three_modes_the_damage_a_units_and_the_heal_a_unit_or_heros() {
            let scripts = script();
            let base = &scripts.base;
            assert_eq!(
                serde_json::to_value(&base.modes).unwrap(),
                json!([{ "kind": "mode", "options": ["damage", "heal", "mana"] }])
            );
            assert_eq!(base.targets.len(), 2);
            for (decl, mode, of) in [
                (&base.targets[0], "damage", vec![FilterOf::Unit]),
                (&base.targets[1], "heal", vec![FilterOf::Unit, FilterOf::Hero]),
            ] {
                assert_eq!(decl.kind, PromptKind::Target);
                assert_eq!(decl.for_modes, Some(vec![mode.to_string()]));
                assert_eq!((decl.min, decl.max), (1, 1));
                let filter = decl.filter.as_ref().expect("the target's filter");
                assert_eq!(filter.side, Some(FilterSide::Any));
                assert_eq!(filter.of, Some(of));
            }
            assert_eq!(scripts.radiant.modes, base.modes);
            assert_eq!(scripts.radiant.targets, base.targets);
        }

        /// R5691009: the damage mode never names a hero, on either face.
        #[test]
        fn r5691009_the_damage_mode_names_no_hero() {
            for radiant in [false, true] {
                crate::register_all();
                let mut s = dividend_in("dividend-no-hero", radiant, None);
                for hero in ["p1", "p2"] {
                    s.expect_refused(|s| s.play(DIVIDEND, json!({ "x": 1, "modes": ["damage"], "targets": pick::hero(hero) })));
                }
                s.expect_health(P2, HERO_HEALTH);
                s.expect_in_zone(DIVIDEND, "hand");
            }
        }

        /// R767000, R5691009: the script kept before issue #5691 deals X to a hero.
        #[test]
        fn r5691009_the_script_kept_before_issue_5691_deals_damage_to_a_hero() {
            crate::under_kept(DIVIDEND, crate::history::efficiency_dividend_before_5691(), || {
                let mut s = dividend_in("dividend-kept-hero", false, None);
                s.play(DIVIDEND, json!({ "x": 3, "modes": ["damage"], "targets": pick::hero("p2") }));
                s.expect_health(P2, HERO_HEALTH - 6);
            });
        }

        mod base {
            use super::*;

            #[test]
            fn r65_r81_x_travels_with_the_play_bounded_by_current_mana_and_costs_exactly_x() {
                crate::register_all();
                let mut s = dividend_in("dividend-x", false, None);
                // §2.3: 0 ≤ X ≤ current mana, so X = 5 on 4 mana is refused.
                let wall = at_wall(&s);
                s.expect_refused_with(
                    |s| s.play(DIVIDEND, json!({ "x": 5, "modes": ["damage"], "targets": wall.clone() })),
                    "mana",
                );

                s.play(DIVIDEND, json!({ "x": 3, "modes": ["damage"], "targets": at_wall(&s) }));

                s.expect_mana(P1, 1);
                assert!(s.state().pending.is_none());
            }

            /// R5691009: 2X since issue #5691, to a Unit.
            #[test]
            fn r5691009_the_damage_mode_deals_2x_damage_to_the_chosen_unit() {
                crate::register_all();
                let mut s = dividend_in("dividend-damage", false, None);
                s.play(DIVIDEND, json!({ "x": 3, "modes": ["damage"], "targets": at_wall(&s) }));

                assert_eq!(wall_health(&s), WALL_HEALTH - 6);
                s.expect_health(P2, HERO_HEALTH);
            }

            #[test]
            fn the_damage_mode_may_pick_a_friendly_unit() {
                crate::register_all();
                let mut s = dividend_in("dividend-damage-unit", false, None);
                let timmy = s.card(TIMMY).clone();
                s.play(
                    DIVIDEND,
                    json!({ "x": 1, "modes": ["damage"], "targets": [{ "pick": "instance", "instanceId": timmy.id }] }),
                );

                s.expect_stats(&timmy, json!({ "health": 1, "maxHealth": 3 }));
            }

            /// R19, R5691009: 4X since issue #5691.
            #[test]
            fn r19_r5691009_the_heal_mode_heals_the_chosen_target_4x() {
                crate::register_all();
                let mut s = dividend_in("dividend-heal", false, Some(20));
                s.play(DIVIDEND, json!({ "x": 2, "modes": ["heal"], "targets": pick::hero("p1") }));

                // §3: a hero has no maximum health, so the heal is a flat 4X.
                s.expect_health(P1, 28);
            }

            #[test]
            fn the_mana_mode_gains_x_mana_next_turn_s2_3() {
                crate::register_all();
                let mut s = dividend_in("dividend-mana", false, None);
                s.play(DIVIDEND, json!({ "x": 3, "modes": ["mana"] }));

                assert_eq!(s.state().players.p1.mana.next_turn_mod, 3);
                assert_eq!(next_refresh(&mut s), MAX_MANA + 3);
                s.expect_mana(P1, MAX_MANA + 3);
            }

            #[test]
            fn the_mana_mode_at_x_1_gains_1() {
                crate::register_all();
                let mut s = dividend_in("dividend-mana-odd", false, None);
                s.play(DIVIDEND, json!({ "x": 1, "modes": ["mana"] }));

                assert_eq!(s.state().players.p1.mana.next_turn_mod, 1);
                assert_eq!(next_refresh(&mut s), MAX_MANA + 1);
            }

            #[test]
            fn s5_1_r68_at_the_end_of_the_turn_it_returns_to_your_hand() {
                crate::register_all();
                let mut s = dividend_in("dividend-return", false, None);
                s.play(DIVIDEND, json!({ "x": 2, "modes": ["damage"], "targets": at_wall(&s) }));
                let spell = s.card(DIVIDEND).clone();
                s.expect_in_zone(&spell, "graveyard");

                s.end_turn();

                s.expect_in_zone(&spell, "hand");
            }
        }

        mod radiant {
            use super::*;

            /// R275, R5691009: 4X since issue #5691.
            #[test]
            fn r275_r5691009_the_damage_mode_deals_4x_x_2_deals_8_and_costs_2() {
                crate::register_all();
                let mut s = dividend_in("dividend-radiant-damage", true, None);
                s.play(DIVIDEND, json!({ "x": 2, "modes": ["damage"], "targets": at_wall(&s) }));

                // R65: X = 2 is what it cost; 8 is what it dealt.
                assert_eq!(wall_health(&s), WALL_HEALTH - 8);
                s.expect_mana(P1, 2);
            }

            #[test]
            fn r275_r5691009_the_damage_mode_at_an_odd_x_x_3_deals_12() {
                crate::register_all();
                let mut s = dividend_in("dividend-radiant-damage-odd", true, None);
                s.play(DIVIDEND, json!({ "x": 3, "modes": ["damage"], "targets": at_wall(&s) }));

                assert_eq!(wall_health(&s), WALL_HEALTH - 12);
                s.expect_mana(P1, 1);
            }

            #[test]
            fn r348_the_damage_mode_at_x_0_is_refused_and_nothing_happens() {
                crate::register_all();
                let mut s = dividend_in("dividend-radiant-damage-zero", true, None);
                let wall = at_wall(&s);
                s.expect_refused_with(
                    |s| s.play(DIVIDEND, json!({ "x": 0, "modes": ["damage"], "targets": wall.clone() })),
                    "X must be at least 1",
                );

                assert_eq!(wall_health(&s), WALL_HEALTH);
                s.expect_mana(P1, 4);
                s.expect_in_zone(DIVIDEND, "hand");
            }

            /// R275, R5691009: 8X since issue #5691.
            #[test]
            fn r275_r5691009_the_heal_mode_heals_8x_x_2_heals_16() {
                crate::register_all();
                let mut s = dividend_in("dividend-radiant-heal", true, Some(20));
                s.play(DIVIDEND, json!({ "x": 2, "modes": ["heal"], "targets": pick::hero("p1") }));

                s.expect_health(P1, 36);
            }

            #[test]
            fn r275_r5691009_the_heal_mode_at_an_odd_x_x_3_heals_24() {
                crate::register_all();
                let mut s = dividend_in("dividend-radiant-heal-odd", true, Some(10));
                s.play(DIVIDEND, json!({ "x": 3, "modes": ["heal"], "targets": pick::hero("p1") }));

                s.expect_health(P1, 34);
            }

            #[test]
            fn r348_the_heal_mode_at_x_0_is_refused() {
                crate::register_all();
                let mut s = dividend_in("dividend-radiant-heal-zero", true, Some(20));
                s.expect_refused_with(
                    |s| s.play(DIVIDEND, json!({ "x": 0, "modes": ["heal"], "targets": pick::hero("p1") })),
                    "X must be at least 1",
                );

                s.expect_health(P1, 20);
            }

            #[test]
            fn r275_the_mana_mode_gains_x_plus_1_at_an_odd_x_x_3_gains_4_where_the_base_face_gains_3() {
                crate::register_all();
                let mut s = dividend_in("dividend-radiant-mana", true, None);
                s.play(DIVIDEND, json!({ "x": 3, "modes": ["mana"] }));

                assert_eq!(s.state().players.p1.mana.next_turn_mod, 4);
                assert_eq!(next_refresh(&mut s), MAX_MANA + 4);
            }

            #[test]
            fn r275_the_mana_mode_at_x_1_gains_2() {
                crate::register_all();
                let mut s = dividend_in("dividend-radiant-mana-one", true, None);
                s.play(DIVIDEND, json!({ "x": 1, "modes": ["mana"] }));

                assert_eq!(s.state().players.p1.mana.next_turn_mod, 2);
                assert_eq!(next_refresh(&mut s), MAX_MANA + 2);
            }

            #[test]
            fn r275_the_mana_mode_at_an_even_x_x_4_gains_5() {
                crate::register_all();
                let mut s = dividend_in("dividend-radiant-mana-even", true, None);
                s.play(DIVIDEND, json!({ "x": 4, "modes": ["mana"] }));

                assert_eq!(s.state().players.p1.mana.next_turn_mod, 5);
                assert_eq!(next_refresh(&mut s), MAX_MANA + 5);
            }

            #[test]
            fn r348_the_mana_mode_at_x_0_is_refused_so_the_next_refresh_is_untouched() {
                crate::register_all();
                let mut s = dividend_in("dividend-radiant-mana-zero", true, None);
                s.expect_refused_with(|s| s.play(DIVIDEND, json!({ "x": 0, "modes": ["mana"] })), "X must be at least 1");

                assert_eq!(s.state().players.p1.mana.next_turn_mod, 0);
                assert_eq!(next_refresh(&mut s), MAX_MANA);
            }

            #[test]
            fn the_return_to_hand_is_kept_s8_conventions() {
                crate::register_all();
                let mut s = dividend_in("dividend-radiant-return", true, None);
                s.play(DIVIDEND, json!({ "x": 1, "modes": ["damage"], "targets": at_wall(&s) }));
                let spell = s.card(DIVIDEND).clone();

                s.end_turn();

                s.expect_in_zone(&spell, "hand");
                assert_eq!(
                    s.hand(P1).iter().find(|card| card.id == spell.id).map(|card| card.radiant),
                    Some(true)
                );
            }

            #[test]
            fn r386_an_upgrade_deals_5x_and_a_degrade_3x() {
                for (upgrade, per_x) in [(true, 5), (false, 3)] {
                    crate::register_all();
                    let mut s = dividend_in("dividend-radiant-tuned", true, None);
                    let moved = if upgrade {
                        crate::upgrade_number(&mut s, DIVIDEND, "damage")
                    } else {
                        crate::degrade_number(&mut s, DIVIDEND, "damage")
                    };
                    assert_eq!(moved, per_x);
                    s.play(DIVIDEND, json!({ "x": 2, "modes": ["damage"], "targets": at_wall(&s) }));
                    assert_eq!(wall_health(&s), WALL_HEALTH - 2 * per_x);
                }
            }
        }

        #[test]
        fn r386_an_upgrade_heals_5x_and_a_radiant_degrade_7x() {
            for (radiant, upgrade, per_x) in [(false, true, 5), (true, false, 7)] {
                crate::register_all();
                let mut s = dividend_in("dividend-heal-tuned", radiant, Some(10));
                let moved = if upgrade {
                    crate::upgrade_number(&mut s, DIVIDEND, "heal")
                } else {
                    crate::degrade_number(&mut s, DIVIDEND, "heal")
                };
                assert_eq!(moved, per_x);
                s.play(DIVIDEND, json!({ "x": 2, "modes": ["heal"], "targets": pick::hero("p1") }));
                s.expect_health(P1, 10 + 2 * per_x);
            }
        }

        /// R749, R5691009: the base face prints its damage since issue #5691, so a Buff or a Nerf moves it.
        #[test]
        fn r749_r5691009_the_base_face_s_2x_damage_is_tuned() {
            crate::register_all();
            let mut s = dividend_in("dividend-base-tuned", false, None);
            assert!(crate::can_upgrade_number(&s, DIVIDEND, "damage"));
            assert!(crate::can_degrade_number(&s, DIVIDEND, "damage"));
            assert_eq!(crate::upgrade_number(&mut s, DIVIDEND, "damage"), 3);
        }

        /// R77: fuses p1's hand Dividend onto `kept`.
        fn fuse_onto(s: &mut Scenario, kept: &CardInstance) {
            let dividend = s.card(DIVIDEND).clone();
            let mut rng = Rng::new(&s.state().seed.clone(), s.state().rng_cursor);
            let mut events: Vec<GameEvent> = Vec::new();
            let fused = {
                let mut sink = EngineSink::new(s.state_mut(), &mut events, &mut rng);
                let args = json!({ "ingredients": [dividend], "target": kept });
                subsystems::fuse::fuse(&mut sink, json_as(args))
            };
            assert_eq!(fused.map(|card| card.id), Some(kept.id.clone()));
        }

        /// R77, §5.1: the return runs on the field, only on the turn the card was played.
        #[test]
        fn r77_fused_onto_a_unit_already_on_the_field_it_returns_nothing_at_the_end_of_the_turn() {
            crate::register_all();
            let mut s = dividend_in("dividend-fused", false, None);
            let body = s.card(TIMMY).clone();
            fuse_onto(&mut s, &body);

            s.end_turn();

            s.expect_in_zone(&body, "field");
        }

        /// R77, §5.1: no graveyard flag to read (R155 flags a Spell alone).
        #[test]
        fn r77_fused_onto_a_unit_played_this_turn_it_returns_it_to_hand_at_the_end_of_the_turn() {
            let mut s = crate::scenario(json!({
                "seed": "dividend-fused-played",
                "p1": { "hand": [DIVIDEND, TIMMY, FILLER] },
                "p2": { "hand": [FILLER], "field": ["core-008"] },
            }));
            s.play(TIMMY, json!({}));
            let body = s.card(TIMMY).clone();
            fuse_onto(&mut s, &body);

            s.end_turn();

            s.expect_in_zone(&body, "hand");
        }
    }
}
