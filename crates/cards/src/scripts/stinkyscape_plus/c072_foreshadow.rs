//! SPEC §8.12 S+ #72 Foreshadow, a card of the Stinkyscape+ set (R1420, R3535000). Built by S08 (#3555).
//!   Base:    "Tribute 5, Flexible, Indestructible, Immutable, Immune to Spells, Can't attack, Ranged. Float
//!            reduces Tribute requirement by 1. When an enemy Unit is summoned, attack it and Overload ({mana})."
//!   Radiant: the same without Can't attack, 40/40.
//!
//! Tribute 5 is the script's `tribute` (R101), and since issue #5382 each of its owner's Floats lowers it 1
//! while it waits in hand, never below 0 (`float_lowers_tribute`, R1841003, R5382006); every other keyword is
//! catalog data, and issue #5382 took its Can't Defend. An enemy summon is answered at once (R3550000) with one
//! trigger's two effects: a forced attack on the arrival, then 1 less mana next turn — each doing what it
//! can, so a summon that can't be attacked still costs the mana (R3555003). Both faces share the script; the
//! Radiant face drops Can't attack in the catalog. Through v0.7.0 no Float lowered its Tribute
//! (`script_before_5382`, R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-072";

/// "Tribute 5" (R101).
const TRIBUTE: i32 = 5;

/// One face; `floats` adds "Float reduces Tribute requirement by 1" (R1841003), since issue #5382.
fn foreshadow(floats: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE),
            ..StaticFlags::default()
        }),
        // R1841003, R5382006: each of its owner's Floats lowers its Tribute 1 while it waits in hand.
        hand_triggers: if floats {
            vec![float_lowers_tribute("stinkyscapeplus-072-float-hand")]
        } else {
            vec![]
        },
        triggers: vec![
            TriggerDef::new(
                "foreshadow",
                &[GameEventType::Summoned, GameEventType::CardResolved],
                |ctx, event| {
                    let Some(target) = enemy_unit_arrival(ctx.state, ctx.controller, event) else {
                        return Vec::new();
                    };
                    vec![
                        forced_attack(json_as(json!({
                            "attacker": { "of": "self" },
                            "target": { "of": "instance", "instanceId": target },
                        }))),
                        next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "mana") }))),
                    ]
                },
            )
            .with_when(|ctx, event| enemy_unit_arrival(ctx.state, ctx.controller, event).is_some()),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // The Radiant face may declare attacks; both faces answer summons the same way.
    CardScripts {
        base: foreshadow(true),
        radiant: foreshadow(true),
    }
}

/// R767000: the scripts through v0.7.0, whose Tribute no Float lowered (issue #5382). `KEPT_SCRIPTS` folds
/// those replays under it.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: foreshadow(false),
        radiant: foreshadow(false),
    }
}

