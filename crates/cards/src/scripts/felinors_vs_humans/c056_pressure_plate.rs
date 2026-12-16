//! FvH #56 Pressure Plate (SPEC §8.14 row 56; R59, R60, R70, R99, R1839000).
//! Triggers on the opponent's `cardAnnounced` of a Spell in §10.5's window, as IA #37's (R70); `when`
//! needs an opponent Unit on the field (Dormant is none, R1839000), else it stays set (R99). One random
//! enemy Unit (R60) is `destroy`ed; Radiant adds `destroy_adjacent_to`, read as Core #16's Radiant Cleave,
//! the marks collected together (R59), the pick drawn as the list is built (no prompt). A Trap's destroy
//! is no Spell's, so Immune to Spells does not stop it.

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-056";

fn enemy_units(ctx: &EffectContext<'_>) -> Vec<String> {
    active_units_of(&*ctx.state, opponent_of(ctx.controller))
        .into_iter()
        .map(|unit| unit.id.clone())
        .collect()
}

/// R99: what springs it — the opponent's Spell announced while they control a Unit.
fn springs(ctx: &EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::CardAnnounced { player, card_type, .. } = event else {
        return false;
    };
    *player != ctx.controller && *card_type == CardType::Spell && !enemy_units(ctx).is_empty()
}

fn pressure_plate(adjacent_too: bool) -> Script {
    Script {
        triggers: vec![TriggerDef::new(
            "pressure-plate",
            &[GameEventType::CardAnnounced],
            move |ctx, event| {
                if !springs(ctx, event) {
                    return vec![];
                }
                let units = enemy_units(ctx);
                let Some(picked) = ctx.rng.pick(&units).cloned() else {
                    return vec![];
                };
                let aim = json!({ "target": { "of": "instance", "instanceId": picked } });
                let mut effects = vec![destroy(json_as(aim.clone()))];
                if adjacent_too {
                    effects.push(destroy_adjacent_to(json_as(aim)));
                }
                effects
            },
        )
        .with_when(|ctx, event| springs(ctx, event))],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: pressure_plate(false),
        radiant: pressure_plate(true),
    }
}

// FvH #56 Pressure Plate — SPEC §8.14 row 56 (R60, R70, R99).
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const WALL: &str = "stand-in (1) 1/5";

    /// p1's Pressure Plate is set; p2, active, holds Stockpile and a Wall, with `field` on its side.
    fn armed(radiant: bool, field: Value) -> Scenario {
        scenario(json!({
            "seed": "pressure-plate",
            "active": "p2",
            "p1": { "backrow": [card_spec(ID, radiant)], "hand": [STOCKPILE], "library": filler(4) },
            "p2": { "hand": [STOCKPILE, WALL], "field": field, "library": filler(4) },
        }))
    }

    fn enemy_count(s: &Scenario) -> usize {
        (1..=UNIT_ZONES).filter(|lane| s.unit(P2, *lane).is_some()).count()
    }

    fn cast_stockpile(s: &mut Scenario) {
        let spell = must(
            s.hand(P2).into_iter().find(|card| card.def_id == STOCKPILE),
            "p2's Stockpile",
        );
        s.play(&spell, json!({}));
        s.expect_in_zone(&spell, "graveyard");
    }

    mod base {
        use super::*;

        #[test]
        fn the_opponents_spell_springs_it_and_one_random_enemy_unit_is_destroyed() {
            let mut s = armed(false, json!([WALL, WALL, WALL]));
            let hand_before = s.hand(P2).len();
            cast_stockpile(&mut s);
            assert_eq!(s.count("trapFired"), 1);
            s.expect_in_zone(ID, "graveyard");
            assert_eq!(enemy_count(&s), 2, "one of three destroyed");
            assert_eq!(s.hand(P2).len(), hand_before - 1 + 2, "the Spell still resolves: Draw 2");
        }

        #[test]
        fn with_no_enemy_unit_it_stays_set() {
            let mut s = armed(false, json!([]));
            cast_stockpile(&mut s);
            assert_eq!(s.count("trapFired"), 0);
            s.expect_in_zone(ID, "field");
        }

        #[test]
        fn a_unit_immune_to_spells_is_still_destroyed() {
            let mut s = armed(false, json!([WALL]));
            let wall = s.unit_at(P2, 1).id;
            s.card_mut(&wall).granted_keywords.push(Keyword::ImmuneToSpells);
            cast_stockpile(&mut s);
            assert_eq!(s.count("trapFired"), 1);
            assert_eq!(enemy_count(&s), 0, "the Plate's destroy is no Spell's");
        }

        #[test]
        fn r1839000_a_dormant_enemy_unit_is_no_enemy_unit_so_it_stays_set() {
            let mut s = armed(false, json!([{ "def": WALL, "slumber": { "turns": 2 } }]));
            cast_stockpile(&mut s);
            assert_eq!(s.count("trapFired"), 0);
            s.expect_in_zone(ID, "field");
        }

        #[test]
        fn a_unit_play_does_not_spring_it() {
            let mut s = armed(false, json!([WALL]));
            let wall = must(s.hand(P2).into_iter().find(|card| card.def_id == WALL), "p2's Wall");
            s.play(&wall, json!({ "zone": 2 }));
            assert_eq!(s.count("trapFired"), 0);
            s.expect_in_zone(ID, "field");
            assert_eq!(enemy_count(&s), 2);
        }

        #[test]
        fn its_own_controllers_spell_does_not_spring_it() {
            let mut s = armed(false, json!([WALL]));
            s.end_turn();
            assert_eq!(s.state().active, P1);
            let spell = must(
                s.hand(P1).into_iter().find(|card| card.def_id == STOCKPILE),
                "p1's Stockpile",
            );
            s.play(&spell, json!({}));
            assert_eq!(s.count("trapFired"), 0);
            s.expect_in_zone(ID, "field");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn the_random_enemy_unit_dies_with_the_units_adjacent_to_it() {
            // Two Units side by side: whichever is picked, the other is adjacent to it.
            let mut s = armed(true, json!([WALL, WALL]));
            cast_stockpile(&mut s);
            assert_eq!(s.count("trapFired"), 1);
            assert_eq!(enemy_count(&s), 0, "the pick and its neighbour die together");
        }

        #[test]
        fn a_unit_not_adjacent_to_the_pick_survives() {
            // No two side by side: whichever is picked dies alone.
            let field =
                json!([{ "def": WALL, "lane": 1 }, { "def": WALL, "lane": 3 }, { "def": WALL, "lane": 5 }]);
            let mut s = armed(true, field);
            cast_stockpile(&mut s);
            assert_eq!(s.count("trapFired"), 1);
            assert_eq!(enemy_count(&s), 2, "one of three destroyed");
        }

        #[test]
        fn with_no_enemy_unit_it_stays_set() {
            let mut s = armed(true, json!([]));
            cast_stockpile(&mut s);
            assert_eq!(s.count("trapFired"), 0);
            s.expect_in_zone(ID, "field");
        }
    }
}
