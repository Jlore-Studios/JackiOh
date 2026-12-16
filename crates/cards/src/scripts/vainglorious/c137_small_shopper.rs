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
        cry: Some(hook(move |_ctx| {
            vec![
                cast_random(json_as(json!({
                    "query": { "tags": [Tag::ConsumableItem] },
                    "count": CASTS,
                    "radiant": radiant,
                    "targetEnemies": true,
                }))),
                next_turn_mana(json_as(json!({ "amount": -OVERLOAD }))),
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
    use super::ID;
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

    fn shopped(radiant: bool) -> Scenario {
        let _held = preview_sets(&[SetName::Vainglorious]);
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(6) },
            "p2": { "hand": [FILLER], "field": [VANILLA], "library": filler(6) },
        }));
        s.play(ID, json!({}));
        s
    }

    /// The cards the Cry cast, by definition, and whether each was Radiant.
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
}
