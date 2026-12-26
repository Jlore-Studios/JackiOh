//! SPEC §8.14 FvH #27 Book of Monstruo.
//! "a random Chaos Golem" is any Call to Chaos edition's Golem token, which the Golem tag names and only
//! they carry (R5382000). The pool is that tag's cards and tokens (`withTokens`, R60) from the sets that
//! ship (R380). A full hand burns it (§2.4). Kept games draw from the nine ids named before (R767000).

use jackioh_engine::prelude::*;

pub const ID: &str = "felinorsvshumans-027";

fn golems() -> CatalogQueryArgs {
    json_as(json!({ "tags": ["Golem"], "withTokens": true }))
}

/// R767000: the Golems named by id before #9242, the list kept games draw from.
fn golems_before_9242() -> CatalogQueryArgs {
    json_as(json!({ "withTokens": true, "defId": [
        "core-095-1", "classicplus-073-1", "meditative-095-1", "stinkyscape-150-1", "traininggrounds-039-1",
        "stinkyscapeplus-142-1", "stinkyscapeplus-142-2", "felinorsvshumans-100-1", "felinorsvshumans-100-2",
    ] }))
}

fn monstruo(radiant: bool, pool: fn() -> CatalogQueryArgs) -> Script {
    Script {
        cry: Some(hook(move |_ctx| {
            vec![add_random_from_catalog(AddRandomFromCatalogArgs {
                query: Some(pool()),
                count: Some(1),
                radiant: radiant.then_some(true),
                ..AddRandomFromCatalogArgs::default()
            })]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: monstruo(false, golems),
        radiant: monstruo(true, golems),
    }
}

/// R767000: before #9242 the pool stopped at the nine Golems older than Vainglorious.
pub fn script_before_9242() -> CardScripts {
    CardScripts {
        base: monstruo(false, golems_before_9242),
        radiant: monstruo(true, golems_before_9242),
    }
}

#[cfg(test)]
mod tests {
    use super::{ID, golems, script_before_9242};
    use crate::testing::*;

    const NINE_GOLEMS: [&str; 9] = [
        "core-095-1",
        "classicplus-073-1",
        "meditative-095-1",
        "stinkyscape-150-1",
        "traininggrounds-039-1",
        "stinkyscapeplus-142-1",
        "stinkyscapeplus-142-2",
        "felinorsvshumans-100-1",
        "felinorsvshumans-100-2",
    ];

    const ELEVEN_GOLEMS: [&str; 11] = [
        "core-095-1",
        "classicplus-073-1",
        "meditative-095-1",
        "stinkyscape-150-1",
        "traininggrounds-039-1",
        "stinkyscapeplus-142-1",
        "stinkyscapeplus-142-2",
        "felinorsvshumans-100-1",
        "felinorsvshumans-100-2",
        "vainglorious-192-1",
        "vainglorious-192-2",
    ];

    /// Casts the Book once a seed, each adding one card of the asked face, and returns the ids added.
    fn golems_added_over_seeds(radiant: bool) -> IndexSet<String> {
        let mut seen: IndexSet<String> = IndexSet::new();
        for n in 0..150 {
            let mut s = holding(radiant, &format!("monstruo-{n}"), 1);
            s.play(ID, json!({}));
            let added = added(&s);
            assert_eq!(added.len(), 1, "{added:?}");
            for (def_id, added_radiant) in nonempty(added, "the Golem added") {
                assert_eq!(added_radiant, radiant, "{def_id}");
                seen.insert(def_id);
            }
        }
        seen
    }

    fn sorted<'a>(ids: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let mut ids: Vec<String> = ids.into_iter().map(str::to_string).collect();
        ids.sort();
        ids
    }

    fn holding(radiant: bool, seed: &str, fillers: usize) -> Scenario {
        let mut hand = vec![json!(card_spec(ID, radiant))];
        hand.extend((0..fillers).map(|_| json!(FILLER)));
        scenario(json!({
            "seed": seed,
            "p1": { "hand": hand, "library": filler(4), "mana": 10 },
            "p2": idle(),
        }))
    }

    /// Added to p1's hand by the last step: `(def id, radiant)`.
    fn added(s: &Scenario) -> Vec<(String, bool)> {
        s.last_events()
            .iter()
            .filter_map(|event| match event {
                GameEvent::AddedToHand { player: P1, instance_id, .. } => {
                    let card = s.card(instance_id);
                    Some((card.def_id.clone(), card.radiant))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn r5382000_the_pool_is_the_eleven_call_to_chaos_golems() {
        crate::register_all();
        let pool = crate::query::query(&golems());
        assert_eq!(sorted(pool.iter().map(|def| def.id.as_str())), sorted(ELEVEN_GOLEMS));
    }

    #[test]
    fn r767000_the_kept_script_adds_only_the_nine_earlier_golems() {
        crate::under_kept(ID, script_before_9242(), || {
            for radiant in [false, true] {
                let seen = golems_added_over_seeds(radiant);
                assert_eq!(sorted(seen.iter().map(String::as_str)), sorted(NINE_GOLEMS));
            }
        });
    }

    #[test]
    fn it_declares_no_numbers() {
        crate::register_all();
        assert!(crate::card_def(ID).params.is_none());
    }

    mod base {
        use super::*;

        #[test]
        fn r60_adds_one_random_chaos_golem_of_any_edition() {
            let seen = golems_added_over_seeds(false);
            assert_eq!(sorted(seen.iter().map(String::as_str)), sorted(ELEVEN_GOLEMS));
        }

        #[test]
        fn s2_4_a_full_hand_burns_the_golem() {
            let mut s = holding(false, "monstruo-full", 10);
            s.play(ID, json!({}));
            assert!(added(&s).is_empty());
            let burned = s
                .last_events()
                .iter()
                .filter(|event| matches!(event, GameEvent::Burned { def_id, .. } if ELEVEN_GOLEMS.contains(&def_id.as_str())))
                .count();
            assert_eq!(burned, 1);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn adds_one_radiant_chaos_golem() {
            let seen = golems_added_over_seeds(true);
            assert_eq!(sorted(seen.iter().map(String::as_str)), sorted(ELEVEN_GOLEMS));
        }
    }
}
