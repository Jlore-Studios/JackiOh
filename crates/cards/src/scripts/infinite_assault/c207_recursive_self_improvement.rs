//! IA #207 Recursive Self-Improvement (SPEC §8.13 row 207, R4577000, R4593004, R1246).
//! One declared friendly Unit, aimed to help (R656); a Cry (R1): `buff` plus the cast card's
//! memory `extra`, then `shuffle_into` of a fresh same-face card whose `extra` carries that
//! bonus plus `more`.

use jackioh_engine::effects::{buff, shuffle_into};
use jackioh_engine::prelude::*;

use crate::live_counts::{anywhere, worded};

pub const ID: &str = "infiniteassault-207";

const EXTRA: &str = "extra";

fn targets() -> Vec<TargetDecl> {
    vec![TargetDecl {
        aim: Some(TargetAim::Help),
        ..TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"] }))
    }]
}

/// R8855000: what a grown copy gives, once it gives more than its text says.
fn grown() -> PreviewHook {
    anywhere(|ctx| {
        let extra = ctx.self_.memory.get(EXTRA).and_then(Value::as_i64).unwrap_or(0) as i32;
        let printed = param(ctx, "buff");
        let gives = printed + extra;
        let shown = worded(&format!("+{printed}/+{printed}"), gives, format!("+{gives}/+{gives}"));
        (extra > 0).then_some(shown)
    })
}

fn improvement(radiant_face: bool) -> Script {
    Script {
        targets: targets(),
        cry: Some(hook(move |ctx| {
            let Some(_) = instance_of(ctx, &TargetSpec::Chosen { index: None }) else {
                return vec![];
            };
            let extra = recalled(ctx, EXTRA).and_then(|stored| stored.as_i64()).unwrap_or(0) as i32;
            let gain = param(&*ctx, "buff") + extra;
            let mut memory = IndexMap::new();
            memory.insert(EXTRA.to_string(), json!(extra + param(&*ctx, "more")));
            vec![
                buff(json_as(json!({
                    "target": { "of": "chosen" },
                    "attack": gain,
                    "health": gain,
                }))),
                shuffle_into(json_as(json!({
                    "defId": ID,
                    "count": 1,
                    "player": "self",
                    "radiant": radiant_face,
                    "memory": memory,
                }))),
            ]
        })),
        preview: Some(grown()),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: improvement(false),
        radiant: improvement(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{EXTRA, ID};

    fn cast(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "field": [VANILLA],
                "hand": [card_spec(ID, radiant), FILLER],
                "library": crate::filler(4),
                "mana": 10,
            },
            "p2": idle(),
        }));
        let unit = s.unit_at(P1, 1);
        s.play(ID, pick::targets(pick::instance(&unit)));
        s
    }

    fn copies(s: &Scenario) -> Vec<CardInstance> {
        s.state().players[P1]
            .library
            .iter()
            .filter(|card| card.def_id == ID)
            .cloned()
            .collect()
    }

    fn stats(s: &Scenario) -> (i32, i32) {
        let unit = s.unit_at(P1, 1);
        let view = unit_view(s.state(), &unit);
        (view.attack, view.health)
    }

    fn draw_copy(s: &mut Scenario) {
        let id = copies(s)[0].id.clone();
        let state = s.state_mut();
        let at = state.players[P1]
            .library
            .iter()
            .position(|card| card.id == id)
            .expect("the copy is in the library");
        let card = state.players[P1].library.remove(at);
        state.players[P1].hand.push(card);
    }

    mod base {
        use super::*;

        #[test]
        fn r4593004_gives_2_2_and_shuffles_a_copy_remembering_2_more() {
            let mut s = cast(false, "improvement-base");
            assert_eq!(stats(&s), (6, 6));
            let shuffled = copies(&s);
            assert_eq!(shuffled.len(), 1);
            assert_eq!(
                shuffled[0].memory.get(EXTRA).and_then(Value::as_i64),
                Some(2)
            );
            draw_copy(&mut s);
            let unit = s.unit_at(P1, 1);
            s.play(ID, pick::targets(pick::instance(&unit)));
            assert_eq!(stats(&s), (10, 10), "the copy gives buff plus extra");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r4593004_gives_4_4_and_shuffles_a_copy_remembering_4_more() {
            let mut s = cast(true, "improvement-radiant");
            assert_eq!(stats(&s), (8, 8));
            let shuffled = copies(&s);
            assert_eq!(shuffled.len(), 1);
            assert!(shuffled[0].radiant, "the copy keeps the face");
            assert_eq!(
                shuffled[0].memory.get(EXTRA).and_then(Value::as_i64),
                Some(4)
            );
            draw_copy(&mut s);
            let unit = s.unit_at(P1, 1);
            s.play(ID, pick::targets(pick::instance(&unit)));
            assert_eq!(stats(&s), (16, 16), "the copy gives buff plus extra");
        }
    }
}
