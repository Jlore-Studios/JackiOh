//! SPEC §8.16 VG #71 Mr. Wide (R5865100, R5865215, R5865855, R5865944, R5865946, R7619009, R8389009, R9699000, R9699001, R9762000, R10308000, R10308001). Its text is the keyword Wide,
//! the engine's (`giga.rs`): it stands in three neighbouring front-row zones, played only where three are open, an
//! attack at any of them is at it, and never defends. GIGA, it fills its whole side. Set face-down in the backrow it
//! is one card in one zone.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-071";

pub fn script() -> CardScripts {
    CardScripts {
        base: Script::default(),
        radiant: Script::default(),
    }
}

/// R10308000, R767000: Mr. Wide before the keyword, whose script stood him in three zones.
pub fn script_before_10308() -> CardScripts {
    let wide = || Script {
        static_flags: Some(StaticFlags {
            stands_wide: Some(true),
            ..StaticFlags::default()
        }),
        ..Script::default()
    };
    CardScripts {
        base: wide(),
        radiant: wide(),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    fn board(radiant: bool, field: Value) -> Scenario {
        let mut s = crate::scenario(json!({
            "seed": "mr-wide",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "field": field,
                    "library": crate::filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn held(s: &Scenario) -> CardInstance {
        s.hand(P1)
            .into_iter()
            .find(|card| card.def_id == ID)
            .expect("Mr. Wide is in hand")
    }

    fn lanes_offered(s: &Scenario) -> Vec<i32> {
        jackioh_engine::play_choices::legal_zones_for(s.state(), P1, &held(s), &[])
            .into_iter()
            .map(|zone| zone.lane)
            .collect()
    }

    fn check(radiant: bool) {
        let pawn = |lane: i32| json!([{ "def": VANILLA, "position": "ATK", "lane": lane }]);
        assert_eq!(lanes_offered(&board(radiant, pawn(4))), vec![1]);
        assert!(lanes_offered(&board(radiant, pawn(3))).is_empty());
        let mut s = board(radiant, json!([]));
        let wide = held(&s).id;
        s.play(wide.as_str(), json!({ "zone": 2 }));
        let card = s.card(wide.as_str()).clone();
        assert_eq!(jackioh_engine::giga::lanes_of(&card), vec![2, 3, 4]);
        // R10308001: Wide alone bars the Defense Position; Can't Defend is never added.
        assert_eq!(s.stats(wide.as_str()).keywords, vec![Keyword::Wide]);
        s.end_turn().end_turn();
        s.expect_refused_with(|s| s.switch_position(wide.as_str()), "cannot be in Defense Position");
    }

    #[test]
    fn base_it_needs_three_open_in_a_row_and_fills_them() {
        check(false);
    }

    #[test]
    fn radiant_it_needs_three_open_in_a_row_and_fills_them() {
        check(true);
    }

    /// R9762000: GIGA-ify's pick in the hand, he fills all ten zones of an empty side and enters no other.
    fn giga_he_fills_his_whole_side(radiant: bool) {
        const GIGA_IFY: &str = "stinkyscapeplus-023";
        const TRAP: &str = "core-096"; // My Pawn
        let giga_in_hand = |field: Value, backrow: Value| {
            let mut s = crate::scenario(json!({
                "seed": "mr-wide-giga",
                "p1": { "hand": [{ "def": ID, "radiant": radiant }, GIGA_IFY, VANILLA], "field": field,
                        "backrow": backrow, "library": crate::filler(4), "mana": 10 },
                "p2": { "hand": [FILLER], "field": [{ "def": VANILLA, "lane": 3 }], "library": crate::filler(4) },
            }));
            for player in [P1, P2] {
                s.state_mut().players[player].auto_end_turn = Some(false);
            }
            let wide = held(&s).id;
            s.play(GIGA_IFY, json!({ "targets": pick::id(&wide) }));
            (s, wide)
        };
        let at = |def: &str, lane: i32| json!([{ "def": def, "lane": lane }]);
        for (field, backrow) in [(at(VANILLA, 5), json!([])), (json!([]), at(TRAP, 5))] {
            let (mut s, wide) = giga_in_hand(field, backrow);
            assert!(lanes_offered(&s).is_empty());
            s.expect_refused(|s| s.play(wide.as_str(), json!({ "zone": 1 })));
        }
        let (mut s, wide) = giga_in_hand(json!([]), json!([]));
        assert_eq!(lanes_offered(&s), vec![1]);
        s.play(wide.as_str(), json!({ "zone": 1 }));
        assert_eq!(jackioh_engine::giga::lanes_of(s.card(wide.as_str())), vec![1, 2, 3, 4, 5]);
        for row in [Row::Units, Row::Backrow] {
            for lane in 1..=5 {
                let zone = ZoneSlot { player: P1, row, lane };
                assert!(!is_empty(s.state(), zone), "{row} {lane}");
            }
        }
        s.expect_refused(|s| s.play(VANILLA, json!({})));
        assert_eq!(s.unit_at(P2, 3).def_id, VANILLA, "the other side is left alone");
    }

    #[test]
    fn r9762000_base_giga_he_fills_his_whole_side() {
        giga_he_fills_his_whole_side(false);
    }

    #[test]
    fn r9762000_radiant_giga_he_fills_his_whole_side() {
        giga_he_fills_his_whole_side(true);
    }

    #[test]
    fn r5865855_set_face_down_in_the_backrow_it_takes_one_zone() {
        let mut s = board(false, json!([]));
        let mut card = held(&s);
        s.state_mut().players[P1].hand.retain(|held| held.id != card.id);
        card.set_as = Some(SetAs {
            reveal: RevealAt::Cloaked,
            set_turn: s.state().turn - 1,
            echo: None,
            revealing: None,
        });
        let slot = jackioh_engine::zones::ZoneSlot {
            player: P1,
            row: Row::Backrow,
            lane: 1,
        };
        assert!(jackioh_engine::zones::place_on_field(
            s.state_mut(),
            &mut card,
            slot,
            jackioh_engine::zones::PlaceOnFieldOptions::default(),
        ));
        let card = s.card(card.id.as_str()).clone();
        assert_eq!(card.wide, None);
        assert_eq!(jackioh_engine::giga::lanes_of(&card), vec![1]);
    }

    #[test]
    fn r5865944_a_play_into_a_lane_whose_span_is_not_open_is_refused_as_legal_actions_leave_it_out() {
        let pawn = json!([{ "def": VANILLA, "position": "ATK", "lane": 4 }]);
        let mut s = board(false, pawn);
        assert!(!lanes_offered(&s).contains(&2));
        let wide = held(&s).id;
        s.expect_refused(|s| s.play(wide.as_str(), json!({ "zone": 2 })));
        assert!(s.hand(P1).iter().any(|card| card.id == wide), "it stays in hand");
    }

    #[test]
    fn r9699000_no_card_that_stacks_is_offered_him() {
        const MONKEY: &str = "classic-077"; // Anti-Magic Monkey: Stack
        const TICKETED: &str = "stinkyscape-009"; // Ticketed: stacks on a permanent anywhere
        for radiant in [false, true] {
            let mut s = crate::scenario(json!({
                "seed": "mr-wide-stack",
                "p1": { "hand": [{ "def": ID, "radiant": radiant }, MONKEY, TICKETED, FILLER],
                        "field": [{ "def": VANILLA, "lane": 4 }], "library": crate::filler(4), "mana": 10 },
                "p2": { "hand": [FILLER], "library": crate::filler(4) },
            }));
            for player in [P1, P2] {
                s.state_mut().players[player].auto_end_turn = Some(false);
            }
            let wide = held(&s).id;
            s.play(wide.as_str(), json!({ "zone": 1 }));
            let plain = s.unit_at(P1, 4).id;

            let monkey = s.hand(P1).into_iter().find(|card| card.def_id == MONKEY).expect("held");
            let lanes: Vec<i32> = jackioh_engine::play_choices::legal_zones_for(s.state(), P1, &monkey, &[])
                .into_iter()
                .map(|zone| zone.lane)
                .collect();
            assert_eq!(lanes, vec![4, 5]);
            s.expect_refused(|s| s.play(MONKEY, json!({ "zone": 1 })));

            assert_eq!(pick::instance_ids(&s.play_targets(TICKETED)), vec![plain]);
            s.expect_refused_with(
                |s| s.play(TICKETED, json!({ "targets": pick::id(&wide) })),
                "not a legal target",
            );
        }
    }

    #[test]
    fn r9699000_prison_does_not_capture_him() {
        const PRISON: &str = "meditative-097-8";
        let mut s = crate::scenario(json!({
            "seed": "mr-wide-prison",
            "p1": { "field": [{ "def": PRISON, "lane": 1 }], "hand": [FILLER], "library": crate::filler(4) },
            "p2": { "hand": [ID, FILLER], "library": crate::filler(4), "mana": 10 },
        }));
        set_param(s.card_mut(PRISON), "chance", 100);
        s.end_turn();
        s.play(ID, json!({ "zone": 2 }));
        let card = s.card(ID).clone();
        assert_eq!(card.controller, P2);
        assert_eq!(jackioh_engine::giga::lanes_of(&card), vec![2, 3, 4]);
    }

    /// Both rows full, he stands from lane 3, where a Dormant Starship tops a full row (R2249000).
    #[test]
    fn r9699000_a_dormant_starship_does_not_top_him() {
        const PIECE: &str = "stinkyscape-048"; // Ultralight Chassis: a Starship Piece
        const TRAP: &str = "core-096"; // My Pawn
        let backrow: Vec<Value> = (1..=5).map(|lane| json!({ "def": TRAP, "lane": lane })).collect();
        let mut s = crate::scenario(json!({
            "seed": "mr-wide-starship",
            "p1": { "field": [{ "def": VANILLA, "lane": 1 }, { "def": VANILLA, "lane": 2 }],
                    "backrow": backrow, "hand": [ID, FILLER], "library": crate::filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        s.state_mut().players[P1].auto_end_turn = Some(false);
        let wide = held(&s).id;
        s.play(wide.as_str(), json!({ "zone": 3 }));
        let state = s.state_mut();
        let mut rng = Rng::new(&state.seed, state.rng_cursor);
        let mut events = Vec::new();
        let mut sink = jackioh_engine::EngineSink::new(&mut *state, &mut events, &mut rng);
        jackioh_engine::starship::fuse_fresh_piece(&mut sink, P1, PIECE);
        assert!(jackioh_engine::starship::dormant_starship_of(s.state(), P1).is_none());
        assert_eq!(s.unit_at(P1, 3).id, wide);
    }

    /// After Silly Silas turns the rings with Mr. Wide at `anchor`: `Some(lane)` if he stands wide there,
    /// `None` if he went home.
    fn after_silas(radiant: bool, anchor: i32, silas: i32, mode: &str) -> Option<i32> {
        let mut s = crate::scenario(json!({
            "seed": "mr-wide-silas",
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, "core-052", FILLER],
                    "library": crate::filler(4), "mana": 10 },
            "p2": { "hand": [FILLER], "library": crate::filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let wide = held(&s).id;
        s.play(wide.as_str(), json!({ "zone": anchor }));
        s.play("core-052", json!({ "zone": silas, "modes": [mode] }));
        let card = s.card(wide.as_str()).clone();
        match card.zone {
            Zone::Field { player, row, lane } => {
                assert!(jackioh_engine::giga::is_wide(&card), "still wide");
                let at = ZoneSlot { player, row, lane };
                assert!(jackioh_engine::giga::Size::Wide.slots(at).is_some(), "its span fits the row at {lane}");
                Some(lane)
            }
            Zone::Hand { .. } => None,
            other => panic!("Mr. Wide went to {other:?}"),
        }
    }

    #[test]
    fn r5865946_under_silly_silas_it_rotates_whole_or_goes_home_on_both_faces() {
        for radiant in [false, true] {
            let modes = ["left", "right"];
            let from_lane_3: Vec<Option<i32>> = modes.iter().map(|mode| after_silas(radiant, 3, 1, mode)).collect();
            assert!(from_lane_3.contains(&None), "one way its span runs off the row: home ({from_lane_3:?})");
            let from_lane_1: Vec<Option<i32>> = modes.iter().map(|mode| after_silas(radiant, 1, 5, mode)).collect();
            assert!(from_lane_1.iter().any(Option::is_some), "a span that fits rotates whole ({from_lane_1:?})");
        }
    }

    /// Fuzz seed 5769 (#7619): taken by FvH #181 Social Engineer's swap, it lands whole at the leftmost span
    /// open on its new side, its own lane's span blocked, and never leaves the game unseen.
    #[test]
    fn r7619009_swapped_to_a_side_whose_same_lane_span_is_blocked_it_lands_at_the_first_open_span() {
        let mut s = crate::scenario(json!({
            "seed": "mr-wide-swapped",
            "p1": { "hand": [ID, FILLER], "library": crate::filler(4), "mana": 10 },
            "p2": { "hand": ["felinorsvshumans-181", FILLER], "library": crate::filler(4), "mana": 10,
                    "field": [{ "def": VANILLA, "position": "ATK", "lane": 5 }] },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        let wide = held(&s).id;
        s.play(wide.as_str(), json!({ "zone": 3 }));
        s.end_turn();
        let engineer = s
            .hand(P2)
            .into_iter()
            .find(|card| card.def_id == "felinorsvshumans-181")
            .expect("Social Engineer is in hand")
            .id;
        s.state_mut().players[P2].mana.current = 10;
        s.play(engineer.as_str(), json!({ "zone": 1 }));
        let card = s.card(wide.as_str()).clone();
        assert_eq!(card.controller, P2);
        assert_eq!(card.zone.z(), ZoneName::Field);
        assert_eq!(jackioh_engine::giga::lanes_of(&card), vec![1, 2, 3]);
        assert_eq!(s.card(engineer.as_str()).controller, P1);
    }
}
