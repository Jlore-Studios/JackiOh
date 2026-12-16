//! SPEC §8.16 VG #112 Level Juice (R81, R7768002).
//! A declared Unit, on either side's field or in its caster's hand (R81, §9.1), `transform_better`s in place
//! (E16); the Radiant face's is Radiant.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-112";

fn face(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "any", "of": ["unit", "hand"], "type": "Unit" }),
        )],
        cry: Some(hook(move |_ctx| {
            let mut args = json!({ "target": { "of": "chosen" } });
            if radiant {
                args["radiant"] = json!(true);
            }
            vec![transform_better(json_as(args))]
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

    const SPELL: &str = "stand-in (1) Spell";

    /// The Units of the pool's sets better in every way than at least one other, so a test holds one.
    fn juiceable() -> (String, Vec<String>) {
        // The shipped catalog, before any scenario registers it.
        crate::register_all();
        let units = crate::query::query_whole(&json_as(json!({ "type": "Unit" })));
        let old = nonempty(
            units
                .into_iter()
                .filter(|def| !better_in_every_way(def, Some(ID)).is_empty())
                .collect::<Vec<_>>(),
            "a Unit with a better one",
        )[0]
        .clone();
        let better = better_in_every_way(&old, Some(ID)).into_iter().map(|def| def.id.clone()).collect();
        (old.id.clone(), better)
    }

    fn juice(p1: Value, p2: Value) -> Scenario {
        scenario(json!({
            "seed": "level-juice",
            "p1": merged(json!({ "library": filler(4) }), p1),
            "p2": merged(json!({ "library": filler(4) }), p2),
        }))
    }

    #[test]
    fn declares_no_tuned_numbers() {
        assert!(crate::card_def(ID).params.is_none());
    }

    #[test]
    fn r7768002_base_transforms_an_enemy_unit_into_one_better_in_every_way_in_its_zone() {
        let (old, better) = juiceable();
        let mut s = juice(json!({ "hand": [ID] }), json!({ "field": [old] }));
        let target = s.unit_at(P2, 1).id;
        s.play(ID, pick::targets(pick::id(&target)));
        let now = s.unit_at(P2, 1);
        assert!(better.contains(&now.def_id), "{} is better in every way than {old}", now.def_id);
        assert!(!now.radiant, "the base face keeps its face");
    }

    #[test]
    fn r7768002_radiant_transforms_a_hand_unit_in_its_place_and_makes_it_radiant() {
        let (old, better) = juiceable();
        let mut s = juice(json!({ "hand": [{ "def": ID, "radiant": true }, SPELL, old, SPELL] }), json!({}));
        let id = s.hand(P1)[2].id.clone();
        s.play(ID, pick::targets(pick::id(&id)));
        let hand = s.hand(P1);
        assert_eq!(hand.len(), 3, "the Juice is spent");
        assert!(better.contains(&hand[1].def_id), "{} is better than {old}, where it was", hand[1].def_id);
        assert!(hand[1].radiant, "It is Radiant");
        assert_eq!(hand[0].def_id, SPELL);
        assert_eq!(hand[2].def_id, SPELL);
    }

    #[test]
    fn r81_it_aims_at_units_only_and_never_at_the_enemy_hand() {
        let (old, _) = juiceable();
        let s = juice(json!({ "hand": [ID, SPELL, old] }), json!({ "hand": [old] }));
        let offered = pick::instance_ids(&s.play_targets(ID));
        assert!(offered.contains(&s.hand(P1)[2].id), "its own hand Unit");
        assert!(!offered.contains(&s.hand(P1)[1].id), "no Spell");
        assert!(!offered.contains(&s.hand(P2)[0].id), "never the enemy's hand (§9.1)");
    }
}
