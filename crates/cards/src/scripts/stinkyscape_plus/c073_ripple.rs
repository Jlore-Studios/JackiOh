//! SPEC §8.12 S+ #73 Ripple (R1420, R3535000, R5382015, R767000, R5482008, R783005).
//! An enemy summon is answered at once (R3550000) with a forced attack on the arrival: its exertion spent
//! though one already spent does not stop it (R7167000), Can't attack ignored, no window (R53). No mana is lost; that rider is Foreshadow's alone.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-073";

fn ripple() -> Script {
    Script {
        triggers: vec![
            TriggerDef::new(
                "ripple",
                &[GameEventType::Summoned, GameEventType::CardResolved],
                |ctx, event| {
                    let Some(target) = enemy_unit_arrival(ctx.state, ctx.controller, event) else {
                        return Vec::new();
                    };
                    vec![forced_attack(json_as(json!({
                        "attacker": { "of": "self" },
                        "target": { "of": "instance", "instanceId": target },
                    })))]
                },
            )
            .with_when(|ctx, event| enemy_unit_arrival(ctx.state, ctx.controller, event).is_some()),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: ripple(),
        radiant: ripple(),
    }
}

// S+ #73 Ripple — SPEC §8.12 row S+ 73 (R53, R3550000).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const VICTIM: &str = "stand-in (0) 1/1";
    const WALL: &str = "stand-in (0) 1/30";

    fn standing(radiant: bool, seed: &str, hand: Value) -> Scenario {
        weapon_board(
            seed,
            json!({ "field": [{ "def": ID, "radiant": radiant }] }),
            json!({ "hand": hand }),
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

    #[test]
    fn r7167000_r3550000_it_attacks_an_enemy_summon() {
        for radiant in [false, true] {
            let mut s = standing(radiant, &format!("s73-ambush-{radiant}"), json!([VICTIM]));
            let hunter = s.unit_at(P1, 1).id;
            s.end_turn();
            let victim = s.hand(P2).iter().find(|card| card.def_id == VICTIM).unwrap().id.clone();
            s.play(victim.as_str(), json!({ "zone": 1 }));
            assert_eq!(forced_attackers(s.events()), vec![hunter.clone()], "radiant {radiant}");
            s.expect_in_zone(victim.as_str(), "graveyard");
            // The forced attack spends its exertion on the opponent's turn (R7167000).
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
                &format!("s73-only-{radiant}"),
                json!({ "field": [{ "def": ID, "radiant": radiant }] }),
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
    fn r783005_an_enemy_unit_set_face_down_by_its_cloaked_is_not_attacked() {
        let mut s = weapon_board(
            "s73-cloaked",
            json!({ "field": [{ "def": ID }] }),
            json!({ "hand": [crate::CLOAKED_UNIT], "mana": 10 }),
        );
        s.end_turn();
        let set = crate::set_cloaked(&mut s, P2, crate::CLOAKED_UNIT, 1);
        assert!(forced_attackers(s.events()).is_empty());
        s.expect_in_zone(set.as_str(), "field");
    }

    #[test]
    fn r3550000_its_own_summons_are_not_attacked() {
        let mut s = weapon_board(
            "s73-own",
            json!({ "field": [{ "def": ID }], "hand": [VICTIM] }),
            json!({}),
        );
        let mine = s.hand(P1).iter().find(|card| card.def_id == VICTIM).unwrap().id.clone();
        s.play(mine.as_str(), json!({ "zone": 2 }));
        assert!(forced_attackers(s.events()).is_empty());
    }

    #[test]
    fn no_mana_is_lost() {
        let mut s = standing(false, "s73-mana", json!([VICTIM]));
        s.end_turn();
        let victim = s.hand(P2).iter().find(|card| card.def_id == VICTIM).unwrap().id.clone();
        s.play(victim.as_str(), json!({ "zone": 1 }));
        assert_eq!(forced_attackers(s.events()).len(), 1);
        assert_eq!(s.state().players[P1].mana.next_turn_mod, 0);
    }

    mod base {
        use super::*;

        /// R5382015: the base face may declare an attack too.
        #[test]
        fn r5382015_it_may_declare_an_attack() {
            let mut s = weapon_board(
                "s73-cant",
                json!({ "field": [{ "def": ID }] }),
                json!({ "field": [WALL] }),
            );
            s.end_turn();
            s.end_turn();
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            assert_eq!(s.stats(wall.as_str()).health, 30 - 4);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn it_may_declare_an_attack() {
            let mut s = weapon_board(
                "s73-may",
                json!({ "field": [{ "def": ID, "radiant": true }] }),
                json!({ "field": [WALL] }),
            );
            s.end_turn();
            s.end_turn();
            let wall = s.unit_at(P2, 1).id;
            s.attack(ID, wall.as_str());
            // 8 past no armor, and Ranged takes no strike back.
            assert_eq!(s.stats(wall.as_str()).health, 30 - 8);
            s.expect_stats(ID, json!({ "health": 32 }));
        }
    }
}
