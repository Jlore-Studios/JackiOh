//! SPEC §8.16 VG #182 Minion Wave (R7776002, R7776000, R5236020, R5865100, R8907000).
//! The Stabby and Shooty Minions, then the Big Minion or, on one luck-based roll of its `captain` percent
//! (`lucky_outcome` at `minion_luck`), the Captain; each summoned in order (R64), Radiant on the Radiant face.

use jackioh_engine::prelude::*;

use crate::minions::{minion_luck, summon_minion};

pub const ID: &str = "vainglorious-182";

const STABBY: &str = "vainglorious-180-1";
const SHOOTY: &str = "vainglorious-180-2";
const BIG: &str = "vainglorious-180-3";
const CAPTAIN: &str = "vainglorious-180-4";
/// The whole of a percentage roll.
const PERCENT: i32 = 100;

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let captain = param(&*ctx, "captain").clamp(0, PERCENT);
            let lucky = minion_luck(ctx, 0);
            let last = if ctx.rng.lucky_outcome(&[PERCENT - captain, captain], lucky) == 1 { CAPTAIN } else { BIG };
            let stabby = (0..param(&*ctx, "stabby").max(0)).map(|_| STABBY);
            let shooty = (0..param(&*ctx, "shooty").max(0)).map(|_| SHOOTY);
            let summons = stabby
                .chain(shooty)
                .chain([last])
                .map(|def_id| summon_minion(def_id.to_string(), radiant));
            let chance = f64::from(captain) / f64::from(PERCENT);
            let rolled = ChanceRoll::of(last == CAPTAIN, chance, lucky, "Captain Minion", "Big Minion");
            [report_chance(rolled)].into_iter().chain((last == BIG).then(note_failed_roll)).chain(summons).collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use super::{BIG, CAPTAIN, ID, SHOOTY, STABBY};
    use crate::testing::*;

    fn wave(radiant: bool, seed: &str) -> Vec<CardInstance> {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        s.play(ID, json!({}));
        active_units_of(s.state(), P1).into_iter().cloned().collect()
    }

    fn lanes(units: &[CardInstance]) -> Vec<&str> {
        units.iter().map(|unit| unit.def_id.as_str()).collect()
    }

    #[test]
    fn r7776002_base_summons_two_stabby_two_shooty_and_a_big_or_a_captain() {
        let units = wave(false, "wave-base");
        let ids = lanes(&units);
        assert_eq!(ids[..4], [STABBY, STABBY, SHOOTY, SHOOTY]);
        assert!(ids[4] == BIG || ids[4] == CAPTAIN, "{ids:?}");
        assert!(units.iter().all(|unit| !unit.radiant));
    }

    #[test]
    fn r7776002_radiant_every_minion_is_radiant() {
        let units = wave(true, "wave-radiant");
        assert_eq!(units.len(), 5);
        assert!(units.iter().all(|unit| unit.radiant));
    }

    #[test]
    fn r7776002_the_captain_replaces_the_big_minion_a_third_of_the_time() {
        let casts = 150;
        let captains = (0..casts)
            .filter(|n| {
                let ids = lanes(&wave(false, &format!("wave-odds-{n}"))).join(",");
                assert!(ids.matches(BIG).count() + ids.matches(CAPTAIN).count() == 1, "one of the two: {ids}");
                ids.contains(CAPTAIN)
            })
            .count();
        assert!((casts / 5..casts / 2).contains(&captains), "{captains} of {casts}");
    }
}
