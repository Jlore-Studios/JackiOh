//! SPEC §8.12 S+ #25 Snom Bunny (R1420, R3535000, R4322000, R3554003, R9456000).
//! The Death takes a random enemy permanent (E6's take control, R3550009) through the match rng. On
//! the Radiant face the draw is luck-based (R3567005): it draws again for its Lucky plus its
//! controller's Luck (R1438) and keeps the dearer permanent (R396's `cost_now`, never the price
//! paid), the earlier draw on a tie. Can't Defend and Lucky 1 are catalog data (R2657000). R7867004: its Overload (1) was its Cry's, a mana
//! less next turn (`next_turn_mana`), as VG #137 Small Shopper's; kept for replays (R767000):
//! `script_before_9280`.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplus-025";

/// "Overload (1)".
const OVERLOAD: i32 = 1;

/// R7867004: the face with its Overload Cry.
fn overloaded() -> Script {
    Script {
        cry: Some(hook(|_ctx| vec![next_turn_mana(json_as(json!({ "amount": -OVERLOAD })))])),
        ..snom_bunny(true, price_paid)
    }
}

pub(crate) fn snom_bunny(slash_aware: bool, cost: CostReader) -> Script {
    Script {
        death: Some(hook(move |ctx| {
            // R3554003: the kept v0.6.9j face draws across a slash, so it keeps the unchecked pool.
            let pool = slash_aware.then(|| enemy_permanent_pool(ctx));
            let enemies = pool.unwrap_or_else(|| enemy_permanents(ctx.state, ctx.controller));
            if enemies.is_empty() {
                return Vec::new();
            }
            let state: &GameState = &*ctx.state;
            let costs: Vec<i32> = enemies
                .iter()
                .map(|card| cost(state, card))
                .collect();
            let n = enemies.len() as i32;
            let lucky =
                ctx.self_.as_ref().map_or(0, |me| lucky_on(state, me)) + luck_of(state, ctx.controller);
            // R5236020: a net luck below 0 rolls again too, keeping the worst.
            let index = if lucky != 0 {
                ctx.rng.lucky(
                    lucky,
                    |rng| rng.int(n),
                    |a, b| {
                        if costs[b as usize] > costs[a as usize] {
                            b
                        } else {
                            a
                        }
                    },
                )
            } else {
                ctx.rng.int(n)
            };
            vec![steal(json_as(
                json!({ "instanceId": enemies[index as usize].id.clone() }),
            ))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: snom_bunny(true, cost_now),
        radiant: snom_bunny(true, cost_now),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: overloaded(),
        radiant: overloaded(),
    }
}

/// R767000: before Stinkyscape++ Balance Changes V, no Overload.
pub fn script_before_balance_v() -> CardScripts {
    CardScripts {
        base: snom_bunny(true, price_paid),
        radiant: snom_bunny(true, price_paid),
    }
}

/// R767000: v0.6.9k and before: the Death drew across a slash too (R3554003).
pub fn script_v0_6_9j() -> CardScripts {
    CardScripts {
        base: snom_bunny(false, price_paid),
        radiant: snom_bunny(false, price_paid),
    }
}

// S+ #25 Snom Bunny — SPEC §8.12 row 25 (R3550009, R2657000, R3567005).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;
    use jackioh_engine::testkit::{Scenario, cursor_where};

    /// A Unit that may defend, beside the Bunny.
    const GUARD: &str = "stand-in (2) 6/4";
    const CHEAP: &str = "stand-in (1) 1/1";
    const DEAR: &str = "stand-in (5) 5/5";
    /// A Field Spell printing Dormant (R3556000).
    const DOME: &str = "stinkyscapeplus-063";

    fn death_takes(seed: &str, radiant: bool, enemies: Value) -> Option<String> {
        let mut s = weapon_board(
            seed,
            json!({
                "mana": 10,
                "hand": [HIT_JOB],
                "field": [card_spec(ID, radiant)],
                "library": filler(4),
            }),
            json!({ "field": enemies, "library": filler(4) }),
        );
        let bunny = s.unit_at(P1, 1).id;
        s.play(
            HIT_JOB,
            json!({ "targets": [{ "pick": "instance", "instanceId": bunny }] }),
        );
        (1..=5)
            .filter_map(|lane| s.unit(P1, lane))
            .find(|unit| unit.def_id == CHEAP || unit.def_id == DEAR)
            .map(|unit| unit.def_id)
    }

    fn death_takes_drawing(
        radiant: bool,
        backrow: Value,
        enemies: [&str; 2],
        draws: (i32, i32),
    ) -> Option<String> {
        let mut s = weapon_board(
            "s025-drawn",
            json!({
                "mana": 10,
                "hand": [HIT_JOB],
                "field": [card_spec(ID, radiant)],
                "backrow": backrow,
                "library": filler(4),
            }),
            json!({ "field": enemies, "library": filler(4) }),
        );
        let seed = s.state().seed.clone();
        let cursor = cursor_where(&seed, |cursor| {
            let mut rng = Rng::new(&seed, cursor);
            (rng.int(2), rng.int(2)) == draws
        });
        s.state_mut().rng_cursor = cursor;
        let bunny = s.unit_at(P1, 1).id;
        s.play(
            HIT_JOB,
            json!({ "targets": [{ "pick": "instance", "instanceId": bunny }] }),
        );
        assert_eq!(s.state().rng_cursor, cursor + 2, "the Death's two draws and no other");
        (1..=5)
            .filter_map(|lane| s.unit(P1, lane))
            .find(|unit| enemies.contains(&unit.def_id.as_str()))
            .map(|unit| unit.def_id)
    }

    /// The base Bunny killed at `cursor`, with an Overdrive Dome asleep in the enemy backrow (R4322000).
    fn death_beside_a_dormant_dome(cursor: u32, enemies: Value) -> Scenario {
        let mut s = weapon_board(
            "s025-dormant",
            json!({
                "mana": 10,
                "hand": [HIT_JOB],
                "field": [card_spec(ID, false)],
                "library": filler(4),
            }),
            json!({
                "field": enemies,
                "backrow": [{ "def": DOME, "faceUp": true, "slumber": { "turns": 2 } }],
                "library": filler(4),
            }),
        );
        s.state_mut().rng_cursor = cursor;
        let bunny = s.unit_at(P1, 1).id;
        s.play(
            HIT_JOB,
            json!({ "targets": [{ "pick": "instance", "instanceId": bunny }] }),
        );
        s
    }

    /// R3554003: on a slashed board the Death's pick stops at the slash, whatever the draw.
    #[test]
    fn r3554003_its_death_draws_only_among_the_permanents_of_its_own_half() {
        for cursor in 0..16u32 {
            let mut s = weapon_board(
                "s025-slashed",
                json!({
                    "mana": 10,
                    "hand": [HIT_JOB],
                    "field": [ID],
                    "library": filler(4),
                }),
                json!({
                    "field": [{ "def": CHEAP, "lane": 2 }, { "def": DEAR, "lane": 4 }],
                    "library": filler(4),
                }),
            );
            s.state_mut().slashed_lane = Some(3);
            s.state_mut().rng_cursor = cursor;
            let bunny = s.unit_at(P1, 1).id;
            s.play(
                HIT_JOB,
                json!({ "targets": [{ "pick": "instance", "instanceId": bunny }] }),
            );
            assert_eq!(s.card(CHEAP).controller, P1, "cursor {cursor}: the permanent on its half is taken");
            assert_eq!(s.card(DEAR).controller, P2, "cursor {cursor}: the one across the slash stays");
        }
    }

    #[test]
    fn r4322000_its_death_passes_a_dormant_field_spell_by_and_takes_the_awake_permanent() {
        for cursor in 0..16u32 {
            let s = death_beside_a_dormant_dome(cursor, json!([DEAR]));
            assert_eq!(s.card(DEAR).controller, P1, "cursor {cursor}");
            assert_eq!(s.card(DOME).controller, P2, "cursor {cursor}");
            assert_eq!(slumber_turns_of(s.card(DOME)), Some(2), "cursor {cursor}");
        }
    }

    #[test]
    fn r4322000_with_only_a_dormant_dome_nothing_changes_hands_and_nothing_is_drawn() {
        let s = death_beside_a_dormant_dome(0, json!([]));
        assert_eq!(s.count("controlChanged"), 0);
        assert_eq!(s.card(DOME).controller, P2);
        assert_eq!(s.state().rng_cursor, 0, "no permanent to draw among: no draw");
    }

    #[test]
    fn r3567005_on_a_tie_of_cost_the_radiant_death_keeps_the_earlier_draw() {
        // Two enemies of the same cost: the first draw stands, whichever lane it named.
        const FIRST: &str = "stand-in (1) 1/1";
        const SECOND: &str = "stand-in (1) 2/2";
        for (draws, kept) in [((0, 1), FIRST), ((1, 0), SECOND)] {
            let taken = death_takes_drawing(true, json!([]), [FIRST, SECOND], draws);
            assert_eq!(taken, Some(kept.to_string()), "draws {draws:?}");
        }
    }

    /// R3567005, R987: its controller's Luck adds draws, so the base face too keeps the dearer permanent.
    /// No card gives Luck since R3140000, so Feng Shui's kept v0.5.11r script lends it.
    #[test]
    fn r3567005_its_controllers_luck_draws_again_and_keeps_the_dearer_permanent() {
        const FENG_SHUI: &str = "meditative-040";
        crate::under_kept(FENG_SHUI, crate::scripts::meditative::c040_feng_shui::script_v0_5_11o(), || {
            let taken = death_takes_drawing(false, json!([FENG_SHUI]), [CHEAP, DEAR], (0, 1));
            assert_eq!(taken, Some(DEAR.to_string()), "the second draw, the dearer, is kept");
        });
    }

    #[test]
    fn the_base_face_can_t_defend() {
        let mut s = scenario(json!({
            "seed": "s025-defend",
            "p1": { "mana": 10, "hand": [ID, GUARD], "library": filler(4) },
            "p2": { "hand": [GUARD], "library": filler(4) },
        }));
        s.play(GUARD, json!({ "zone": 2 }));
        s.play(ID, json!({ "zone": 1 }));
        let bunny = s.unit_at(P1, 1).id;
        let control = s.unit_at(P1, 2).id;
        s.end_turn();
        s.end_turn();
        s.switch_position(&control);
        s.expect_refused(|s| s.switch_position(&bunny));
    }

    #[test]
    fn its_death_takes_the_enemy_permanent() {
        for radiant in [false, true] {
            let taken = death_takes("s025-take", radiant, json!([DEAR]));
            assert_eq!(taken, Some(DEAR.to_string()));
        }
    }

    #[test]
    fn its_death_with_no_enemy_permanent_takes_nothing() {
        for radiant in [false, true] {
            let taken = death_takes("s025-empty", radiant, json!([]));
            assert_eq!(taken, None);
        }
    }

    #[test]
    fn r3567005_the_radiant_lucky_roll_takes_the_dearer_permanent_more_often() {
        let mut base = 0;
        let mut radiant = 0;
        for n in 0..20 {
            let enemies = json!([CHEAP, DEAR]);
            if death_takes(&format!("s025-lucky-base-{n}"), false, enemies.clone()) == Some(DEAR.to_string())
            {
                base += 1;
            }
            if death_takes(&format!("s025-lucky-radiant-{n}"), true, enemies) == Some(DEAR.to_string()) {
                radiant += 1;
            }
        }
        assert!(
            radiant > base,
            "the Radiant face takes the dearer permanent more often ({radiant} vs {base})"
        );
    }

    /// The mana p1 will have less next turn.
    fn overload(s: &Scenario) -> i32 {
        -s.state().players[P1].mana.next_turn_mod
    }

    /// What p1 is Overloaded by once it plays the Bunny.
    fn overload_after_play(radiant: bool) -> i32 {
        let mut s = scenario(json!({
            "p1": { "mana": 10, "hand": [card_spec(ID, radiant), FILLER], "library": filler(4) },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }));
        assert_eq!(overload(&s), 0);
        s.play(ID, json!({ "zone": 1 }));
        s.expect_in_zone(ID, "field");
        overload(&s)
    }

    #[test]
    fn r7867004_played_it_overloads_nothing_on_either_face() {
        for radiant in [false, true] {
            assert_eq!(overload_after_play(radiant), 0, "radiant {radiant}");
        }
    }

    /// R7867004, R767000: until #9280 its Cry Overloaded (1).
    #[test]
    fn r7867004_r767000_the_script_kept_before_9280_overloads_1_on_both_faces() {
        crate::under_kept(ID, script_before_9280(), || {
            for radiant in [false, true] {
                assert_eq!(overload_after_play(radiant), OVERLOAD, "radiant {radiant}");
            }
        });
    }

    #[test]
    fn r7867004_under_the_kept_script_summoned_without_its_cry_it_overloads_nothing() {
        crate::under_kept(ID, script_before_9280(), || {
            let mut s = scenario(json!({
                "p1": { "mana": 10, "hand": [FILLER], "field": [card_spec(ID, false)], "library": filler(4) },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            s.end_turn();
            assert_eq!(overload(&s), 0);
        });
    }

    #[test]
    fn r767000_kept_before_balance_v_it_overloads_nothing() {
        crate::under_kept(ID, script_before_balance_v(), || {
            let mut s = scenario(json!({
                "p1": { "mana": 10, "hand": [ID, FILLER], "library": filler(4) },
                "p2": { "hand": [FILLER], "library": filler(4) },
            }));
            s.play(ID, json!({ "zone": 1 }));
            assert_eq!(overload(&s), 0);
        });
    }

    /// The Radiant Death between `rival`, played in lane 1, and a (3) Unit, whichever is drawn first.
    fn ranked_against_a_3(rival: &str, options: Value) -> String {
        const THREE: &str = "stand-in (3) 3/3";
        let taken = [(0, 1), (1, 0)].map(|draws| {
            let mut s = against_played(
                json!({ "hand": [HIT_JOB], "field": [card_spec(ID, true)] }),
                &[(rival, options.clone()), (THREE, json!({ "zone": 4 }))],
            );
            let enemies = [s.unit_at(P2, 1), s.unit_at(P2, 4)];
            let seed = s.state().seed.clone();
            s.state_mut().rng_cursor = cursor_where(&seed, |cursor| {
                let mut rng = Rng::new(&seed, cursor);
                (rng.int(2), rng.int(2)) == draws
            });
            let bunny = s.unit_at(P1, 1);
            s.play(HIT_JOB, pick::targets(pick::instance(&bunny)));
            let mut stolen = enemies.iter().filter(|enemy| s.card(*enemy).controller == P1);
            let taken = must(stolen.next(), "the permanent it takes").def_id.clone();
            assert!(stolen.next().is_none(), "one permanent");
            taken
        });
        assert_eq!(taken[0], taken[1], "whichever is drawn first");
        taken[0].clone()
    }

    #[test]
    fn r9456000_the_radiant_death_ranks_an_embiggened_permanent_at_its_base_cost() {
        let wall = ranked_against_a_3(THORIUM_WALL, json!({ "embiggen": true, "zone": 1 }));
        assert_eq!(wall, "stand-in (3) 3/3", "a (1) Wall that was paid (4)");
        for options in [json!({ "x": 4, "zone": 1 }), json!({ "x": 4, "zone": 1, "free": true })] {
            assert_eq!(ranked_against_a_3(BUFF_BILLY, options), BUFF_BILLY, "an X of 4");
        }
    }
}
