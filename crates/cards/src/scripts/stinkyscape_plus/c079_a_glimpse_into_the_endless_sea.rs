//! SPEC §8.12 S+ #79 A Glimpse into the Endless Sea (R1420, R3535000, R3569005, R3569006, R1).
//! The whole library is exiled with no draw, so no fatigue (§2.4), as S+ #80 does. The countdown is `delay`
//! "in N turns" (R1181000): a badge counts down the owner's turn starts, and at the start of their `count`th
//! turn, before the draw (§2.2), the delayed step wins them the game (R850; a hero at 0 still loses first).
//! Only the owner's turns tick it; one made on the other player's turn counts from their next (R3569005).
//! A Wincon, so Bob's Plan may pick it: its Core #75 Infinite Reserves keeps the empty deck from costing
//! the game before the countdown ends (R3569006; `c001_bobs_plan.rs`). Radiant's Armor is `gain_hero_armor`
//! of the declared `armor` (R386), kept until hits wear it (R124, R5183000, R5183004). Both faces exile
//! every permanent after the deck (R4154200), each side's board, the caster's first, by `exile_board` as
//! S #80's, face-down and Dormant cards included. Both faces' caster then gets a `fatigueImmune` modifier,
//! expiry `never`, so each later empty-deck draw is a counted fatigue draw that deals nothing (R4353020).
//! Kept scripts (R767000): `script_v0_6_8b` has no immunity, `script_v0_6_6h` exiles the deck alone,
//! `script_v0_6_4c` gives no Armor. The countdown's win names it on `gameOver` (R7053001).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-079";

/// The countdown's badge (R169).
const BADGE: &str = "A Glimpse into the Endless Sea: you win";
const STEP: &str = "win";

/// `armor`: the Radiant face's hero Armor; `board`: exile every permanent after the deck (R4154200);
/// `fatigue`: fatigue immunity (R4353020).
fn glimpse(armor: bool, board: bool, fatigue: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let mut effects = vec![exile_bottom_of_library(json_as(json!({
                "count": zone_cards(&*ctx.state, ctx.controller, OffFieldZone::Library).len(),
            })))];
            if board {
                effects.push(exile_board(json_as(json!({}))));
                effects.push(exile_board(json_as(json!({ "player": "enemy" }))));
            }
            if armor {
                effects.push(gain_hero_armor(json_as(json!({ "amount": param(ctx, "armor") }))));
            }
            if fatigue {
                effects.push(add_player_modifier(json_as(json!({
                    "mod": { "expiry": { "until": "never" }, "kind": "fatigueImmune" },
                }))));
            }
            effects.push(delay(json_as(json!({
                "at": { "phase": "start", "player": "self" },
                "step": STEP,
                "turns": param(ctx, "count"),
                "label": BADGE,
            }))));
            effects
        })),
        delayed: Some(hook(|_ctx| vec![win_game(json_as(json!({})))])),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: glimpse(false, true, true),
        radiant: glimpse(true, true, true),
    }
}

/// R767000: replays through v0.6.8d, which gave no fatigue immunity.
pub fn script_v0_6_8b() -> CardScripts {
    CardScripts {
        base: glimpse(false, true, false),
        radiant: glimpse(true, true, false),
    }
}

/// R767000: replays through v0.6.6h, which exiled no permanent.
pub fn script_v0_6_6h() -> CardScripts {
    CardScripts {
        base: glimpse(false, false, false),
        radiant: glimpse(true, false, false),
    }
}

