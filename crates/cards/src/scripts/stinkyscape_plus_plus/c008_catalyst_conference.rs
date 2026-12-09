//! SPEC §8.15 S++ #8 Catalyst Conference (R380, R64, R5684000, R129).
//! Summons random Catalyst Units one at a time, each triggering its Cry.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-008";

fn is_catalyst(state: &GameState, id: &str) -> bool {
    find_instance(state, id).is_some_and(|card| tags_of(state, card).contains(&Tag::Catalyst))
}

fn nth_catalyst(ctx: &EffectContext<'_>, n: usize) -> Vec<String> {
    summoned_so_far(ctx)
        .into_iter()
        .filter(|id| is_catalyst(&*ctx.state, id))
        .nth(n)
        .into_iter()
        .collect()
}

fn summon_and_cry(n: usize, radiant: bool) -> [Effect; 2] {
    [
        summon_random(json_as(json!({
            "query": { "type": "Unit", "tags": ["Catalyst"] },
            "radiant": radiant,
        }))),
        for_each_card(ForEachCardArgs {
            cards: Arc::new(move |ctx: &mut EffectContext<'_>| nth_catalyst(ctx, n)),
            each: Arc::new(|instance_id: &str| trigger_cry(json_as(json!({ "instanceId": instance_id })))),
        }),
    ]
}

fn conference(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let units = usize::try_from(param(&*ctx, "units")).unwrap_or_default();
            (0..units).flat_map(|n| summon_and_cry(n, radiant)).collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: conference(false),
        radiant: conference(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::{P1, P2};
    use jackioh_engine::testkit::*;

    use super::ID;
    use crate::{filler, scenario};

    const STANDING: &str = "stand-in (1) 1/1";
    const UNITS: usize = 3;
    const SEEDS: usize = 12;
    const PROMPTS: usize = 20;
    const YILEGPT: &str = "meditative-049";
    const YILES_VIRUS: &str = "meditative-049-2";
    const YILE: &str = "felinorsvshumans-074";
    const AESTHETIST: &str = "felinorsvshumans-079";
    const YARMA: &str = "felinorsvshumans-098";
    const DREAM_PORTAL: &str = "felinorsvshumans-098-2";

    fn conference(seed: &str, radiant: bool, standing: usize) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }],
                "field": vec![STANDING; standing],
                "library": filler(4),
            },
            "p2": { "library": filler(4) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn settle(s: &mut Scenario) {
        for _ in 0..PROMPTS {
            let Some(who) = s.state().pending.as_ref().map(|pending| pending.player_id) else {
                return;
            };
            let answer = must(
                s.offered(who)
                    .into_iter()
                    .find(|action| matches!(action, ActionBody::Answer { .. })),
                "an answer to the open prompt",
            );
            s.act(answer, who, "answer a triggered Cry's prompt");
        }
        assert!(s.state().pending.is_none(), "the Cries' prompts end");
    }

    fn convened(seed: &str, radiant: bool, standing: usize) -> Scenario {
        let mut s = conference(seed, radiant, standing);
        s.play(ID, json!({}));
        settle(&mut s);
        s
    }

    fn summoned(s: &Scenario) -> Vec<CardInstance> {
        (1..=UNIT_ZONES)
            .filter_map(|lane| s.unit(P1, lane))
            .filter(|unit| unit.def_id != STANDING)
            .collect()
    }

    fn cries_seen(s: &Scenario) -> usize {
        let units = summoned(s);
        let of = |def_id: &str| units.iter().filter(|unit| unit.def_id == def_id).count();
        let viruses = (1..=UNIT_ZONES)
            .filter_map(|lane| s.unit(P2, lane))
            .filter(|unit| unit.def_id == YILES_VIRUS)
            .count();
        assert_eq!(
            viruses,
            of(YILEGPT),
            "each YileGPT's Cry summons a Yile's Virus for the opponent"
        );
        let aesthetists = s.hand(P1).iter().filter(|card| card.def_id == AESTHETIST).count();
        assert_eq!(
            aesthetists,
            of(YILE),
            "each Yile's Cry adds a Post Human Aesthetist"
        );
        let portals = s
            .pile(P1, "library")
            .iter()
            .filter(|card| card.def_id == DREAM_PORTAL)
            .count();
        assert_eq!(portals, of(YARMA), "each Yarma's Cry shuffles a Dream Portal in");
        of(YILEGPT) + of(YILE) + of(YARMA)
    }

    mod base {
        use super::*;

        #[test]
        fn r64_summons_three_random_catalyst_units_into_your_leftmost_open_zones() {
            for n in 0..SEEDS {
                let s = convened(&format!("spp-008-{n}"), false, 0);
                assert_eq!(summoned(&s).len(), UNITS, "seed {n}");
                let lanes: Vec<i32> = (1..=UNIT_ZONES)
                    .filter(|lane| s.unit(P1, *lane).is_some())
                    .collect();
                assert_eq!(lanes, [1, 2, 3], "seed {n}");
            }
        }

        #[test]
        fn r380_never_a_token_and_never_a_card_without_the_catalyst_tag() {
            for n in 0..SEEDS {
                let s = convened(&format!("spp-008-pool-{n}"), false, 0);
                for unit in nonempty(summoned(&s), "the summoned Units") {
                    let def = crate::card_def(&unit.def_id);
                    let def_id = &unit.def_id;
                    assert!(def.tags.contains(&Tag::Catalyst), "seed {n}: {def_id}");
                    assert_eq!(def.type_, CardType::Unit, "seed {n}: {def_id}");
                    assert!(!def.token, "seed {n}: {def_id} is no token");
                }
            }
        }

        #[test]
        fn r5684000_each_ones_cry_is_triggered() {
            let seen: usize = (0..SEEDS)
                .map(|n| cries_seen(&convened(&format!("spp-008-cry-{n}"), false, 0)))
                .sum();
            assert!(seen > 0, "a Catalyst whose Cry shows comes up over the seeds");
        }

        #[test]
        fn the_base_face_summons_no_radiant_one() {
            for n in 0..SEEDS {
                let s = convened(&format!("spp-008-plain-{n}"), false, 0);
                for unit in nonempty(summoned(&s), "the summoned Units") {
                    let def_id = &unit.def_id;
                    assert!(!unit.radiant, "seed {n}: {def_id}");
                }
            }
        }

        #[test]
        fn none_is_summoned_for_the_opponent() {
            for n in 0..SEEDS {
                let s = convened(&format!("spp-008-theirs-{n}"), false, 0);
                let theirs: Vec<String> = (1..=UNIT_ZONES)
                    .filter_map(|lane| s.unit(P2, lane))
                    .map(|unit| unit.def_id)
                    .filter(|def_id| def_id != YILES_VIRUS)
                    .collect();
                assert!(theirs.is_empty(), "seed {n}: {theirs:?}");
            }
        }

        #[test]
        fn r129_with_one_open_zone_only_one_is_summoned() {
            let open = (UNIT_ZONES - 1) as usize;
            for n in 0..SEEDS {
                let s = convened(&format!("spp-008-one-{n}"), false, open);
                let units = summoned(&s);
                assert_eq!(units.len(), 1, "seed {n}");
                assert_eq!(
                    s.unit_at(P1, UNIT_ZONES).id,
                    units[0].id,
                    "seed {n}: the last open zone"
                );
            }
        }

        #[test]
        fn r129_with_no_open_zone_none_is_summoned_and_the_spell_still_resolves() {
            let mut s = convened("spp-008-full", false, UNIT_ZONES as usize);
            assert!(summoned(&s).is_empty());
            s.expect_in_zone(ID, "graveyard");
        }

        #[test]
        fn reads_its_units_param() {
            let mut s = conference("spp-008-param", false, 0);
            set_param(s.card_mut(ID), "units", 2);
            s.play(ID, json!({}));
            settle(&mut s);
            assert_eq!(summoned(&s).len(), 2);
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn summons_three_radiant_catalyst_units() {
            for n in 0..SEEDS {
                let s = convened(&format!("spp-008-radiant-{n}"), true, 0);
                let units = summoned(&s);
                assert_eq!(units.len(), UNITS, "seed {n}");
                for unit in &units {
                    let def_id = &unit.def_id;
                    assert!(unit.radiant, "seed {n}: {def_id} is Radiant");
                    assert!(
                        crate::card_def(def_id).tags.contains(&Tag::Catalyst),
                        "seed {n}: {def_id}"
                    );
                }
            }
        }

        #[test]
        fn r5684000_each_radiant_ones_cry_is_triggered() {
            let seen: usize = (0..SEEDS)
                .map(|n| cries_seen(&convened(&format!("spp-008-radiant-cry-{n}"), true, 0)))
                .sum();
            assert!(seen > 0, "a Catalyst whose Cry shows comes up over the seeds");
        }
    }

    #[test]
    fn r5684000_each_catalysts_cry_resolves_before_the_next_is_summoned() {
        let mut checked = 0;
        for n in 0..SEEDS * 2 {
            let s = convened(&format!("spp-008-r5684000-{n}"), false, 0);
            let order: Vec<String> = s
                .events()
                .iter()
                .filter_map(|event| match event {
                    GameEvent::Summoned { def_id, .. } => Some(def_id.clone()),
                    _ => None,
                })
                .collect();
            for (at, def_id) in order.iter().enumerate() {
                let later = order[at + 1..].iter().any(|next| next != YILES_VIRUS);
                if def_id == YILEGPT && later {
                    let next = order.get(at + 1).map(String::as_str);
                    assert_eq!(next, Some(YILES_VIRUS), "seed {n}: {order:?}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 0, "a YileGPT summoned before the last Catalyst");
    }
}
