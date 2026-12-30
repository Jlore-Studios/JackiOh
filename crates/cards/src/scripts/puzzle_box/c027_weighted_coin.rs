//! SPEC §8.17 PB #27 Weighted Coin (R9983001).

use jackioh_engine::prelude::*;

pub const ID: &str = "puzzlebox-027";

fn weighs(weight: CoinWeight) -> Script {
    Script {
        static_flags: Some(StaticFlags {
            weighs_coins: Some(weight),
            ..StaticFlags::default()
        }),
        ..Script::default()
    }
}

/// The order the two sides come in from here, 1 the next coin's: a number, so no language has a word to miss.
fn coming(ctx: &ConditionContext<'_>) -> Vec<PreviewValue> {
    let tails = ctx.self_.memory.get(TAILS_NEXT_KEY).and_then(Value::as_bool) == Some(true);
    let order = |label: &str, waits: bool| PreviewValue {
        label: label.into(),
        value: 1 + i32::from(waits),
        display: None,
        ids: None,
    };
    vec![order("heads", tails), order("tails", !tails)]
}

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            preview: Some(condition_hook(|ctx| coming(&ctx))),
            ..weighs(CoinWeight::InTurns)
        },
        radiant: weighs(CoinWeight::YoursHeads),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const BET: &str = "puzzlebox-028";

    /// p1 bets on three of its own 1/1s in turn; which of them still stand.
    fn bets(mine: Option<bool>, theirs: Option<bool>) -> Vec<bool> {
        let coin = |radiant: Option<bool>| {
            radiant.map_or(json!([]), |radiant| json!([{ "def": ID, "radiant": radiant, "faceUp": true }]))
        };
        let mut s = scenario(json!({
            "p1": {
                "field": ["stand-in (1) 1/1", "stand-in (1) 1/1", "stand-in (1) 1/1"],
                "backrow": coin(mine),
                "hand": [BET, BET, BET, FILLER],
                "library": filler(2),
                "mana": 9,
            },
            "p2": { "backrow": coin(theirs), "library": filler(2) },
        }));
        let units: Vec<CardInstance> = (1..=3).map(|lane| s.unit_at(P1, lane)).collect();
        let cursor = s.state().rng_cursor;
        for unit in &units {
            s.play(BET, pick::targets(pick::instance(unit)));
        }
        if mine.is_some() || theirs == Some(false) {
            assert_eq!(s.state().rng_cursor, cursor, "a decided coin draws nothing");
        }
        (1..=3).map(|lane| s.unit(P1, lane).is_some()).collect()
    }

    #[test]
    fn r9983001_coins_land_heads_and_tails_in_turn() {
        assert_eq!(bets(Some(false), None), [true, false, true]);
        assert_eq!(bets(None, Some(false)), [true, false, true], "either side's");
    }

    #[test]
    fn r9983001_it_shows_how_the_next_coin_lands() {
        let mut s = scenario(json!({
            "p1": {
                "field": ["stand-in (1) 1/1", "stand-in (1) 1/1"],
                "backrow": [{ "def": ID, "faceUp": true }],
                "hand": [BET, BET, FILLER],
                "library": filler(2),
                "mana": 9,
            },
            "p2": { "library": filler(2) },
        }));
        let shown = |s: &Scenario| {
            let coin = s.card(ID).clone();
            let read = preview_of(s.state(), &coin, P1, ConditionZone::Field).expect("a preview");
            assert!(read.iter().all(|entry| entry.display.is_none()), "a word here reads in English everywhere");
            read.into_iter().map(|entry| (entry.label, entry.value)).collect::<Vec<_>>()
        };
        let mut read = vec![shown(&s)];
        for lane in 1..=2 {
            let unit = s.unit_at(P1, lane);
            s.play(BET, pick::targets(pick::instance(&unit)));
            read.push(shown(&s));
        }
        let order = |heads, tails| vec![("heads".to_string(), heads), ("tails".to_string(), tails)];
        assert_eq!(read, [order(1, 2), order(2, 1), order(1, 2)]);
    }

    #[test]
    fn r9983001_the_first_of_two_decides_and_turns() {
        assert_eq!(bets(Some(false), Some(false)), [true, false, true]);
    }

    #[test]
    fn r9983001_radiant_lands_every_coin_of_yours_heads() {
        assert_eq!(bets(Some(true), None), [true, true, true]);
        assert_eq!(bets(Some(true), Some(false)), [true, true, true]);
    }

    #[test]
    fn r9983001_radiant_leaves_the_opponents_coins_alone() {
        let seeds = (0..20).map(|at| format!("coin-{at}"));
        let landed: std::collections::BTreeSet<bool> = seeds
            .map(|seed| {
                let mut s = scenario(json!({
                    "seed": seed,
                    "p1": { "field": ["stand-in (1) 1/1"], "hand": [BET, FILLER], "library": filler(2), "mana": 9 },
                    "p2": { "backrow": [{ "def": ID, "radiant": true, "faceUp": true }], "library": filler(2) },
                }));
                let unit = s.unit_at(P1, 1);
                s.play(BET, pick::targets(pick::instance(&unit)));
                s.unit(P1, 1).is_some()
            })
            .collect();
        assert_eq!(landed.len(), 2, "both sides come up");
    }
}
