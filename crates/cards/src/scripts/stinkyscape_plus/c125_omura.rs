//! SPEC §8.12 S+ #125 Omura (R1420, R3535000, R101, R3560008, R1862000, R703, R346, R3550003, R767000,
//! R5382005, R386, R5691005). Tribute 2 is the script's `tribute` (R101); `script_before_5382` replays
//! Tribute 3 (R767000). R3560008: the Activate aims at one declared enemy Unit (R1862000), not offered with
//! none (R703); Pierce is `ignoreArmor`, Trample's excess hits that Unit's controller's hero (R346).
//! R3550003: a 3-turn cooldown sits out two turns after a use.

use jackioh_engine::effects::{DamageEffectArgs, DamageFlagArgs, TargetSpec, damage};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-125";

const TRIBUTE: i32 = 1;
const TRIBUTE_BEFORE_9280: i32 = 2;
/// "Tribute 3", through v0.7.0.
const TRIBUTE_BEFORE_5382: i32 = 3;

/// One use a turn (R384).
const USES: i32 = 1;

/// A 3-turn cooldown: the use sits out two turns (R3550003).
const COOLDOWN_TURNS: i32 = 3;

fn omura(tribute: i32, trample: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(tribute),
            ..StaticFlags::default()
        }),
        activations: vec![ActivationDecl {
            id: "omura".into(),
            label: if trample {
                "Deal Pierce Trample damage to an enemy Unit".into()
            } else {
                "Deal Pierce damage to an enemy Unit".into()
            },
            uses: ActivationUses::Count(USES),
            cost: Some(ActivationCost {
                cooldown_turns: Some(COOLDOWN_TURNS),
                ..ActivationCost::default()
            }),
            // R703: needs its Unit, never offered with no enemy Unit to aim at.
            targets: vec![TargetDecl {
                required: Some(true),
                ..TargetDecl::target(1, 1, json!({ "side": "enemy", "of": ["unit"] }))
            }],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(move |ctx| {
                vec![damage(DamageEffectArgs {
                    to: TargetSpec::Chosen { index: None },
                    amount: param(ctx, "damage"),
                    flags: DamageFlagArgs {
                        ignore_armor: Some(true),
                        trample: trample.then_some(true),
                        ..DamageFlagArgs::default()
                    },
                })]
            }),
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: omura(TRIBUTE, false),
        radiant: omura(TRIBUTE, false),
    }
}

/// R767000: its damage Trampled.
pub fn script_before_9686() -> CardScripts {
    CardScripts {
        base: omura(TRIBUTE, true),
        radiant: omura(TRIBUTE, true),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: omura(TRIBUTE_BEFORE_9280, true),
        radiant: omura(TRIBUTE_BEFORE_9280, true),
    }
}

