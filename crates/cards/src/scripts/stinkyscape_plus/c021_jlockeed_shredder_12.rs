//! SPEC §8.12 S+ #21 Jlockeed Shredder-12 (R1420, R3535000, R62, R42).
//! Pierce is catalog data (the Radiant face keeps it), so the script is the same for both faces; the
//! shipped catalogs keep the base face's Pierce through v0.6.8b (R767000).
//! Tribute 3 is the play validator's (§6.3, R101), read off `staticFlags.tribute` (R366). Until #9280 it was
//! 4, lowered 1 by each of its owner's Floats while it waited in hand, never in the deck (R2657002), never
//! below 0 (`float_lowers_tribute`, R1841003). The end of turn is #13's shape: one
//! `damage_all` per pass (R51, R59), and "twice" is two passes, so every enemy takes two damage
//! instances, the hero last in each (R3553000). Kept for replays (R767000): `script_v0_6_13h` Tribute
//! 3 with the Float line, `script_v0_6_6h` Tribute 2 with no Float, `script_v0_6_5b` Tribute 1.

use jackioh_engine::effects::damage_all;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-021";

/// "Tribute 3" (R101, R366: printed, declared nowhere).
const TRIBUTE: i32 = 3;
const TRIBUTE_BEFORE_9280: i32 = 4;
const TRIBUTE_V0_6_6H: i32 = 2;
const TRIBUTE_V0_6_5B: i32 = 1;
/// "twice": two end-of-turn passes over every enemy (R3553000, R1748003).
const TWICE: i32 = 2;

