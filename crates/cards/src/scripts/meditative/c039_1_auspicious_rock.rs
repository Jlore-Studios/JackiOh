//! Meditative #39.1 Auspicious Rock (SPEC §8.8 row 39.1, §2.4; R18, R960, MD-C1, R1438, R3140000, R987,
//! R8190006).
//! `lose_health` on your hero (R18: no pipeline, no Armor), then one roll of the match rng in the hook, Lucky
//! and Luck never rolling it again (R8190006): below 1 in `COSMIC_JADE_ODDS_DENOMINATOR` (1000) it adds the
//! hidden Cosmic Jade (M #39.6) in place of the table's token; otherwise one weighted roll (ME-WEIGHTED-ROLL:
//! `add_rolled` over `AUSPICIOUS_ROCK_ODDS`, R960, MD-C1). The token lands in your hand uncast, on its base
//! face; a burned roll is lost (§2.4). Extra rolls of Lucky or Luck (ME-LUCK; no shipped card gives Luck since
//! #3140, M #40 did through v0.5.11r) keep the better of the table's.

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-039-1";

/// The table the Rock rolls on (R960).
pub const ROCK_TABLE: &str = "auspiciousRock";

fn lose_life(ctx: &EffectContext<'_>) -> Effect {
    lose_health(json_as(json!({ "player": "self", "amount": param(ctx, "life") })))
}

fn rolled() -> Effect {
    add_rolled(json_as(json!({ "table": ROCK_TABLE })))
}

fn rock_cry() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let cosmic = ctx.rng.rare(COSMIC_JADE_ODDS_DENOMINATOR);
            let added = if cosmic {
                add_to_hand(AddToHandArgs {
                    def_id: Some(COSMIC_JADE_DEF_ID.to_string()),
                    ..AddToHandArgs::default()
                })
            } else {
                rolled()
            };
            vec![lose_life(ctx), added]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // Same script: Lucky 2 is printed, which `add_rolled` reads off the running face.
    let base = rock_cry();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

