//! SPEC §8.12 S+ #41 Mend Projector (R3556003, R4665001; R62, R1420, R386, R4353024, R767000).
//! At its controller's end of turn (R62) it heals their Units to full (`heal` with `toFull`, R3556003),
//! then gives each +`health` Health (declared, R386; a permanent `buff`, §10.4 layer 4), so each stands
//! at full after it (R4353024); Radiant adds Divine Shield (as S+ #13's). Through v0.6.12c it mended the
//! opponent's Units too (`script_v0_6_12c`), through v0.6.8d it gave no Health (`script_v0_6_8b`), both
//! kept for replays (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-041";

/// `health`: whether each Unit healed also gets +`health` Health (R4353024); `both`: whether it
/// mends the opponent's Units too (R4665001).
fn mend_projector(radiant: bool, health: bool, both: bool) -> Script {
    Script {
        end_of_turn: Some(hook(move |ctx| {
            let controller = ctx.controller;
            let gain = if health { param(&*ctx, "health") } else { 0 };
            let mut effects = Vec::new();
            // R3556003: the controller's Units, then (through v0.6.12c) the opponent's (R4665001).
            let sides = if both {
                vec![controller, opponent_of(controller)]
            } else {
                vec![controller]
            };
            for player in sides {
                for unit in active_units_of(ctx.state, player) {
                    let id = unit.id.clone();
                    effects.push(heal(json_as(
                        json!({ "target": { "of": "instance", "instanceId": id }, "toFull": true }),
                    )));
                    if health {
                        effects.push(buff(json_as(json!({
                            "target": { "of": "instance", "instanceId": id },
                            "health": gain,
                        }))));
                    }
                    if radiant {
                        effects.push(grant_keyword(json_as(json!({
                            "target": { "of": "instance", "instanceId": id },
                            "keyword": { "kind": "Divine Shield" },
                        }))));
                    }
                }
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: mend_projector(false, true, false),
        radiant: mend_projector(true, true, false),
    }
}

/// R767000: through v0.6.12c it mended both sides' Units (R4665001).
pub fn script_v0_6_12c() -> CardScripts {
    CardScripts {
        base: mend_projector(false, true, true),
        radiant: mend_projector(true, true, true),
    }
}

/// R767000: through v0.6.8d it gave no Health.
pub fn script_v0_6_8b() -> CardScripts {
    CardScripts {
        base: mend_projector(false, false, true),
        radiant: mend_projector(true, false, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 4/4 R12/12";

    fn projected(radiant: bool, seed: &str) -> Scenario {
        let mut s = weapon_board(
            seed,
            json!({
                "mana": 10,
                "hand": [card_spec(ID, radiant)],
                "field": [BODY, BODY],
                "library": filler(6),
            }),
            json!({
                "field": [BODY, BODY],
                "library": filler(6),
            }),
        );
        s.play(ID, json!({ "zone": 1 }));
        s
    }

    fn wound_all(s: &mut Scenario) {
        for player in [P1, P2] {
            for lane in 1..=2 {
                if let Some(unit) = s.unit(player, lane) {
                    let id = unit.id.clone();
                    run_as(
                        s,
                        jackioh_engine::effects::damage(json_as(json!({
                            "to": { "of": "instance", "instanceId": id },
                            "amount": 2,
                        }))),
                        P1,
                    );
                }
            }
        }
    }

    fn full(s: &Scenario, player: PlayerId, lane: i32) -> bool {
        let id = s.unit(player, lane).expect("a Unit there").id;
        let view = s.stats(id.as_str());
        view.health == view.max_health
    }

    fn shielded(s: &Scenario, id: &str) -> bool {
        s.stats(id).keywords.iter().any(|keyword| keyword.kind() == KeywordKind::DivineShield)
    }

    const BODY_HEALTH: i32 = 4;
    /// The declared `health` (2, Radiant 4 since issue #8566).
    const GAIN: i32 = 2;
    const RADIANT_GAIN: i32 = 4;

    /// R4353024: every Unit of `player`'s stands at full at `BODY_HEALTH` + `gain`.
    fn assert_side_at(s: &Scenario, player: PlayerId, gain: i32) {
        for lane in 1..=2 {
            let id = s.unit(player, lane).expect("a Unit there").id;
            let view = s.stats(id.as_str());
            assert_eq!(
                (view.health, view.max_health),
                (BODY_HEALTH + gain, BODY_HEALTH + gain),
                "{player:?}'s lane {lane}"
            );
        }
    }

    fn assert_all_at(s: &Scenario, gain: i32) {
        for player in [P1, P2] {
            assert_side_at(s, player, gain);
        }
    }

    /// R4665001: the opponent's Units are as `wound_all` left them, 2 below printed Health, no Divine Shield.
    fn assert_enemies_untouched(s: &Scenario) {
        for lane in 1..=2 {
            let id = s.unit(P2, lane).expect("a Unit there").id;
            let view = s.stats(id.as_str());
            assert_eq!(
                (view.health, view.max_health),
                (BODY_HEALTH - 2, BODY_HEALTH),
                "p2's lane {lane}"
            );
            assert!(!shielded(s, id.as_str()), "p2's lane {lane} has no Divine Shield");
        }
    }

    mod base {
        use super::*;

        /// R4665001: its controller's Units alone.
        #[test]
        fn r3556003_r4665001_end_of_turn_heals_every_unit_of_its_controllers_to_full_and_no_enemy() {
            let mut s = projected(false, "s41-heal");
            wound_all(&mut s);
            for player in [P1, P2] {
                for lane in 1..=2 {
                    assert!(!full(&s, player, lane), "wounded before the end of turn");
                }
            }
            s.end_turn();
            for lane in 1..=2 {
                assert!(full(&s, P1, lane), "p1's lane {lane} healed to full");
            }
            assert_enemies_untouched(&s);
        }

        /// R4353024: after the heal each of its controller's Units gets +2 Health, every end of turn.
        #[test]
        fn r4353024_end_of_turn_gives_every_friendly_unit_plus_2_health_after_the_heal() {
            let mut s = projected(false, "s41-health");
            wound_all(&mut s);
            s.end_turn();
            assert_side_at(&s, P1, GAIN);
            assert_enemies_untouched(&s);
            next_turn_of(&mut s, P1);
            wound_all(&mut s);
            s.end_turn();
            assert_side_at(&s, P1, 2 * GAIN);
        }

        /// R386: the Health is the declared `health`, read through `param`.
        #[test]
        fn r386_the_health_reads_through_param() {
            let mut s = projected(false, "s41-tuned");
            let gain = crate::upgrade_number(&mut s, ID, "health");
            s.end_turn();
            assert_side_at(&s, P1, gain);
        }

        /// R767000, R4665001: through v0.6.12c it mended both sides, its controller's Units first.
        #[test]
        fn r767000_r4665001_the_script_kept_for_v0_6_12c_mends_both_sides() {
            crate::under_kept(ID, script_v0_6_12c(), || {
                let mut s = projected(false, "s41-kept-both");
                wound_all(&mut s);
                s.end_turn();
                assert_all_at(&s, GAIN);
            });
        }

        /// R767000: through v0.6.8d it healed to full and gave no Health (issue #4353).
        #[test]
        fn r767000_the_script_kept_for_v0_6_8b_gives_no_health() {
            crate::under_kept(ID, script_v0_6_8b(), || {
                for radiant in [false, true] {
                    let mut s = projected(radiant, &format!("s41-kept-{radiant}"));
                    wound_all(&mut s);
                    s.end_turn();
                    assert_all_at(&s, 0);
                }
            });
        }

        #[test]
        fn r3556003_not_on_the_opponents_end_of_turn() {
            let mut s = projected(false, "s41-turns");
            next_turn_of(&mut s, P2);
            wound_all(&mut s);
            s.end_turn();
            assert!(!full(&s, P1, 1), "the opponent's end of turn heals nothing");
        }

        #[test]
        fn base_shields_no_one() {
            crate::register_all();
            let mut s = projected(false, "s41-no-shield");
            wound_all(&mut s);
            s.end_turn();
            for player in [P1, P2] {
                for lane in 1..=2 {
                    let id = s.unit(player, lane).expect("a Unit there").id;
                    assert!(!shielded(&s, id.as_str()), "{player}'s lane {lane} has no Divine Shield");
                }
            }
            assert_side_at(&s, P1, GAIN);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3556003_r4665001_radiant_gives_every_friendly_unit_divine_shield_and_no_enemy() {
            let mut s = projected(true, "s41-radiant");
            wound_all(&mut s);
            s.end_turn();
            for lane in 1..=2 {
                let id = s.unit(P1, lane).expect("a Unit there").id;
                assert!(full(&s, P1, lane), "p1's lane {lane} healed to full");
                assert!(shielded(&s, id.as_str()), "p1's lane {lane} has Divine Shield");
            }
            assert_side_at(&s, P1, RADIANT_GAIN);
            assert_enemies_untouched(&s);
        }

        /// R767000, R4665001: the Radiant face kept for v0.6.12c shields the enemies too.
        #[test]
        fn r767000_r4665001_the_radiant_script_kept_for_v0_6_12c_shields_both_sides() {
            crate::under_kept(ID, script_v0_6_12c(), || {
                let mut s = projected(true, "s41-kept-radiant");
                wound_all(&mut s);
                s.end_turn();
                for player in [P1, P2] {
                    for lane in 1..=2 {
                        let id = s.unit(player, lane).expect("a Unit there").id;
                        assert!(
                            shielded(&s, id.as_str()),
                            "{player:?}'s lane {lane} has Divine Shield"
                        );
                    }
                }
                assert_all_at(&s, RADIANT_GAIN);
            });
        }
    }
}
