//! SPEC §8.12 S+ #T-AI-5 Lantern Distiller (R482, R1420, R3535000, R7619000, R3571001, R1421).
//! "The first time your turn starts" is a `start_of_turn` hook running on its controller's turn alone
//! ("owner's" as Burn reads it, R3540001), behind the first-time mark (`first_time`, R7619000). Declares no
//! numbers (R482).
//! Row: R767000, R3536001, R3536000.

use jackioh_engine::effects::buff;
use jackioh_engine::prelude::*;

use crate::first_time::{first_time, first_time_preview};

pub const ID: &str = "stinkyscapeplus-t-ai-05";

const GAIN: i32 = 2;

const RADIANT_GAIN: i32 = 4;

fn face(gain: i32) -> Script {
    Script {
        start_of_turn: Some(hook(move |ctx| {
            first_time(
                ctx,
                vec![buff(json_as(json!({
                    "target": { "of": "self" },
                    "attack": gain,
                    "health": gain,
                })))],
            )
        })),
        preview: Some(first_time_preview("The first time your turn starts")),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(GAIN),
        radiant: face(RADIANT_GAIN),
    }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::effects::{buff, evolve};
    use jackioh_engine::prelude::*;


    const GAIN: i32 = 2;

    const RADIANT_GAIN: i32 = 4;

    fn face(gain: i32) -> Script {
        Script {
            start_of_turn: Some(hook(|_ctx| {
                vec![evolve(json_as(json!({ "target": { "of": "self" } })))]
            })),
            evolve: Some(hook(move |_ctx| {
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
            base: face(GAIN),
            radiant: face(RADIANT_GAIN),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GAIN, ID, RADIANT_GAIN};
    use crate::testing::*;

    #[test]
    fn grows_at_its_controllers_next_turn_start_once() {
        for radiant in [false, true] {
            let mut s = weapon_board(
                "s-t-ai-05",
                json!({ "field": [card_spec(ID, radiant)] }),
                json!({}),
            );
            let (attack, health, gain) = if radiant {
                (2, 4, RADIANT_GAIN)
            } else {
                (1, 2, GAIN)
            };
            s.expect_stats(ID, json!({ "attack": attack, "health": health }));
            s.end_turn();
            s.expect_stats(ID, json!({ "attack": attack, "health": health }));
            s.end_turn();
            assert_eq!(s.state().active, P1);
            s.expect_stats(ID, json!({ "attack": attack + gain, "health": health + gain }));
            // Once: the turn after changes nothing.
            next_turn_of(&mut s, P1);
            s.expect_stats(ID, json!({ "attack": attack + gain, "health": health + gain }));
        }
    }
}
