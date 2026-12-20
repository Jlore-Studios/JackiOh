//! SPEC §8.16 VG #137 Small Shopper (R5865100, R7774003, R452, R656, R70, R387).
//! Cry: a random cast (R452) of one non-token Consumable-Item, Radiant on the Radiant face, its targets
//! aimed by their declarations (`targetEnemies`, R656: harm at enemies, help at home), which is how its
//! targets are "chosen well" (R7774003); then Overload (1), a mana less next turn (`next_turn_mana`).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-137";

const CASTS: i32 = 1;
/// "Overload (1)".
const OVERLOAD: i32 = 1;

fn face(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            vec![
                cast_random(json_as(json!({
                    "query": { "tags": [Tag::ConsumableItem] },
                    "count": CASTS,
                    "radiant": radiant,
                    "targetEnemies": true,
                }))),
                next_turn_mana(json_as(json!({ "amount": -param_or(&*ctx, "overload", OVERLOAD) }))),
            ]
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
    use super::*;
    use crate::testing::*;

    const CONSUMABLES: [&str; 8] = [
        "vainglorious-031",
        "vainglorious-032",
        "vainglorious-056",
        "vainglorious-092",
        "vainglorious-093",
        "vainglorious-112",
        "vainglorious-114",
        "vainglorious-115",
    ];

    const LEVEL_JUICE: &str = "vainglorious-112";
    /// Seeds tried for a cast of Level Juice, the only Consumable-Item that declares a target.
    const SEEDS: usize = 64;

    /// A Unit that Level Juice can better, none of whose betters is the Small Shopper.
    fn juiceable() -> String {
        crate::register_all();
        let units = crate::query::query_whole(&json_as(json!({ "type": "Unit" })));
        nonempty(
            units
                .into_iter()
                .filter(|def| {
                    let better = better_in_every_way(def, Some(LEVEL_JUICE));
                    !better.is_empty() && better.iter().all(|def| def.id != ID)
                })
                .collect::<Vec<_>>(),
            "a Unit with a better one",
        )[0]
        .id
        .clone()
    }

    fn shopped(radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(6) },
            "p2": { "hand": [FILLER], "field": [VANILLA], "library": filler(6) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn cast(s: &Scenario) -> Vec<(String, bool)> {
        collect_events!(s.events(), GameEvent::CardResolved { def_id, radiant, .. } if def_id.as_str() != ID
            => (def_id.clone(), *radiant == Some(true)))
    }

    fn overload(s: &Scenario) -> i32 {
        -s.state().players[P1].mana.next_turn_mod
    }

    #[test]
    fn r7774003_r452_base_casts_one_random_consumable_item_aimed_and_overloads_1() {
        let s = shopped(false);
        let made = cast(&s);
        assert_eq!(made.len(), 1, "one cast: {made:?}");
        assert!(CONSUMABLES.contains(&made[0].0.as_str()), "{} is no Consumable-Item", made[0].0);
        assert!(!made[0].1);
        assert_eq!(overload(&s), super::OVERLOAD);
    }

    #[test]
    fn r7774003_r452_radiant_casts_it_radiant_and_overloads_1() {
        let s = shopped(true);
        let made = cast(&s);
        assert_eq!(made.len(), 1, "one cast: {made:?}");
        assert!(made[0].1, "cast Radiant");
        assert_eq!(overload(&s), super::OVERLOAD);
    }

    #[test]
    fn r7774003_r656_a_cast_level_juice_is_aimed_at_its_casters_unit_never_the_enemys() {
        let old = juiceable();
        let mut hits = 0;
        let mut juiced = 0;
        for n in 0..SEEDS {
            let mut s = scenario(json!({
                "seed": format!("small-shopper-aim-{n}"),
                "p1": { "hand": [ID, FILLER], "field": [old], "library": filler(6) },
                "p2": { "hand": [FILLER], "field": [old], "library": filler(6) },
            }));
            s.play(ID, json!({}));
            if cast(&s).first().map(|(def_id, _)| def_id.as_str()) != Some(LEVEL_JUICE) {
                continue;
            }
            hits += 1;
            let enemy: Vec<String> = active_units_of(s.state(), P2).iter().map(|unit| unit.def_id.clone()).collect();
            assert_eq!(enemy, vec![old.clone()], "seed {n}: help is aimed at home, never at the enemy (R656)");
            let bettered = active_units_of(s.state(), P1)
                .iter()
                .filter(|unit| unit.def_id != old && unit.def_id != ID)
                .count();
            assert!(bettered <= 1, "seed {n}: one cast bettered at most one Unit");
            juiced += bettered;
        }
        assert!(hits > 0, "no seed of {SEEDS} cast Level Juice");
        assert!(juiced > 0, "no cast Level Juice bettered its caster's own Unit");
    }
}
