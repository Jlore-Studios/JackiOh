//! #52 Silly Silas (SPEC §8.3, §3.1's rotation-topology ruling, §3.2, §6.3 Rotate; R4, R11, R12,
//! R14, R33, R78, R81, R88, R3837000, R3837001, R3837002, R4353025, R360, R64, R7203012, R4353021, R767000).
//! Both faces stay with their player (R4353025); every Cry Overloads (`mana`, R7203012, R4353021);
//! `script_before_7203` keeps "Float reduces cost" (§6.2, R1563000, R464).
//! `script_v0_6_8b` keeps the base face summoned for the opponent, no Float, for the replays v0.6.2d through
//! v0.6.8d (R3837000, the `summonForOpponent` flag; the zone the play named when none was open, R3837001; the
//! Cry stays the player's, "left" and "right" from their seat, R3837002; a GIGA one takes their leftmost
//! four-zone fit, else the zone the play named, R6383000), `script_v0_6_2c` the scripts through
//! v0.6.2c (R767000). A face-down play by a lent Cloaked (M #45) of the v0.6.8b base face is set on the
//! player's own side (R4265000).
//! The direction is a play-time choice, not a prompt: R81 names this card and §10.6 says no Core card opens
//! a `direction` prompt, so the script declares `modes` and `chosen_options(ctx)` reads `ctx.modes`.
//! The rotation is `subsystems/rotation.rs`'s (R14), not in the effects barrel (CLAUDE.md rule 5); the
//! `rotate` verb wraps it with the controller's perspective and the running face's `radiant`, so both faces
//! share one hook.
//!   * both rings turn together, read whole before anything is placed (§3.1); a Stack travels whole
//!     (§3.2, R13); a card never leaves the field, so R78's reset never runs and damage travels;
//!   * a crossing card enters summoning sick (R171); `controller` changes and `owner` does not (R12,
//!     R747), and a face-down trap is read by its new controller (R33);
//!   * a Reborn-reserved destination bounces the card to its controller's hand (R88): the hand cap
//!     applies (R4) and a unit token ceases to exist (R11); a Locked one takes the card (R831000, #831);
//!   * radiant turns an OUTBOUND crossing into that bounce at `cost_override: 0` (R65).

use jackioh_engine::prelude::*;

pub const ID: &str = "core-052";

/// R81: the declared direction, enumerated by `legal_actions` and answered in the `play` action.
const DIRECTIONS: [&str; 2] = ["left", "right"];

fn direction_decl() -> ModeDecl {
    ModeDecl {
        kind: PromptKind::Direction,
        options: DIRECTIONS.iter().map(|direction| direction.to_string()).collect(),
    }
}

