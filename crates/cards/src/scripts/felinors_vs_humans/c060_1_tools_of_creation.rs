//! SPEC §8.14 FvH #60.1 Tools of Creation (R5237005, R3558000, R70, R386, R4).
//! A `cardPlayed` trigger when `played_rightmost` holds (FV2 #60.1): the card's place as it left the hand,
//! `cardPlayed.fromHand`, the one card of a one-card hand both ends; a cast or a play from no hand never
//! counts (R70). Then `draw` (R386), the hand cap burning the rest (R4). `fromHand` is kept in any game
//! holding a Felinors vs Humans card (`fvh_kept`).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-060-1";

fn you_played_the_rightmost(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    matches!(event, GameEvent::CardPlayed { player, .. } if *player == ctx.controller)
        && played_rightmost(event)
}

fn creation() -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("tools-of-creation", &[GameEventType::CardPlayed], |ctx, _event| {
                vec![draw(json_as(json!({ "count": param(&*ctx, "draw") })))]
            })
            .with_when(you_played_the_rightmost),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script on both faces: the number is catalog data.
    let base = creation();
    CardScripts {
        radiant: base.clone(),
        base,
    }
}

// FvH #60.1 Tools of Creation — SPEC §8.14 row 60.1 (R5237005, R386).
#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const DRAW: usize = 1;
    const RADIANT_DRAW: usize = 3;

    const SPELL: &str = "stand-in (0) Spell";

    /// p1's Tools in its backrow, `hand` Spells in its hand; `active` takes the turn.
    fn tools_out(radiant: bool, hand: usize, active: &str) -> Scenario {
        let mut s = weapon_board(
            "fvh060-1",
            json!({
                "backrow": [{ "def": ID, "radiant": radiant }],
                "hand": vec![SPELL; hand],
                "library": filler(8),
            }),
            json!({ "hand": vec![SPELL; 3], "library": filler(8) }),
        );
        if active == "p2" {
            s.end_turn();
        }
        s
    }

    fn drawn_by(s: &Scenario, player: PlayerId) -> usize {
        s.last_events()
            .iter()
            .filter(|event| matches!(event, GameEvent::Drawn { player: drawer, .. } if *drawer == player))
            .count()
    }

    fn play_at(s: &mut Scenario, index: usize) {
        let card = s.hand(P1)[index].clone();
        s.play(card, json!({}));
    }

    /// R70: p1's turn draws Hinder, which casts itself on draw from no hand place; only the turn's draw
    /// and the draw its cast repeats take cards from the deck.
    fn a_cast_never_counts(radiant: bool) {
        let mut s = weapon_board(
            "fvh060-1-cast",
            json!({
                "backrow": [{ "def": ID, "radiant": radiant }],
                "hand": [SPELL],
                "library": [HINDER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER],
            }),
            json!({ "hand": vec![SPELL; 3], "library": filler(8) }),
        );
        next_turn_of(&mut s, P1);
        s.expect_in_zone(HINDER, "graveyard");
        let cast = s.events_of("cardPlayed").into_iter().filter(
            |event| matches!(event, GameEvent::CardPlayed { player: P1, def_id, .. } if def_id == HINDER),
        );
        assert_eq!(cast.count(), 1, "radiant {radiant}: Hinder's cast is a play");
        assert_eq!(
            s.pile(P1, "library").len(),
            7 - 2,
            "radiant {radiant}: no draw of the Tools'"
        );
    }

    #[test]
    fn r70_a_card_cast_on_draw_never_counts() {
        a_cast_never_counts(false);
        a_cast_never_counts(true);
    }

    mod base {
        use super::*;

        #[test]
        fn r5237005_playing_the_rightmost_card_draws_1() {
            let mut s = tools_out(false, 3, "p1");
            play_at(&mut s, 2);
            assert_eq!(drawn_by(&s, P1), DRAW);
            assert_eq!(s.hand(P1).len(), 2 + DRAW);
        }

        #[test]
        fn r5237005_playing_the_leftmost_or_a_middle_card_draws_nothing() {
            let mut s = tools_out(false, 3, "p1");
            play_at(&mut s, 1);
            assert_eq!(drawn_by(&s, P1), 0);
            play_at(&mut s, 0);
            assert_eq!(drawn_by(&s, P1), 0);
            assert_eq!(s.hand(P1).len(), 1);
        }

        #[test]
        fn r5237005_the_one_card_of_a_one_card_hand_is_the_rightmost() {
            let mut s = tools_out(false, 1, "p1");
            play_at(&mut s, 0);
            assert_eq!(drawn_by(&s, P1), DRAW);
        }

        #[test]
        fn the_opponents_plays_draw_nothing() {
            let mut s = tools_out(false, 3, "p2");
            let theirs = s.hand(PlayerId::P2);
            let rightmost = must(theirs.last().cloned(), "p2's rightmost card");
            s.play(rightmost, json!({}));
            assert_eq!(drawn_by(&s, P1), 0);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5237005_playing_the_rightmost_card_draws_3() {
            let mut s = tools_out(true, 3, "p1");
            play_at(&mut s, 2);
            assert_eq!(drawn_by(&s, P1), RADIANT_DRAW);
            assert_eq!(s.hand(P1).len(), 2 + RADIANT_DRAW);
        }

        #[test]
        fn r5237005_playing_the_leftmost_card_draws_nothing() {
            let mut s = tools_out(true, 3, "p1");
            play_at(&mut s, 0);
            assert_eq!(drawn_by(&s, P1), 0);
        }
    }
}