/// R767000: the scripts through v0.7.0 (Tribute 3).
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: omura(TRIBUTE_BEFORE_5382, true),
        radiant: omura(TRIBUTE_BEFORE_5382, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::subsystems::activate::activate_actions_for;
    use crate::testing::*;

    /// R5382005: Tribute 2 since #5382 on both faces: refused a Unit short, paid by its fodder.
    #[test]
    fn r5382005_tribute_2_is_paid() {
        const FODDER: &str = "stand-in (0) 1/1";
        for radiant in [false, true] {
            let mut s = weapon_board(
                "s125-tribute",
                json!({ "hand": [card_spec(ID, radiant)], "field": vec![FODDER; TRIBUTE as usize] }),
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

    const DAMAGE: i32 = 9;
    const RADIANT_DAMAGE: i32 = 18;
    const BODY: &str = "stand-in (1) 4/4 R12/12";
    const ARMORED: &str = "stand-in (0) 40/60 Armor 5";

    fn at(target: &str) -> Value {
        json!({ "ability": "omura", "targets": pick::id(target) })
    }

    fn omura_on(p2: Value) -> Scenario {
        weapon_board("s125", json!({ "field": [ID] }), p2)
    }

    fn omura_radiant_on(p2: Value) -> Scenario {
        weapon_board(
            "s125-radiant",
            json!({ "field": [card_spec(ID, true)] }),
            p2,
        )
    }

    /// The damage on the 4-Health Unit it aims at, and on the hero behind it.
    fn struck(radiant: bool) -> (i32, i32) {
        let mut s = if radiant {
            omura_radiant_on(json!({ "field": [BODY] }))
        } else {
            omura_on(json!({ "field": [BODY] }))
        };
        let target = s.unit_at(P2, 1).id;
        s.activate(ID, at(&target));
        let on = |id: &str| hits(s.last_events()).into_iter().filter(|(hit, _)| hit == id).map(|(_, amount)| amount).sum();
        (on(&target), on("hero-p2"))
    }

    #[test]
    fn r3560008_it_never_damages_a_hero_whatever_the_excess() {
        for radiant in [false, true] {
            let (_, hero) = struck(radiant);
            assert_eq!(hero, 0, "radiant {radiant}");
        }
    }

    #[test]
    fn r3560008_it_deals_9_and_radiant_18_past_armor() {
        for (radiant, damage) in [(false, 9), (true, 18)] {
            let field = json!({ "field": [ARMORED] });
            let mut s = if radiant { omura_radiant_on(field) } else { omura_on(field) };
            let wall = s.unit_at(P2, 1).id;
            s.activate(ID, at(&wall));
            assert_eq!(s.stats(wall.as_str()).health, 60 - damage);
            s.expect_health(P2, 30);
        }
    }

    /// R767000: before #9686 the excess hit the hero.
    #[test]
    fn r3560008_an_older_games_excess_tramples() {
        crate::under_kept(ID, script_before_9686(), || {
            for (radiant, damage) in [(false, 9), (true, 18)] {
                let (_, hero) = struck(radiant);
                assert_eq!(hero, damage - 4, "radiant {radiant}");
            }
        });
    }

    #[test]
    fn r3550003_it_sits_out_two_turns_after_a_use() {
        let mut s = omura_on(json!({ "field": [BODY, BODY] }));
        let first = s.unit_at(P2, 1).id;
        let second = s.unit_at(P2, 2).id;
        s.activate(ID, at(&first));
        s.expect_refused_with(|s| s.activate(ID, at(&second)), "already been used");
        // A cooldown of 3 sits out two of its user's turns (R3550003): two refused, the third has it back.
        next_turn_of(&mut s, P1);
        s.expect_refused_with(|s| s.activate(ID, at(&second)), "cooling down");
        next_turn_of(&mut s, P1);
        s.expect_refused_with(|s| s.activate(ID, at(&second)), "cooling down");
        next_turn_of(&mut s, P1);
        s.activate(ID, at(&second));
        assert_eq!(hits(s.last_events()), vec![(second, DAMAGE)]);
    }

    fn offers(s: &Scenario) -> usize {
        activate_actions_for(s.state(), P1, s.card(ID)).len()
    }

    #[test]
    fn r3560008_not_offered_without_an_enemy_unit() {
        for radiant in [false, true] {
            let mut s = if radiant {
                omura_radiant_on(json!({}))
            } else {
                omura_on(json!({}))
            };
            assert_eq!(offers(&s), 0, "radiant {radiant}");
            assert!(s.activations_of(ID).is_empty(), "radiant {radiant}");
            s.expect_refused(|s| s.activate(ID, at("hero")));
        }
    }

    /// R3560008: the Activate aims at an enemy Unit only; its own side, itself included, is refused.
    #[test]
    fn r3560008_a_friendly_target_is_refused() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = weapon_board(
                "s125-friendly",
                json!({ "field": [card_spec(ID, radiant), BODY] }),
                json!({ "field": [BODY] }),
            );
            let own = [s.unit_at(P1, 1).id, s.unit_at(P1, 2).id];
            for friend in &own {
                s.expect_refused(|s| s.activate(ID, at(friend)));
                assert_eq!(s.card(friend).damage, 0, "radiant {radiant}");
            }
            s.expect_health(P1, 30);
            // The enemy Unit is still a legal aim: the refusals spent no use and started no cooldown.
            let enemy = s.unit_at(P2, 1).id;
            s.activate(ID, at(&enemy));
            let dealt = if radiant { RADIANT_DAMAGE } else { DAMAGE };
            assert_eq!(hits(s.last_events()), vec![(enemy, dealt)], "radiant {radiant}");
        }
    }

    #[test]
    fn r3560008_no_cooldown_starts_while_nothing_is_there_to_aim_at() {
        let mut s = omura_on(json!({}));
        assert_eq!(offers(&s), 0);
        s.expect_refused(|s| s.activate(ID, at("hero")));
        next_turn_of(&mut s, P1);
        assert_eq!(offers(&s), 0);
        s.expect_refused(|s| s.activate(ID, at("hero")));
        let mut s = omura_on(json!({ "field": [BODY] }));
        assert_eq!(s.activations_of(ID).len(), 1);
        let target = s.unit_at(P2, 1).id;
        s.activate(ID, at(&target));
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5691005_armor_6_is_printed_since_issue_9686() {
            let s = omura_radiant_on(json!({}));
            assert_eq!(s.stats(ID).armor, 6);
            assert_eq!(omura_on(json!({})).stats(ID).armor, 3, "the base face's");
        }
    }
}