// S+ #72 Foreshadow — SPEC §8.12 row S+ 72 (R53, R101, R3543002, R3550000, R3555003).
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::play_choices::tribute_cost_of;
    use jackioh_engine::testkit::*;

    use crate::weapon_board;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const FODDER: &str = "stand-in (0) 1/1";
    const VICTIM: &str = "stand-in (0) 1/1";
    const EVASIVE: &str = "stand-in (0) 1/1 Evasive";
    const WALL: &str = "stand-in (0) 1/30";

    /// Foreshadow standing for p1, p2 holding units to summon.
    fn standing(radiant: bool, seed: &str, hand: Value) -> Scenario {
        weapon_board(
            seed,
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            json!({ "hand": hand }),
        )
    }

    /// Foreshadow in p1's hand with `fodder` units to pay its Tribute.
    fn holding(radiant: bool, seed: &str, fodder: usize) -> Scenario {
        weapon_board(
            seed,
            json!({
                "hand": [{ "def": ID, "radiant": radiant }],
                "field": vec![FODDER; fodder],
                "mana": 10,
            }),
            json!({ "field": [WALL] }),
        )
    }

    /// The attackers of the forced attacks among the events, in order.
    fn forced_attackers(events: &[GameEvent]) -> Vec<String> {
        events
            .iter()
            .filter_map(|event| match event {
                GameEvent::AttackDeclared {
                    attacker_id,
                    forced: true,
                    ..
                } => Some(attacker_id.clone()),
                _ => None,
            })
            .collect()
    }

    /// Plays Foreshadow into lane 1, paying the units in lanes 1..=5.
    fn play(s: &mut Scenario) {
        let tributes: Vec<String> = (1..=5).map(|lane| s.unit_at(P1, lane).id).collect();
        let tributes: Vec<&str> = tributes.iter().map(String::as_str).collect();
        s.play(ID, json!({ "zone": 1, "tributes": tributes }));
    }

    /// R5382006: since issue #5382 each of p1's Floats lowers its Tribute 1 while it waits in hand, as R1841003
    /// reads "Float reduces Tribute requirement by 1".
    #[test]
    fn r5382006_each_float_lowers_its_tribute_in_hand() {
        let mut s = weapon_board("s072-float", json!({ "hand": [ID], "library": crate::filler(8) }), json!({}));
        let tribute = |s: &Scenario| tribute_cost_of(s.state(), s.card(ID));
        assert_eq!(tribute(&s), TRIBUTE);
        s.end_turn();
        assert_eq!(tribute(&s), TRIBUTE - 1, "p1's turn ended with mana unspent");
        s.end_turn().end_turn();
        assert_eq!(tribute(&s), TRIBUTE - 2);
    }

    /// R767000: the script kept for v0.7.0 and before has no Float trigger.
    #[test]
    fn r767000_the_kept_script_lowers_no_tribute() {
        let kept = script_before_5382();
        assert!(kept.base.hand_triggers.is_empty() && kept.radiant.hand_triggers.is_empty());
    }

    #[test]
    fn r101_tribute_5() {
        for radiant in [false, true] {
            let mut s = holding(radiant, &format!("s72-tribute-{radiant}"), TRIBUTE as usize);
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE, "radiant {radiant}");
            s.expect_refused(|s| s.play(ID, json!({ "zone": 1 })));
            play(&mut s);
            assert_eq!(s.unit_at(P1, 1).def_id, ID, "radiant {radiant}");
        }
    }

    #[test]
    fn r3550000_it_attacks_an_enemy_unit_as_it_is_played() {
        for radiant in [false, true] {
            let mut s = standing(radiant, &format!("s72-ambush-{radiant}"), json!([VICTIM]));
            let hunter = s.unit_at(P1, 1).id;
            s.end_turn();
            let victim = s.hand(P2).iter().find(|card| card.def_id == VICTIM).unwrap().id.clone();
            s.play(victim.as_str(), json!({ "zone": 1 }));
            assert_eq!(forced_attackers(s.events()), vec![hunter.clone()], "radiant {radiant}");
            s.expect_in_zone(victim.as_str(), "graveyard");
            // A forced attack exerts nothing (R53), though the base face Can't attack.
            let exertion = &s.card(hunter.as_str()).exertion;
            assert!(!exertion.attacked && exertion.attacks.unwrap_or(0) == 0, "radiant {radiant}");
        }
    }

    #[test]
    fn r783005_an_enemy_unit_set_face_down_by_its_cloaked_is_not_attacked_and_costs_no_mana() {
        let mut s = weapon_board(
            "s72-cloaked",
            json!({ "field": [{ "def": ID }] }),
            json!({ "hand": [crate::CLOAKED_UNIT], "mana": 10 }),
        );
        s.end_turn();
        let set = crate::set_cloaked(&mut s, P2, crate::CLOAKED_UNIT, 1);
        assert!(forced_attackers(s.events()).is_empty());
        s.expect_in_zone(set.as_str(), "field");
        assert_eq!(s.state().players[P1].mana.next_turn_mod, 0);
    }

    #[test]
    fn r3550000_its_own_summons_are_not_attacked() {
        let mut s = weapon_board(
            "s72-own",
            json!({ "field": [{ "def": ID }], "hand": [VICTIM] }),
            json!({}),
        );
        let mine = s.hand(P1).iter().find(|card| card.def_id == VICTIM).unwrap().id.clone();
        s.play(mine.as_str(), json!({ "zone": 2 }));
        assert!(forced_attackers(s.events()).is_empty());
    }

    #[test]
    fn r3555003_each_enemy_summon_queues_1_less_mana_next_turn() {
        let mut s = standing(false, "s72-mana", json!([VICTIM, VICTIM]));
        s.end_turn();
        for zone in [1, 2] {
            let victim = s.hand(P2).iter().find(|card| card.def_id == VICTIM).unwrap().id.clone();
            s.play(victim.as_str(), json!({ "zone": zone }));
        }
        assert_eq!(s.state().players[P1].mana.next_turn_mod, -2);
    }

    #[test]
    fn r3555003_an_evasive_summon_is_not_attacked_and_still_costs_the_mana() {
        let mut s = standing(false, "s72-evasive", json!([EVASIVE]));
        let hunter = s.unit_at(P1, 1).id;
        s.end_turn();
        let victim = s.hand(P2).iter().find(|card| card.def_id == EVASIVE).unwrap().id.clone();
        s.play(victim.as_str(), json!({ "zone": 1 }));
        // Evasive bars every attack (R3543002): no combat, but the mana is still lost.
        assert!(forced_attackers(s.events()).is_empty());
        s.expect_in_zone(victim.as_str(), "field");
        assert_eq!(s.state().players[P1].mana.next_turn_mod, -1);
        s.expect_stats(hunter.as_str(), json!({ "health": 20 }));
    }

    mod base {
        use super::*;

        #[test]
        fn cant_declare_an_attack() {
            let mut s = weapon_board(
                "s72-cant",
                json!({ "field": [{ "def": ID }] }),
                json!({ "field": [WALL] }),
            );
            let wall = s.unit_at(P2, 1).id;
            s.expect_refused(|s| s.attack(ID, wall.as_str()));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn it_may_declare_an_attack() {
            let mut s = weapon_board(
                "s72-may",
                json!({ "field": [{ "def": ID, "radiant": true }] }),
                json!({ "field": ["stand-in (0) 1/60"] }),
            );
            // A setup unit attacks once its sickness wears off.
            s.end_turn();
            s.end_turn();
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            // 40 past no armor, and Ranged takes no strike back.
            assert_eq!(s.stats(wall.as_str()).health, 60 - 40);
            s.expect_stats(ID, json!({ "health": 40 }));
        }
    }
}
