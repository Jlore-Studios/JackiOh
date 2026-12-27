//! S #113 A Very Dandy Lad (SPEC §8.10 row 113; §6.3, R66, R101, R275, R1850002, R4353021, R767000,
//! R9456000).
//! The aura is an exile aura (`Script.exile_auras`): both rows, `maxCost` 2, each card's cost now, never the
//! price paid (R9456000). At every state check each face-up card it reaches is exiled, never this card, a
//! face-down or a Dormant one; an arrival's Cry resolves first. Radiant reaches the enemy side only. Its Cry
//! Overloads by the declared `mana` (R4353021); `script_before_9280` keeps Tribute 2 and no Cry for replays
//! (R767000), and `history.rs`'s `a_very_dandy_lad_before_9456` the price paid.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscape-113";

/// §6.3 "Tribute 2", before #9280: two of your Units, or one Sheep Token, worth 2 (R101).
const TRIBUTE_BEFORE_9280: i32 = 2;
/// The aura's printed filter: "cost (2) or less", static data, no param (ST-S17-11).
const MAX_COST: i32 = 2;

/// `price_paid`: a kept face's aura, which read what was paid for a card (R9456000).
pub(crate) fn lad(side: &str, price_paid: bool) -> Script {
    let mut cost: CostFilter = json_as(json!({ "maxCost": MAX_COST }));
    cost.price_paid = price_paid;
    Script {
        // R4353021: Overload, its Cry's.
        cry: Some(hook(|ctx| {
            vec![next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "mana") })))]
        })),
        exile_auras: vec![ExileAura {
            scope: json_as(json!({ "side": side, "rows": ["units", "backrow"] })),
            cost: Some(cost),
            not_keywords: Vec::new(),
        }],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: lad("any", false),
        radiant: lad("enemy", false),
    }
}