/// R3553000: two `damage_all` passes of `damage`, one instance per enemy unit and the hero last (R51,
/// R59); `tribute` to play it, `float`: whether the Float line is printed, a hand trigger (R1841003).
fn shredder(tribute: i32, float: bool) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            tribute: Some(tribute),
            ..StaticFlags::default()
        }),
        hand_triggers: if float {
            vec![float_lowers_tribute("stinkyscapeplus-021-float-hand")]
        } else {
            vec![]
        },
        end_of_turn: Some(hook(|ctx| {
            let amount = param(&*ctx, "damage");
            (0..param_or(&*ctx, "times", TWICE))
                .map(|_| damage_all(json_as(json!({ "side": "enemy", "amount": amount, "heroes": true }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = shredder(TRIBUTE, false);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

pub fn script_before_9280() -> CardScripts {
    let base = shredder(TRIBUTE_BEFORE_9280, true);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: v0.6.6h to v0.6.13h, Tribute 3, each Float lowering it by 1.
pub fn script_v0_6_13h() -> CardScripts {
    let base = shredder(TRIBUTE, true);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: v0.6.5b to v0.6.6h, Tribute 2 with no Float.
pub fn script_v0_6_6h() -> CardScripts {
    let base = shredder(TRIBUTE_V0_6_6H, false);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: through v0.6.5b, Tribute 1.
pub fn script_v0_6_5b() -> CardScripts {
    let base = shredder(TRIBUTE_V0_6_5B, false);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

// S+ #21 Jlockeed Shredder-12 — SPEC §8.12 row S+ 21 (R3553000; R51, R59, R101, R366, R1841003).
#[cfg(test)]
mod tests {
    use super::*;
    use jackioh_engine::play_choices::tribute_cost_of;
    use crate::testing::*;

    fn hits(s: &Scenario) -> Vec<(String, i32)> {
        collect_events!(s.last_events(), GameEvent::Damage { target_id, amount, .. } => (target_id.clone(), *amount))
    }

    fn shredder_board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "field": [card_spec(ID, radiant)],
                "hand": [FILLER],
                "library": [FILLER]
            },
            "p2": {
                "field": [
                    { "def": VANILLA, "radiant": true, "lane": 1 },
                    { "def": VANILLA, "radiant": true, "lane": 2 },
                ],
                "hand": [FILLER],
                "library": [FILLER]
            }
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn issue_4353_the_base_face_has_no_pierce_and_the_radiant_face_keeps_it() {
            let def = crate::card_def(ID);
            assert!(def.base.keywords.iter().all(|keyword| keyword.kind() != KeywordKind::Pierce));
            assert!(!def.base.text.contains("Pierce"), "{}", def.base.text);
            assert!(def.radiant.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Pierce));
            assert!(def.radiant.text.starts_with("Tribute 3, Pierce\n"), "{}", def.radiant.text);
        }

        #[test]
        fn r3553000_twice_is_two_damage_instances_per_enemy_the_hero_last_each_time() {
            let mut s = shredder_board(false);

            s.end_turn();

            let hits = hits(&s);
            assert_eq!(hits.iter().map(|hit| hit.1).collect::<Vec<_>>(), vec![2, 2, 2, 2, 2, 2]);
            let heroes: Vec<usize> = hits
                .iter()
                .enumerate()
                .filter(|(_, hit)| hit.0 == "hero-p2")
                .map(|(at, _)| at)
                .collect();
            assert_eq!(heroes, vec![2, 5]);
            for lane in [1, 2] {
                let id = s.unit(PlayerId::P2, lane).expect("still standing").id;
                s.expect_stats(id.as_str(), json!({ "health": 8, "maxHealth": 12 }));
            }
            s.expect_health(PlayerId::P2, 26);
            s.expect_health(PlayerId::P1, 30);
            s.expect_in_zone(ID, "field");
        }

        #[test]
        fn r3553000_a_unit_the_first_pass_kills_still_takes_the_second_r59() {
            let mut s = scenario(json!({
                "p1": { "field": [ID], "hand": [FILLER], "library": [FILLER] },
                "p2": { "field": ["core-020"], "hand": [FILLER], "library": [FILLER] },
            }));
            s.end_turn();
            let unit = s.card("core-020").id.clone();
            assert_eq!(hits(&s).iter().filter(|hit| hit.0 == unit).count(), 2);
            s.expect_in_zone("core-020", "graveyard");
            s.expect_health(PlayerId::P2, 26);
        }

        #[test]
        fn opponents_end_of_turn_is_silent() {
            let mut s = scenario(json!({
                "p1": { "field": [card_spec(VANILLA, true)], "hand": [FILLER], "library": [FILLER] },
                // The Shredder belongs to the player who is NOT ending a turn here.
                "p2": { "field": [ID], "hand": [FILLER], "library": [FILLER] }
            }));

            s.end_turn();

            s.expect_health(PlayerId::P1, 30);
            assert_eq!(
                s.events()
                    .iter()
                    .filter(|event| event.event_type() == GameEventType::Damage)
                    .count(),
                0
            );
        }

        fn to_play(radiant: bool) -> Scenario {
            scenario(json!({
                "p1": {
                    "hand": [card_spec(ID, radiant)],
                    "field": [VANILLA, VANILLA, VANILLA, VANILLA],
                    "library": [FILLER],
                },
                "p2": { "hand": [FILLER], "library": [FILLER] },
            }))
        }

        #[test]
        fn r101_it_needs_tribute_3_on_both_faces() {
            for radiant in [false, true] {
                let mut s = to_play(radiant);
                assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE);
                let two = [1, 2].map(|lane| s.unit_at(PlayerId::P1, lane).id);
                let three = [1, 2, 3].map(|lane| s.unit_at(PlayerId::P1, lane).id);
                s.expect_refused(|s| s.play(ID, json!({ "zone": 5 })));
                s.expect_refused(|s| s.play(ID, json!({ "zone": 5, "tributes": two })));
                s.play(ID, json!({ "zone": 5, "tributes": three }));
                s.expect_in_zone(ID, "field");
                for id in &three {
                    s.expect_in_zone(id.as_str(), "graveyard");
                }
                assert!(s.unit(PlayerId::P1, 4).is_some(), "the fourth Unit stays");
            }
        }

        /// One Shredder in hand and one in the deck, beside three Units, after p1's turn ended on a Float.
        fn floated(radiant: bool) -> (Scenario, [String; 2]) {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [card_spec(ID, radiant), FILLER],
                    "field": [VANILLA, VANILLA, VANILLA],
                    "library": [FILLER, FILLER, FILLER, FILLER, card_spec(ID, radiant)],
                    "mana": 2,
                },
                "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER, FILLER] },
            }));
            let of = |pile: Vec<CardInstance>| -> String {
                pile.into_iter().find(|card| card.def_id == ID).expect("a Shredder").id
            };
            let cards = [of(s.hand(PlayerId::P1)), of(s.pile(PlayerId::P1, "library"))];
            s.end_turn();
            (s, cards)
        }

        /// R1841003, R2657002, R767000: until #9280 each of its owner's Floats lowered its Tribute 4 by 1 while
        /// it waited in hand, never in the deck, never below 0; a lowered Tribute 3 is paid by three Units.
        #[test]
        fn r1841003_in_the_kept_script_each_float_lowers_its_tribute_by_1_in_hand_never_in_the_deck() {
            crate::under_kept(ID, script_before_9280(), || {
                for radiant in [false, true] {
                    let (mut s, [in_hand, in_deck]) = floated(radiant);
                    let tribute = |s: &Scenario, id: &str| tribute_cost_of(s.state(), s.card(id));
                    assert_eq!(
                        (tribute(&s, &in_hand), tribute(&s, &in_deck)),
                        (TRIBUTE_BEFORE_9280 - 1, TRIBUTE_BEFORE_9280),
                        "radiant {radiant}"
                    );
                    next_turn_of(&mut s, PlayerId::P1);
                    assert_eq!(tribute(&s, &in_hand), TRIBUTE_BEFORE_9280 - 1, "radiant {radiant}");
                    let three = [1, 2, 3].map(|lane| s.unit_at(PlayerId::P1, lane).id);
                    s.play(&in_hand, json!({ "zone": 4, "tributes": three }));
                    s.expect_in_zone(&in_hand, "field");
                }
            });
        }

        /// R1841003: since #9280 it has no Float line, so its Tribute stays 3.
        #[test]
        fn r1841003_no_float_lowers_its_tribute() {
            for radiant in [false, true] {
                let (s, cards) = floated(radiant);
                for id in &cards {
                    assert_eq!(tribute_cost_of(s.state(), s.card(id)), TRIBUTE, "radiant {radiant}");
                }
            }
        }

        #[test]
        fn r767000_the_script_kept_for_v0_6_13h_needs_tribute_3_and_a_float_lowers_it() {
            crate::under_kept(ID, script_v0_6_13h(), || {
                let mut s = to_play(false);
                assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE);
                assert!(!script_v0_6_13h().base.hand_triggers.is_empty(), "its Float");
                let two = [1, 2].map(|lane| s.unit_at(PlayerId::P1, lane).id);
                let three = [1, 2, 3].map(|lane| s.unit_at(PlayerId::P1, lane).id);
                s.expect_refused(|s| s.play(ID, json!({ "zone": 5, "tributes": two })));
                s.play(ID, json!({ "zone": 5, "tributes": three }));
                s.expect_in_zone(ID, "field");
                assert!(s.unit(PlayerId::P1, 4).is_some(), "the fourth Unit stays");
            });
        }

        #[test]
        fn r767000_the_script_kept_for_v0_6_6h_needs_tribute_2_and_no_float_lowers_it() {
            crate::under_kept(ID, script_v0_6_6h(), || {
                let mut s = to_play(false);
                assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE_V0_6_6H);
                assert!(script_v0_6_6h().base.hand_triggers.is_empty(), "no Float");
                let [first, second] = [1, 2].map(|lane| s.unit_at(PlayerId::P1, lane).id);
                s.expect_refused(|s| s.play(ID, json!({ "zone": 5, "tributes": [first.as_str()] })));
                s.play(ID, json!({ "zone": 5, "tributes": [first.as_str(), second.as_str()] }));
                s.expect_in_zone(ID, "field");
                assert!(s.unit(PlayerId::P1, 3).is_some(), "the third Unit stays");
            });
        }

        #[test]
        fn r767000_the_script_kept_for_v0_6_5b_needs_tribute_1() {
            crate::under_kept(ID, script_v0_6_5b(), || {
                let mut s = to_play(false);
                assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE_V0_6_5B);
                let first = s.unit_at(PlayerId::P1, 1).id;
                s.play(ID, json!({ "zone": 5, "tributes": [first.as_str()] }));
                s.expect_in_zone(ID, "field");
                s.expect_in_zone(first.as_str(), "graveyard");
                assert!(s.unit(PlayerId::P1, 2).is_some(), "the second Unit stays");
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3553000_the_radiant_face_deals_4_twice() {
            let mut s = shredder_board(true);

            s.end_turn();

            let hits = hits(&s);
            assert_eq!(hits.iter().map(|hit| hit.1).collect::<Vec<_>>(), vec![4, 4, 4, 4, 4, 4]);
            for lane in [1, 2] {
                let id = s.unit(PlayerId::P2, lane).expect("still standing").id;
                s.expect_stats(id.as_str(), json!({ "health": 4, "maxHealth": 12 }));
            }
            s.expect_health(PlayerId::P2, 22);
            s.expect_health(PlayerId::P1, 30);
        }
    }
}