/// R767000: the script #8190 replaced, the table's roll alone.
pub fn script_kept_8190() -> CardScripts {
    let base = Script {
        cry: Some(hook(|ctx| vec![lose_life(ctx), rolled()])),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const DUD: &str = "meditative-039-3";
    const JADE: &str = "meditative-039-2";
    const RED_JADE: &str = "meditative-039-4";

    const FILLER: &str = "core-008";

    fn rank(def_id: &str) -> i64 {
        [DUD, JADE, RED_JADE]
            .iter()
            .position(|id| *id == def_id)
            .map_or(-1, |i| i as i64)
    }

    fn rolled(s: &Scenario) -> String {
        let mut hand = def_ids(&s.hand(P1));
        hand.retain(|def| def != FILLER);
        assert_eq!(hand.len(), 1, "one rolled token");
        hand[0].clone()
    }

    #[test]
    fn r18_loses_2_health_through_armor() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, FILLER], "armor": 5 },
            "p2": { "hand": [FILLER] },
        }));
        s.play(ID, json!({}));

        // R18: lose health is no pipeline, so Armor never stops it; no `damage` event fires.
        s.expect_health(P1, 28);
        assert_eq!(s.view(P1).you.hero.armor, 5, "the Armor is untouched");
    }

    #[test]
    fn r960_adds_one_base_dud_jade_or_red_jade() {
        let mut s = scenario(json!({
            "seed": "rock-roll",
            "p1": { "hand": [ID, FILLER] },
            "p2": { "hand": [FILLER] },
        }));

        s.play(ID, json!({}));

        let def = rolled(&s);
        assert!(rank(&def) >= 0, "{def} is a Dud, a Jade or a Red Jade");
        let card = s
            .hand(P1)
            .into_iter()
            .find(|card| card.def_id == def)
            .expect("the roll");
        assert!(!card.radiant, "the roll lands on its base face");
        // Uncast: in the hand, and no Jade Counter moved for a Jade.
        assert!(rank(&def) != 1 || s.view(P1).you.jade.unwrap_or(0) == 0);
    }

    #[test]
    fn a_full_hand_burns_the_roll() {
        let mut s = scenario(json!({
            "seed": "rock-burn",
            "p1": { "hand": [ID, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER, FILLER] },
            "p2": { "hand": [FILLER] },
        }));

        s.play(ID, json!({}));

        assert_eq!(s.hand(P1).len(), 10);
        let burned = def_ids(&s.pile(P1, "graveyard"));
        assert!(
            burned.iter().any(|def| rank(def) >= 0),
            "the roll burned: {burned:?}"
        );
    }

    #[test]
    fn r960_the_radiant_rock_never_rolls_worse_than_the_base_on_one_seed_and_sometimes_better() {
        crate::register_all();
        let mut worse_never = true;
        let mut better_once = false;
        for n in 0..30 {
            let seed = format!("rock-lucky-{n}");
            let mut base =
                scenario(json!({ "seed": seed, "p1": { "hand": [ID, FILLER] }, "p2": { "hand": [FILLER] } }));
            base.play(ID, json!({}));
            let mut lucky = scenario(
                json!({ "seed": seed, "p1": { "hand": [card_spec(ID, true), FILLER] }, "p2": { "hand": [FILLER] } }),
            );
            lucky.play(ID, json!({}));
            let (plain, gifted) = (rank(&rolled(&base)), rank(&rolled(&lucky)));
            assert!(plain >= 0 && gifted >= 0);
            worse_never &= gifted >= plain;
            better_once |= gifted > plain;
        }
        assert!(worse_never, "Lucky 2 keeps the best of three");
        assert!(better_once, "over 30 seeds some roll improves");
    }

    #[test]
    fn r18_a_hero_immunity_does_not_stop_it() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, FILLER] },
            "p2": { "hand": [FILLER] },
        }));
        // MD-C21's hero immunity stops damage, not lose health (R18).
        s.state_mut().players[P1].mods.push(PlayerModifier {
            id: "immune".to_string(),
            expiry: ModifierExpiry::Never,
            kind: ModifierKind::HeroImmune,
        });
        s.play(ID, json!({}));
        s.expect_health(P1, 28);
    }

    #[test]
    fn r960_over_many_seeds_the_odds_hold_at_20_75_5() {
        crate::register_all();
        let odds: Vec<(&str, i32)> = AUSPICIOUS_ROCK_ODDS
            .iter()
            .map(|row| (row.def_id, row.percent))
            .collect();
        assert_eq!(odds, vec![(DUD, 20), (JADE, 75), (RED_JADE, 5)]);
        const ROLLS: usize = 600;
        let mut counts = [0usize; 3];
        for n in 0..ROLLS {
            let mut s = scenario(json!({
                "seed": format!("rock-odds-{n}"),
                "p1": { "hand": [ID, FILLER] },
                "p2": { "hand": [FILLER] },
            }));
            s.play(ID, json!({}));
            // R8190006: the 1-in-1000 Cosmic Jade comes before the table and leaves it unrolled,
            // so it counts toward no share.
            let got = rolled(&s);
            if got != COSMIC_JADE_DEF_ID {
                counts[rank(&got) as usize] += 1;
            }
        }
        let table: usize = counts.iter().sum();
        assert!(table + 5 >= ROLLS, "Cosmic Jade is a rare roll, not a share");
        // Each share within six points of its odds (over four standard deviations at 600 rolls).
        for (count, (def, percent)) in counts.iter().zip(odds) {
            let share = (*count * 100) as f64 / table as f64;
            assert!(
                (share - percent as f64).abs() <= 6.0,
                "{def}: {share}% against {percent}%"
            );
        }
    }

    #[test]
    fn life_reads_through_param() {
        let mut s = scenario(json!({
            "p1": { "hand": [ID, FILLER] },
            "p2": { "hand": [FILLER] },
        }));
        set_param(s.card_mut(ID), "life", 5);
        s.play(ID, json!({}));
        s.expect_health(P1, 25);
    }

    #[test]
    fn r987_a_lucky_x_given_to_the_rock_joins_the_roll() {
        // Lucky 1 on the base Rock (R1438) gives a second roll, keeping the better: the best-of path Feng Shui's
        // Luck 1 took through v0.5.11r (R3140000; the engine keeps it, tested on its fixture).
        crate::register_all();
        let mut worse_never = true;
        let mut better_once = false;
        for n in 0..30 {
            let seed = format!("rock-luck-{n}");
            let mut plain =
                scenario(json!({ "seed": seed, "p1": { "hand": [ID, FILLER] }, "p2": { "hand": [FILLER] } }));
            plain.play(ID, json!({}));
            let mut lucky =
                scenario(json!({ "seed": seed, "p1": { "hand": [ID, FILLER] }, "p2": { "hand": [FILLER] } }));
            crate::give_lucky(&mut lucky, ID, 1);
            lucky.play(ID, json!({}));
            let (without, with) = (rank(&rolled(&plain)), rank(&rolled(&lucky)));
            worse_never &= with >= without;
            better_once |= with > without;
        }
        assert!(worse_never, "Lucky keeps the best of the rolls");
        assert!(better_once, "over 30 seeds some roll improves");
    }

    mod cosmic {
        use super::*;

        fn rock_on(seed: &str, radiant: bool) -> Scenario {
            let mut s = scenario(json!({
                "seed": seed,
                "p1": { "hand": [card_spec(ID, radiant), FILLER] },
                "p2": { "hand": [FILLER] },
            }));
            s.play(ID, json!({}));
            s
        }

        fn cosmic_seed(radiant: bool) -> String {
            seed_where("r8190006-cosmic", |seed| rolled(&rock_on(seed, radiant)) == COSMIC_JADE_DEF_ID)
        }

        #[test]
        fn r8190006_a_rare_roll_adds_cosmic_jade_in_place_of_the_tables_token() {
            let mut s = rock_on(&cosmic_seed(false), false);
            assert_eq!(rolled(&s), COSMIC_JADE_DEF_ID);
            s.expect_health(P1, 28);
        }

        #[test]
        fn r8190006_lucky_never_rolls_it_again_so_the_radiant_rock_hits_on_the_same_draw() {
            let seed = cosmic_seed(false);
            assert_eq!(rolled(&rock_on(&seed, true)), COSMIC_JADE_DEF_ID, "one draw, whatever the Lucky");
        }

        #[test]
        fn r8190006_the_kept_script_never_adds_it() {
            let seed = cosmic_seed(false);
            crate::under_kept(ID, super::super::script_kept_8190(), || {
                assert!(rank(&rolled(&rock_on(&seed, false))) >= 0, "the table's token");
            });
        }
    }
}
