//! SPEC §8.15 S++ #5 Mineral Launcher (R384, R380, R946, R1862004): casts a random Mineral at an ally Unit.

use jackioh_engine::effects::cast_random_at;
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-005";

const USES: i32 = 1;

fn launch(radiant: bool) -> Script {
    let label = if radiant {
        "Cast a random Radiant Mineral on a friendly Unit"
    } else {
        "Cast a random Mineral on a friendly Unit"
    };
    let activation = ActivationDecl {
        id: "launchMineral".to_string(),
        label: label.to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: vec![TargetDecl {
            aim: Some(TargetAim::Help),
            ..TargetDecl::target(1, 1, json!({ "side": "ally", "of": ["unit"] }))
        }],
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let Some(aim) = ctx.targets.first().map(option_key) else {
                return Vec::new();
            };
            vec![cast_random_at(
                json_as(json!({
                    "query": { "tags": [Tag::Mineral] },
                    "radiant": radiant,
                })),
                aim,
            )]
        }),
    };
    Script {
        activations: vec![activation],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: launch(false),
        radiant: launch(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;

    const ALLY: &str = "stand-in (2) 2/5";
    const TOUGH: &str = "stand-in (1) 0/30";
    const SEEDS: usize = 8;

    /// The Launcher in lane 1 and friendly Units in lanes 2 and 3; p2 a Unit.
    fn board(seed: &str, radiant: bool) -> Scenario {
        crate::weapon_board(
            seed,
            json!({ "field": [{ "def": ID, "radiant": radiant }, ALLY, ALLY] }),
            json!({ "field": [TOUGH] }),
        )
    }

    fn is_mineral(def_id: &str) -> bool {
        crate::CATALOG
            .get(def_id)
            .is_some_and(|def| def.tags.contains(&Tag::Mineral))
    }

    /// The Minerals cast since setup: (caster, card, cost paid).
    fn minerals_cast(s: &Scenario) -> Vec<(PlayerId, String, i32)> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::CardPlayed {
                    player,
                    def_id,
                    cost_paid,
                    ..
                } if is_mineral(def_id) => Some((*player, def_id.clone(), *cost_paid)),
                _ => None,
            })
            .collect()
    }

    /// The faces the Minerals resolved as since setup.
    fn mineral_faces(s: &Scenario) -> Vec<Option<bool>> {
        s.events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::CardResolved { def_id, radiant, .. } if is_mineral(def_id) => Some(*radiant),
                _ => None,
            })
            .collect()
    }

    /// Activates at the friendly Unit; checks one free Mineral was cast by p1 and changed that Unit.
    fn cast_on_the_ally(seed: &str, radiant: bool) -> (Scenario, String) {
        let mut s = board(seed, radiant);
        let ally = s.unit_at(P1, 2);
        let before = s.stats(&ally);
        s.activate(ID, pick::targets(pick::instance(&ally)));
        assert!(
            s.state().pending.is_none(),
            "{seed}: the Mineral is aimed, so it asks nothing"
        );
        let cast = minerals_cast(&s);
        let [(player, def_id, cost_paid)] = cast.as_slice() else {
            panic!("{seed}: one Mineral cast, got {cast:?}");
        };
        assert_eq!((*player, *cost_paid), (P1, 0), "{seed}: {def_id}");
        assert_ne!(
            s.stats(&ally),
            before,
            "{seed}: {def_id} left the friendly Unit as it was"
        );
        let def_id = def_id.clone();
        (s, def_id)
    }

    mod base {
        use super::*;

        #[test]
        fn b7_it_casts_a_random_mineral_on_the_declared_friendly_unit() {
            let mut seen = IndexSet::new();
            for n in 0..SEEDS {
                let seed = format!("spp-005-cast-{n}");
                let (s, mineral) = cast_on_the_ally(&seed, false);
                let faces = nonempty(mineral_faces(&s), "a resolved Mineral");
                assert!(faces.iter().all(|face| *face != Some(true)), "{seed}: {faces:?}");
                seen.insert(mineral);
            }
            assert!(seen.len() > 1, "the Mineral is random: {seen:?}");
        }

        #[test]
        fn b7_an_enemy_unit_is_refused() {
            let mut s = board("spp-005-enemy", false);
            let enemy = s.unit_at(P2, 1);
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&enemy))));
            assert!(minerals_cast(&s).is_empty());
        }

        #[test]
        fn b7_a_hero_is_refused() {
            let mut s = board("spp-005-hero", false);
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P1))));
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P2))));
            assert!(minerals_cast(&s).is_empty());
        }

        #[test]
        fn b7_a_second_activate_in_the_turn_is_refused() {
            let (mut s, _) = cast_on_the_ally("spp-005-once", false);
            let untouched = s.unit_at(P1, 3);
            s.expect_refused_with(
                |s| s.activate(ID, pick::targets(pick::instance(&untouched))),
                "already been used",
            );
            assert_eq!(minerals_cast(&s).len(), 1);
        }

        #[test]
        fn b16_it_carries_no_miner_tag_so_the_miner_pool_never_holds_it() {
            crate::register_all();
            assert!(!crate::card_def(ID).tags.contains(&Tag::Miner));
            let _preview = preview_sets(&[SetName::StinkyscapePlusPlus]);
            let miners = crate::query::pool_ids(&crate::query::miners());
            assert!(!miners.is_empty());
            assert!(!miners.contains(&ID.to_string()), "{miners:?}");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn b7_the_mineral_is_radiant() {
            for n in 0..SEEDS {
                let seed = format!("spp-005-radiant-{n}");
                let (s, mineral) = cast_on_the_ally(&seed, true);
                let faces = nonempty(mineral_faces(&s), "a resolved Mineral");
                assert!(
                    faces.iter().all(|face| *face == Some(true)),
                    "{seed}: {mineral} {faces:?}"
                );
            }
        }

        #[test]
        fn b7_radiant_an_enemy_unit_or_a_hero_is_refused() {
            let mut s = board("spp-005-radiant-refused", true);
            let enemy = s.unit_at(P2, 1);
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::instance(&enemy))));
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P2))));
            s.expect_refused(|s| s.activate(ID, pick::targets(pick::hero(P1))));
            assert!(minerals_cast(&s).is_empty());
        }
    }

    #[test]
    fn r5682002_an_ally_the_mineral_cannot_take_leaves_it_a_random_pick() {
        for n in 0..SEEDS {
            let seed = format!("spp-005-r5682002-{n}");
            let mut s = crate::weapon_board(
                &seed,
                json!({ "field": [ID, "stand-in (2) 2/5 Immune to Spells", ALLY] }),
                json!({ "field": [TOUGH] }),
            );
            let immune = s.unit_at(P1, 2);
            let before = s.stats(&immune);
            s.activate(ID, pick::targets(pick::instance(&immune)));
            assert!(s.state().pending.is_none(), "{seed}: the rng picks");
            assert_eq!(minerals_cast(&s).len(), 1, "{seed}: a Mineral is still cast");
            assert_eq!(s.stats(&immune), before, "{seed}");
        }
    }
}
