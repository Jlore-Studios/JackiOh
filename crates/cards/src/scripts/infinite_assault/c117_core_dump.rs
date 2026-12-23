//! SPEC §8.13 IA #117 Core Dump (R4577000, R8817000).
//! IA #111's trigger shape on a Field Trap: answers its controller's Unit deaths (`is_unit_death`,
//! R4423000), shuffling a fresh copy on the face it died with (R4577002) up to the library cap (R80,
//! R316). A Field Trap stays and fires again, so every death shuffles another copy (R2657001).

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-117";

fn core_dump(face_radiant: bool) -> Script {
    Script {
        triggers: vec![TriggerDef::new(
            "core-dump",
            &[GameEventType::Destroyed],
            move |_ctx, event| {
                let Some(copy) = DeadCopy::of_event(event) else {
                    return vec![];
                };
                vec![shuffle_into(copy.or_radiant(face_radiant).shuffle_into_args())]
            },
        )
        .with_when(|ctx, event| {
            matches!(event, GameEvent::Destroyed { controller, .. } if *controller == ctx.controller)
                && is_unit_death(ctx.state, event)
        })],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: core_dump(false),
        radiant: core_dump(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const FODDER: &str = "stand-in (1) 2/2";
    const FILLER: &str = "stand-in (0) Spell";

    /// The Dump set face-down behind p1's two Fodder; p1 kills both.
    fn dumped(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [HIT_JOB, HIT_JOB],
                "field": [FODDER, FODDER],
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": false, "lane": 1 }],
                "library": crate::filler(4),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        let first = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&first)));
        let second = s.unit_at(P1, 2);
        s.play(HIT_JOB, pick::targets(pick::instance(&second)));
        s
    }

    fn dumped_copies(s: &Scenario) -> Vec<CardInstance> {
        s.pile(P1, "library")
            .into_iter()
            .filter(|card| card.def_id == FODDER)
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn every_death_shuffles_a_copy_on_the_face_it_died_with() {
            let s = dumped(false);
            let copies = dumped_copies(&s);
            assert_eq!(copies.len(), 2, "a Field Trap fires on every death");
            for copy in nonempty(copies, "the copies") {
                assert!(!copy.radiant);
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn every_death_shuffles_a_radiant_copy() {
            let s = dumped(true);
            let copies = dumped_copies(&s);
            assert_eq!(copies.len(), 2, "a Field Trap fires on every death");
            for copy in nonempty(copies, "the copies") {
                assert!(copy.radiant);
            }
        }
    }

    #[test]
    fn r8817000_a_dead_x_x_token_s_copy_keeps_its_x_x() {
        let mut s = scenario(json!({
            "p1": {
                "hand": [HIT_JOB, FILLER],
                "field": [x_x(BREAD, 6)],
                "backrow": [{ "def": ID, "faceUp": false, "lane": 1 }],
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        let dead = s.unit_at(P1, 1).id;
        s.play(HIT_JOB, pick::targets(pick::id(&dead)));
        let library = s.pile(P1, "library");
        assert_eq!(library.len(), 1, "only the copy, so it is the next draw");
        assert_eq!(library[0].stats_override, Some(AttackHealth { attack: 6, health: 6 }));
        s.end_turn();
        s.end_turn();
        s.play(BREAD, json!({ "zone": 1 }));
        let copy = s.unit_at(P1, 1);
        assert_eq!(copy.id, library[0].id, "drawn and played");
        let view = s.stats(&copy);
        assert_eq!((view.attack, view.max_health), (6, 6));
    }
}
