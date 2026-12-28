//! SPEC §8.16 VG #173 One Trick (R5865100, R7779000, R7779004, R9663013, R9686000; §6.3, §2.4, R60).
//! One draw from every Roll Lock's six (`query::every_roll_lock_unit`), added Radiant; the Radiant face's
//! card costs (0) in hand (`costOverride`, kept until it leaves the hand or deck, R766). Since #9686 it is
//! Bound there for `bind` turns (R9686000); `script_before_9686` binds nothing (R767000).

use jackioh_engine::prelude::*;
use jackioh_engine::wire::Enchantment;

use crate::query::every_roll_lock_unit;

pub const ID: &str = "vainglorious-173";

/// R7779004: `count` random Roll Lock Units, made Radiant, `cost` their price, Bound for `bind` turns.
fn tricks(count: i32, cost: Option<i32>, bind: Option<i32>) -> Effect {
    add_random_from_catalog(AddRandomFromCatalogArgs {
        query: Some(every_roll_lock_unit()),
        count: Some(count),
        radiant: Some(true),
        cost_override: cost,
        enchantments: bind.map(|turns| vec![Enchantment::Bind { turns }]),
        ..AddRandomFromCatalogArgs::default()
    })
}

pub fn script() -> CardScripts {
    face_pair(|_| 1, true)
}

pub fn script_before_9686() -> CardScripts {
    face_pair(|_| 1, false)
}

pub(crate) fn face_pair(count: fn(&EffectContext<'_>) -> i32, binds: bool) -> CardScripts {
    let face = |radiant: bool| Script {
        cry: Some(hook(move |ctx| {
            let cost = radiant.then(|| param_or(&*ctx, "setCost", 0));
            let bind = binds.then(|| param(&*ctx, "bind"));
            vec![tricks(count(ctx), cost, bind)]
        })),
        ..Script::default()
    };
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

/// R7779004: the tricks' shared proof.
#[cfg(test)]
pub(crate) mod proof {
    use jackioh_engine::bind::bound_turns;

    use crate::query::every_roll_lock;
    use crate::testing::*;

    const BIND: i32 = 2;

    /// R9686000, R9686001: playable again on the turn after its next, and never Bound in an older game.
    pub(crate) fn binds_through_the_next_turn(id: &str, before: CardScripts) {
        for radiant in [false, true] {
            let (mut s, added) = tricked(id, radiant);
            crate::next_turn_of(&mut s, P1);
            assert_eq!(bound_turns(s.card(&added[0].id)), Some(BIND - 1));
            assert!(plays_in(s.state(), P1, &added[0].id).is_empty());
            crate::next_turn_of(&mut s, P1);
            s.state_mut().players[P1].mana.current = 10;
            assert!(!plays_in(s.state(), P1, &added[0].id).is_empty(), "radiant {radiant}");
        }
        crate::under_kept(id, before, || {
            let (_, added) = tricked(id, false);
            assert!(added.iter().all(|card| bound_turns(card).is_none()), "R767000");
        });
    }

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
            assert_eq!(bound_turns(card), Some(BIND), "{} is Bound", card.def_id);
            assert!(plays_in(s.state(), P1, &card.id).is_empty());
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
    use super::{ID, script_before_9686};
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

        #[test]
        fn r9686000_what_it_adds_is_bound_through_the_next_turn() {
            binds_through_the_next_turn(ID, script_before_9686());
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
