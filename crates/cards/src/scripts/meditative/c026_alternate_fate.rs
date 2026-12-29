//! M #26 Alternate Fate (SPEC §8.8 row 26, §6.2; MD-B2, R941; MD-B3, R942; R68, R1, R9131020).
//! - Aura: ME-TURN's zeroed refresh as `static_flags.no_natural_mana`, read by `mana::refresh_mana` for both
//!   players while this acts on the field; max mana is still computed, only current mana is the next-turn rider.
//! - End of turn (the controller's): `fill_board` (`row: backrow, side: any`) summons Core #6 Mana Well into
//!   every empty unlocked backrow zone of both players, the active player's side first (R68), each owned by
//!   its zone's player; summoned, so no Cry. The base face's are all Radiant, the Radiant face's only its
//!   controller's (R9994009); `script_before_9994` keeps the base face's normal ones (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-026";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Wells {
    None,
    Yours,
    All,
}

/// Core #6 Mana Well, summoned into every empty backrow zone.
const WELL: &str = "core-006";

fn fate(wells: Wells) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            no_natural_mana: Some(true),
            ..StaticFlags::default()
        }),
        end_of_turn: Some(hook(move |_ctx| {
            let mut fill = json!({ "defId": WELL, "row": "backrow", "side": "any" });
            match wells {
                Wells::None => {}
                Wells::Yours => fill["radiantFor"] = json!("self"),
                Wells::All => fill["radiant"] = json!(true),
            }
            vec![fill_board(json_as(fill))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: fate(Wells::All),
        radiant: fate(Wells::Yours),
    }
}

pub fn script_before_9994() -> CardScripts {
    CardScripts {
        base: fate(Wells::None),
        radiant: fate(Wells::Yours),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const FATE: &str = "meditative-026";
    const WELL: &str = "core-006";
    const COIN: &str = "core-t-coin";
    const JAMMED: &str = "core-036";

    fn library() -> Value {
        json!([FILLER, FILLER, FILLER, FILLER, FILLER, FILLER])
    }

    fn casting(seed: &str, radiant: bool) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "mana": 10,
                "hand": [card_spec(FATE, radiant), FILLER],
                "library": library(),
            },
            "p2": { "hand": [FILLER], "library": library() },
        }))
    }

    fn backrow_defs(s: &Scenario, player: PlayerId) -> Vec<(i32, String, bool)> {
        (1..=5)
            .filter_map(|lane| s.backrow(player, lane).map(|card| (lane, card.def_id, card.radiant)))
            .collect()
    }

    #[test]
    fn r941_while_it_acts_each_refresh_gives_only_the_rider() {
        // Each side also holds a (0) Coin: with no mana, a (1) filler is no legal play, and a turn
        // with nothing but ending it would end by itself (R82), on and on until a deck ran out.
        let mut s = scenario(json!({
            "seed": "fate-aura",
            "p1": {
                "mana": 10,
                "hand": [{ "def": FATE }, COIN, FILLER],
                "library": library(),
            },
            "p2": { "hand": [COIN, FILLER], "library": library() },
        }));
        // Lock every backrow zone but Fate's own: no Well is summoned, so the refresh reads alone.
        {
            let state = s.state_mut();
            for player in [P1, P2] {
                for lane in 1..=5 {
                    if player == P1 && lane == 1 {
                        continue;
                    }
                    lock_zone(state, ZoneSlot { player, row: Row::Backrow, lane });
                }
            }
        }
        s.play(FATE, json!({ "zone": 1 }));
        s.expect_in_zone(FATE, "field");
        s.end_turn();
        assert_eq!(s.state().players[P2].mana.current, 0, "no natural mana for p2");
        assert!(s.state().players[P2].mana.max > 0, "max mana is still set");
        s.end_turn();
        assert_eq!(s.state().players[P1].mana.current, 0, "no natural mana for p1 either");
        assert!(s.state().players[P1].mana.max > 0, "max mana is still set");
    }

    #[test]
    fn r941_the_coin_hinder_and_a_mana_well_still_work() {
        let mut s = scenario(json!({
            "seed": "fate-coin",
            "p1": {
                "mana": 10,
                "hand": [{ "def": FATE }, { "def": COIN }, FILLER],
                "library": library(),
            },
            "p2": { "hand": [FILLER], "library": library() },
        }));
        s.play(FATE, json!({ "zone": 1 }));
        // The Coin's gain is mana from an effect, not a refresh: it still works.
        let before = s.state().players[P1].mana.current;
        s.play(COIN, json!({}));
        assert_eq!(s.state().players[P1].mana.current, before + 1, "the Coin still gains");
        s.end_turn();
        s.end_turn();
        assert!(
            s.state().players[P1].mana.current > 0,
            "the Wells' gains arrive after the empty refresh"
        );
    }

    #[test]
    fn r941_off_the_field_the_next_refresh_is_natural() {
        let mut s = casting("fate-hand", false);
        let max_before = s.state().players[P1].mana.max;
        s.end_turn();
        s.end_turn();
        let side = &s.state().players[P1];
        assert_eq!(side.mana.max, max_before, "max mana is already at its cap and stays there");
        assert_eq!(side.mana.current, side.mana.max, "a natural refresh fills to max");
        assert!(side.mana.max > 0);
    }

    #[test]
    fn r942_end_of_turn_summons_a_well_into_every_empty_unlocked_backrow_zone_for_its_owner_without_a_cry() {
        crate::under_kept(FATE, script_before_9994(), || {
            let mut s = casting("fate-fill", false);
            {
                let state = s.state_mut();
                let slot = ZoneSlot { player: P2, row: Row::Backrow, lane: 5 };
                jackioh_engine::zones::lock_zone(state, slot);
            }
            s.play(FATE, json!({ "zone": 1 }));
            let mark = s.events().len();
            s.end_turn();
            assert_eq!(
                backrow_defs(&s, P1),
                vec![
                    (1, FATE.to_string(), false),
                    (2, WELL.to_string(), false),
                    (3, WELL.to_string(), false),
                    (4, WELL.to_string(), false),
                    (5, WELL.to_string(), false),
                ]
            );
            assert_eq!(
                backrow_defs(&s, P2),
                vec![
                    (1, WELL.to_string(), false),
                    (2, WELL.to_string(), false),
                    (3, WELL.to_string(), false),
                    (4, WELL.to_string(), false),
                ]
            );
            for lane in 2..=5 {
                let well = s.backrow(P1, lane).expect("p1's well");
                assert_eq!(well.owner, P1);
                assert_eq!(well.controller, P1);
            }
            for lane in 1..=4 {
                let well = s.backrow(P2, lane).expect("p2's well");
                assert_eq!(well.owner, P2);
                assert_eq!(well.controller, P2);
            }
            let summoned = s.events()[mark..].iter().filter(|event| matches!(event, GameEvent::Summoned { .. })).count();
            assert_eq!(summoned, 8, "eight Wells summoned");
        });
    }

    fn alone(seed: &str, hand: Value, p2_hand: Value) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "mana": 10, "hand": hand, "library": library() },
            "p2": { "hand": p2_hand, "library": library() },
        }));
        let state = s.state_mut();
        for player in [P1, P2] {
            for lane in 1..=5 {
                if player == P1 && lane == 1 {
                    continue;
                }
                lock_zone(state, ZoneSlot { player, row: Row::Backrow, lane });
            }
        }
        s
    }

    #[test]
    fn r941_a_refresh_under_it_gives_the_next_turn_rider_and_nothing_more() {
        let mut s = alone("fate-rider", json!([FATE, COIN, FILLER]), json!([COIN, FILLER]));
        s.play(FATE, json!({ "zone": 1 }));
        s.state_mut().players.p2.mana.next_turn_mod = 3;
        s.end_turn();
        let side = &s.state().players[P2];
        assert_eq!(side.mana.current, 3, "the rider alone");
        assert_eq!(side.mana.max, MAX_MANA, "max mana as usual");
    }

    #[test]
    fn r941_hinder_still_works() {
        let mut s = alone("fate-hinder", json!([FATE, HINDER, FILLER, FILLER]), json!([COIN, FILLER]));
        s.play(FATE, json!({ "zone": 1 }));
        s.state_mut().players.p2.mana.next_turn_mod = 3;
        let hinder = crate::card_def(HINDER)
            .params
            .as_ref()
            .and_then(|params| params.iter().find(|param| param.key == "mana").map(|param| param.base))
            .expect("Hinder's number");
        s.play(HINDER, json!({}));
        s.end_turn();
        assert_eq!(s.state().players[P2].mana.current, (3 - hinder).max(0), "Hinder still takes its share");
    }

    #[test]
    fn r941_leaving_the_field_restores_natural_mana_from_the_next_refresh() {
        let mut s = alone("fate-leaves", json!([FATE, JAMMED, FILLER]), json!([COIN, FILLER]));
        s.play(FATE, json!({ "zone": 1 }));
        let fate = s.card(FATE).id.clone();
        s.play(JAMMED, json!({ "targets": [{ "pick": "instance", "instanceId": fate }] }));
        s.expect_in_zone(&fate, "graveyard");
        s.end_turn();
        let side = &s.state().players[P2];
        assert_eq!(side.mana.current, side.mana.max, "a natural refresh");
        assert!(side.mana.max > 0);
    }

    #[test]
    fn r9994009_the_base_wells_are_radiant_on_both_sides_and_the_radiant_faces_on_its_controllers() {
        for (radiant, theirs) in [(false, true), (true, false)] {
            let mut s = casting("fate-radiant-wells", radiant);
            s.play(FATE, json!({ "zone": 1 }));
            s.end_turn();
            let wells = |lanes: std::ops::RangeInclusive<i32>, radiant: bool| -> Vec<(i32, String, bool)> {
                lanes.map(|lane| (lane, WELL.to_string(), radiant)).collect()
            };
            assert_eq!(backrow_defs(&s, P1).split_off(1), wells(2..=5, true), "radiant {radiant}");
            assert_eq!(backrow_defs(&s, P2), wells(1..=5, theirs), "radiant {radiant}");
        }
    }

    #[test]
    fn r942_the_active_side_first_lane_1_upward() {
        let mut s = casting("fate-order", false);
        s.play(FATE, json!({ "zone": 1 }));
        let mark = s.events().len();
        s.end_turn();
        let order: Vec<(String, i64)> = s.events()[mark..]
            .iter()
            .filter_map(|event| match event {
                GameEvent::Summoned { instance_id, .. } => Some(instance_id.clone()),
                _ => None,
            })
            .map(|id| {
                let card = s.card(&id);
                (card.controller.as_str().to_string(), crate::js(&card.zone)["lane"].as_i64().unwrap_or(0))
            })
            .collect();
        let expected: Vec<(String, i64)> = [("p1", 2), ("p1", 3), ("p1", 4), ("p1", 5)]
            .into_iter()
            .chain((1..=5).map(|lane| ("p2", lane)))
            .map(|(player, lane)| (player.to_string(), lane))
            .collect();
        assert_eq!(order, expected);
    }

    #[test]
    fn r942_an_occupied_zone_gets_no_well() {
        let mut s = scenario(json!({
            "seed": "fate-occupied",
            "p1": { "mana": 10, "hand": [FATE, FILLER], "library": library() },
            "p2": { "hand": [FILLER], "backrow": [{ "def": SHEEPISH, "lane": 3 }], "library": library() },
        }));
        s.play(FATE, json!({ "zone": 1 }));
        s.end_turn();
        assert_eq!(s.backrow(P2, 3).expect("the Trap stays").def_id, SHEEPISH);
        let wells = (1..=5).filter(|lane| s.backrow(P2, *lane).is_some_and(|card| card.def_id == WELL)).count();
        assert_eq!(wells, 4);
    }

    #[test]
    fn r941_r942_each_well_gains_its_owner_mana_after_the_empty_refresh() {
        let mut s = casting("fate-wells", false);
        s.play(FATE, json!({ "zone": 1 }));
        s.end_turn();
        assert_eq!(s.state().players[P2].mana.current, 10, "R9994009: five Radiant Wells");
        s.end_turn();
        assert_eq!(s.state().players[P1].mana.current, 8);
    }

    #[test]
    fn r942_radiant_your_wells_give_2_mana_each_theirs_1() {
        let mut s = casting("fate-radiant-mana", true);
        s.play(FATE, json!({ "zone": 1 }));
        s.end_turn();
        assert_eq!(s.state().players[P2].mana.current, 5, "the opponent's base Wells");
        s.end_turn();
        assert_eq!(s.state().players[P1].mana.current, 8, "your four Radiant Wells, 2 each");
    }

    #[test]
    fn r942_radiant_makes_only_your_wells_radiant() {
        let mut s = casting("fate-radiant", true);
        s.play(FATE, json!({ "zone": 1 }));
        s.end_turn();
        for lane in 2..=5 {
            let well = s.backrow(P1, lane).expect("p1's well");
            assert!(well.radiant, "your Wells are Radiant");
        }
        for lane in 1..=5 {
            let well = s.backrow(P2, lane).expect("p2's well");
            assert!(!well.radiant, "the opponent's Wells are base");
        }
    }
}