/// R767000: replays through v0.6.4c, whose Radiant face gained no Armor.
pub fn script_v0_6_4c() -> CardScripts {
    CardScripts {
        base: glimpse(false, false, false),
        radiant: glimpse(false, false, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    fn game(seed: &str, radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }],
                "library": filler(5),
                // The empty deck is fatigue each turn (§2.4): a hero that outlasts a dozen of them.
                "health": 200,
                "mana": 4,
            },
            "p2": { "library": filler(20), "health": 200 },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn all_badges(s: &Scenario, viewer: PlayerId) -> Vec<String> {
        let view = s.view(viewer);
        let modifiers = if viewer == P1 {
            view.you.modifiers
        } else {
            view.opponent.modifiers
        };
        modifiers.iter().map(|modifier| modifier.label.clone()).collect()
    }

    fn badges(s: &Scenario, viewer: PlayerId) -> Vec<String> {
        all_badges(s, viewer).into_iter().filter(|label| label.starts_with(BADGE)).collect()
    }

    /// R4353020: the badge of the immunity to fatigue damage (`view_for`'s words for it).
    const FATIGUE_BADGE: &str = "You are immune to fatigue damage";

    fn immunities(s: &Scenario, player: PlayerId) -> usize {
        s.state().players[player]
            .mods
            .iter()
            .filter(|modifier| modifier.kind == ModifierKind::FatigueImmune && modifier.expiry == ModifierExpiry::Never)
            .count()
    }

    fn turns_to_win(s: &mut Scenario, bound: usize) -> (usize, Option<Winner>) {
        for turns in 1..=bound {
            next_turn_of(s, P1);
            if let Some(result) = s.state().result {
                return (turns, Some(result.winner));
            }
        }
        (bound, None)
    }

    mod base {
        use super::*;

        #[test]
        fn r3569005_the_deck_is_exiled_and_the_owner_wins_when_it_ends() {
            let mut s = game("glimpse-base", false);
            let deck: Vec<String> = s.pile(P1, "library").iter().map(|card| card.id.clone()).collect();
            assert_eq!(deck.len(), 5);
            s.play(ID, json!({}));
            assert!(s.pile(P1, "library").is_empty(), "the deck is exiled");
            assert_eq!(s.pile(P1, "exile").len(), 5);
            assert!(s.pile(P2, "library").len() == 20, "only the owner's deck");
            // The countdown is 7 of p1's turns; none of the first six ends it.
            let (turns, winner) = turns_to_win(&mut s, 12);
            assert_eq!((turns, winner), (7, Some(Winner::P1)));
            assert_eq!(s.state().players[P1].hero.armor, 0, "the base face gives no Armor");
            let result = s.state().result.expect("the game is over");
            assert_eq!(result.reason, GameOverReason::WonByEffect);
        }

        /// R7053001: the last `gameOver`'s `wonBy`.
        fn won_by(events: &[GameEvent]) -> Option<String> {
            events.iter().rev().find_map(|event| match event {
                GameEvent::GameOver { won_by, .. } => Some(won_by.clone()),
                _ => None,
            })?
        }

        #[test]
        fn r7053001_its_win_names_it() {
            let mut s = game("glimpse-base", false);
            s.play(ID, json!({}));
            let (turns, winner) = turns_to_win(&mut s, 12);
            assert_eq!((turns, winner), (7, Some(Winner::P1)));
            let result = s.state().result.expect("the game is over");
            assert_eq!(result.reason, GameOverReason::WonByEffect);
            assert_eq!(won_by(s.events()).as_deref(), Some(ID));
        }

        #[test]
        fn r3569005_the_badge_counts_down() {
            let mut s = game("glimpse-badge", false);
            s.play(ID, json!({}));
            let at = |turns: i32| vec![format!("{BADGE} in {turns} turns")];
            assert_eq!(badges(&s, P1), at(7));
            assert_eq!(badges(&s, P2), at(7), "the other seat reads it too");
            // The opponent's turn is no tick of it; p1's own is.
            s.end_turn();
            assert_eq!(badges(&s, P1), at(7), "the other player's turn does not tick it");
            s.end_turn();
            assert_eq!(badges(&s, P1), at(6));
            assert_eq!(badges(&s, P2), at(6));
        }

        #[test]
        fn r3569005_an_empty_deck_has_nothing_to_exile_and_the_countdown_still_starts() {
            let mut s = game("glimpse-empty", false);
            s.state_mut().players[P1].library.clear();
            s.play(ID, json!({}));
            let (turns, winner) = turns_to_win(&mut s, 12);
            // With no deck every draw is a fatigue draw that hits nothing (R4353020).
            assert_eq!((turns, winner), (7, Some(Winner::P1)));
            assert_eq!(s.state().players[P1].hero.health, 200);
        }

        /// R767000: through v0.6.8d no immunity, so the empty deck's fatigue hits.
        #[test]
        fn r767000_the_script_kept_for_v0_6_8b_leaves_fatigue_hitting() {
            crate::under_kept(ID, script_v0_6_8b(), || {
                let mut s = game("glimpse-fatigue-kept", false);
                s.play(ID, json!({}));
                assert_eq!(immunities(&s, P1), 0);
                let health = s.state().players[P1].hero.health;
                next_turn_of(&mut s, P1);
                assert_eq!(s.state().players[P1].fatigue_count, 1);
                assert_eq!(s.state().players[P1].hero.health, health - FATIGUE_DAMAGE(1));
            });
        }

        /// R767000: through v0.6.4c neither face gave Armor.
        #[test]
        fn r767000_the_script_kept_for_v0_6_4c_gives_the_radiant_face_no_armor() {
            crate::under_kept(ID, script_v0_6_4c(), || {
                let mut s = game("glimpse-kept", true);
                s.play(ID, json!({}));
                assert_eq!(s.state().players[P1].hero.armor, 0);
            });
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r3569005_r5183004_radiant_counts_7_and_gives_your_hero_armor_8() {
            let mut s = game("glimpse-radiant", true);
            s.play(ID, json!({}));
            assert!(s.pile(P1, "library").is_empty());
            assert_eq!(s.state().players[P1].hero.armor, 8);
            let (turns, winner) = turns_to_win(&mut s, 12);
            assert_eq!((turns, winner), (7, Some(Winner::P1)));
        }
    }

    /// R4353020: both faces' caster is fatigue-immune: each draw from the exiled deck is a counted fatigue
    /// draw that hurts nothing; the badge shows on both seats, the opponent gets none.
    #[test]
    fn r4353020_both_faces_make_the_caster_immune_to_fatigue_damage_for_the_rest_of_the_game() {
        for radiant in [false, true] {
            let mut s = game(&format!("glimpse-fatigue-{radiant}"), radiant);
            s.play(ID, json!({}));
            assert_eq!(immunities(&s, P1), 1, "radiant {radiant}");
            assert_eq!(immunities(&s, P2), 0, "radiant {radiant}");
            assert!(all_badges(&s, P1).contains(&FATIGUE_BADGE.to_string()), "radiant {radiant}");
            assert!(all_badges(&s, P2).contains(&FATIGUE_BADGE.to_string()), "radiant {radiant}");
            let health = s.state().players[P1].hero.health;
            for _turn in 0..3 {
                next_turn_of(&mut s, P1);
            }
            assert_eq!(s.state().players[P1].fatigue_count, 3, "radiant {radiant}");
            assert_eq!(s.state().players[P1].hero.health, health, "radiant {radiant}");
            assert_eq!(immunities(&s, P1), 1, "radiant {radiant}: it lasts");
        }
    }

    mod every_permanent {
        use super::*;

        const UNIT: &str = "stand-in (1) 4/4 R12/12";
        const TRAP: &str = "stand-in (1) Trap";

        /// The countdown's game: p1's Unit and face-down Trap, p2's Unit, Dormant Unit and face-down Trap;
        /// the five ids, p1's first.
        fn boards(seed: &str, radiant: bool) -> (Scenario, Vec<String>) {
            let mut s = scenario(json!({
                "seed": seed,
                "p1": {
                    "hand": [{ "def": ID, "radiant": radiant }],
                    "library": filler(5),
                    "field": [UNIT],
                    "backrow": [{ "def": TRAP, "lane": 2 }],
                    "health": 200,
                    "mana": 4,
                },
                "p2": {
                    "library": filler(20),
                    "health": 200,
                    "field": [UNIT, { "def": UNIT, "lane": 2, "slumber": { "turns": 2 } }],
                    "backrow": [{ "def": TRAP, "lane": 3 }],
                },
            }));
            for player in [P1, P2] {
                s.state_mut().players[player].auto_end_turn = Some(false);
            }
            let permanents = vec![
                s.unit(P1, 1).expect("p1's Unit").id,
                s.backrow(P1, 2).expect("p1's face-down Trap").id,
                s.unit(P2, 1).expect("p2's Unit").id,
                s.unit(P2, 2).expect("p2's Dormant Unit").id,
                s.backrow(P2, 3).expect("p2's face-down Trap").id,
            ];
            (s, permanents)
        }

        fn exiled(s: &Scenario, player: PlayerId) -> Vec<String> {
            s.pile(player, "exile").iter().map(|card| card.id.clone()).collect()
        }

        #[test]
        fn r4154200_both_faces_exile_every_permanent_face_down_and_dormant_ones_included() {
            for radiant in [false, true] {
                let (mut s, permanents) = boards("glimpse-board", radiant);
                s.play(ID, json!({}));
                assert!(s.pile(P1, "library").is_empty(), "the deck still goes");
                assert_eq!(s.pile(P2, "library").len(), 20, "the opponent's deck stays");
                let (mine, theirs) = (exiled(&s, P1), exiled(&s, P2));
                for id in &permanents[..2] {
                    assert!(mine.contains(id), "{id} reaches p1's exile (radiant {radiant})");
                }
                for id in &permanents[2..] {
                    assert!(theirs.contains(id), "{id} reaches p2's exile (radiant {radiant})");
                }
                for lane in 1..=5 {
                    assert!(s.unit(P1, lane).is_none() && s.unit(P2, lane).is_none(), "no Unit stays");
                    assert!(s.backrow(P1, lane).is_none() && s.backrow(P2, lane).is_none(), "nor a backrow card");
                }
                let armor = if radiant { 8 } else { 0 };
                assert_eq!(s.state().players[P1].hero.armor, armor);
                let (turns, winner) = turns_to_win(&mut s, 12);
                assert_eq!((turns, winner), (7, Some(Winner::P1)));
            }
        }

        /// R767000: through v0.6.6h the deck alone was exiled.
        #[test]
        fn r767000_the_script_kept_for_v0_6_6h_leaves_the_board() {
            crate::under_kept(ID, script_v0_6_6h(), || {
                for radiant in [false, true] {
                    let (mut s, permanents) = boards("glimpse-board-kept", radiant);
                    s.play(ID, json!({}));
                    assert!(s.pile(P1, "library").is_empty());
                    assert_eq!(s.pile(P1, "exile").len(), 5, "the deck alone");
                    assert!(s.pile(P2, "exile").is_empty());
                    assert_eq!(s.unit(P1, 1).map(|card| card.id), Some(permanents[0].clone()));
                    assert_eq!(s.unit(P2, 2).map(|card| card.id), Some(permanents[3].clone()));
                    let armor = if radiant { 8 } else { 0 };
                    assert_eq!(s.state().players[P1].hero.armor, armor);
                }
            });
        }
    }
}
