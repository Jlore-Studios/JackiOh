//! SPEC §8.13 IA #236 Infinite Assault (R4577000, R1846001, R129, R3570006).
//! One `summonRandom` per open unit zone from the set-named pool (R1846001), each with Rush (they
//! attack at once), Radiant on the Radiant face. Occupied zones are kept; none open draws nothing
//! (R129, R3570006).

use jackioh_engine::prelude::*;

pub const ID: &str = "infiniteassault-236";

const SET: &str = "Infinite Assault";

fn assault(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            fill_board_zones(&*ctx.state, ctx.controller)
                .into_iter()
                .map(|slot| {
                    summon_random_with(json_as(json!({
                        "query": { "set": SET, "type": "Unit" },
                        "lane": slot.lane,
                        "radiant": radiant,
                        "keywords": [{ "kind": "Rush" }],
                    })))
                })
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts { base: assault(false), radiant: assault(true) }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::scenario;

    const KEEP: &str = "core-008"; // Mr. Vanilla: holds lane 1.
    const STOCKPILE: &str = "core-005"; // Stockpile: Draw 2. Heal your hero 2.

    fn summoned(s: &Scenario) -> Vec<CardInstance> {
        s.state().players[P1]
            .units
            .iter()
            .flatten()
            .flatten()
            .filter(|card| card.def_id != KEEP)
            .cloned()
            .collect()
    }

    fn cast(radiant: bool, seed: &str) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, STOCKPILE], "field": [KEEP], "library": crate::filler(4) },
            // A Unit for the Rush to hit: Rush hits no hero on its summon turn.
            "p2": { "hand": [STOCKPILE], "field": [{ "def": "stand-in (1) 1/9", "lane": 1 }], "library": crate::filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn expect_rush_ia(s: &Scenario, radiant: bool, count: usize) {
        let made = summoned(s);
        assert_eq!(made.len(), count, "one per open zone");
        for card in nonempty(made, "the summoned Units") {
            let def = def_of(Some(s.state()), &card.def_id);
            assert_eq!(def.set, SetName::InfiniteAssault, "{}", def.id);
            assert_eq!(card.radiant, radiant, "{}", def.id);
            let view = unit_view(s.state(), &card);
            assert!(view.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::Rush));
        }
        assert_eq!(s.unit_at(P1, 1).def_id, KEEP);
    }

    mod base {
        use super::*;

        #[test]
        fn the_rush_units_attack_at_once_occupied_lanes_kept() {
            let s = cast(false, "assault-base");
            expect_rush_ia(&s, false, 4);
            // A fresh Rush summon lists attacks at once on the enemy Unit (one that can't attack lists none).
            assert!(
                summoned(&s).iter().any(|card| !s.attacks_of(card.id.as_str()).is_empty()),
                "Rush attacks at once"
            );
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn the_copies_are_radiant_and_have_rush() {
            let s = cast(true, "assault-radiant");
            expect_rush_ia(&s, true, 4);
        }
    }
}
