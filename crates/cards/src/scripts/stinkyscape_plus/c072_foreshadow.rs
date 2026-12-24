//! SPEC §8.12 S+ #72 Foreshadow (R1420, R3535000, R5382015, R53, R3543002, R5888009, R783005).
//! Tribute 3 is `tribute` (R101); each of its owner's Floats lowers it 1 in hand, never below 0
//! (`float_lowers_tribute`, R1841003, R5382006). An enemy summon is answered at once (R3550000) by one
//! trigger's two effects: a forced attack on the arrival (spending its exertion, R7167000), then the declared
//! `mana` less next turn, each doing what it can, so an unattackable summon still costs the mana (R3555003).
//! Both faces share the script. Replays through v0.7.0 use `script_before_5382`,
//! and those before #9131 `script_before_9131`, both Tribute 5 (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-072";

const TRIBUTE: i32 = 3;
const TRIBUTE_BEFORE_9131: i32 = 5;

/// One face; `floats` adds the Float trigger (R1841003).
fn foreshadow(floats: bool, tribute: i32) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(tribute),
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
    // The Radiant face may declare attacks; both faces answer summons alike.
    CardScripts {
        base: foreshadow(true, TRIBUTE),
        radiant: foreshadow(true, TRIBUTE),
    }
}

/// R767000: before #9131.
pub fn script_before_9131() -> CardScripts {
    CardScripts {
        base: foreshadow(true, TRIBUTE_BEFORE_9131),
        radiant: foreshadow(true, TRIBUTE_BEFORE_9131),
    }
}

/// R767000: replays through v0.7.0, whose Tribute no Float lowered.
pub fn script_before_5382() -> CardScripts {
    CardScripts {
        base: foreshadow(false, TRIBUTE_BEFORE_9131),
        radiant: foreshadow(false, TRIBUTE_BEFORE_9131),
    }
}

// S+ #72 Foreshadow — SPEC §8.12 row S+ 72 (R53, R101, R3543002, R3550000, R3555003).
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::play_choices::tribute_cost_of;
    use crate::testing::*;

    const FODDER: &str = "stand-in (0) 1/1";
    const VICTIM: &str = "stand-in (0) 1/1";
    const EVASIVE: &str = "stand-in (0) 1/1 Evasive";
    const WALL: &str = "stand-in (0) 1/30";

    /// Foreshadow standing for p1, p2 holding units to summon.
    fn standing(radiant: bool, seed: &str, hand: Value) -> Scenario {
        weapon_board(
            seed,
            json!({ "field": [card_spec(ID, radiant)] }),
            json!({ "hand": hand }),
        )
    }

    /// Foreshadow in p1's hand with `fodder` units to pay its Tribute.
    fn holding(radiant: bool, seed: &str, fodder: usize) -> Scenario {
        weapon_board(
            seed,
            json!({
                "hand": [card_spec(ID, radiant)],
                "field": vec![FODDER; fodder],
                "mana": 10,
            }),
            json!({ "field": [WALL] }),
        )
    }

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

    fn play(s: &mut Scenario) {
        let tributes: Vec<String> = (1..=TRIBUTE).map(|lane| s.unit_at(P1, lane).id).collect();
        let tributes: Vec<&str> = tributes.iter().map(String::as_str).collect();
        s.play(ID, json!({ "zone": 1, "tributes": tributes }));
    }

    /// R5382006: each of p1's Floats lowers its Tribute 1 in hand (R1841003).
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

    #[test]
    fn r767000_the_kept_script_lowers_no_tribute() {
        let kept = script_before_5382();
        assert!(kept.base.hand_triggers.is_empty() && kept.radiant.hand_triggers.is_empty());
    }

    #[test]
    fn r101_tribute_3() {
        for radiant in [false, true] {
            let mut s = holding(radiant, &format!("s72-tribute-{radiant}"), TRIBUTE as usize);
            assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE, "radiant {radiant}");
            s.expect_refused(|s| s.play(ID, json!({ "zone": 1 })));
            play(&mut s);
            assert_eq!(s.unit_at(P1, 1).def_id, ID, "radiant {radiant}");
        }
    }

    #[test]
    fn r7167000_r3550000_it_attacks_an_enemy_unit_as_it_is_played() {
        for radiant in [false, true] {
            let mut s = standing(radiant, &format!("s72-ambush-{radiant}"), json!([VICTIM]));
            let hunter = s.unit_at(P1, 1).id;
            s.end_turn();
            let victim = s.hand(P2).iter().find(|card| card.def_id == VICTIM).unwrap().id.clone();
            s.play(victim.as_str(), json!({ "zone": 1 }));
            assert_eq!(forced_attackers(s.events()), vec![hunter.clone()], "radiant {radiant}");
            s.expect_in_zone(victim.as_str(), "graveyard");
            // The forced attack spends its exertion on the opponent's turn (R7167000), though the base face Can't attack.
            assert!(s.card(hunter.as_str()).exertion.attacked, "radiant {radiant}");
            // Its controller's turn start resets it as ever.
            s.end_turn();
            assert_eq!(s.card(hunter.as_str()).exertion, Exertion::default(), "radiant {radiant}");
        }
    }

    #[test]
    fn r3550000_the_forced_attack_names_only_the_arrival() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = weapon_board(
                &format!("s72-only-{radiant}"),
                json!({ "field": [card_spec(ID, radiant)] }),
                json!({ "field": [WALL], "hand": [VICTIM] }),
            );
            let hunter = s.unit_at(P1, 1).id;
            let bystander = s.unit_at(P2, 1).id;
            s.end_turn();
            let victim = s.hand(P2).iter().find(|card| card.def_id == VICTIM).unwrap().id.clone();
            s.play(victim.as_str(), json!({ "zone": 2 }));
            let forced: Vec<(String, String)> = collect_events!(
                s.events(),
                GameEvent::AttackDeclared { attacker_id, target_id, forced: true, .. } =>
                    (attacker_id.clone(), target_id.clone())
            );
            assert_eq!(forced, vec![(hunter.clone(), victim.clone())], "radiant {radiant}");
            s.expect_stats(bystander.as_str(), json!({ "health": 30 }));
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
        s.expect_stats(hunter.as_str(), json!({ "health": 10 }));
    }

    /// #5888: 30/30 and 60/60, Ranged, no longer Indestructible.
    #[test]
    fn it_is_ranged_and_no_longer_indestructible() {
        let def = crate::card_def(ID);
        for (face, stats) in [(&def.base, 10), (&def.radiant, 20)] {
            assert_eq!((face.attack, face.health), (Some(stats), Some(stats)));
            assert!(face.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Ranged));
            assert!(!face.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Indestructible));
        }
    }

    #[test]
    fn its_mana_loss_tunes_down() {
        let params = crate::card_def(ID).params.clone().unwrap_or_default();
        let mana = params
            .iter()
            .find(|param| param.key == "mana")
            .expect("a declared mana");
        assert_eq!(mana.better, jackioh_engine::ParamBetter::Down);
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
                json!({ "field": [card_spec(ID, true)] }),
                json!({ "field": ["stand-in (0) 1/90"] }),
            );
            s.end_turn();
            s.end_turn();
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            // 20 past no armor, and Ranged takes no strike back.
            assert_eq!(s.stats(wall.as_str()).health, 90 - 20);
            s.expect_stats(ID, json!({ "health": 20 }));
        }
    }
}
