//! SPEC §8.12 S+ #23 GIGA-ify (R1420, R3535000, R6510000, R5382016).
//! "A permanent in your hand" is a declared hand pick (R81, R3555000): a Unit, Field Spell, Trap or
//! Field Trap, never a Spell. Each pick is given GIGA and Indestructible in the hand and keeps them
//! onto the field (R1878003), where it enters GIGA (R3546002); fewer picks resolve on what there is (R90).
//! R5888006: each pick that's a Unit first gains +`buff`/+`buff` (`buff`, carried onto the field), the Unit's
//! type read as the Cry resolves, before the keywords, as an Indestructible card refuses another's buff
//! (R4353000); a Trap or Field pick gains no stats. `script_before_5888` (R767000) kept.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-023";

const BASE_PICKS: i32 = 1;
const RADIANT_PICKS: i32 = 2;

/// R5888006: whether the `index`th pick is a Unit as the Cry resolves.
fn picked_unit(ctx: &EffectContext<'_>, index: usize) -> bool {
    let Some(Selection::Instance { instance_id }) = ctx.targets.get(index) else {
        return false;
    };
    find_instance(ctx.state, instance_id).is_some_and(|card| card_type_of(ctx.state, card) == CardType::Unit)
}

fn giga_ify(picks: i32, buffs_units: bool) -> Script {
    Script {
        targets: vec![TargetDecl::hand(
            picks,
            picks,
            json!({ "of": ["hand"], "type": ["Unit", "Field Spell", "Trap", "Field Trap"] }),
        )],
        cry: Some(hook(move |ctx| {
            let n = param(&*ctx, "buff");
            (0..picks)
                .flat_map(|index| {
                    // R5888006: the stats first, as Indestructible would keep them off (R4353000).
                    let mut effects = Vec::new();
                    if buffs_units && usize::try_from(index).is_ok_and(|at| picked_unit(&*ctx, at)) {
                        effects.push(buff(json_as(json!({
                            "target": { "of": "chosen", "index": index },
                            "attack": n,
                            "health": n,
                        }))));
                    }
                    effects.extend([
                        grant_keyword(json_as(json!({
                            "target": { "of": "chosen", "index": index },
                            "keyword": { "kind": "GIGA" },
                        }))),
                        grant_keyword(json_as(json!({
                            "target": { "of": "chosen", "index": index },
                            "keyword": { "kind": "Indestructible" },
                        }))),
                    ]);
                    effects
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: giga_ify(BASE_PICKS, true),
        radiant: giga_ify(RADIANT_PICKS, true),
    }
}

/// R767000: before #5888, no stats for a Unit pick (R5888006).
pub fn script_before_5888() -> CardScripts {
    CardScripts {
        base: giga_ify(BASE_PICKS, false),
        radiant: giga_ify(RADIANT_PICKS, false),
    }
}

// S+ #23 GIGA-ify — SPEC §8.12 row S+ 23 (R81, R90, R1878003, R3546002, R3555000).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use jackioh_engine::zones::{ZoneSlot, is_empty};

    const UNIT: &str = "stand-in (1) 4/4 R12/12";
    const TRAP: &str = "stand-in (1) Trap";
    const SPELL: &str = "stand-in (0) Spell";
    /// FvH #129 Plagiarized: Overflow Error, a Trap that answers an opponent's third card in a turn with a
    /// random discard (R5382016).
    const OVERFLOW_ERROR: &str = "felinorsvshumans-129";

    fn holding(radiant: bool, seed: &str, others: Value) -> Scenario {
        let mut hand = vec![json!({ "def": ID, "radiant": radiant })];
        hand.extend(others.as_array().cloned().unwrap_or_default());
        weapon_board(seed, json!({ "hand": hand, "mana": 10 }), json!({}))
    }

    fn held_id(s: &Scenario, def: &str) -> String {
        s.hand(P1).iter().find(|card| card.def_id == def).unwrap().id.clone()
    }

    fn keyword_kinds(s: &Scenario, id: &str) -> Vec<String> {
        s.card(id)
            .granted_keywords
            .iter()
            .map(|keyword| keyword.kind().to_string())
            .collect()
    }

    fn play_with(s: &mut Scenario, picks: Vec<String>) {
        let targets: Vec<Value> = picks
            .iter()
            .map(|id| json!({ "pick": "instance", "instanceId": id }))
            .collect();
        s.play(ID, json!({ "targets": targets }));
    }

    fn buffs(s: &Scenario, id: &str) -> (i32, i32) {
        let buffs = &s.card(id).buffs;
        (buffs.attack, buffs.health)
    }

    #[test]
    fn r5888006_kept_script_gives_no_stats() {
        crate::under_kept(ID, script_before_5888(), || {
            let mut s = holding(false, "s23-kept", json!([UNIT]));
            let unit = held_id(&s, UNIT);
            play_with(&mut s, vec![unit.clone()]);
            assert_eq!(buffs(&s, &unit), (0, 0));
            assert!(keyword_kinds(&s, &unit).contains(&"GIGA".to_string()));
        });
    }

    const FIELD_SPELL: &str = "stand-in (1) Field Spell";

    #[test]
    fn r3555000_the_enemy_hand_is_never_offered_and_its_pick_is_refused() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = weapon_board(
                "s23-enemy-hand",
                json!({ "hand": [{ "def": ID, "radiant": radiant }, UNIT], "mana": 10 }),
                json!({ "hand": [UNIT, FIELD_SPELL] }),
            );
            let own = held_id(&s, UNIT);
            let enemy: Vec<String> = s.hand(P2).into_iter().map(|card| card.id).collect();
            assert_eq!(enemy.len(), 2);
            let offered = pick::instance_ids(&s.play_targets(ID));
            assert!(offered.contains(&own), "radiant {radiant}: the own Unit is offered");
            for id in &enemy {
                assert!(!offered.contains(id), "radiant {radiant}: p2's {id} is never offered");
            }
            for id in &enemy {
                s.expect_refused(|s| s.play(ID, json!({ "targets": pick::id(id) })));
            }
            for id in &enemy {
                assert!(keyword_kinds(&s, id).is_empty(), "radiant {radiant}: {id} took no grant");
                assert_eq!(buffs(&s, id), (0, 0), "radiant {radiant}");
            }
        }
    }

    #[test]
    fn r3555000_a_field_spell_pick_is_giga_and_indestructible_with_no_stats() {
        crate::register_all();
        for radiant in [false, true] {
            let mut s = holding(radiant, "s23-field-spell", json!([FIELD_SPELL, SPELL]));
            let field_spell = held_id(&s, FIELD_SPELL);
            assert!(pick::instance_ids(&s.play_targets(ID)).contains(&field_spell));
            play_with(&mut s, vec![field_spell.clone()]);
            assert!(s.state().pending.is_none());
            for keyword in ["GIGA", "Indestructible"] {
                assert!(
                    keyword_kinds(&s, &field_spell).contains(&keyword.to_string()),
                    "radiant {radiant}: the Field Spell has {keyword}"
                );
            }
            assert_eq!(buffs(&s, &field_spell), (0, 0), "radiant {radiant}: a Field Spell gains no stats");
            s.expect_in_zone(ID, "graveyard");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5888006_a_unit_pick_gains_2_2_and_keeps_it_onto_the_field() {
            let mut s = holding(false, "s23-buff", json!([UNIT]));
            let unit = held_id(&s, UNIT);
            play_with(&mut s, vec![unit.clone()]);
            assert_eq!(buffs(&s, &unit), (2, 2));
            s.play(unit.as_str(), json!({ "zone": 1 }));
            s.expect_stats(unit.as_str(), json!({ "attack": 6, "maxHealth": 6 }));
        }

        #[test]
        fn r5888006_a_trap_pick_gains_no_stats() {
            let mut s = holding(false, "s23-trap", json!([TRAP]));
            let trap = held_id(&s, TRAP);
            play_with(&mut s, vec![trap.clone()]);
            assert_eq!(buffs(&s, &trap), (0, 0));
            assert!(keyword_kinds(&s, &trap).contains(&"GIGA".to_string()));
        }

        #[test]
        fn r3555000_the_chosen_permanent_is_giga_and_indestructible_and_plays_into_four_zones() {
            let mut s = holding(false, "s23-giga", json!([UNIT, SPELL]));
            let unit = held_id(&s, UNIT);
            play_with(&mut s, vec![unit.clone()]);
            assert!(s.state().pending.is_none());
            for keyword in ["GIGA", "Indestructible"] {
                assert!(keyword_kinds(&s, &unit).contains(&keyword.to_string()), "hand has {keyword}");
            }
            s.play(unit.as_str(), json!({ "zone": 1 }));
            assert_eq!(s.card(unit.as_str()).giga, Some(true));
            for (row, lane) in [(Row::Units, 1), (Row::Units, 2), (Row::Backrow, 1), (Row::Backrow, 2)] {
                assert!(
                    !is_empty(s.state(), ZoneSlot { player: P1, row, lane }),
                    "{row} {lane} is filled"
                );
            }
            s.expect_in_zone(ID, "graveyard");
        }

        #[test]
        fn r3555000_only_permanents_are_offered() {
            let s = holding(false, "s23-offered", json!([UNIT, TRAP, SPELL]));
            let unit = held_id(&s, UNIT);
            let trap = held_id(&s, TRAP);
            let spell = held_id(&s, SPELL);
            let giga = held_id(&s, ID);
            let offered = pick::instance_ids(&s.play_targets(&giga));
            assert!(offered.contains(&unit), "the Unit is offered");
            assert!(offered.contains(&trap), "the Trap is offered");
            assert!(!offered.contains(&spell), "the Spell is never offered");
        }

        /// R5382016: Felinors vs Humans #129 Plagiarized: Overflow Error answers GIGA-ify, p1's third card
        /// of the turn, and discards the only card left in the hand, the pick: the Cry gives it nothing,
        /// so no graveyard card holds a keyword (R78).
        #[test]
        fn r5382016_a_pick_the_answering_trap_discarded_takes_no_grant() {
            let hand = json!([{ "def": ID }, UNIT, SPELL, SPELL]);
            let mut s = weapon_board(
                "s23-overflow",
                json!({ "hand": hand, "mana": 10 }),
                json!({ "backrow": [OVERFLOW_ERROR] }),
            );
            s.play(SPELL, json!({}));
            s.play(SPELL, json!({}));
            let unit = held_id(&s, UNIT);
            play_with(&mut s, vec![unit.clone()]);
            assert!(s.state().pending.is_none());
            s.expect_in_zone(OVERFLOW_ERROR, "graveyard");
            s.expect_in_zone(unit.as_str(), "graveyard");
            assert!(keyword_kinds(&s, &unit).is_empty(), "{:?}", keyword_kinds(&s, &unit));
            s.expect_in_zone(ID, "graveyard");
        }

        #[test]
        fn r90_with_no_permanent_it_still_resolves() {
            let mut s = holding(false, "s23-empty", json!([SPELL]));
            s.play(ID, json!({}));
            assert!(s.state().pending.is_none());
            s.expect_in_zone(ID, "graveyard");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3555000_the_radiant_face_marks_two() {
            let mut s = holding(true, "s23-radiant", json!([UNIT, TRAP, SPELL]));
            let unit = held_id(&s, UNIT);
            let trap = held_id(&s, TRAP);
            play_with(&mut s, vec![unit.clone(), trap.clone()]);
            assert!(s.state().pending.is_none());
            for id in [&unit, &trap] {
                for keyword in ["GIGA", "Indestructible"] {
                    assert!(keyword_kinds(&s, id).contains(&keyword.to_string()));
                }
            }
            let spell = held_id(&s, SPELL);
            assert!(!keyword_kinds(&s, &spell).contains(&"GIGA".to_string()));
            s.expect_in_zone(ID, "graveyard");
            // R5888006: the Unit gains +4/+4, the Trap nothing.
            assert_eq!(buffs(&s, &unit), (4, 4));
            assert_eq!(buffs(&s, &trap), (0, 0));
        }

        /// R90: with one permanent in hand the Radiant face's two picks resolve on the one there is.
        #[test]
        fn r90_with_one_permanent_it_marks_that_one() {
            let mut s = holding(true, "s23-radiant-one", json!([UNIT, SPELL]));
            let unit = held_id(&s, UNIT);
            play_with(&mut s, vec![unit.clone()]);
            assert!(s.state().pending.is_none());
            for keyword in ["GIGA", "Indestructible"] {
                assert!(keyword_kinds(&s, &unit).contains(&keyword.to_string()), "hand has {keyword}");
            }
            s.expect_in_zone(ID, "graveyard");
        }

        #[test]
        fn r90_with_no_permanent_it_still_resolves() {
            let mut s = holding(true, "s23-radiant-empty", json!([SPELL]));
            s.play(ID, json!({}));
            assert!(s.state().pending.is_none());
            s.expect_in_zone(ID, "graveyard");
        }
    }
}
