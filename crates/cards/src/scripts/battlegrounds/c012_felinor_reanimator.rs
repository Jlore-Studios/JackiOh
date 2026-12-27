//! SPEC §8.18 BG #12 Felinor Reanimator (R9249052, R9249053, R9251003, R64, R129, R923, R9455000).
//! FvH #71 as a Death: the `count` Felinor Units that have lain longest in its graveyard, oldest first (§3), no
//! Felinor Reanimator among them (R9251003), each as it lies there and with no Cry. One with no zone stays.

use jackioh_engine::prelude::*;

pub const ID: &str = "battlegrounds-012";

fn first_fallen(state: &GameState, player: PlayerId, count: usize) -> Vec<String> {
    zone_cards(state, player, OffFieldZone::Graveyard)
        .iter()
        .filter(|card| {
            identity_of(&card.def_id) != ID
                && def_of(Some(state), &card.def_id).type_ == CardType::Unit
                && tags_of(state, card).contains(&Tag::Felinor)
        })
        .take(count)
        .map(|card| card.id.clone())
        .collect()
}

pub fn script() -> CardScripts {
    let base = Script {
        death: Some(hook(|ctx| {
            let count = param(&*ctx, "count").max(0) as usize;
            vec![for_each_card(ForEachCardArgs {
                cards: Arc::new(move |ctx: &mut EffectContext<'_>| first_fallen(ctx.state, ctx.controller, count)),
                each: Arc::new(|id: &str| {
                    summon(json_as(json!({ "instance": { "of": "instance", "instanceId": id } })))
                }),
            })]
        })),
        ..Script::default()
    };
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const HUMAN: &str = "traininggrounds-001"; // Spikey Steven
    const DUPLICATING: &str = "core-012";
    const MROW: &str = "core-086";
    const COSPLAYER: &str = "felinorsvshumans-069";
    const SHRINKING: &str = "meditative-094";
    const PALTRY: &str = "felinorsvshumans-097";

    fn returned(radiant: bool) -> Vec<String> {
        let mut s = scenario(json!({
            "p1": {
                "field": [card_spec(ID, radiant)],
                "graveyard": [HUMAN, ID, DUPLICATING, MROW, COSPLAYER, SHRINKING, PALTRY],
                "hand": [HIT_JOB], "mana": 10, "library": crate::filler(4),
            },
            "p2": { "library": crate::filler(4) },
        }));
        let me = s.unit_at(P1, 1);
        s.play(HIT_JOB, pick::targets(pick::instance(&me)));
        s.expect_in_zone(&me, "graveyard");
        units_of(&s, P1).into_iter().map(|unit| unit.def_id).collect()
    }

    #[test]
    fn r9251003_base_death_resummons_the_first_2_felinors_and_no_reanimator() {
        assert_eq!(returned(false), [DUPLICATING, MROW]);
    }

    #[test]
    fn r9251003_radiant_death_resummons_the_first_4() {
        assert_eq!(returned(true), [DUPLICATING, MROW, COSPLAYER, SHRINKING]);
    }

    /// Its own Death finds it in the graveyard, passed over as a plain one is.
    #[test]
    fn r9455000_a_fused_reanimator_is_passed_over() {
        for fused in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "field": [ID], "graveyard": [DUPLICATING],
                    "hand": [HIT_JOB], "mana": 10, "library": crate::filler(4),
                },
                "p2": { "library": crate::filler(4) },
            }));
            let me = s.unit_at(P1, 1);
            if fused {
                s.fuse_in(&me, MENACE);
            }
            s.play(HIT_JOB, pick::targets(pick::instance(&me)));
            s.expect_in_zone(&me, "graveyard");
            assert_eq!(def_ids(&units_of(&s, P1)), [DUPLICATING], "fused: {fused}");
        }
    }
}
