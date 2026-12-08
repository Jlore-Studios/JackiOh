//! SPEC §8.16 VS #70 Scapegoat (R6063100, R64, R385, §7).
//! `sheep` `summon`s of a Sheep Token (Core T-sheep, §7), each where a Unit goes (R64), the rest fizzling on a
//! full board, then each Sheep it summoned is given Brittle `brittle` (R385, as IA #36 Deepfake's copy). The
//! Radiant face summons `sheep` copies of The True Sheep (M #88), its base face, and gives no Brittle.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorioussovereigns-070";

const SHEEP: &str = "core-t-sheep";
const TRUE_SHEEP: &str = "meditative-088";

fn base() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let brittle = param(&*ctx, "brittle");
            let mut effects: Vec<Effect> = (0..param(&*ctx, "sheep"))
                .map(|_| summon(json_as(json!({ "defId": SHEEP }))))
                .collect();
            effects.push(for_each_card(ForEachCardArgs {
                cards: Arc::new(|ctx: &mut EffectContext<'_>| summoned_so_far(ctx)),
                each: Arc::new(move |instance_id: &str| {
                    give_brittle(json_as(json!({ "instanceId": instance_id, "n": brittle })))
                }),
            }));
            effects
        })),
        ..Script::default()
    }
}

fn radiant() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            (0..param(&*ctx, "sheep"))
                .map(|_| summon(json_as(json!({ "defId": TRUE_SHEEP }))))
                .collect()
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: base(),
        radiant: radiant(),
    }
}

#[cfg(test)]
mod tests {
    use jackioh_engine::testkit::PlayerId::P1;
    use jackioh_engine::testkit::*;

    use super::{ID, SHEEP, TRUE_SHEEP};
    use crate::scenario;

    const STOCKPILE: &str = "core-005"; // Stockpile
    const BODY: &str = "stand-in (1) 2/2";

    fn cast(radiant: bool, field: Value) -> Scenario {
        let mut s = scenario(json!({
            "p1": {
                "hand": [{ "def": ID, "radiant": radiant }, STOCKPILE],
                "field": field,
                "library": crate::filler(4),
            },
            "p2": { "hand": [STOCKPILE], "library": crate::filler(4) },
        }));
        s.play(ID, json!({}));
        s
    }

    fn units(s: &Scenario, def_id: &str) -> Vec<CardInstance> {
        (1..=5)
            .filter_map(|lane| s.unit(P1, lane))
            .filter(|unit| unit.def_id == def_id)
            .collect()
    }

    mod base {
        use super::*;

        #[test]
        fn r385_it_summons_two_sheep_tokens_with_brittle_1() {
            let s = cast(false, json!([]));
            let sheep = units(&s, SHEEP);
            assert_eq!(sheep.len(), 2);
            for one in &sheep {
                assert_eq!(one.brittle.map(|brittle| brittle.count), Some(1), "{one:?}");
                assert!(!one.radiant);
            }
        }

        #[test]
        fn r64_with_one_zone_open_one_sheep_lands() {
            let s = cast(false, json!([BODY, BODY, BODY, BODY]));
            assert_eq!(units(&s, SHEEP).len(), 1);
            assert_eq!(units(&s, SHEEP)[0].brittle.map(|brittle| brittle.count), Some(1));
            assert!(
                units(&s, BODY).iter().all(|body| body.brittle.is_none()),
                "only the Sheep it summoned"
            );
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn it_summons_two_copies_of_the_true_sheep_with_no_brittle() {
            let s = cast(true, json!([]));
            let sheep = units(&s, TRUE_SHEEP);
            assert_eq!(sheep.len(), 2);
            for one in &sheep {
                assert_eq!(one.brittle, None);
                assert!(!one.radiant, "its base face");
            }
            assert!(units(&s, SHEEP).is_empty());
        }
    }
}
