//! SPEC §8.19 VG+ #5 Mr. Vamos (R9663032, R1, R21, R33, R347).
//! Cry: #6 Vamos Machine of this face set in its controller's leftmost open backrow zone (R1, R33). When a Vamos
//! Machine its controller controls is destroyed on the field, by either player and on either face, it gains every
//! combat keyword it lacks until the end of its controller's next turn (`grant_combat_keywords_next_turn`). The
//! Machine's own reveal spends it and destroys nothing (R9663032).

use jackioh_engine::prelude::*;

use super::c006_vamos_machine::ID as MACHINE;

pub const ID: &str = "vaingloriousplus-005";

fn machine_lost(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    matches!(
        event,
        GameEvent::Destroyed { def_id, controller, .. }
            if identity_of(def_id) == MACHINE && *controller == ctx.controller
    )
}

fn mr_vamos(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![summon(json_as(json!({ "defId": MACHINE, "radiant": radiant })))]
        })),
        triggers: vec![
            TriggerDef::new("vamos-machine-destroyed", &[GameEventType::Destroyed], |_ctx, _event| {
                vec![grant_combat_keywords_next_turn(GrantCombatKeywordsArgs {
                    target: TargetSpec::SelfCard,
                })]
            })
            .with_when(machine_lost),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: mr_vamos(false),
        radiant: mr_vamos(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, MACHINE};
    use crate::testing::*;
    use jackioh_engine::effects::random_pool_keywords;

    const KILLER: &str = "stand-in (1) 14/14";
    /// Core #36: destroys a backrow card.
    const JAMMED: &str = "core-036";

    fn kinds(s: &Scenario) -> Vec<KeywordKind> {
        s.stats(ID).keywords.iter().map(Keyword::kind).collect()
    }

    fn pool() -> Vec<KeywordKind> {
        random_pool_keywords().iter().map(Keyword::kind).collect()
    }

    fn holds_every_one(s: &Scenario) -> bool {
        let held = kinds(s);
        pool().iter().all(|kind| held.contains(kind))
    }

    fn holds_none(s: &Scenario) -> bool {
        let held = kinds(s);
        !pool().iter().any(|kind| held.contains(kind))
    }

    /// p1's Vamos and Machine; `active` to move.
    fn board(radiant: bool, active: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": "vgp-005",
            "active": active,
            "p1": {
                "field": [{ "def": ID, "lane": 1, "radiant": radiant }],
                "backrow": [{ "def": MACHINE, "lane": 1 }],
                "hand": [FILLER, JAMMED],
                "mana": 10,
                "library": filler(8),
            },
            "p2": {
                "field": [{ "def": KILLER, "lane": 5 }],
                "backrow": [{ "def": MACHINE, "lane": 1 }],
                "hand": [FILLER, JAMMED],
                "mana": 10,
                "library": filler(8),
            },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    /// The player to move jams `of`'s Machine.
    fn destroy_machine(s: &mut Scenario, of: PlayerId) {
        let machine = s.backrow(of, 1).expect("the Machine");
        s.play(JAMMED, json!({ "targets": pick::instance(&machine) }));
        assert!(s.backrow(of, 1).is_none());
    }

    #[test]
    fn its_cry_sets_a_vamos_machine_of_its_face() {
        for radiant in [false, true] {
            let mut s = weapon_board(
                "vgp-005-cry",
                json!({ "hand": [card_spec(ID, radiant), FILLER], "mana": 10 }),
                json!({}),
            );
            s.play(ID, json!({ "zone": 1 }));
            let machine = s.backrow(P1, 1).expect("the Machine");
            assert_eq!((machine.def_id.as_str(), machine.radiant), (MACHINE, radiant));
            assert!(jackioh_engine::preview::is_face_down(s.state(), &machine));
        }
    }

    #[test]
    fn with_a_full_backrow_its_cry_sets_none() {
        let backrow: Vec<Value> = (1..=BACKROW_ZONES).map(|lane| json!({ "def": MANA_WELL, "lane": lane })).collect();
        let mut s = weapon_board(
            "vgp-005-full",
            json!({ "hand": [ID, FILLER], "mana": 10, "backrow": backrow }),
            json!({}),
        );
        s.play(ID, json!({ "zone": 1 }));
        assert!((1..=BACKROW_ZONES).all(|lane| s.backrow(P1, lane).is_some_and(|card| card.def_id == MANA_WELL)));
    }

    #[test]
    fn r9663032_destroyed_on_the_enemys_turn_it_lasts_to_the_end_of_its_next() {
        for radiant in [false, true] {
            let mut s = board(radiant, "p2");
            assert!(holds_none(&s));
            destroy_machine(&mut s, P1);
            assert!(holds_every_one(&s));
            s.end_turn();
            assert_eq!(s.state().active, P1);
            assert!(holds_every_one(&s), "through its controller's next turn");
            s.end_turn();
            assert!(holds_none(&s), "over at that turn's end");
        }
    }

    #[test]
    fn r9663032_destroyed_on_its_controllers_turn_it_outlasts_the_enemys() {
        let mut s = board(false, "p1");
        destroy_machine(&mut s, P1);
        assert!(holds_every_one(&s));
        s.end_turn();
        assert!(holds_every_one(&s));
        s.end_turn();
        assert!(holds_every_one(&s), "its next turn");
        s.end_turn();
        assert!(holds_none(&s));
    }

    #[test]
    fn the_enemys_vamos_machine_destroyed_gives_nothing() {
        let mut s = board(false, "p1");
        destroy_machine(&mut s, P2);
        assert!(holds_none(&s));
    }

    #[test]
    fn r9663032_the_machines_own_reveal_is_no_destruction() {
        let mut s = board(false, "p2");
        let killer = s.unit_at(P2, 5);
        s.attack(&killer, ID);
        assert!(s.backrow(P1, 1).is_none(), "the Machine revealed");
        s.expect_in_zone(ID, "hand");
        assert_eq!(s.last_events_of("destroyed").len(), 0);
    }
}
