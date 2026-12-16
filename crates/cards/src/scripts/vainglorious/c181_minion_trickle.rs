//! SPEC §8.16 VG #181 Minion Trickle (R7776000, R5865100).
//! `summon_random_minions` of its `minions` (`crate::minions`), Radiant on the Radiant face.

use jackioh_engine::prelude::*;

use crate::minions::summon_random_minions;

pub const ID: &str = "vainglorious-181";

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let count = param(&*ctx, "minions");
            summon_random_minions(ctx, count, radiant, 0)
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
    use super::ID;
    use crate::testing::*;

    const MINIONS: [&str; 4] = ["vainglorious-180-1", "vainglorious-180-2", "vainglorious-180-3", "vainglorious-180-4"];
    const BODY: &str = "stand-in (1) 1/1";
    const TRAP: &str = "stand-in (1) Trap";

    fn trickle(radiant: bool, seed: &str, field: Value) -> Vec<CardInstance> {
        let backrow = if field.as_array().is_some_and(|units| !units.is_empty()) { json!(vec![TRAP; 5]) } else { json!([]) };
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }], "field": field, "backrow": backrow, "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        s.play(ID, json!({}));
        units_on_field_of(s.state(), P1)
            .into_iter()
            .filter(|unit| MINIONS.contains(&unit.def_id.as_str()))
            .cloned()
            .collect()
    }

    #[test]
    fn r7776000_base_summons_two_random_minions() {
        let summoned = trickle(false, "trickle-base", json!([]));
        assert_eq!(summoned.len(), 2);
        assert!(summoned.iter().all(|unit| !unit.radiant));
    }

    #[test]
    fn r7776000_radiant_summons_two_radiant_minions() {
        let summoned = trickle(true, "trickle-radiant", json!([]));
        assert_eq!(summoned.len(), 2);
        assert!(summoned.iter().all(|unit| unit.radiant));
    }

    /// R7776000: each Minion is its own roll of `MINION_ODDS`, so over many casts every Minion comes, the Captain
    /// least.
    #[test]
    fn r7776000_each_roll_draws_every_minion_by_its_odds() {
        let mut counts = [0usize; 4];
        for n in 0..300 {
            for unit in trickle(false, &format!("trickle-odds-{n}"), json!([])) {
                let at = MINIONS.iter().position(|id| *id == unit.def_id).expect("a Minion");
                counts[at] += 1;
            }
        }
        assert!(counts.iter().all(|count| *count > 0), "every Minion comes: {counts:?}");
        assert!(counts[3] < counts[2] && counts[2] < counts[0] && counts[2] < counts[1], "40/40/15/5: {counts:?}");
    }

    /// R7776000: with one zone open (a full backrow) the second Minion has nowhere to land.
    #[test]
    fn r7776000_with_one_zone_open_one_minion_lands() {
        let summoned = trickle(false, "trickle-full", json!([BODY, BODY, BODY, BODY]));
        assert_eq!(summoned.len(), 1);
    }
}
