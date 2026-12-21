//! SPEC §8.11 TG #28 Occidental (§3, §3.1, R446, R653, R1420, R2194000, R2196003, R3546001, R8566008, R13).
//! C+ #24 Crushing Walls' sweep on the enemy's permanents in the rightmost lane (`UNIT_ZONES`; §3: lanes run
//! left to right from each owner's seat), Radiant the two rightmost (R8566008), each zone's top card in both
//! rows, passing a Unit standing on an Ivory Tower as its play resolves (R446, R653). A GIGA covering a swept
//! lane is in it (R3546001). Before #8566 the base face swept both sides, itself included (R2196003), kept for
//! replays.

use jackioh_engine::prelude::*;

pub const ID: &str = "traininggrounds-028";

/// The rightmost lane, the board's last (§3.1, R2196003).
const RIGHTMOST: i32 = UNIT_ZONES;
/// R8566008: the lanes each face sweeps, counted from the rightmost.
const BASE_LANES: i32 = 1;
const RADIANT_LANES: i32 = 2;

/// `lanes`: how many lanes, counted in from the rightmost, the sweep reaches.
fn sweep(side: ScopeSide, lanes: i32) -> Script {
    let in_the_lane = move |ctx: &mut EffectContext<'_>| -> Vec<String> {
        cards_in_scope(ctx, &json_as(json!({ "side": side, "rows": ["units", "backrow"] })))
            .into_iter()
            .filter(|card| !is_carried(&*ctx.state, card))
            // R3546001: a GIGA covering a swept lane is in it.
            .filter(|card| lanes_of(card).iter().any(|lane| *lane > RIGHTMOST - lanes))
            .map(|card| card.id.clone())
            .collect()
    };
    Script {
        cry: Some(hook(move |_ctx| {
            vec![for_each_card(ForEachCardArgs {
                cards: Arc::new(in_the_lane),
                each: Arc::new(|instance_id: &str| {
                    destroy(json_as(json!({ "target": { "of": "instance", "instanceId": instance_id } })))
                }),
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: sweep(ScopeSide::Enemy, BASE_LANES),
        radiant: sweep(ScopeSide::Enemy, RADIANT_LANES),
    }
}

/// Before Vainglorious Balance Changes II (#8566): base swept both sides' rightmost lane, Radiant the
/// enemy's; kept for replays.
pub fn script_before_balance_vg_ii() -> CardScripts {
    CardScripts {
        base: sweep(ScopeSide::Any, BASE_LANES),
        radiant: sweep(ScopeSide::Enemy, BASE_LANES),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const OCCIDENTAL: &str = super::ID;
    const LANE: i32 = super::RIGHTMOST;
    const BODY: &str = "core-008";
    const FIELD_SPELL: &str = "core-064";
    const TRAP: &str = "core-060";
    const FLAGBEARER: &str = "classicplus-046"; // Felinor Flagbearer: Death: shuffle a Felinor Flagbearer Prime into your deck
    const PRIME: &str = "classicplus-046-1";
    const GIGA_BODY: &str = "stand-in (1) 4/4 GIGA R12/12";
    const AIRBLAST_DRILL: &str = "stinkyscapeplus-052"; // Airblast Drill: a printed GIGA Field Spell

    /// Both sides hold Mr. Vanillas and backrow cards in lanes 2 and 5, p1's lane-5 one a face-down Trap.
    fn swept(radiant: bool, zone: i32) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": OCCIDENTAL, "radiant": radiant }, FILLER],
                "field": [{ "def": BODY, "lane": 2 }, { "def": BODY, "lane": LANE }],
                "backrow": [{ "def": FIELD_SPELL, "lane": 2 }, { "def": TRAP, "lane": LANE, "faceUp": false }],
            },
            "p2": {
                "hand": [FILLER],
                "field": [{ "def": BODY, "lane": 2 }, { "def": BODY, "lane": LANE }],
                "backrow": [{ "def": FIELD_SPELL, "lane": 2 }, { "def": FIELD_SPELL, "lane": LANE }],
            },
        }));
        s.play(OCCIDENTAL, json!({ "zone": zone }));
        s
    }

    fn holds(s: &Scenario, player: PlayerId, lane: i32) -> (bool, bool) {
        (s.unit(player, lane).is_some(), s.backrow(player, lane).is_some())
    }

    mod base {
        use super::*;

        #[test]
        fn r8566008_only_the_enemy_s_lane_5_unit_and_backrow_card_are_destroyed() {
            let s = swept(false, 1);
            assert_eq!(holds(&s, P1, LANE), (true, true));
            assert_eq!(holds(&s, P2, LANE), (false, false));
        }

        #[test]
        fn r2196003_lanes_1_to_4_are_untouched() {
            let s = swept(false, 1);
            assert!(s.unit(P1, 1).is_some_and(|card| card.def_id == OCCIDENTAL));
            assert_eq!(holds(&s, P1, 2), (true, true));
            assert_eq!(holds(&s, P2, 2), (true, true));
        }

        #[test]
        fn r3546001_a_giga_anchored_in_lane_4_dies_in_both_rows() {
            let mut s = scenario(json!({
                "p1": { "hand": [OCCIDENTAL, FILLER] },
                "p2": {
                    "hand": [FILLER],
                    "field": [{ "def": GIGA_BODY, "lane": LANE - 1 }],
                },
            }));
            let giga = s.unit(P2, LANE - 1).expect("setup").id;
            s.play(OCCIDENTAL, json!({ "zone": 1 }));
            s.expect_in_zone(&giga, "graveyard");
            let mut s = scenario(json!({
                "p1": { "hand": [OCCIDENTAL, FILLER] },
                "p2": { "hand": [FILLER], "backrow": [{ "def": AIRBLAST_DRILL, "lane": LANE - 1 }] },
            }));
            let drill = s.backrow(P2, LANE - 1).expect("setup").id;
            s.play(OCCIDENTAL, json!({ "zone": 1 }));
            s.expect_in_zone(&drill, "graveyard");
        }

        #[test]
        fn r3546001_a_giga_in_lanes_3_and_4_survives() {
            let mut s = scenario(json!({
                "p1": { "hand": [OCCIDENTAL, FILLER] },
                "p2": { "hand": [FILLER], "field": [{ "def": GIGA_BODY, "lane": LANE - 2 }] },
            }));
            let giga = s.unit(P2, LANE - 2).expect("setup").id;
            s.play(OCCIDENTAL, json!({ "zone": 1 }));
            s.expect_in_zone(&giga, "field");
        }

        #[test]
        fn s6_1_an_indestructible_one_stays() {
            let mut s = scenario(json!({
                "p1": { "hand": [OCCIDENTAL, FILLER] },
                "p2": { "hand": [FILLER], "field": [{ "def": ROCK, "lane": LANE }] },
            }));
            s.play(OCCIDENTAL, json!({ "zone": 1 }));
            assert!(s.unit(P2, LANE).is_some_and(|card| card.def_id == ROCK));
        }

        #[test]
        fn r13_a_card_beneath_a_stack_in_lane_5_resumes() {
            let mut s = scenario(json!({
                "p1": { "hand": [OCCIDENTAL, FILLER] },
                "p2": { "hand": [FILLER], "field": [{ "def": BODY, "lane": LANE }, { "def": FIENDER, "lane": LANE, "stack": true }] },
            }));
            s.play(OCCIDENTAL, json!({ "zone": 1 }));
            assert!(s.unit(P2, LANE).is_some_and(|card| card.def_id == BODY));
        }

        #[test]
        fn r8566008_played_into_lane_5_it_spares_itself() {
            let mut s = scenario(json!({
                "p1": { "hand": [OCCIDENTAL, FILLER] },
                "p2": { "hand": [FILLER], "field": [{ "def": BODY, "lane": LANE }, { "def": BODY, "lane": LANE - 1 }] },
            }));
            s.play(OCCIDENTAL, json!({ "zone": LANE }));
            s.expect_in_zone(OCCIDENTAL, "field");
            assert!(s.unit(P2, LANE).is_none());
            assert!(s.unit(P2, LANE - 1).is_some(), "the base face sweeps one lane");
        }

        #[test]
        fn s4_5_a_destroyed_card_s_death_fires() {
            let mut s = scenario(json!({
                "p1": { "hand": [OCCIDENTAL, FILLER] },
                "p2": { "hand": [FILLER], "library": [FILLER], "field": [{ "def": FLAGBEARER, "lane": LANE }] },
            }));
            s.play(OCCIDENTAL, json!({ "zone": 1 }));
            assert!(s.pile(P2, "library").iter().any(|card| card.def_id == PRIME));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3546001_destroys_only_the_enemy_giga_in_lanes_4_and_5() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [{ "def": OCCIDENTAL, "radiant": true }, FILLER],
                    "field": [{ "def": GIGA_BODY, "lane": LANE - 1 }],
                },
                "p2": { "hand": [FILLER], "field": [{ "def": GIGA_BODY, "lane": LANE - 1 }] },
            }));
            let mine = s.unit(P1, LANE - 1).expect("setup").id;
            let theirs = s.unit(P2, LANE - 1).expect("setup").id;
            s.play(OCCIDENTAL, json!({ "zone": 1 }));
            s.expect_in_zone(&mine, "field");
            s.expect_in_zone(&theirs, "graveyard");
        }

        #[test]
        fn r2196003_an_18_10_that_destroys_only_the_enemy_s_lane_5_cards() {
            let mut s = swept(true, 1);
            s.expect_stats(OCCIDENTAL, json!({ "attack": 18, "health": 10 }));
            assert_eq!(holds(&s, P2, LANE), (false, false));
            assert_eq!(holds(&s, P1, LANE), (true, true));
            assert_eq!(holds(&s, P2, 2), (true, true));
        }

        #[test]
        fn r8566008_it_sweeps_the_enemy_s_two_rightmost_lanes_and_leaves_lane_3() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [{ "def": OCCIDENTAL, "radiant": true }, FILLER],
                    "field": [{ "def": BODY, "lane": LANE - 1 }],
                },
                "p2": {
                    "hand": [FILLER],
                    "field": [{ "def": BODY, "lane": LANE - 2 }, { "def": BODY, "lane": LANE - 1 }],
                    "backrow": [{ "def": FIELD_SPELL, "lane": LANE - 1 }],
                },
            }));
            s.play(OCCIDENTAL, json!({ "zone": 1 }));
            assert_eq!(holds(&s, P2, LANE - 1), (false, false));
            assert!(s.unit(P2, LANE - 2).is_some());
            assert!(s.unit(P1, LANE - 1).is_some(), "its own side is spared");
        }

        #[test]
        fn r8566008_a_giga_in_lanes_3_and_4_dies() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": OCCIDENTAL, "radiant": true }, FILLER] },
                "p2": { "hand": [FILLER], "field": [{ "def": GIGA_BODY, "lane": LANE - 2 }] },
            }));
            let giga = s.unit(P2, LANE - 2).expect("setup").id;
            s.play(OCCIDENTAL, json!({ "zone": 1 }));
            s.expect_in_zone(&giga, "graveyard");
        }

        #[test]
        fn r2196003_played_into_lane_5_it_spares_itself() {
            let mut s = scenario(json!({
                "p1": { "hand": [{ "def": OCCIDENTAL, "radiant": true }, FILLER] },
                "p2": { "hand": [FILLER], "field": [{ "def": BODY, "lane": LANE }] },
            }));
            s.play(OCCIDENTAL, json!({ "zone": LANE }));
            s.expect_in_zone(OCCIDENTAL, "field");
            assert!(s.unit(P2, LANE).is_none());
        }
    }

    mod before_balance_vg_ii {
        use super::*;

        #[test]
        fn r2196003_the_kept_base_face_destroys_both_sides_lane_5_cards_face_down_included() {
            crate::under_kept(super::super::ID, super::super::script_before_balance_vg_ii(), || {
                let s = swept(false, 1);
                assert_eq!(holds(&s, P1, LANE), (false, false));
                assert_eq!(holds(&s, P2, LANE), (false, false));
            });
        }

        #[test]
        fn r2196003_the_kept_base_face_played_into_lane_5_destroys_itself_as_well() {
            crate::under_kept(super::super::ID, super::super::script_before_balance_vg_ii(), || {
                let mut s = scenario(json!({
                    "p1": { "hand": [OCCIDENTAL, FILLER] },
                    "p2": { "hand": [FILLER], "field": [{ "def": BODY, "lane": LANE }] },
                }));
                s.play(OCCIDENTAL, json!({ "zone": LANE }));
                s.expect_in_zone(OCCIDENTAL, "graveyard");
            });
        }
    }
}
