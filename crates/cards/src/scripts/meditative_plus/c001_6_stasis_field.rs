//! Meditative+ #1.6 Stasis Field (SPEC §8.9 row 1.6, §7, R5720000, R386, R1174000, R4353001).
//! FvH #196 Plagiarized: Singularity's companion from Bob's Plan (R5720000): Freeze every enemy Unit
//! (`freeze_all`, FvH #169's shape), then heal each of the caster's Units `heal` (M #7's walk). Freeze
//! is no stat change, so Immutable does not stop it (R1174000), and a heal lands on an Immutable Unit
//! as damage does (R4353001). Needs no target. One script for both faces: the Radiant 30 is its
//! declared `heal` (R386).
//! R1178002: an AI generated token, with no printed rarity.

use jackioh_engine::effects::{ForEachCardArgs, for_each_card, freeze_all, heal};
use jackioh_engine::prelude::*;

pub const ID: &str = "meditativeplus-001-6";

fn stasis_field() -> Script {
    Script {
        cry: Some(hook(|ctx| {
            let amount = param(&*ctx, "heal");
            vec![
                freeze_all(json_as(json!({ "side": "enemy" }))),
                for_each_card(ForEachCardArgs {
                    cards: Arc::new(|each: &mut EffectContext<'_>| {
                        cards_in_scope(each, &json_as(json!({ "side": "self" })))
                            .into_iter()
                            .map(|card| card.id)
                            .collect()
                    }),
                    each: Arc::new(move |instance_id: &str| {
                        heal(json_as(json!({
                            "target": { "of": "instance", "instanceId": instance_id },
                            "amount": amount,
                        })))
                    }),
                }),
            ]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = stasis_field();
    // Same script: the Radiant 30 is its declared `heal`.
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    const FILLER: &str = "core-005";
    /// FvH #13 Mr. Small, a vanilla 20/20.
    const BODY: &str = "felinorsvshumans-013";
    /// FvH #196 Plagiarized: Singularity, Immutable 0/30.
    const SINGULARITY: &str = "felinorsvshumans-196";

    fn casting(radiant: bool, mine: Value, theirs: Value) -> Scenario {
        crate::scenario(json!({
            "seed": "m+001-6",
            "p1": {
                "hand": [card_spec(ID, radiant), FILLER],
                "field": mine,
                "library": crate::filler(4),
            },
            "p2": { "hand": [FILLER], "field": theirs, "library": crate::filler(4) },
        }))
    }

    fn frozen(s: &Scenario, player: PlayerId, lane: i32) -> bool {
        s.unit(player, lane).expect("a unit").frozen.is_some()
    }

    fn damaged_pair() -> Value {
        json!([
            { "def": SINGULARITY, "lane": 1, "damage": 25 },
            { "def": BODY, "lane": 2, "damage": 18 },
        ])
    }

    mod base {
        use super::*;

        #[test]
        fn r5720000_freezes_every_enemy_unit_and_none_of_yours() {
            let mut s = casting(
                false,
                json!([{ "def": BODY, "lane": 1 }]),
                json!([{ "def": BODY, "lane": 1 }, { "def": BODY, "lane": 2 }]),
            );
            s.play(ID, json!({}));
            assert!(frozen(&s, P2, 1));
            assert!(frozen(&s, P2, 2));
            assert!(!frozen(&s, P1, 1));
        }

        #[test]
        fn r1174000_an_immutable_enemy_unit_is_frozen_too() {
            let mut s = casting(false, json!([]), json!([{ "def": SINGULARITY, "lane": 1 }]));
            s.play(ID, json!({}));
            assert!(frozen(&s, P2, 1), "Freeze is no stat change");
        }

        #[test]
        fn r5720000_heals_each_of_your_units_15_an_immutable_one_included() {
            let mut s = casting(false, damaged_pair(), json!([{ "def": BODY, "lane": 1, "damage": 5 }]));
            s.play(ID, json!({}));
            assert_eq!(s.unit(P1, 1).expect("Singularity").damage, 10, "Immutable takes the heal");
            assert_eq!(s.unit(P1, 2).expect("the body").damage, 3);
            assert_eq!(s.unit(P2, 1).expect("theirs").damage, 5, "the enemy is not healed");
        }

        #[test]
        fn r5720000_needs_no_target_and_is_fine_on_an_empty_board() {
            let mut s = casting(false, json!([]), json!([]));
            s.play(ID, json!({}));
            assert_no_prompt(&s);
            s.expect_in_zone(ID, "graveyard");
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5720000_heals_each_of_your_units_30_and_still_freezes() {
            let mut s = casting(true, damaged_pair(), json!([{ "def": BODY, "lane": 1 }]));
            s.play(ID, json!({}));
            assert_eq!(s.unit(P1, 1).expect("Singularity").damage, 0);
            assert_eq!(s.unit(P1, 2).expect("the body").damage, 0);
            assert!(frozen(&s, P2, 1));
        }
    }
}
