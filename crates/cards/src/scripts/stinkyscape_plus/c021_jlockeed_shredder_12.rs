//! SPEC §8.12 S+ #21 Jlockeed Shredder-12 (R1420, R3535000).
//! Pierce is catalog data (the Radiant face keeps it), so the script is the same for both faces; the
//! shipped catalogs keep the base face's Pierce through v0.6.8b (R767000).
//! Tribute 4 is the play validator's (§6.3, R101), read off `staticFlags.tribute` (R366), lowered 1 by
//! each of its owner's Floats while it waits in hand, never in the deck (R2657002), never below 0
//! (`float_lowers_tribute`, R1841003, as S #86 Prototype-X2's). The end of turn is #13's shape: one
//! `damage_all` per pass (R51, R59), and "twice" is two passes, so every enemy takes two damage
//! instances, the hero last in each (R3553000). Kept for replays (R767000): `script_v0_6_13h` Tribute
//! 3 with the Float line, `script_v0_6_6h` Tribute 2 with no Float, `script_v0_6_5b` Tribute 1.

use jackioh_engine::effects::damage_all;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-021";

/// "Tribute 4" (R101, R366: printed, declared nowhere).
const TRIBUTE: i32 = 4;
const TRIBUTE_V0_6_13C: i32 = 3;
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
            (0..TWICE)
                .map(|_| damage_all(json_as(json!({ "side": "enemy", "amount": amount, "heroes": true }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = shredder(TRIBUTE, true);
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: v0.6.6h to v0.6.13h, Tribute 3, each Float lowering it by 1.
pub fn script_v0_6_13h() -> CardScripts {
    let base = shredder(TRIBUTE_V0_6_13C, true);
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
    use jackioh_engine::testkit::*;

    use crate::{next_turn_of, scenario};

    const VANILLA: &str = "stand-in (1) 4/4 R12/12";
    const FILLER: &str = "core-005"; // Stockpile: a Spell, p1's spare card (§2.5)

    fn hits(s: &Scenario) -> Vec<(String, i32)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::Damage { target_id, amount, .. } => Some((target_id.clone(), *amount)),
                _ => None,
            })
            .collect()
    }

    fn shredder_board(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": {
                "field": [{ "def": ID, "radiant": radiant }],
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
            assert!(def.radiant.text.starts_with("Tribute 4, Pierce\n"), "{}", def.radiant.text);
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
                "p1": { "field": [{ "def": VANILLA, "radiant": true }], "hand": [FILLER], "library": [FILLER] },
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
                    "hand": [{ "def": ID, "radiant": radiant }],
                    "field": [VANILLA, VANILLA, VANILLA, VANILLA],
                    "library": [FILLER],
                },
                "p2": { "hand": [FILLER], "library": [FILLER] },
            }))
        }

        #[test]
        fn r101_it_needs_tribute_4_on_both_faces() {
            for radiant in [false, true] {
                let mut s = to_play(radiant);
                assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE);
                let three = [1, 2, 3].map(|lane| s.unit_at(PlayerId::P1, lane).id);
                let four = [1, 2, 3, 4].map(|lane| s.unit_at(PlayerId::P1, lane).id);
                s.expect_refused(|s| s.play(ID, json!({ "zone": 5 })));
                s.expect_refused(|s| s.play(ID, json!({ "zone": 5, "tributes": three })));
                s.play(ID, json!({ "zone": 5, "tributes": four }));
                s.expect_in_zone(ID, "field");
                for id in &four {
                    s.expect_in_zone(id.as_str(), "graveyard");
                }
            }
        }

        /// R1841003, R2657002: each of its owner's Floats lowers its Tribute by 1 while it waits in hand,
        /// never in the deck, never below 0; a lowered Tribute 3 is paid by three Units.
        #[test]
        fn r1841003_each_float_lowers_its_tribute_by_1_in_hand_never_in_the_deck() {
            for radiant in [false, true] {
                let mut s = scenario(json!({
                    "p1": {
                        "hand": [{ "def": ID, "radiant": radiant }, FILLER],
                        "field": [VANILLA, VANILLA, VANILLA],
                        "library": [FILLER, FILLER, FILLER, FILLER, { "def": ID, "radiant": radiant }],
                        "mana": 2,
                    },
                    "p2": { "hand": [FILLER], "library": [FILLER, FILLER, FILLER, FILLER] },
                }));
                let in_hand = s
                    .hand(PlayerId::P1)
                    .into_iter()
                    .find(|card| card.def_id == ID)
                    .expect("the Shredder in hand")
                    .id;
                let in_deck = s
                    .pile(PlayerId::P1, "library")
                    .into_iter()
                    .find(|card| card.def_id == ID)
                    .expect("the Shredder in the deck")
                    .id;
                let tribute = |s: &Scenario, id: &str| tribute_cost_of(s.state(), s.card(id));
                s.end_turn();
                assert_eq!(
                    (tribute(&s, &in_hand), tribute(&s, &in_deck)),
                    (TRIBUTE - 1, TRIBUTE),
                    "radiant {radiant}"
                );
                next_turn_of(&mut s, PlayerId::P1);
                assert_eq!(tribute(&s, &in_hand), TRIBUTE - 1, "radiant {radiant}");
                let three = [1, 2, 3].map(|lane| s.unit_at(PlayerId::P1, lane).id);
                s.play(&in_hand, json!({ "zone": 4, "tributes": three }));
                s.expect_in_zone(&in_hand, "field");
            }
        }

        #[test]
        fn r767000_the_script_kept_for_v0_6_13h_needs_tribute_3_and_a_float_lowers_it() {
            crate::under_kept(ID, script_v0_6_13h(), || {
                let mut s = to_play(false);
                assert_eq!(tribute_cost_of(s.state(), s.card(ID)), TRIBUTE_V0_6_13C);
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
