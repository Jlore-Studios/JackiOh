//! SPEC §8.16 VS #A1.1 Ooo Feeding Time?, an Artifact (R6063403, R6063203, R64, R129, R70).
//! A trigger on its seat's `cardPlayed` of a card carrying the Fruit tag as played (`tags_of`, granted tags
//! included; a cast is a play, R70): `summon` of a Happy Dino (VS #1.1) where a Unit goes (R64), then a lasting
//! `buff` of +`growth`/+`growth` for each Fruit it answered before, a count it keeps on itself for the game
//! (`fed`, R6063201) and raises whether or not the Dino landed; a full row summons nothing (R129). The Radiant face's
//! `growth` is 2 and its Dino lands with Rush and Reborn (R6063403).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-a1-1";

/// Happy Dino, VS #1.1.
const DINO: &str = "vainglorioussovereigns-001-1";
/// The Fruits it has answered.
const FED: &str = "fed";

fn fed(ctx: &EffectContext<'_>) -> i32 {
    recalled(ctx, FED).and_then(|seen| seen.as_i64()).map_or(0, |n| n as i32)
}

/// A card of its seat's, played with the Fruit tag.
fn fruit_by_you(ctx: &mut EffectContext<'_>, event: &GameEvent) -> bool {
    let GameEvent::CardPlayed {
        player,
        instance_id,
        def_id,
        ..
    } = event
    else {
        return false;
    };
    let tags = match find_instance(&*ctx.state, instance_id) {
        Some(card) => tags_of(&*ctx.state, card),
        None => def_of(Some(&*ctx.state), def_id).tags.clone(),
    };
    *player == ctx.controller && tags.contains(&Tag::Fruit)
}

fn feeding(radiant: bool) -> Script {
    Script {
        triggers: vec![
            TriggerDef::new("feed", &[GameEventType::CardPlayed], move |ctx, _event| {
                let before = fed(ctx);
                let growth = param(&*ctx, "growth") * before;
                let mut dino = json!({ "defId": DINO });
                if radiant {
                    dino["keywords"] = json!([{ "kind": "Rush" }, { "kind": "Reborn" }]);
                }
                let mut effects = vec![
                    remember(RememberArgs {
                        key: FED.to_string(),
                        value: json!(before + 1),
                    }),
                    summon(json_as(dino)),
                ];
                if growth > 0 {
                    effects.push(for_each_card(ForEachCardArgs {
                        cards: Arc::new(|ctx: &mut EffectContext<'_>| summoned_so_far(ctx)),
                        each: Arc::new(move |instance_id: &str| {
                            buff(json_as(json!({
                                "target": { "of": "instance", "instanceId": instance_id },
                                "attack": growth,
                                "health": growth,
                            })))
                        }),
                    }));
                }
                effects
            })
            .with_when(fruit_by_you),
        ],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: feeding(false),
        radiant: feeding(true),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::{DINO, FED, ID};
    use crate::scenario;

    /// Fig of Life: a Spell with the Fruit tag.
    const FIG: &str = "core-047";
    /// Stockpile: no Fruit.
    const PLAIN: &str = "core-005";

    fn fed_with(radiant: bool, hand: Value) -> Scenario {
        scenario(json!({
            "seed": "ooo-feeding-time",
            "p1": {
                "hand": hand,
                "library": crate::filler(4),
                "artifacts": [{ "def": ID, "radiant": radiant }],
                "mana": 10,
            },
            "p2": { "library": crate::filler(4) },
        }))
    }

    /// p1's Happy Dinos, lane by lane: attack, health and keywords as they stand.
    fn dinos(s: &Scenario) -> Vec<(i32, i32, Vec<Keyword>)> {
        (1..=5)
            .filter_map(|lane| s.unit(P1, lane))
            .filter(|unit| unit.def_id == DINO)
            .map(|unit| {
                let stats = s.stats(unit);
                (stats.attack, stats.health, stats.keywords)
            })
            .collect()
    }

    /// Casts every Fig of Life in p1's hand at p1's hero, one after another.
    fn play_figs(s: &mut Scenario) {
        while let Some(fig) = s.hand(P1).into_iter().find(|card| card.def_id == FIG) {
            s.play(&fig, pick::targets(pick::hero(P1)));
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r6063403_each_fruit_summons_a_happy_dino_one_bigger_than_the_last() {
            let mut s = fed_with(false, json!([FIG, FIG, FIG]));
            play_figs(&mut s);
            assert_eq!(
                dinos(&s),
                vec![(1, 1, vec![]), (2, 2, vec![]), (3, 3, vec![])]
            );
        }

        #[test]
        fn r6063403_a_card_without_the_fruit_tag_feeds_nothing() {
            let mut s = fed_with(false, json!([PLAIN]));
            s.play(PLAIN, json!({}));
            assert!(dinos(&s).is_empty());
            assert_eq!(artifacts_of(s.state(), P1)[0].memory.get(FED), None);
        }

        #[test]
        fn r6063403_a_fruit_on_a_full_row_summons_nothing_but_still_counts() {
            // A row of five Rats, then one Fig: no zone, so no Dino, but the Fruit is counted.
            let full: Vec<Value> = (1..=5).map(|lane| json!({ "def": RAT, "lane": lane })).collect();
            let mut s = scenario(json!({
                "seed": "ooo-feeding-time-full",
                "p1": {
                    "hand": [FIG],
                    "library": crate::filler(4),
                    "artifacts": [{ "def": ID }],
                    "field": full,
                    "mana": 10,
                },
                "p2": { "library": crate::filler(4) },
            }));
            play_figs(&mut s);
            assert!(dinos(&s).is_empty(), "no zone, no Dino");
            assert_eq!(
                artifacts_of(s.state(), P1)[0].memory.get(FED),
                Some(&json!(1)),
                "the Fruit is counted all the same"
            );
        }

        /// Rat, VS #8.1: a vanilla 1/1 to fill a row.
        const RAT: &str = "vainglorioussovereigns-008-1";
    }

    mod radiant {
        use super::*;

        #[test]
        fn r6063403_each_dino_grows_by_2_and_lands_with_rush_and_reborn() {
            let mut s = fed_with(true, json!([FIG, FIG]));
            play_figs(&mut s);
            let landed = dinos(&s);
            assert_eq!(
                landed.iter().map(|(attack, health, _)| (*attack, *health)).collect::<Vec<_>>(),
                vec![(1, 1), (3, 3)]
            );
            for (_, _, keywords) in landed {
                assert!(has_keyword(&keywords, KeywordKind::Rush), "{keywords:?}");
                assert!(has_keyword(&keywords, KeywordKind::Reborn), "{keywords:?}");
            }
        }
    }
}
