//! SPEC §8.16 VG #173 One Trick (R5865100, R7779000, R7779004, R9663013; §6.3, §2.4, R60).
//! One draw from every Roll Lock's six (`query::every_roll_lock_unit`), added Radiant; the Radiant face's
//! card costs (0) in hand (`costOverride`, kept until it leaves the hand or deck, R766).

use jackioh_engine::prelude::*;

use crate::query::every_roll_lock_unit;

pub const ID: &str = "vainglorious-173";

/// R7779004: `count` random Roll Lock Units, made Radiant, `free` ones costing (0).
pub(crate) fn tricks(count: i32, cost: Option<i32>) -> Effect {
    add_random_from_catalog(AddRandomFromCatalogArgs {
        query: Some(every_roll_lock_unit()),
        count: Some(count),
        radiant: Some(true),
        cost_override: cost,
        ..AddRandomFromCatalogArgs::default()
    })
}

pub fn script() -> CardScripts {
    CardScripts {
        base: Script {
            cry: Some(hook(|_ctx| vec![tricks(1, None)])),
            ..Script::default()
        },
        radiant: Script {
            cry: Some(hook(|ctx| vec![tricks(1, Some(param_or(&*ctx, "setCost", 0)))])),
            ..Script::default()
        },
    }
}

/// R7779004: the tricks' shared proof.
#[cfg(test)]
pub(crate) mod proof {
    use crate::query::every_roll_lock;
    use crate::testing::*;

    pub(crate) fn tricked(id: &str, radiant: bool) -> (Scenario, Vec<CardInstance>) {
        let mut s = scenario(json!({
            "p1": { "hand": [card_spec(id, radiant), FILLER], "library": filler(4), "mana": 10 },
            "p2": idle(),
        }));
        s.play(id, json!({}));
        let added = s.hand(P1)[1..].to_vec();
        (s, added)
    }

    pub(crate) fn adds_radiant_roll_lock_units(id: &str, radiant: bool, count: usize) {
        let (s, added) = tricked(id, radiant);
        assert_eq!(added.len(), count);
        for card in &added {
            let of_a_lock = every_roll_lock().any(|lock| lock.units.contains(&card.def_id.as_str()));
            assert!(of_a_lock, "{} is no Roll Lock Unit", card.def_id);
            assert!(card.radiant, "{} made Radiant", card.def_id);
            let price = effective_cost(s.state(), card, CostOptions::default());
            if radiant {
                assert_eq!(price, 0, "{} costs (0)", card.def_id);
            } else {
                assert_eq!(card.cost_override, None, "{} keeps its price", card.def_id);
            }
        }
    }

    const TRIES: usize = 200;

    pub(crate) fn draws_from_every_roll_lock(id: &str) {
        let mut lanes: Vec<&str> = Vec::new();
        for n in 0..TRIES {
            let mut s = scenario(json!({
                "seed": format!("trick-{n}"),
                "p1": { "hand": [card_spec(id, false), FILLER], "library": filler(4), "mana": 10 },
                "p2": idle(),
            }));
            s.play(id, json!({}));
            for card in &s.hand(P1)[1..] {
                if let Some(lock) = every_roll_lock().find(|lock| lock.units.contains(&card.def_id.as_str()))
                    && !lanes.contains(&lock.lane)
                {
                    lanes.push(lock.lane);
                }
            }
            if lanes.len() == every_roll_lock().count() {
                return;
            }
        }
        panic!("only {lanes:?} were drawn");
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use super::proof::*;
    use crate::testing::*;

    mod base {
        use super::*;

        #[test]
        fn r7779004_adds_a_radiant_roll_lock_unit() {
            adds_radiant_roll_lock_units(ID, false, 1);
        }

        #[test]
        fn r7779000_draws_from_every_roll_lock() {
            draws_from_every_roll_lock(ID);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r7779004_adds_a_radiant_roll_lock_unit_costing_0() {
            adds_radiant_roll_lock_units(ID, true, 1);
        }
    }

    #[test]
    fn r9663013_it_can_add_each_of_rivers_six() {
        const TRIES: usize = 400;
        let mut left = crate::query::RIVER.units.to_vec();
        for n in 0..TRIES {
            let mut s = scenario(json!({
                "seed": format!("river-trick-{n}"),
                "p1": { "hand": [ID, FILLER], "library": filler(4), "mana": 10 },
                "p2": idle(),
            }));
            s.play(ID, json!({}));
            left.retain(|unit| *unit != s.hand(P1)[1].def_id);
            if left.is_empty() {
                return;
            }
        }
        panic!("never drawn: {left:?}");
    }
}
