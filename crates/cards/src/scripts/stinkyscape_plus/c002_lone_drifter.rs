//! SPEC §8.12 S+ #2 Lone Drifter (R1420, R3535000, R7619001).
//! "Has +X/+X while all your Unit zones are full": a self aura (§10.4 layer 5, R7619001) read whenever its
//! stats are: no zone of its controller's unit row is empty (a pile counts once, a Dormant card fills its
//! zone, R1839000; a zone a GIGA covers or the slash voided is full, R3546000, R3554002). It gives nothing
//! once a zone opens again. `buff` on the base face, `buff2` on the Radiant (the faces print different
//! numbers).

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-002";

/// No unit zone is empty by the board's own reading (`is_empty`), so a GIGA-covered (R3546000) or voided
/// (R3554002) zone counts as full.
fn zones_full(state: &GameState, controller: PlayerId) -> bool {
    slots_of(controller, Row::Units)
        .into_iter()
        .all(|slot| !is_empty(state, slot))
}

fn drifter(key: &'static str) -> Script {
    Script {
        aura: Some(aura_hook(move |args| {
            if !zones_full(args.state, args.self_.controller) {
                return Vec::new();
            }
            let bonus = param(&args, key);
            let id = args.self_.id.clone();
            vec![AuraEntry {
                applies: Box::new(move |card: &CardInstance| card.id == id),
                mod_: StatMod {
                    attack: Some(bonus),
                    max_health: Some(bonus),
                    ..StatMod::default()
                },
            }]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: drifter("buff"),
        radiant: drifter("buff2"),
    }
}

/// R767000: replays before issue #7619, whose script ran an Evolve text.
pub fn script_before_7619() -> CardScripts {
    before_7619::script()
}

mod before_7619 {
    use jackioh_engine::prelude::*;


    /// R3536001: no unit zone is empty by the board's own reading (`is_empty`), so a GIGA-covered
    /// (R3546000) or voided (R3554002) zone counts as full.
    fn zones_full() -> HasHook {
        read_hook(|a| {
            slots_of(a.self_.controller, Row::Units)
                .into_iter()
                .all(|slot| !is_empty(&*a.state, slot))
        })
    }

    fn gain(key: &'static str) -> Hook {
        hook(move |ctx| {
            let amount = param(ctx, key);
            vec![buff(json_as(json!({
                "target": { "of": "self" },
                "attack": amount,
                "health": amount,
            })))]
        })
    }

    pub fn script() -> CardScripts {
        CardScripts {
            base: Script {
                evolves_when: Some(zones_full()),
                evolve: Some(gain("buff")),
                ..Script::default()
            },
            radiant: Script {
                evolves_when: Some(zones_full()),
                evolve: Some(gain("buff2")),
                ..Script::default()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    fn board(radiant: bool, others: usize) -> Scenario {
        let mut field = vec![json!(card_spec(ID, radiant))];
        field.extend((0..others).map(|_| json!(VANILLA)));
        scenario(json!({
            "p1": { "mana": 10, "hand": [VANILLA, HIT_JOB], "field": field, "library": crate::filler(4) },
            "p2": { "library": crate::filler(4) },
        }))
    }

    mod base {
        use super::*;

        #[test]
        fn five_full_zones_make_it_6_6() {
            let mut s = board(false, 3);
            let drifter = s.unit_at(P1, 1);
            s.expect_stats(&drifter, json!({ "attack": 2, "health": 2 }));
            s.play(VANILLA, json!({ "zone": 5 }));
            s.expect_stats(&drifter, json!({ "attack": 6, "health": 6 }));
            assert!(s.state().pending.is_none(), "it opens no prompt");
        }

        /// R7619001: an aura, not a gain: an opened zone takes the bonus off.
        #[test]
        fn r7619001_an_open_zone_takes_the_bonus_off() {
            let mut s = board(false, 4);
            let drifter = s.unit_at(P1, 1);
            s.expect_stats(&drifter, json!({ "attack": 6, "health": 6 }));
            let other = s.unit_at(P1, 5);
            s.play(HIT_JOB, json!({ "targets": pick::instance(&other) }));
            s.expect_in_zone(&other, "graveyard");
            s.expect_stats(&drifter, json!({ "attack": 2, "health": 2 }));
        }

        /// R3546000: a GIGA in lanes 4 and 5 fills the row though only four piles hold a card.
        #[test]
        fn a_giga_covering_the_last_zone_fills_the_row() {
            const GIGA: &str = "stinkyscapeplus-t-ai-04";
            let mut s = scenario(json!({
                "p1": {
                    "hand": [GIGA],
                    "field": [{ "def": ID }, VANILLA, VANILLA],
                    "mana": 10,
                    "library": crate::filler(4),
                },
                "p2": { "library": crate::filler(4) },
            }));
            let drifter = s.unit_at(P1, 1);
            s.expect_stats(&drifter, json!({ "attack": 2, "health": 2 }));
            s.play(GIGA, json!({ "zone": 4 }));
            s.expect_stats(&drifter, json!({ "attack": 6, "health": 6 }));
        }

        #[test]
        fn four_zones_give_nothing() {
            let mut s = board(false, 3);
            let drifter = s.unit_at(P1, 1);
            s.end_turn();
            s.end_turn();
            s.expect_stats(&drifter, json!({ "attack": 2, "health": 2 }));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn five_full_zones_make_it_12_12() {
            let mut s = board(true, 3);
            let drifter = s.unit_at(P1, 1);
            s.expect_stats(&drifter, json!({ "attack": 4, "health": 4 }));
            s.play(VANILLA, json!({ "zone": 5 }));
            s.expect_stats(&drifter, json!({ "attack": 12, "health": 12 }));
            assert_no_prompt(&s);
        }
    }
}
