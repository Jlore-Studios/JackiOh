//! SPEC §8.12 S+ #75 J-lease S-Space EX-plorer (R1420, R3535000, R1852003, R58, R7619000).
//! Its own trigger on `starshipLaunched` when the launcher is its controller, the first time a stay
//! (`first_time`, R7619000): one fresh Pack on top of the library (`shuffle_into` at the top, so the next
//! draw is the Pack, which casts on draw); the Radiant face's is Radiant. Cloaked is catalog data (R783004).
//! Row: R767000, R3536001, R3536000, R3536003.

use jackioh_engine::prelude::*;

use crate::first_time::{first_time, first_time_preview};

pub const ID: &str = "stinkyscapeplus-075";

/// The Pack its text puts on top of the deck (S+ #75.1).
const PACK: &str = "stinkyscapeplus-075-1";

const PACKS: i32 = 1;

fn explorer(radiant: bool) -> Script {
    Script {
        triggers: vec![TriggerDef::new(
            "explorer-launch",
            &[GameEventType::StarshipLaunched],
            move |ctx, event| match event {
                GameEvent::StarshipLaunched { player, .. } if *player == ctx.controller => {
                    let mut args = json!({ "defId": PACK, "count": PACKS, "position": "top" });
                    if radiant {
                        args["radiant"] = json!(true);
                    }
                    first_time(ctx, vec![shuffle_into(json_as(args))])
                }
                _ => vec![],
            },
        )],
        preview: Some(first_time_preview("The first time you launch a Starship")),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: explorer(false),
        radiant: explorer(true),
    }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::prelude::*;

    const PACK: &str = "stinkyscapeplus-075-1";

    const PACKS: i32 = 1;

    fn explorer(radiant: bool) -> Script {
        Script {
            triggers: vec![TriggerDef::new(
                "explorer-launch",
                &[GameEventType::StarshipLaunched],
                |ctx, event| match event {
                    GameEvent::StarshipLaunched { player, .. } if *player == ctx.controller => {
                        vec![evolve(json_as(json!({ "target": { "of": "self" } })))]
                    }
                    _ => vec![],
                },
            )],
            evolve: Some(hook(move |_ctx| {
                let mut args = json!({ "defId": PACK, "count": PACKS, "position": "top" });
                if radiant {
                    args["radiant"] = json!(true);
                }
                vec![shuffle_into(json_as(args))]
            })),
            ..Script::default()
        }
    }

    pub fn script() -> CardScripts {
        CardScripts {
            base: explorer(false),
            radiant: explorer(true),
        }
    }
}

// S+ #75 J-lease S-Space EX-plorer — SPEC §8.12 row 75 (R7619000, R1852003).
#[cfg(test)]
mod tests {
    use super::{ID, PACK};
    use crate::testing::*;

    /// p1's Starship, one EX-plorer on `side`'s field, and a stocked library for p1.
    fn board(seed: &str, radiant: bool, mine: bool) -> (Scenario, String) {
        let explorer = json!([card_spec(ID, radiant)]);
        let (p1_field, p2_field) = if mine { (explorer, json!([])) } else { (json!([]), explorer) };
        let mut p1 = json!({ "field": [] });
        p1["field"] = p1_field;
        built_starship(seed, json!([{ "def": AP_ROUNDS, "lane": 1 }]), p1, json!({ "field": p2_field }))
    }

    mod base {
        use super::*;

        #[test]
        fn your_launch_puts_a_pack_on_top() {
            let (mut s, ship) = board("s075-base", false, true);
            launch_starship(&mut s, &ship);
            let top = &s.pile(P1, "library")[0];
            assert_eq!(top.def_id, PACK);
            assert!(!top.radiant);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn a_radiant_pack_goes_on_top() {
            let (mut s, ship) = board("s075-radiant", true, true);
            launch_starship(&mut s, &ship);
            let top = &s.pile(P1, "library")[0];
            assert_eq!(top.def_id, PACK);
            assert!(top.radiant);
        }
    }

    #[test]
    fn an_opponents_launch_does_nothing() {
        let (mut s, ship) = board("s075-theirs", false, false);
        launch_starship(&mut s, &ship);
        assert!(s.pile(P1, "library").iter().all(|card| card.def_id != PACK));
    }
}
