//! SPEC §8.14 FvH #149 Plagiarized: Inevitable (R2195003, R4577000, R4593008, R2476000, R8686001, R78, §8.13, R5235001,
//! R767000). A copy of IA #212 as of the set's founding (FV4), not a re-export; cost is card data. A Field
//! Spell's `end_of_turn` hook: its memory `turns` rises by one (this end included) and a permanent
//! `buff_all_units` of `buff` times that count lands on its controller's Units (R4593008; R78 resets the count
//! when it leaves the field).

use jackioh_engine::effects::{buff_all_units, remember};
use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-149";

const TURNS: &str = "turns";

fn inevitable() -> Script {
    Script {
        end_of_turn: Some(hook(|ctx| {
            let turns =
                recalled(ctx, TURNS).and_then(|stored| stored.as_i64()).unwrap_or(0) as i32 + 1;
            let gain = param(&*ctx, "buff") * turns;
            vec![
                remember(json_as(json!({ "key": TURNS, "value": turns }))),
                buff_all_units(json_as(json!({ "attack": gain, "health": gain }))),
            ]
        })),
        preview: Some(preview()),
        ..Script::default()
    }
}

/// R8686001, R2476000: on the field, the turns its next end counts (this one included), after "for each turn
/// this has been on the field"; R78 forgets them off it. Its stay is public.
fn preview() -> PreviewHook {
    condition_hook(|ctx: ConditionContext<'_>| -> Vec<PreviewValue> {
        if ctx.zone != ConditionZone::Field {
            return vec![];
        }
        let turns = ctx.self_.memory.get(TURNS).and_then(Value::as_i64).unwrap_or(0) as i32 + 1;
        vec![count_preview("for each turn this has been on the field", turns)]
    })
}

pub fn script() -> CardScripts {
    // Same script: the Radiant face's +2/+2 is its declared `buff`.
    let radiant = inevitable();
    CardScripts {
        base: inevitable(),
        radiant,
    }
}

// FvH #149 — SPEC §8.14 row 149; IA #212's tests (SPEC §8.13 row 212, R4593008), on this card.
#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;

    fn standing(radiant: bool, seed: &str) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "field": [VANILLA],
                "backrow": [card_spec(ID, radiant)],
                "hand": [FILLER],
                "library": crate::filler(6),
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

    mod base {
        use super::*;

        #[test]
        fn r4593008_gives_1_then_2() {
            let mut s = standing(false, "inevitable-base");
            s.end_turn();
            assert_eq!(stats(&s), (5, 5));
            s.end_turn();
            assert_eq!(stats(&s), (5, 5), "the opponent's end adds nothing");
            s.end_turn();
            assert_eq!(stats(&s), (7, 7));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4593008_gives_2_then_4() {
            let mut s = standing(true, "inevitable-radiant");
            s.end_turn();
            assert_eq!(stats(&s), (6, 6));
            s.end_turn();
            s.end_turn();
            assert_eq!(stats(&s), (10, 10));
        }
    }

    /// R8686001 (R2476000): what the card remembers, shown in its text.
    mod r8686001_shows_what_it_remembers {
        use super::*;
        fn board(def: Value) -> Scenario {
            scenario(json!({
                "seed": "remembered",
                "p1": { "backrow": [def], "hand": [FILLER, FILLER], "library": crate::filler(4), "mana": 10 },
                "p2": idle(),
            }))
        }

        fn shown(turns: i32) -> Vec<(String, i32, Option<String>)> {
            vec![("for each turn this has been on the field".to_string(), turns, None)]
        }

        #[test]
        fn r8686001_it_shows_the_turns_its_next_end_counts_and_the_opponents_end_counts_none() {
            let mut s = board(json!({ "def": super::super::ID, "faceUp": true }));
            let id = s.card(super::super::ID).id.clone();
            assert_eq!(crate::preview_seen(&s, P1, &id), shown(1));
            s.end_turn();
            assert_eq!(crate::preview_seen(&s, P2, &id), shown(2));
            s.end_turn();
            assert_eq!(crate::preview_seen(&s, P1, &id), shown(2));
        }
    }
}