/// `chosen_options(ctx)` reads a prompt answer's mode, then `ctx.modes` (an Echo repeat too); R90: a play
/// carrying no direction fizzles rather than guess a side.
fn direction_of(ctx: &EffectContext<'_>) -> Option<&'static str> {
    let chosen = chosen_options(ctx);
    let picked = chosen.first().map(String::as_str);
    DIRECTIONS.iter().copied().find(|direction| Some(*direction) == picked)
}

fn silas(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    match direction_of(ctx) {
        None => vec![],
        Some(direction) => vec![rotate(json_as(json!({ "direction": direction })))],
    }
}

fn silas_overloading(ctx: &mut EffectContext<'_>) -> Vec<Effect> {
    let mut effects = silas(ctx);
    effects.push(next_turn_mana(json_as(json!({ "amount": -param(&*ctx, "mana") }))));
    effects
}

/// Both faces; the base summoned for the opponent when `for_opponent` (R3837000), "Float reduces cost" on
/// both when `float` (R4353025), a hand trigger (R1563000).
fn silly_silas(for_opponent: bool, float: bool, overload: bool) -> CardScripts {
    let cry = || {
        if overload {
            hook(silas_overloading)
        } else {
            hook(silas)
        }
    };
    let hand_triggers = || {
        if float {
            vec![float_reduces_cost("silly-silas-float-hand")]
        } else {
            vec![]
        }
    };
    CardScripts {
        base: Script {
            modes: vec![direction_decl()],
            cry: Some(cry()),
            hand_triggers: hand_triggers(),
            static_flags: for_opponent.then(|| StaticFlags {
                summon_for_opponent: Some(true),
                ..StaticFlags::default()
            }),
            ..Script::default()
        },
        // Same hook: the radiant difference is `ctx.radiant`, read by the rotation subsystem (R14, R747).
        radiant: Script {
            modes: vec![direction_decl()],
            cry: Some(cry()),
            hand_triggers: hand_triggers(),
            ..Script::default()
        },
    }
}

pub fn script() -> CardScripts {
    silly_silas(false, false, true)
}

pub fn script_before_7203() -> CardScripts {
    silly_silas(false, true, false)
}

/// R767000: v0.6.2d through v0.6.8d: base face summoned for the opponent, no Float; `KEPT_SCRIPTS` folds
/// those replays under it.
pub fn script_v0_6_8b() -> CardScripts {
    silly_silas(true, false, false)
}

/// R767000: through v0.6.2c both faces stayed with their player; `KEPT_SCRIPTS` folds them under it.
pub fn script_v0_6_2c() -> CardScripts {
    silly_silas(false, false, false)
}

// The ring, from p1's seat (§3.1): p1 lanes 1→5, then p2 lanes 5→1, back to p1 lane 1; "right" is one step
// forward along it, "left" one back. Boards give p1 `MANA`, room for his (4) and more.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    const MANA: i32 = 10;

    fn backrow_at(s: &Scenario, player: PlayerId, lane: i32) -> CardInstance {
        s.backrow(player, lane)
            .unwrap_or_else(|| panic!("no backrow card in {}'s lane {lane}", player.as_str()))
            .clone()
    }

    fn slot_of(card: &CardInstance) -> String {
        match &card.zone {
            Zone::Field { player, row, lane } => format!("{} {} {}", player.as_str(), row.as_str(), lane),
            other => other.z().as_str().to_string(),
        }
    }

    /// Locks a unit zone with the engine's own `lock_zone`: `SideSetup` has no `locks` option.
    fn lock_unit_zone(s: &mut Scenario, player: PlayerId, lane: i32) {
        lock_zone(
            s.state_mut(),
            ZoneSlot {
                player,
                row: Row::Units,
                lane,
            },
        );
    }

    fn landed(s: &Scenario) -> (PlayerId, i32) {
        s.last_events()
            .iter()
            .find_map(|event| match event {
                GameEvent::Summoned { player, def_id, lane, .. } if def_id == "core-052" => Some((*player, *lane)),
                _ => None,
            })
            .expect("Silas was summoned")
    }

    fn price_of(s: &Scenario, id: &str) -> i32 {
        jackioh_engine::mana::effective_cost(s.state(), s.card(id), jackioh_engine::mana::CostOptions::default())
    }

    /// No zone is Locked as he arrives, and nothing is Locked after the Rotate.
    #[test]
    fn issue_3837_neither_face_has_crater_and_no_zone_is_locked() {
        for radiant in [false, true] {
            let def = crate::card_def("core-052");
            let face = if radiant { &def.radiant } else { &def.base };
            assert!(face.keywords.is_empty(), "radiant {radiant}");
            let mut s = scenario(json!({ "p1": { "hand": [{ "def": "core-052", "radiant": radiant }], "mana": MANA } }));

            s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));

            assert_eq!(s.state().players.p1.locks.units, vec![false; 5]);
            assert_eq!(s.state().players.p2.locks.units, vec![false; 5]);
            assert!(
                !s.last_events()
                    .iter()
                    .any(|event| event.event_type() == GameEventType::Locked)
            );
        }
    }

    mod n52_silly_silas_stays_with_its_player_and_overloads_r4353025_r7203012 {
        use super::*;

        const PRINTED: i32 = 4;
        const OVERLOAD: i32 = 3;

        const FILLER: &str = "core-005"; // Stockpile: a card kept in hand

        /// p1 holds Silas and has one in the deck, with `mana` left to Float.
        fn floating(mana: i32, radiant: bool) -> (Scenario, String, String) {
            let s = scenario(json!({
                "p1": {
                    "hand": [{ "def": "core-052", "radiant": radiant }, FILLER],
                    "library": [{ "def": "core-052", "radiant": radiant }, FILLER, FILLER],
                    "mana": mana,
                },
                "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
            }));
            let hand = s.hand(P1).into_iter().find(|card| card.def_id == "core-052").map(|card| card.id).unwrap_or_default();
            let deck = s.pile(P1, "library").into_iter().find(|card| card.def_id == "core-052").map(|card| card.id).unwrap_or_default();
            (s, hand, deck)
        }

        #[test]
        fn r4353025_both_faces_land_where_the_play_named_and_stay_with_their_player() {
            for radiant in [false, true] {
                let mut s = scenario(json!({ "p1": { "hand": [{ "def": "core-052", "radiant": radiant }], "mana": MANA } }));

                s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));

                assert_eq!(landed(&s), (P1, 1), "radiant {radiant}");
                assert_eq!(slot_of(s.card("core-052")), "p1 units 2", "radiant {radiant}");
                assert_eq!(s.card("core-052").controller, P1, "radiant {radiant}");
                assert!(
                    crate::card_def("core-052").cost == CardCost::Fixed(PRINTED),
                    "issue #7203 made it (4), from (6)"
                );
            }
        }

        #[test]
        fn r7203012_both_faces_overload_3_and_have_no_float() {
            for radiant in [false, true] {
                let mut s = scenario(json!({ "p1": { "hand": [{ "def": "core-052", "radiant": radiant }], "mana": MANA } }));
                s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));
                assert_eq!(s.state().players.p1.mana.next_turn_mod, -OVERLOAD, "radiant {radiant}");
                assert_eq!(s.state().players.p2.mana.next_turn_mod, 0, "radiant {radiant}: its own side");
                let (mut s, hand, _) = floating(3, radiant);
                s.end_turn();
                assert_eq!(s.card(hand.as_str()).cost_mod, 0, "radiant {radiant}: no Float");
                assert_eq!(price_of(&s, &hand), PRINTED, "radiant {radiant}");
            }
        }

        #[test]
        fn r7203012_a_cry_with_no_direction_rotates_nothing_and_still_overloads_3() {
            for radiant in [false, true] {
                let mut s = scenario(json!({ "p1": { "hand": [{ "def": "core-052", "radiant": radiant }], "mana": MANA } }));
                s.play("core-052", json!({ "zone": 1 }));
                assert_eq!(slot_of(s.card("core-052")), "p1 units 1", "radiant {radiant}: no rotation");
                assert_eq!(s.state().players.p1.mana.next_turn_mod, -OVERLOAD, "radiant {radiant}");
            }
        }

        #[test]
        fn r7203012_at_4_it_is_played_on_4_mana() {
            let mut s = scenario(json!({ "p1": { "hand": ["core-052", FILLER], "mana": PRINTED } }));
            s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));
            assert_eq!(slot_of(s.card("core-052")), "p1 units 2");
        }

        #[test]
        fn r4353025_r767000_the_kept_scripts_float_lowers_its_cost_in_hand_on_both_faces() {
            crate::under_kept(super::super::ID, super::super::script_before_7203(), || {
                for radiant in [false, true] {
                    let (mut s, hand, deck) = floating(3, radiant);
                    s.end_turn();
                    assert_eq!(s.card(hand.as_str()).cost_mod, -3, "radiant {radiant}");
                    assert_eq!(s.card(deck.as_str()).cost_mod, 0, "radiant {radiant}");
                    assert_eq!(price_of(&s, &hand), PRINTED - 3, "radiant {radiant}");
                }
                let mut s = scenario(json!({ "p1": { "hand": ["core-052"], "mana": MANA } }));
                s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));
                assert_eq!(s.state().players.p1.mana.next_turn_mod, 0);
            });
        }

        /// R767000: the scripts kept for v0.6.8b and v0.6.2c print no Float: it lowers nothing.
        #[test]
        fn r767000_the_kept_scripts_have_no_float() {
            let kept: [fn() -> CardScripts; 2] = [super::super::script_v0_6_8b, super::super::script_v0_6_2c];
            for kept in kept {
                crate::under_kept(super::super::ID, kept(), || {
                    let (mut s, hand, _) = floating(3, false);
                    s.end_turn();
                    assert_eq!(s.card(hand.as_str()).cost_mod, 0);
                });
            }
        }
    }

    /// R3837000: the base face summoned for the opponent, kept by `script_v0_6_8b`.
    mod n52_silly_silas_summoned_for_the_opponent_through_v0_6_8b_r3837000 {
        use super::*;

        fn through_v0_6_8b(run: impl FnOnce()) {
            crate::under_kept(super::super::ID, super::super::script_v0_6_8b(), run);
        }

        /// R4265000: Silas set by the Cloaked M #45.1 lends stays on p1's side and reveals there, sick (fuzz
        /// seed 9854).
        #[test]
        fn r4265000_a_cloaked_play_sets_him_on_his_players_side_and_his_reveal_keeps_him_there() {
            through_v0_6_8b(|| {
                let mut s = scenario(json!({
                    "seed": "silas-cloaked",
                    "p1": { "mana": MANA, "hand": ["core-052"], "field": [{ "def": "meditative-045-1", "lane": 1 }], "library": ["core-001", "core-001"] },
                    "p2": { "library": ["core-001", "core-001"] },
                }));
                s.play("core-052", json!({ "zone": 2, "row": "backrow", "faceDown": "cloaked" }));
                let set = backrow_at(&s, P1, 2);
                assert_eq!(set.def_id, "core-052");
                assert_eq!(set.controller, P1);
                assert!(set.set_as.is_some());
                assert!(s.state().players.p2.units.iter().all(Option::is_none));
                assert!(!s.last_events().iter().any(|event| matches!(event, GameEvent::Summoned { player: P2, .. })));
                s.end_turn().end_turn();
                let turn = s.state().turn;
                s.activate(set.id.as_str(), json!({ "ability": jackioh_engine::alt_play::CLOAKED_REVEAL }));
                let revealed = s.card(set.id.as_str()).clone();
                assert!(matches!(revealed.zone, Zone::Field { player: P1, row: Row::Units, .. }), "{}", slot_of(&revealed));
                assert_eq!(revealed.controller, P1);
                assert_eq!(revealed.summoned_turn, Some(turn));
                assert!(s.attacks_of(set.id.as_str()).is_empty());
            });
        }

        #[test]
        fn r3837000_the_base_face_lands_in_the_opponents_leftmost_open_unit_zone_under_their_control() {
            through_v0_6_8b(|| {
                let mut s = scenario(json!({
                    "p1": { "hand": ["core-052"], "mana": MANA },
                    "p2": { "field": [{ "def": "core-t-felinor", "lane": 1 }] },
                }));
                let felinor = s.unit_at(P2, 1).id;

                s.play("core-052", json!({ "zone": 3, "modes": ["left"] }));

                // Not p1's lane 3, nor p2's lane 3 as #55 would take (R360): p2's leftmost open zone.
                assert_eq!(landed(&s), (P2, 2));
                // Then the Cry: "left" is one step back along p1's ring, so p2's lanes step up by one.
                assert_eq!(slot_of(s.card("core-052")), "p2 units 3");
                assert_eq!(s.card("core-052").controller, P2);
                assert_eq!(s.card("core-052").owner, P1);
                assert_eq!(slot_of(s.card(&felinor)), "p2 units 2");
                assert!(s.state().players.p1.units.iter().all(Option::is_none));
                assert!(
                    s.last_events()
                        .iter()
                        .any(|event| matches!(event, GameEvent::CardPlayed { player, .. } if *player == P1))
                );
            });
        }

        #[test]
        fn r3837000_only_a_play_hands_him_over_a_summoned_silas_stays_with_its_summoner() {
            through_v0_6_8b(|| {
                let mut s = scenario(json!({ "p1": { "hand": [] } }));
                crate::run_as(
                    &mut s,
                    jackioh_engine::effects::summon(json_as(json!({ "defId": "core-052" }))),
                    P1,
                );
                assert_eq!(slot_of(s.card("core-052")), "p1 units 1");
                assert_eq!(s.card("core-052").controller, P1);
            });
        }

        #[test]
        fn r3837000_the_radiant_face_stays_with_its_player() {
            through_v0_6_8b(|| {
                let mut s = scenario(json!({ "p1": { "hand": [{ "def": "core-052", "radiant": true }], "mana": MANA } }));

                s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));

                assert_eq!(landed(&s), (P1, 1));
                assert_eq!(slot_of(s.card("core-052")), "p1 units 2");
                assert_eq!(s.card("core-052").controller, P1);
            });
        }

        #[test]
        fn r3837001_with_no_open_unit_zone_on_the_opponents_side_it_lands_where_the_play_named() {
            through_v0_6_8b(|| {
                let field: Vec<Value> = (1..=5)
                    .map(|lane| json!({ "def": "stand-in (1) 1/1", "lane": lane }))
                    .collect();
                let mut s = scenario(json!({ "p1": { "hand": ["core-052"], "mana": MANA }, "p2": { "field": field } }));

                s.play("core-052", json!({ "zone": 3, "modes": ["right"] }));

                assert_eq!(landed(&s), (P1, 3));
                assert_eq!(slot_of(s.card("core-052")), "p1 units 4");
                assert_eq!(s.card("core-052").controller, P1);
            });
        }

        #[test]
        fn r3837002_the_cry_rotates_after_the_landing_from_the_players_seat() {
            through_v0_6_8b(|| {
                let mut right = scenario(json!({ "p1": { "hand": ["core-052"], "mana": MANA } }));
                right.play("core-052", json!({ "zone": 1, "modes": ["right"] }));
                assert_eq!(landed(&right), (P2, 1));
                assert_eq!(slot_of(right.card("core-052")), "p1 units 1");
                assert_eq!(right.card("core-052").controller, P1);
                let kinds: Vec<GameEventType> = right.last_events().iter().map(|event| event.event_type()).collect();
                let summoned = kinds.iter().position(|kind| *kind == GameEventType::Summoned);
                let rotated = kinds.iter().position(|kind| *kind == GameEventType::Rotated);
                assert!(summoned.is_some() && rotated.is_some());
                assert!(summoned < rotated);

                let mut left = scenario(json!({ "p1": { "hand": ["core-052"], "mana": MANA } }));
                left.play("core-052", json!({ "zone": 1, "modes": ["left"] }));
                assert_eq!(landed(&left), (P2, 1));
                assert_eq!(slot_of(left.card("core-052")), "p2 units 2");
                assert_eq!(left.card("core-052").controller, P2);
            });
        }

        /// The landing, then the Cry's `Rotated` after it (R3837002); where a GIGA ends after the rotation is
        /// R3546003's, not this ruling's.
        fn landed_then_rotated(s: &Scenario) -> (PlayerId, i32) {
            let kinds: Vec<GameEventType> = s.last_events().iter().map(|event| event.event_type()).collect();
            let summoned = kinds.iter().position(|kind| *kind == GameEventType::Summoned);
            let rotated = kinds.iter().position(|kind| *kind == GameEventType::Rotated);
            assert!(summoned.is_some() && rotated.is_some() && summoned < rotated, "{kinds:?}");
            assert!(s.pile(P1, "graveyard").iter().all(|card| card.def_id != "core-052"), "never the graveyard");
            landed(s)
        }

        /// R6383000: under p1's lasting GIGA p2's leftmost open unit zone, lane 2, has its backrow zone taken,
        /// so the base face takes lane 3, the first anchor with four open zones.
        #[test]
        fn r6383000_a_giga_base_face_lands_on_the_opponents_four_zone_fit_and_its_cry_still_rotates() {
            through_v0_6_8b(|| {
                let mut s = scenario(json!({
                    "p1": { "hand": ["core-052"], "mana": MANA },
                    "p2": {
                        "field": [{ "def": "core-t-felinor", "lane": 1 }],
                        "backrow": [{ "def": "stand-in (2) Field Spell", "faceUp": true, "lane": 2 }],
                    },
                }));
                crate::hold_lasting_giga(&mut s, P1);

                s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));

                assert_eq!(landed_then_rotated(&s), (P2, 3));
            });
        }

        /// R6383000, R3837001: three open unit zones of p2's, none beside another, fit no GIGA: he lands where
        /// the play named.
        #[test]
        fn r6383000_with_no_fit_on_the_opponents_side_a_giga_base_face_lands_where_the_play_named() {
            through_v0_6_8b(|| {
                let field: Vec<Value> = [1, 3, 5]
                    .into_iter()
                    .map(|lane| json!({ "def": "stand-in (1) 1/1", "lane": lane }))
                    .collect();
                let mut s = scenario(json!({ "p1": { "hand": ["core-052"], "mana": MANA }, "p2": { "field": field } }));
                crate::hold_lasting_giga(&mut s, P1);

                s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));

                assert_eq!(landed_then_rotated(&s), (P1, 1));
            });
        }

        #[test]
        fn r767000_the_kept_v0_6_2c_script_stays_with_its_player() {
            crate::under_kept(super::super::ID, super::super::script_v0_6_2c(), || {
                let mut s = scenario(json!({ "p1": { "hand": ["core-052"], "mana": MANA } }));
                s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));
                assert_eq!(landed(&s), (P1, 1));
                assert_eq!(slot_of(s.card("core-052")), "p1 units 2");
                assert_eq!(s.card("core-052").controller, P1);
            });
        }
    }

    mod n52_silly_silas_base_rotating_right {
        use super::*;

        #[test]
        fn r14_turns_both_rings_one_step_and_silas_rotates_with_them() {
            let mut s = scenario(json!({
                "p1": {
                    "hand": ["core-052"],
                    "mana": MANA,
                    "field": [{ "def": "core-053", "lane": 5, "damage": 2, "position": "DEF" }],
                    "backrow": [{ "def": "core-058", "lane": 1 }],
                },
                "p2": {
                    "field": [{ "def": "core-t-felinor", "lane": 1 }],
                    "backrow": [{ "def": "core-071", "lane": 1 }],
                },
            }));
            let reno = s.unit_at(P1, 5).id;
            let felinor = s.unit_at(P2, 1).id;
            let farm = backrow_at(&s, P1, 1).id;
            let stimmy = backrow_at(&s, P2, 1).id;

            s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));

            // The Engine cell's "Silas rotates too": he is on the field for his own Cry (§10.5 step 4),
            // in the zone the play named, p1's lane 1, and steps on to lane 2.
            assert_eq!(s.unit_at(P1, 2).def_id, "core-052");
            assert_eq!(slot_of(s.card(&reno)), "p2 units 5");
            assert_eq!(slot_of(s.card(&felinor)), "p1 units 1");
            assert_eq!(slot_of(s.card(&farm)), "p1 backrow 2");
            assert_eq!(slot_of(s.card(&stimmy)), "p1 backrow 1");
            s.expect_events(json!(["cardPlayed", "rotated", "controlChanged"]));
        }

        #[test]
        fn r12_a_card_that_crosses_the_center_line_changes_controller_and_never_owner() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-052"], "mana": MANA, "field": [{ "def": "core-053", "lane": 5 }] },
                "p2": { "field": [{ "def": "core-t-felinor", "lane": 1 }] },
            }));
            let reno = s.unit_at(P1, 5).id;
            let felinor = s.unit_at(P2, 1).id;

            s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));

            assert_eq!(s.card(&reno).controller, P2);
            assert_eq!(s.card(&reno).owner, P1);
            assert_eq!(s.card(&felinor).controller, P1);
            assert_eq!(s.card(&felinor).owner, P2);
            assert_eq!(slot_of(s.card("core-052")), "p1 units 2");
            assert_eq!(s.card("core-052").controller, P1);
            assert_eq!(s.card("core-052").owner, P1);
        }

        #[test]
        fn r14_r78_damage_and_every_other_part_of_the_instance_travel_with_the_card() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-052"], "mana": MANA, "field": [{ "def": "core-053", "lane": 5, "damage": 2, "position": "DEF" }] },
            }));
            let reno = s.unit_at(P1, 5).id;

            s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));

            s.expect_stats(&reno, json!({ "attack": 4, "health": 4, "maxHealth": 6 }));
            assert_eq!(s.card(&reno).damage, 2);
            assert_eq!(s.card(&reno).position, Some(Position::Def));
            assert_eq!(slot_of(s.card(&reno)), "p2 units 5");
        }

        #[test]
        fn r33_a_face_down_trap_that_crosses_is_read_by_its_new_controller_alone() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-052"], "mana": MANA },
                "p2": { "backrow": [{ "def": "core-071", "lane": 1, "faceUp": false }] },
            }));
            let stimmy = backrow_at(&s, P2, 1).id;

            s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));

            // Identity follows `controller` and nothing else, so the flip is not a flip: `face_up` is
            // untouched and p1 now sees the card because p1 controls it.
            assert_eq!(s.card(&stimmy).controller, P1);
            assert_eq!(s.card(&stimmy).owner, P2);
            assert_ne!(s.card(&stimmy).face_up, Some(true));
            assert_eq!(slot_of(s.card(&stimmy)), "p1 backrow 1");
        }
    }

    mod n52_silly_silas_base_rotating_left {
        use super::*;

        #[test]
        fn r81_the_declared_direction_turns_the_ring_the_other_way() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-052"], "mana": MANA, "field": [{ "def": "core-053", "lane": 1 }] },
                "p2": { "field": [{ "def": "core-t-felinor", "lane": 5 }] },
            }));
            let reno = s.unit_at(P1, 1).id;
            let felinor = s.unit_at(P2, 5).id;

            s.play("core-052", json!({ "zone": 3, "modes": ["left"] }));

            assert_eq!(s.unit_at(P1, 2).def_id, "core-052");
            assert_eq!(slot_of(s.card(&reno)), "p2 units 1");
            assert_eq!(s.card(&reno).controller, P2);
            assert_eq!(slot_of(s.card(&felinor)), "p1 units 5");
            assert_eq!(s.card(&felinor).controller, P1);
        }

        #[test]
        fn r11_a_unit_token_that_crosses_stays_on_the_field_it_changed_control_it_did_not_leave() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-052"], "mana": MANA },
                "p2": { "field": [{ "def": "core-t-felinor", "lane": 5 }] },
            }));
            let felinor = s.unit_at(P2, 5).id;

            s.play("core-052", json!({ "zone": 3, "modes": ["left"] }));

            s.expect_in_zone(&felinor, "field");
            assert_eq!(s.card(&felinor).controller, P1);
        }
    }

    mod n52_silly_silas_a_locked_destination_r14_r831000 {
        use super::*;

        #[test]
        fn r14_r831000_the_card_rotates_into_the_locked_zone_its_damage_and_position_kept() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-052"], "mana": MANA, "field": [{ "def": "core-053", "lane": 5, "damage": 2, "position": "DEF" }] },
            }));
            let reno = s.unit_at(P1, 5).id;
            // §3.2 Lock, the destination of p1 lane 5 under a rightward rotation.
            lock_unit_zone(&mut s, P2, 5);

            s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));

            assert_eq!(s.unit_at(P2, 5).id, reno);
            assert_eq!(s.card(&reno).controller, P2);
            assert_eq!(s.card(&reno).owner, P1);
            assert_eq!(s.card(&reno).damage, 2);
            s.expect_events(json!(["rotated", "controlChanged"]));
            assert_eq!(s.unit_at(P1, 2).def_id, "core-052");
        }

        #[test]
        fn r831000_a_unit_token_rotates_into_a_locked_zone_too() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-052"], "mana": MANA, "field": [{ "def": "core-t-felinor", "lane": 5 }] },
            }));
            let felinor = s.unit_at(P1, 5).id;
            lock_unit_zone(&mut s, P2, 5);

            s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));

            s.expect_in_zone(&felinor, "field");
            assert_eq!(s.unit_at(P2, 5).id, felinor);
        }
    }

    mod n52_silly_silas_radiant {
        use super::*;

        #[test]
        fn r14_every_card_that_would_move_to_the_opponent_is_bounced_to_its_controller_s_hand_costing_0_instead_and_a_card_crossing_to_its_side_still_crosses()
         {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-052"], "mana": MANA, "field": [{ "def": "core-053", "lane": 5, "damage": 2 }] },
                "p2": { "field": [{ "def": "core-019", "lane": 1 }] },
            }));
            // HARNESS GAP (reported): `SideSetup.hand` takes no `{ def, radiant }` form, and a radiant Cry
            // only fires if the card is PLAYED, so the flag goes on the hand instance (§5.2).
            s.card_mut("core-052").radiant = true;
            let reno = s.unit_at(P1, 5).id;
            let menace = s.unit_at(P2, 1).id;

            s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));

            // "Cards that would move to the opponent": Reno goes home at cost 0 (R747: the CONTROLLER's hand, R65).
            s.expect_in_zone(&reno, "hand");
            assert_eq!(s.card(&reno).owner, P1);
            assert_eq!(s.card(&reno).cost_override, Some(0));
            // Menace moves to Silas's controller, so the base clause holds: it crosses and changes control
            // (§8 Conventions, R14, R171).
            assert_eq!(s.unit_at(P1, 1).id, menace);
            assert_eq!(s.card(&menace).controller, P1);
            assert_eq!(s.card(&menace).owner, P2);
            assert!(s.card(&menace).cost_override.is_none());
            let changed: Vec<String> = collect_events!(s.last_events(), GameEvent::ControlChanged { instance_id, .. } => instance_id.clone());
            assert_eq!(changed, vec![menace.clone()]);
        }

        #[test]
        fn s8_conventions_keep_the_rest_the_rotation_still_happens_and_silas_still_moves() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-052"], "mana": MANA, "field": [{ "def": "core-053", "lane": 3 }] },
            }));
            s.card_mut("core-052").radiant = true;

            s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));

            assert_eq!(s.unit_at(P1, 2).def_id, "core-052");
            assert_eq!(s.unit_at(P1, 4).def_id, "core-053");
            s.expect_stats("core-052", json!({ "attack": 14, "maxHealth": 14 }));
        }

        #[test]
        fn r11_a_crossing_unit_token_is_bounced_so_it_ceases_to_exist_s3_2() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-052"], "mana": MANA, "field": [{ "def": "core-t-felinor", "lane": 5 }] },
            }));
            s.card_mut("core-052").radiant = true;
            let felinor = s.unit_at(P1, 5).id;

            s.play("core-052", json!({ "zone": 1, "modes": ["right"] }));

            s.expect_in_zone(&felinor, "gone");
        }

        #[test]
        fn r14_the_direction_is_still_declared_leftward_crossings_bounce_the_same_way() {
            let mut s = scenario(json!({
                "p1": { "hand": ["core-052"], "mana": MANA, "field": [{ "def": "core-053", "lane": 1 }] },
            }));
            s.card_mut("core-052").radiant = true;
            let reno = s.unit_at(P1, 1).id;

            s.play("core-052", json!({ "zone": 3, "modes": ["left"] }));

            s.expect_in_zone(&reno, "hand");
            assert_eq!(s.card(&reno).cost_override, Some(0));
        }
    }
}
