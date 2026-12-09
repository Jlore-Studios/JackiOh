//! M #32 Spiritually 中国 (SPEC §8.8 row 32; MD-B9, R920; MD-B10, R921; R440, R387, R31, R671, R35, R673, R60, R64, R129).
//! The hand cards cost their printed prices; `script_v0_5_11o` (cost 1) and `script_v0_5_9f` (cost 0) are
//! kept for replays (R767000).
//! - All three effects, in order: the learning, the hand, the summon. Through v0.5.2 it was one uniform pick
//!   of the three by the match rng (MD-B9, R920), which `script_v0_5_2` keeps (R767000).
//! - "Get ready to learn Chinese" (ME-CN) sets `chinese` on every card in both hands and both libraries,
//!   silently (R440); Radiant only the opponent's. The printed text never says what it does, as the
//!   designer asked.
//! - Transform the hand draws one definition from `query({ tags: [CN] })`, never this card (R387), then
//!   replaces every card in the caster's hand in place (R31, R671; an Immutable one too, R35), each at its
//!   own printed cost and Radiant on the Radiant face (MD-B10, R921); only the kept scripts set
//!   `costOverride`. Each is generated into a hand for R673's own Glitch roll.
//! - Summon `units` random CN Units (no repeat until the pool runs out, R3563000), each into the leftmost empty unlocked unit zone
//!   (R64); a full row takes fewer, drawing nothing for the rest (R129).

use jackioh_engine::prelude::*;

pub const ID: &str = "meditative-032";

const EFFECTS: i32 = 3;

const CN_CARD_COST_V0_5_11O: i32 = 1;
const CN_CARD_COST_V0_5_9E: i32 = 0;

/// One of the three: 0 the learning, 1 the hand, 2 the summon; the hand's cards cost `cost` when a kept script
/// prices them, and their printed prices otherwise.
fn effect(ctx: &mut EffectContext<'_>, radiant: bool, which: i32, cost: Option<i32>) -> Vec<Effect> {
    match which {
        0 => vec![translate(json_as(json!({
            "scope": {
                "side": if radiant { "enemy" } else { "any" },
                "zones": ["hand", "library"],
            },
        })))],
        1 => {
            let mut args = json!({
                "scope": { "side": "self", "zones": ["hand"] },
                "same": true,
                "query": { "tags": ["CN"] },
            });
            if let Some(cost) = cost {
                args["costOverride"] = json!(cost);
            }
            if radiant {
                args["radiant"] = json!(true);
            }
            vec![transform_random(json_as(args))]
        }
        _ => (0..param(&*ctx, "units"))
            .map(|_| {
                let mut args = json!({ "query": { "type": "Unit", "tags": ["CN"] } });
                if radiant {
                    args["radiant"] = json!(true);
                }
                summon_random(json_as(args))
            })
            .collect(),
    }
}

fn spiritually(radiant: bool, cost: Option<i32>) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            (0..EFFECTS)
                .flat_map(|which| effect(ctx, radiant, which, cost))
                .collect()
        })),
        ..Script::default()
    }
}

fn spiritually_v0_5_2(radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| {
            let which = ctx.rng.int(EFFECTS);
            effect(ctx, radiant, which, Some(CN_CARD_COST_V0_5_9E))
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = spiritually(false, None);
    let radiant = spiritually(true, None);
    CardScripts { base, radiant }
}

/// R767000: through v0.5.11r the hand cards cost (1); `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_5_11o() -> CardScripts {
    CardScripts {
        base: spiritually(false, Some(CN_CARD_COST_V0_5_11O)),
        radiant: spiritually(true, Some(CN_CARD_COST_V0_5_11O)),
    }
}

/// R767000: through v0.5.9f they cost (0); `KEPT_SCRIPTS` folds those replays under it.
pub fn script_v0_5_9f() -> CardScripts {
    CardScripts {
        base: spiritually(false, Some(CN_CARD_COST_V0_5_9E)),
        radiant: spiritually(true, Some(CN_CARD_COST_V0_5_9E)),
    }
}

