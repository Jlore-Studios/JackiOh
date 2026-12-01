//! SPEC §8.12 S+ #162 Edwin Van’Spacechief (§6.2 Combo, §10.4; R1420, R70, R195, R280, R1748003, R4189000).
//! X is the cards played before this one this turn: `played_earlier`, a cast counted (R70), this card not, as
//! Core #10 reads it; nothing earlier gains nothing. A permanent buff of attack and health by X times the
//! multiple (§10.4 layer 4). The hand glow (R195) is a `conditionMet` hook asking the same count (R4189000);
//! PREVIEW (R280) shows the gain now, on both faces. The multiples are printed in the words, so named
//! constants, not declared numbers (R1748003).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-162";

const COMBO: i32 = 1;
const BASE_MULTIPLE: i32 = 2;
const RADIANT_MULTIPLE: i32 = 4;
const BASE_LABEL: &str = "+2X";
const RADIANT_LABEL: &str = "+4X";

fn preview(multiple: i32, label: &'static str) -> PreviewHook {
    condition_hook(move |ctx| {
        vec![count_preview(
            label,
            played_earlier(ctx.state, ctx.controller, ctx.self_) * multiple,
        )]
    })
}

fn edwin(multiple: i32, label: &'static str) -> Script {
    Script {
        // R4189000: in hand it glows once a card was played earlier, the count the Cry's X reads.
        condition_met: Some(condition_hook(|ctx: ConditionContext<'_>| {
            ctx.zone == ConditionZone::Hand
                && played_earlier(ctx.state, ctx.controller, ctx.self_) >= COMBO
        })),
        preview: Some(preview(multiple, label)),
        cry: Some(hook(move |ctx| {
            let x = played_earlier(ctx.state, ctx.controller, ctx.live_self());
            if x < COMBO {
                return vec![];
            }
            let gain = x * multiple;
            vec![buff(json_as(json!({
                "target": { "of": "self" },
                "attack": gain,
                "health": gain,
            })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: edwin(BASE_MULTIPLE, BASE_LABEL),
        radiant: edwin(RADIANT_MULTIPLE, RADIANT_LABEL),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::*;

    use super::{BASE_LABEL, BASE_MULTIPLE, ID, RADIANT_LABEL, RADIANT_MULTIPLE};
    use crate::scenario;

    const CHEAP: &str = "stand-in (0) Spell"; // a play that does nothing: only the turn's count
    const FILLER: &str = "core-005"; // Stockpile: a card in hand, so no turn ends by itself

    /// p1 holds Edwin of `radiant`'s face behind `plays` free plays; p2 has a card so its turns never end alone.
    fn board(radiant: bool, plays: usize) -> Scenario {
        let mut hand = vec![json!(CHEAP); plays];
        hand.push(json!({ "def": ID, "radiant": radiant }));
        hand.push(json!(FILLER));
        scenario(json!({
            "p1": { "hand": hand, "mana": 10, "library": [FILLER, FILLER, FILLER] },
            "p2": { "hand": [FILLER], "library": [FILLER, FILLER] },
        }))
    }

    #[test]
    fn combo_x_gains_twice_x() {
        crate::register_all();
        let mut s = board(false, 2);
        s.play(CHEAP, json!({}))
            .play(CHEAP, json!({}))
            .play(ID, json!({}));
        // Two cards played earlier: X is 2, +4/+4 on the printed 2/2.
        s.expect_stats(ID, json!({ "attack": 2 + 4, "health": 2 + 4 }));
    }

    #[test]
    fn x_zero_gains_nothing() {
        crate::register_all();
        let mut s = board(false, 0);
        s.play(ID, json!({}));
        s.expect_stats(ID, json!({ "attack": 2, "health": 2 }));
        assert!(
            !s.events()
                .iter()
                .any(|event| matches!(event, GameEvent::Buffed { .. }))
        );
    }

    #[test]
    fn one_card_played_earlier_gains_two() {
        crate::register_all();
        let mut s = board(false, 1);
        s.play(CHEAP, json!({})).play(ID, json!({}));
        s.expect_stats(ID, json!({ "attack": 2 + 2, "health": 2 + 2 }));
    }

    /// R4189000: dark with nothing played earlier, glows after one play, and that play gains +2/+2.
    #[test]
    fn r4189000_base_dark_first_glows_after_one_play_and_gains_2() {
        crate::register_all();
        let mut s = board(false, 1);
        let edwin = s.card(ID).id.clone();
        assert!(!hand_glows(&s, &edwin, PlayerId::P1));
        s.play(CHEAP, json!({}));
        let edwin = s.card(ID).id.clone();
        assert!(hand_glows(&s, &edwin, PlayerId::P1));
        assert!(
            !serde_json::to_string(&s.view(PlayerId::P2)).unwrap().contains("conditionActive"),
            "the opponent never sees the flag"
        );
        s.play(ID, json!({}));
        s.expect_stats(ID, json!({ "attack": 2 + 2, "health": 2 + 2 }));
    }

    /// R4189000: the Radiant face asks the same count from the hand, and the play gains +4.
    #[test]
    fn r4189000_radiant_glows_after_one_play_and_gains_4() {
        crate::register_all();
        let mut s = board(true, 1);
        let edwin = s.card(ID).id.clone();
        assert!(!hand_glows(&s, &edwin, PlayerId::P1));
        s.play(CHEAP, json!({}));
        let edwin = s.card(ID).id.clone();
        assert!(hand_glows(&s, &edwin, PlayerId::P1));
        s.play(ID, json!({}));
        s.expect_stats(ID, json!({ "attack": 4 + 4, "health": 4 + 4 }));
    }

    #[test]
    fn radiant_gains_four_times_x() {
        crate::register_all();
        let mut s = board(true, 3);
        s.play(CHEAP, json!({}))
            .play(CHEAP, json!({}))
            .play(CHEAP, json!({}))
            .play(ID, json!({}));
        // Three cards played earlier: X is 3, +12/+12 on the Radiant 4/4.
        s.expect_stats(ID, json!({ "attack": 4 + 12, "health": 4 + 12 }));
    }

    #[test]
    fn radiant_with_nothing_played_earlier_gains_nothing() {
        crate::register_all();
        let mut s = board(true, 0);
        s.play(ID, json!({}));
        s.expect_stats(ID, json!({ "attack": 4, "health": 4 }));
    }

    #[test]
    fn x_counts_the_turn_it_is_played_not_an_earlier_one() {
        crate::register_all();
        let mut s = board(false, 2);
        s.play(CHEAP, json!({})).play(CHEAP, json!({}));
        s.end_turn().end_turn();
        // A new turn: the two plays of the last one no longer count.
        s.play(ID, json!({}));
        s.expect_stats(ID, json!({ "attack": 2, "health": 2 }));
    }

    /// R280: the hand preview is the gain the Cry would give now; playing it gains exactly that.
    fn previews_and_gains(radiant: bool, plays: usize) {
        crate::register_all();
        let mut s = board(radiant, plays);
        for _ in 0..plays {
            s.play(CHEAP, json!({}));
        }
        let (label, multiple, printed) = if radiant {
            (RADIANT_LABEL, RADIANT_MULTIPLE, 4)
        } else {
            (BASE_LABEL, BASE_MULTIPLE, 2)
        };
        let gain = multiple * plays as i32;
        let edwin = s.card(ID).id.clone();
        assert_eq!(
            crate::preview_seen(&s, PlayerId::P1, &edwin),
            vec![(label.to_string(), gain, None)]
        );
        s.play(ID, json!({}));
        s.expect_stats(
            ID,
            json!({ "attack": printed + gain, "health": printed + gain }),
        );
    }

    #[test]
    fn r280_base_previews_twice_plays_earlier_and_the_play_gains_it() {
        previews_and_gains(false, 2);
    }

    #[test]
    fn r280_base_with_nothing_played_earlier_previews_0_and_gains_nothing() {
        previews_and_gains(false, 0);
    }

    #[test]
    fn r280_radiant_previews_four_times_plays_earlier_and_the_play_gains_it() {
        previews_and_gains(true, 3);
    }

    #[test]
    fn r280_radiant_with_nothing_played_earlier_previews_0_and_gains_nothing() {
        previews_and_gains(true, 0);
    }
}
