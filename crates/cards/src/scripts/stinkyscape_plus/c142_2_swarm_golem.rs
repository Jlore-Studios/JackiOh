//! SPEC §8.12 S+ #142.2 Swarm Golem (R1420, R3535000, R2285001, R5382000, R767000, R7619000).
//! `after_attack` (R1849001), once the combat's state check has run, declared or forced: `summon_copy`
//! (R57, R64's zone, no Cry, R1), the propagation of S #92 The Propagation's Hornet without its Flying.
//! The copy has Rush (catalog data), so it may attack a Unit that turn and copy again; one that died
//! attacking copies nothing (R2285001); a full row summons none. `script_before_7619` keeps the summon of
//! an Evolved Swarm card (R3570001, R3570006).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-142-2";

pub fn script() -> CardScripts {
    let base = Script {
        after_attack: Some(hook(|_ctx| {
            vec![summon_copy(json_as(json!({ "of": { "of": "self" } })))]
        })),
        ..Script::default()
    };
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::prelude::*;


    /// R3570006: the permanents a Golem's pool takes, as every random summon's does (R64's rows).
    const PERMANENTS: [&str; 4] = ["Unit", "Field Spell", "Trap", "Field Trap"];

    fn golem(radiant: bool) -> Script {
        Script {
            after_attack: Some(hook(move |_ctx| {
                vec![summon_random_with(json_as(json!({
                    "query": { "set": CATALOG_SETS, "tags": [Tag::Swarm], "type": PERMANENTS },
                    "radiant": radiant,
                    "entersEvolved": true,
                })))]
            })),
            ..Script::default()
        }
    }

    pub fn script() -> CardScripts {
        CardScripts {
            base: golem(false),
            radiant: golem(true),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    /// A defender that survives the Golem's hit and barely scratches it back, and one that kills it.
    const WALL: &str = "stand-in (1) 1/99";
    const KILLER: &str = "stand-in (1) 99/99";

    fn board(radiant: bool, defender: &str, others: usize) -> Scenario {
        let mut field = vec![json!(card_spec(ID, radiant))];
        field.extend((0..others).map(|_| json!(VANILLA)));
        crate::scenario(json!({
            "p1": { "hand": [FILLER], "field": field, "library": crate::filler(4) },
            "p2": { "hand": [FILLER], "field": [defender], "library": crate::filler(4) },
        }))
    }

    fn copies(s: &Scenario) -> Vec<CardInstance> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned {
                    instance_id, def_id, ..
                } if def_id == ID => Some(s.card(instance_id).clone()),
                _ => None,
            })
            .collect()
    }

    fn swing(s: &mut Scenario) {
        let golem = s.unit_at(P1, 1);
        let target = s.unit_at(P2, 1);
        s.attack(&golem, &target);
    }

    #[test]
    fn its_faces_are_4_4_and_8_8_with_rush() {
        for (radiant, stats) in [
            (false, json!({ "attack": 4, "health": 4 })),
            (true, json!({ "attack": 8, "health": 8 })),
        ] {
            let mut s = board(radiant, WALL, 0);
            s.expect_stats(ID, stats);
            assert!(has_keyword(&s.stats(ID).keywords, KeywordKind::Rush));
        }
    }

    #[test]
    fn after_it_attacks_it_summons_a_copy_of_itself_without_flying() {
        for radiant in [false, true] {
            let mut s = board(radiant, WALL, 0);
            swing(&mut s);
            let made = copies(&s);
            assert_eq!(made.len(), 1, "radiant {radiant}: one copy per attack");
            assert_eq!(made[0].radiant, radiant, "on this one's face");
            assert_eq!(s.unit_at(P1, 2).id, made[0].id, "R64: the leftmost open zone");
            assert!(has_keyword(&s.stats(&made[0]).keywords, KeywordKind::Rush));
            assert!(!has_keyword(&s.stats(ID).keywords, KeywordKind::Flying), "no Flying");
            assert_no_prompt(&s);
        }
    }

    #[test]
    fn a_full_row_summons_no_copy() {
        let mut s = board(false, WALL, 4);
        swing(&mut s);
        assert!(copies(&s).is_empty());
    }

    #[test]
    fn r2285001_a_golem_killed_attacking_summons_nothing() {
        let mut s = board(false, KILLER, 0);
        swing(&mut s);
        // A token that dies ceases to exist (R11); the kill is the record.
        assert!(
            s.events()
                .iter()
                .any(|event| matches!(event, GameEvent::Destroyed { def_id, .. } if def_id == ID))
        );
        assert!(copies(&s).is_empty());
    }
}