pub fn script_before_9280() -> CardScripts {
    let before = |side: &str| Script {
        static_flags: Some(StaticFlags {
            tribute: Some(TRIBUTE_BEFORE_9280),
            ..StaticFlags::default()
        }),
        cry: None,
        ..lad(side, true)
    };
    CardScripts {
        base: before("any"),
        radiant: before("enemy"),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_before_9280};

    const VANILLA: &str = "core-008"; // Mr. Vanilla
    const TIMMY: &str = "core-011";
    const POINTMASTER: &str = "core-020";
    const ARMOR: &str = "core-073"; // Anti-oneshot Armor: a Field Spell, face-up

    fn board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                "field": [VANILLA, VANILLA, TIMMY, POINTMASTER],
                "backrow": [{ "def": SHEEPISH, "faceUp": false }],
                "library": filler(4),
                "mana": 10,
            },
            "p2": {
                "hand": [FILLER],
                "field": [VANILLA, MENACE],
                "backrow": [ARMOR],
                "library": filler(4),
            },
        }))
    }

    fn exiled(s: &Scenario) -> Vec<String> {
        collect_events!(s.last_events(), GameEvent::Exiled { instance_id, .. } => s.card(instance_id.as_str()).def_id.clone())
    }

    /// Into lane 5, the one lane open.
    fn play_lad(s: &mut Scenario) {
        s.play(ID, json!({ "zone": 5 }));
    }

    #[test]
    fn r4353021_it_needs_no_tribute_and_its_cry_overloads_2() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "p1": { "hand": [card_spec(ID, radiant), FILLER], "field": [MENACE], "library": filler(4) },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            s.play(ID, json!({}));
            assert_eq!(s.unit_at(P1, 1).def_id, MENACE, "radiant {radiant}: no Unit paid");
            assert_eq!(s.state().players.p1.mana.next_turn_mod, -2, "radiant {radiant}");
        }
    }

    /// R767000: before #9280 two Units paid it and it had no Overload.
    #[test]
    fn r101_r767000_the_script_kept_before_issue_9280_needs_tribute_2() {
        crate::under_kept(ID, script_before_9280(), || {
            let mut s = scenario(json!({
                "p1": { "hand": [ID, FILLER], "field": [MENACE], "library": filler(4), "mana": 10 },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            s.expect_refused(|s| s.play(ID, json!({})));
            let mut s = board(false);
            let tributes = [s.unit_at(P1, 1).id, s.unit_at(P1, 2).id];
            s.play(ID, json!({ "tributes": tributes, "zone": 1 }));
            assert_eq!(s.unit_at(P1, 1).def_id, ID);
            assert_eq!(s.state().players.p1.mana.next_turn_mod, 0, "no Overload");
        });
    }

    #[test]
    fn r1850002_every_face_up_permanent_of_cost_2_or_less_is_exiled_on_both_sides() {
        let mut s = board(false);
        play_lad(&mut s);
        // R68's board order: the active player's Units, their backrow, then the opponent's.
        assert_eq!(exiled(&s), vec![VANILLA, VANILLA, TIMMY, POINTMASTER, VANILLA, ARMOR]);
        assert_eq!(s.unit_at(P1, 5).def_id, ID, "never the Lad itself");
        assert_eq!(s.unit_at(P2, 2).def_id, MENACE, "a (3) stays");
        assert!(s.backrow(P1, 1).is_some(), "a face-down Trap stays");
        s.expect_stats(ID, json!({ "attack": 9, "health": 15 }));
    }

    #[test]
    fn r1850002_a_cheap_permanent_played_later_is_exiled() {
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "field": [ID], "library": filler(4) },
            "p2": { "hand": [VANILLA, FILLER], "library": filler(4), "mana": 10 },
            "active": "p2",
        }));
        s.play(VANILLA, json!({}));
        assert_eq!(exiled(&s), vec![VANILLA]);
        assert!(s.unit(P1, 1).is_some(), "the Lad stays");
    }

    #[test]
    fn r1850002_leaving_the_field_ends_it() {
        let mut s = scenario(json!({
            "p1": { "hand": [FILLER], "field": [ID], "library": filler(4) },
            "p2": { "hand": [HIT_JOB, VANILLA, FILLER], "library": filler(4), "mana": 10 },
            "active": "p2",
        }));
        let lad = s.unit_at(P1, 1).id;
        s.play(HIT_JOB, json!({ "targets": pick::id(&lad) }));
        s.expect_in_zone(&lad, "graveyard");
        s.play(VANILLA, json!({ "zone": 1 }));
        assert!(exiled(&s).is_empty());
        assert!(
            s.unit(P2, 1).is_some_and(|unit| unit.def_id == VANILLA),
            "a (1) now stays"
        );
    }

    #[test]
    fn r275_radiant_18_30_exiles_the_enemys_alone() {
        let mut s = board(true);
        play_lad(&mut s);
        assert_eq!(exiled(&s), vec![VANILLA, ARMOR]);
        assert!(s.unit(P1, 3).is_some_and(|unit| unit.def_id == TIMMY));
        assert!(s.unit(P1, 4).is_some_and(|unit| unit.def_id == POINTMASTER));
        s.expect_stats(ID, json!({ "attack": 18, "health": 30 }));
    }

    #[test]
    fn r9456000_both_faces_exile_an_embiggened_thorium_wall_and_suppressive_aura() {
        for radiant in [false, true] {
            let mut s = against_played(
                json!({ "hand": [card_spec(ID, radiant)] }),
                &[
                    (THORIUM_WALL, json!({ "embiggen": true, "zone": 1 })),
                    (SUPPRESSIVE_AURA, json!({ "embiggen": true })),
                    (BUFF_BILLY, json!({ "x": 3, "zone": 4 })),
                    (BUFF_BILLY, json!({ "x": 3, "zone": 5, "free": true })),
                ],
            );
            s.play(ID, json!({}));
            assert_eq!(exiled(&s), vec![THORIUM_WALL, SUPPRESSIVE_AURA], "radiant {radiant}");
            for lane in [4, 5] {
                assert_eq!(s.unit_at(P2, lane).def_id, BUFF_BILLY, "radiant {radiant}: an X of 3 stays");
            }
        }
    }
}
