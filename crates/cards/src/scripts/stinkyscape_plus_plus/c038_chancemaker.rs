//! SPEC §8.15 S++ #38 Chancemaker (R1852000, R987, R5687001, R6510000).
//! When launched, roll a lucky d12; the Starship gains +X/+X.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-038";

const SIDES: i32 = 12;

const BASE_PER_FACE: i32 = 1;

const RADIANT_PER_FACE: i32 = 2;

fn chancemaker(per_face: i32) -> Script {
    Script {
        triggers: vec![when_launched("chancemaker", move |ctx, _event| {
            let lucky = ctx.live_self().map_or(0, |ship| lucky_on(&*ctx.state, ship))
                + luck_of(&*ctx.state, ctx.controller);
            let die = roll_die_highest(ctx, SIDES, lucky);
            let gain = die.kept_face() * param_or(&*ctx, "multiple", per_face);
            vec![
                report_rolls(RollKind::Die, SIDES, vec![die]),
                buff(json_as(json!({
                    "target": { "of": "self" },
                    "attack": gain,
                    "health": gain,
                }))),
            ]
        })],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: chancemaker(BASE_PER_FACE),
        radiant: chancemaker(RADIANT_PER_FACE),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::ID;
    use crate::expect_costs;

    const AP_ROUNDS: &str = "stinkyscape-100"; // AP Rounds: a Starship Piece with Pierce, no text.
    const SIDES: i32 = 12;
    const SEEDS: usize = 8;

    /// p1's Starship holding a Chancemaker, launched: the scenario and what it gained.
    fn launched(seed: &str, radiant: bool) -> (Scenario, i32, i32) {
        let (mut s, ship) = built_starship(
            seed,
            json!([{ "def": ID, "lane": 1, "radiant": radiant }]),
            json!({}),
            json!({}),
        );
        let before = s.stats(ship.as_str());
        launch_starship(&mut s, &ship);
        let after = s.stats(ship.as_str());
        (
            s,
            after.attack - before.attack,
            after.max_health - before.max_health,
        )
    }

    fn d12_rolls(events: &[GameEvent]) -> Vec<RollResult> {
        events
            .iter()
            .filter_map(|event| match event {
                GameEvent::Rolled {
                    kind: RollKind::Die,
                    sides: SIDES,
                    rolls,
                    ..
                } => Some(rolls.clone()),
                _ => None,
            })
            .flatten()
            .collect()
    }

    fn keyword_names(s: &Scenario, id: &str) -> Vec<String> {
        let mut names: Vec<String> = s.stats(id).keywords.iter().map(keyword_key).collect();
        names.sort();
        names
    }

    #[test]
    fn its_faces_are_2_2_lucky_1_and_4_4_lucky_2() {
        for (radiant, size, lucky) in [(false, 2, "Lucky 1"), (true, 4, "Lucky 2")] {
            let mut s = scenario(json!({
                "seed": "chancemaker-faces",
                "p1": {
                    "field": [card_spec(ID, radiant)],
                    "hand": [FILLER],
                    "library": filler(4),
                },
                "p2": idle(),
            }));
            let chancemaker = s.unit_at(P1, 1).id;
            s.expect_stats(chancemaker.as_str(), json!({ "attack": size, "health": size }));
            assert_eq!(
                keyword_names(&s, &chancemaker),
                [lucky, "Starship Piece"],
                "radiant {radiant}"
            );
        }
    }

    #[test]
    fn r6510000_it_costs_3_on_both_faces() {
        for radiant in [false, true] {
            let mut s = scenario(json!({
                "seed": "chancemaker-cost",
                "p1": {
                    "hand": [card_spec(ID, radiant), FILLER],
                    "library": filler(4),
                    "mana": 10,
                },
                "p2": idle(),
            }));
            expect_costs(&mut s, ID, 3, json!({ "zone": 1 }));
        }
    }

    #[test]
    fn r5687001_launched_its_starship_gains_x_x_where_x_is_a_d12_face() {
        for seed in 0..SEEDS {
            let (_, attack, health) = launched(&format!("chancemaker-{seed}"), false);
            assert_eq!(attack, health, "seed {seed}: +X/+X");
            assert!(
                (1..=SIDES).contains(&attack),
                "seed {seed}: +{attack} is no d12 face"
            );
        }
    }

    #[test]
    fn r5687001_radiant_launched_its_starship_gains_2x_2x() {
        for seed in 0..SEEDS {
            let (_, attack, health) = launched(&format!("chancemaker-radiant-{seed}"), true);
            assert_eq!(attack, health, "seed {seed}: +2X/+2X");
            assert_eq!(attack % 2, 0, "seed {seed}: +{attack} is no doubled face");
            assert!(
                (2..=2 * SIDES).contains(&attack),
                "seed {seed}: +{attack} is past twice a d12"
            );
        }
    }

    #[test]
    fn r987_at_lucky_1_the_d12_keeps_the_highest_of_two_rolls() {
        for seed in 0..SEEDS {
            let (s, attack, _) = launched(&format!("chancemaker-roll-{seed}"), false);
            let rolls = d12_rolls(s.last_events());
            assert_eq!(rolls.len(), 1, "seed {seed}: one d12");
            assert_eq!(rolls[0].faces.len(), 2, "seed {seed}: 1 + Lucky 1 rolls");
            let highest = must(rolls[0].faces.iter().copied().max(), "a face");
            assert_eq!(
                rolls[0].kept_face(),
                highest,
                "seed {seed}: the highest face is kept"
            );
            assert_eq!(attack, highest, "seed {seed}: +X/+X of the kept face");
        }
    }

    #[test]
    fn r987_radiant_at_lucky_2_the_d12_keeps_the_highest_of_three_rolls() {
        for seed in 0..SEEDS {
            let (s, attack, _) = launched(&format!("chancemaker-roll-radiant-{seed}"), true);
            let rolls = d12_rolls(s.last_events());
            assert_eq!(rolls.len(), 1, "seed {seed}: one d12");
            assert_eq!(rolls[0].faces.len(), 3, "seed {seed}: 1 + Lucky 2 rolls");
            let highest = must(rolls[0].faces.iter().copied().max(), "a face");
            assert_eq!(
                rolls[0].kept_face(),
                highest,
                "seed {seed}: the highest face is kept"
            );
            assert_eq!(attack, 2 * highest, "seed {seed}: +2X/+2X of the kept face");
        }
    }

    #[test]
    fn played_it_rolls_nothing() {
        let mut s = scenario(json!({
            "seed": "chancemaker-played",
            "p1": { "hand": [ID, FILLER], "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        s.play(ID, json!({ "zone": 1 }));
        assert_eq!(s.last_count("rolled"), 0);
        let chancemaker = s.unit_at(P1, 1).id;
        s.expect_stats(chancemaker.as_str(), json!({ "attack": 2, "health": 2 }));
    }

    #[test]
    fn the_fusion_alone_rolls_nothing() {
        let (s, ship) = built_starship(
            "chancemaker-dormant",
            json!([{ "def": ID, "lane": 1 }]),
            json!({}),
            json!({}),
        );
        assert_eq!(s.count("rolled"), 0);
        let view = s.stats(ship.as_str());
        assert_eq!(
            (view.attack, view.max_health),
            (2, 2),
            "the Dormant Starship holds its 2/2 alone"
        );
    }

    #[test]
    fn a_chancemaker_on_the_field_gives_another_starships_launch_nothing() {
        let (mut s, ship) = built_starship(
            "chancemaker-standing",
            json!([{ "def": AP_ROUNDS, "lane": 1 }]),
            json!({ "field": [{ "def": ID, "lane": 3 }] }),
            json!({}),
        );
        let before = s.stats(ship.as_str());
        launch_starship(&mut s, &ship);
        let after = s.stats(ship.as_str());
        assert_eq!(
            (after.attack, after.max_health),
            (before.attack, before.max_health)
        );
        assert!(d12_rolls(s.last_events()).is_empty());
    }

    #[test]
    fn r5687001_two_fused_chancemakers_roll_once_each_and_the_gain_lasts() {
        let (mut s, ship) = built_starship(
            "chancemaker-r5687001",
            json!([{ "def": ID, "lane": 1 }, { "def": ID, "lane": 2 }]),
            json!({}),
            json!({}),
        );
        let before = s.stats(ship.as_str()).attack;
        launch_starship(&mut s, &ship);
        let rolls = d12_rolls(s.last_events());
        assert_eq!(rolls.len(), 2, "one d12 each");
        assert!(
            rolls.iter().all(|roll| roll.faces.len() == 3),
            "each at the ship's Lucky 2"
        );
        let gain: i32 = rolls.iter().map(RollResult::kept_face).sum();
        assert_eq!(s.stats(ship.as_str()).attack - before, gain);
        crate::next_turn_of(&mut s, P1);
        assert_eq!(s.stats(ship.as_str()).attack - before, gain, "a lasting buff");
    }
}
