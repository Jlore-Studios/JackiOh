//! SPEC §8.14 FvH #142 Plagiarized: Core Dump (R2195003, R4577000, R4423000, R4577002, R80, R316, R2657001,
//! R5235001, R386, R8817000).
//! A copy of IA #117 (§8.13) as of the set's founding (FV4), not a re-export. Change: it costs (1), from (2).
//! IA #111's trigger shape on a Field Trap: it answers its controller's Unit deaths (`is_unit_death`, R4423000)
//! and shuffles a fresh copy of the card that died on its face (R4577002) into its deck, up to the library cap
//! (R80, R316). A Field Trap fires again, so every death shuffles another copy (R2657001); Radiant always
//! shuffles a Radiant copy. Since #8566 the copy is Buffed once (`buffs`) where it lies (R8566002), on
//! both faces; `script_before_balance_vg_ii` keeps it unbuffed (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-142";

/// "Buff it": the copy's Buffs.
const BUFFS: i32 = 1;

fn core_dump(face_radiant: bool, buffs: i32) -> Script {
    Script {
        triggers: vec![TriggerDef::new(
            "core-dump",
            &[GameEventType::Destroyed],
            move |_ctx, event| {
                let Some(copy) = DeadCopy::of_event(event) else {
                    return vec![];
                };
                let face = copy.token_face.unwrap_or_default();
                vec![shuffle_into(ShuffleIntoArgs {
                    def_id: copy.def_id,
                    count: 1,
                    player: Some(PlayerSpec::SelfSide),
                    radiant: Some(face_radiant || copy.radiant),
                    stats_override: face.stats_override,
                    armor_override: face.armor_override,
                    buffs: (buffs > 0).then_some(buffs),
                    ..ShuffleIntoArgs::default()
                })]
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
        base: core_dump(false, BUFFS),
        radiant: core_dump(true, BUFFS),
    }
}

/// R767000: through #8566 the copy was not Buffed.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: core_dump(false, 0),
        radiant: core_dump(true, 0),
    }
}

// FvH #142 — SPEC §8.14 row 142; IA #117's tests (SPEC §8.13 row 117), on this card.
#[cfg(test)]
mod tests {
    use super::{ID, script_before_balance_vg_ii};
    use crate::testing::*;

    const FODDER: &str = "stand-in (1) 2/2";
    const FILLER: &str = "stand-in (0) Spell";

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

    #[test]
    fn r8566002_each_copy_is_buffed_once() {
        for radiant in [false, true] {
            let s = dumped(radiant);
            let copies = nonempty(dumped_copies(&s), "the copies");
            let upgraded: Vec<String> = s
                .events()
                .iter()
                .filter_map(|event| match event {
                    GameEvent::Upgraded { instance_id, .. } => Some(instance_id.clone()),
                    _ => None,
                })
                .collect();
            for copy in &copies {
                assert_eq!(
                    upgraded.iter().filter(|id| **id == copy.id).count(),
                    1,
                    "radiant {radiant}: Buffed once"
                );
            }
        }
    }

    #[test]
    fn r767000_kept_before_balance_vg_ii_the_copies_are_not_buffed() {
        crate::under_kept(ID, script_before_balance_vg_ii(), || {
            let s = dumped(false);
            nonempty(dumped_copies(&s), "the copies");
            assert_eq!(s.count(GameEventType::Upgraded), 0);
        });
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
        // Its Buff (R8566002) may raise either number.
        assert!(view.attack >= 6 && view.max_health >= 6, "{view:?}");
    }
}
