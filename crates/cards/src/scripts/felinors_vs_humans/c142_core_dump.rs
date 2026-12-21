//! SPEC §8.14 FvH #142 Plagiarized: Core Dump (R2195003, R4577000, R4423000, R4577002, R80, R316, R2657001,
//! R5235001).
//! A copy of IA #117 (§8.13) as of the set's founding (FV4), not a re-export. Change: it costs (1), from (2).
//! IA #111's trigger shape on a Field Trap: it answers its controller's Unit deaths (`is_unit_death`, R4423000)
//! and shuffles a fresh copy of the card that died on its face (R4577002) into its deck, up to the library cap
//! (R80, R316). A Field Trap fires again, so every death shuffles another copy (R2657001); Radiant always
//! shuffles a Radiant copy. Since issue #8566 the copy is Buffed once (`buffs`) where it lies (R8566002), on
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
                let buffs = (buffs > 0).then_some(buffs);
                let GameEvent::Destroyed {
                    def_id, radiant, ..
                } = event
                else {
                    return vec![];
                };
                vec![shuffle_into(json_as(json!({
                    "defId": def_id.clone(),
                    "count": 1,
                    "player": "self",
                    "radiant": face_radiant || *radiant == Some(true),
                    "buffs": buffs,
                })))]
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

/// R767000: through issue #8566 the copy was not Buffed.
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

    /// R8566002: each copy shuffled in is Buffed once (an `upgraded`, R386), on either face.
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
}