/// R767000: through v0.5.2 it did one of the three at random; `KEPT_SCRIPTS` folds those replays.
pub fn script_v0_5_2() -> CardScripts {
    CardScripts {
        base: spiritually_v0_5_2(false),
        radiant: spiritually_v0_5_2(true),
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::def_ids;
    use crate::filler;
    use jackioh_engine::testkit::*;

    use crate::scenario;

    const P1: PlayerId = PlayerId::P1;
    const P2: PlayerId = PlayerId::P2;

    const SPIRITUALLY: &str = "meditative-032";
    const FILLER: &str = "core-005";
    /// Shipped non-token CN cards the pools may draw (R387 keeps this card out): SPEC §8's CN rows of
    /// every set that ships (R380, R1420).
    const CN_IDS: [&str; 26] = [
        "core-080",
        "core-090",
        "classicplus-004",
        "classicplus-023",
        "classicplus-076",
        "meditative-033",
        "meditative-034",
        "meditative-035",
        "meditative-036",
        "meditative-037",
        "meditative-038",
        "meditative-039",
        "meditative-040",
        "meditative-041",
        "meditative-042",
        "meditative-043",
        "meditative-044",
        "meditative-045",
        "meditative-047",
        "meditative-049",
        "meditative-050",
        "meditative-055",
        "meditative-078",
        "meditative-087",
        "meditative-101",
        "meditative-102",
    ];

    fn casting(seed: &str, radiant_face: bool) -> Scenario {
        scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [{ "def": SPIRITUALLY, "radiant": radiant_face }, FILLER, FILLER],
                "library": filler(4),
            },
            "p2": { "hand": [FILLER], "library": filler(4) },
        }))
    }

    /// The roll the match rng would make for a scenario built but not yet played: the kept script's
    /// first draw, as c036 predicts its coins.
    fn roll(s: &Scenario) -> i32 {
        let mut rng = Rng::new(&s.state().seed, s.state().rng_cursor);
        rng.int(EFFECTS)
    }

    fn units_of(s: &Scenario) -> Vec<CardInstance> {
        (1..=5).filter_map(|lane| s.unit(P1, lane)).collect()
    }

    /// The first `<prefix>-<n>` seed whose base cast leaves its two hand cards in the hand: the CN card
    /// the hand becomes may leave it by itself (M #87 Tatches the Totem summons itself, #3951), and which
    /// card that is moves with every CN card joining the pool (#848). `prepare` runs before the play.
    fn kept_hand(prefix: &str, prepare: impl Fn(&mut Scenario)) -> String {
        seed_where(prefix, |seed| {
            let mut s = casting(seed, false);
            prepare(&mut s);
            s.play(SPIRITUALLY, json!({}));
            s.hand(P1).len() == 2
        })
    }

    mod m32_spiritually_zhongguo {
        use super::*;

        mod base {
            use super::*;

            #[test]
            fn all_three_in_order_the_learning_the_hand_and_three_cn_units() {
                let mut s = casting("spiritually-all", false);
                s.play(SPIRITUALLY, json!({}));
                for card in s.hand(P2) {
                    assert_eq!(card.chinese, Some(true));
                }
                for player in [P1, P2] {
                    let library = &s.state().players[player].library;
                    assert!(!library.is_empty());
                    for card in library {
                        assert_eq!(card.chinese, Some(true), "{}", card.id);
                    }
                }
                let defs = def_ids(&s.hand(P1));
                assert_eq!(defs.len(), 2);
                assert!(defs.iter().all(|def| *def == defs[0]));
                assert!(CN_IDS.contains(&defs[0].as_str()));
                let units = units_of(&s);
                assert_eq!(units.len(), 3);
                for unit in &units {
                    let def = crate::card_def(&unit.def_id);
                    assert_eq!(def.type_, CardType::Unit);
                    assert!(def.tags.contains(&Tag::Cn));
                    assert!(!unit.radiant);
                }
                let order: Vec<GameEventType> = s
                    .events()
                    .iter()
                    .map(GameEvent::event_type)
                    .filter(|kind| {
                        matches!(kind, GameEventType::Translated | GameEventType::Transformed | GameEventType::Summoned)
                    })
                    .collect();
                let first_transform = order.iter().position(|kind| *kind == GameEventType::Transformed);
                let first_summon = order.iter().position(|kind| *kind == GameEventType::Summoned);
                assert!(first_transform < first_summon, "{order:?}");
            }

            #[test]
            fn r921_one_cn_definition_replaces_the_hand_in_place_at_its_printed_cost() {
                let mut s = casting("spiritually-hand", false);
                let before: Vec<String> = s.hand(P1).iter().map(|card| card.id.clone()).collect();
                s.play(SPIRITUALLY, json!({}));
                let defs = def_ids(&s.hand(P1));
                assert_eq!(defs.len(), 2);
                assert!(defs.iter().all(|def| *def == defs[0]));
                assert!(CN_IDS.contains(&defs[0].as_str()));
                for card in s.hand(P1) {
                    assert!(!before.contains(&card.id));
                    assert_eq!(card.cost_override, None);
                    assert!(!card.radiant);
                }
                let def = crate::card_def(SPIRITUALLY);
                assert!(!def.base.text.contains("costs (1)") && !def.radiant.text.contains("costs (1)"));
            }

            #[test]
            fn r921_the_hand_keeps_the_printed_costs_of_whatever_cn_card_is_drawn() {
                let mut prices: IndexSet<i32> = IndexSet::new();
                for n in 0..40 {
                    let mut s = casting(&format!("spiritually-prices-{n}"), false);
                    s.play(SPIRITUALLY, json!({}));
                    let hand = s.hand(P1);
                    // A hand made Tatches the Totem summons itself into the lanes the Units leave open,
                    // leaving no hand to read.
                    let Some(card) = hand.first() else { continue };
                    let def = crate::card_def(&card.def_id);
                    assert_eq!(effective_cost(s.state(), card, CostOptions::default()), printed_cost(s.state(), card));
                    if let CardCost::Fixed(price) = def.cost {
                        assert_eq!(printed_cost(s.state(), card), price);
                        prices.insert(price);
                    }
                }
                assert!(prices.len() > 1, "{prices:?}");
            }

            #[test]
            fn r129_a_full_row_takes_fewer_units() {
                let mut full = scenario(json!({
                    "seed": "spiritually-full",
                    "p1": {
                        "hand": [{ "def": SPIRITUALLY }, FILLER],
                        "field": [
                            { "def": "core-008", "lane": 1 },
                            { "def": "core-008", "lane": 2 },
                            { "def": "core-008", "lane": 3 },
                        ],
                        "library": filler(4),
                    },
                    "p2": { "hand": [FILLER], "library": filler(4) },
                }));
                full.play(SPIRITUALLY, json!({}));
                assert_eq!(units_of(&full).len(), 5, "three stood and two arrive");
            }

            #[test]
            fn units_reads_through_param() {
                let seed = kept_hand("spiritually-param", |s| {
                    set_param(s.card_mut(SPIRITUALLY), "units", 2);
                });
                let mut s = casting(&seed, false);
                set_param(s.card_mut(SPIRITUALLY), "units", 2);
                s.play(SPIRITUALLY, json!({}));
                assert_eq!(units_of(&s).len(), 2);
            }
        }

        mod radiant {
            use super::*;

            #[test]
            fn r920_learning_reaches_only_the_opponent_and_the_hand_cards_and_units_are_radiant() {
                let mut s = casting("spiritually-radiant", true);
                s.play(SPIRITUALLY, json!({}));
                assert!(!s.hand(P2).is_empty());
                for card in s.hand(P2) {
                    assert_eq!(card.chinese, Some(true));
                }
                for card in &s.state().players[P1].library {
                    assert_eq!(card.chinese, None);
                }
                assert_eq!(def_ids(&s.hand(P1)).len(), 2);
                for card in s.hand(P1) {
                    assert!(card.radiant);
                    assert_eq!(card.cost_override, None);
                }
                let units = units_of(&s);
                assert_eq!(units.len(), 3);
                for unit in &units {
                    assert!(unit.radiant);
                }
            }

            #[test]
            fn its_radiant_face_is_printed_in_english() {
                let def = crate::card_def(SPIRITUALLY);
                assert!(def.radiant.text.starts_with("Get ready to learn Chinese!"));
                assert!(def.radiant.text.contains("Radiant CN"));
            }
        }

        /// R767000: kept for replays through v0.5.11r, hand cards cost (1).
        mod v0_5_11o {
            use super::*;

            #[test]
            fn r767000_a_game_on_v0_5_11o_makes_the_hand_cost_1() {
                for radiant in [false, true] {
                    crate::under_kept(SPIRITUALLY, script_v0_5_11o(), || {
                        let mut s = casting("spiritually-kept-11o", radiant);
                        s.play(SPIRITUALLY, json!({}));
                        assert!(!s.hand(P1).is_empty());
                        for card in s.hand(P1) {
                            assert_eq!(card.cost_override, Some(1), "radiant {radiant}");
                            assert_eq!(card.radiant, radiant);
                        }
                    });
                }
            }
        }

        /// R767000: kept for replays through v0.5.9f, hand cards cost (0).
        mod v0_5_9f {
            use super::*;

            #[test]
            fn r767000_a_game_on_v0_5_9f_makes_the_hand_cost_0() {
                crate::under_kept(SPIRITUALLY, script_v0_5_9f(), || {
                    let seed = kept_hand("spiritually-kept-9e", |_| {});
                    let mut s = casting(&seed, false);
                    s.play(SPIRITUALLY, json!({}));
                    assert!(!s.hand(P1).is_empty());
                    for card in s.hand(P1) {
                        assert_eq!(card.cost_override, Some(0));
                    }
                });
            }
        }

        mod v0_5_2 {
            use super::*;

            #[test]
            fn r767000_r920_a_game_on_v0_5_2_does_one_effect_by_one_roll() {
                crate::under_kept(SPIRITUALLY, script_v0_5_2(), || {
                    let mut saw = [false; 3];
                    for n in 0..32 {
                        let seed = format!("spiritually-rolls-{n}");
                        let mut s = casting(&seed, false);
                        let effect = roll(&s);
                        saw[effect as usize] = true;
                        s.play(SPIRITUALLY, json!({}));
                        let transformed = s.events().iter().any(|event| event.event_type() == GameEventType::Transformed);
                        // A hand made Tatches the Totem summons itself after this CN play.
                        let summoned = units_of(&s).iter().any(|unit| unit.def_id != crate::scripts::meditative::c087_tatches_the_totem::ID);
                        let learned = s.hand(P2).iter().all(|card| card.chinese == Some(true));
                        assert_eq!((learned, transformed, summoned), (effect == 0, effect == 1, effect == 2), "{seed}");
                    }
                    assert!(saw.iter().all(|seen| *seen), "all three effects occur over 32 seeds");
                });
            }
        }
    }
}
