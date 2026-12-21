//! SPEC §8.14 FvH #189 Plagiarized: Emergent Mind, a frozen copy of IA #214 (R2195003, R4577000, FV4; §8.13,
//! R5235001, R5691005, R767000, R5700001, R2476000, R8686001).
//! A copy, not a re-export, so later IA patches do not move it.
//! At each of its controller's ends of turn its memory `played` remembers `cards_played_this_turn` (itself
//! included on the turn it is played); at their next start of turn a permanent `buff` of the declared `buff`
//! times that count lands (R4593009). A Mind that arrived on the opponent's turn remembered nothing, so gains
//! nothing at its first start.

use jackioh_engine::effects::{buff, remember};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-189";

const PLAYED: &str = "played";

fn mind() -> Script {
    Script {
        end_of_turn: Some(hook(|ctx| {
            vec![remember(json_as(json!({
                "key": PLAYED,
                "value": cards_played_this_turn(ctx.state, ctx.controller),
            })))]
        })),
        start_of_turn: Some(hook(|ctx| {
            let last =
                recalled(ctx, PLAYED).and_then(|stored| stored.as_i64()).unwrap_or(0) as i32;
            let gain = param(&*ctx, "buff") * last;
            vec![buff(json_as(json!({
                "target": { "of": "self" },
                "attack": gain,
                "health": gain,
            })))]
        })),
        preview: Some(preview()),
        ..Script::default()
    }
}

/// R8686001, R2476000: on the field, the plays its next start counts, after "for each card you played last
/// turn": on its controller's turn the plays so far, which their end remembers; on the opponent's, what that
/// end remembered (none for a card that arrived since). Each play was public.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let played = if ctx.your_turn {
            cards_played_this_turn(ctx.state, ctx.controller)
        } else {
            ctx.self_.memory.get(PLAYED).and_then(Value::as_i64).unwrap_or(0) as i32
        };
        vec![count_preview("for each card you played last turn", played)]
    })
}

pub fn script() -> CardScripts {
    // The same script: the Radiant face's +3/+3 is its declared `buff`.
    let radiant = mind();
    CardScripts {
        base: mind(),
        radiant,
    }
}

// IA #214's tests (R4593009), on this card.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    fn standing(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "field": [{ "def": ID, "lane": 1, "radiant": radiant }],
                "hand": [FILLER, FILLER],
                "library": crate::filler(8),
                "mana": 10,
            },
            "p2": idle(),
        }))
    }

    fn stats(s: &Scenario) -> (i32, i32) {
        let unit = s.unit_at(P1, 1);
        let view = unit_view(s.state(), &unit);
        (view.attack, view.health)
    }

    /// R4593009: the Mind counts itself among the cards played on the turn it is played.
    fn counts_itself_on_the_turn_it_is_played(radiant: bool, per_play: i32) {
        let mut s = scenario(json!({
            "seed": "mind-self",
            "p1": { "hand": [card_spec(ID, radiant), FILLER], "library": crate::filler(8), "mana": 10 },
            "p2": idle(),
        }));
        s.play(ID, json!({ "zone": 1 }));
        let before = stats(&s);
        s.end_turn();
        s.end_turn();
        let after = stats(&s);
        assert_eq!(
            (after.0 - before.0, after.1 - before.1),
            (per_play, per_play),
            "itself alone was played: one play remembered"
        );
    }

    mod base {
        use super::*;

        #[test]
        fn r4593009_it_counts_itself_on_the_turn_it_is_played() {
            counts_itself_on_the_turn_it_is_played(false, 1);
        }

        #[test]
        fn r4593009_gains_for_last_turns_plays_and_nothing_for_none() {
            let mut s = standing(false, "mind-base");
            s.end_turn();
            s.end_turn();
            s.end_turn();
            assert_eq!(stats(&s), (4, 4), "no plays remembered, no gain");
            s.end_turn();
            s.play(FILLER, json!({}));
            s.play(FILLER, json!({}));
            s.end_turn();
            s.end_turn();
            s.end_turn();
            assert_eq!(stats(&s), (6, 6));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4593009_r5700001_it_counts_itself_on_the_turn_it_is_played() {
            counts_itself_on_the_turn_it_is_played(true, 3);
        }

        #[test]
        fn r4593009_r5700001_gains_3_3_per_play() {
            let mut s = standing(true, "mind-radiant");
            s.play(FILLER, json!({}));
            s.play(FILLER, json!({}));
            s.end_turn();
            s.end_turn();
            s.end_turn();
            assert_eq!(stats(&s), (14, 14));
        }
    }

    /// R8686001 (R2476000): what the card remembers, shown in its text.
    mod r8686001_shows_what_it_remembers {
        use super::*;
        fn board(def: Value) -> Scenario {
            scenario(json!({
                "seed": "remembered",
                "p1": { "field": [def], "hand": [FILLER, FILLER], "library": crate::filler(4), "mana": 10 },
                "p2": idle(),
            }))
        }

        fn shown(plays: i32) -> Vec<(String, i32, Option<String>)> {
            vec![("for each card you played last turn".to_string(), plays, None)]
        }

        #[test]
        fn r8686001_it_shows_the_plays_its_next_start_counts() {
            let mut s = board(json!({ "def": super::super::ID, "lane": 1 }));
            let id = s.card(super::super::ID).id.clone();
            assert_eq!(crate::preview_seen(&s, P1, &id), shown(0));
            s.play(FILLER, json!({}));
            assert_eq!(crate::preview_seen(&s, P1, &id), shown(1));
            s.end_turn();
            // On the opponent's turn, what its controller's end remembered.
            assert_eq!(crate::preview_seen(&s, P2, &id), shown(1));
            s.end_turn();
            assert_eq!(crate::preview_seen(&s, P1, &id), shown(0));
        }
    }
}
