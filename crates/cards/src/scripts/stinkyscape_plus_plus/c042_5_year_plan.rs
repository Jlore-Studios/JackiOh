//! SPEC §8.15 S++ #42 5 Year Plan (R4751000, R126, R102, R5684002, R5560000, R767000, R9280006).
//! Overload, then one year at the start of each of the caster's next five turns.

use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-042";

const MANA_WELL: &str = "core-006";
const FIGHTER: &str = "stinkyscapeplusplus-043";

const YEAR_1: &str = "year1";
const YEAR_2: &str = "year2";
const YEAR_3: &str = "year3";
const YEAR_4: &str = "year4";
const YEAR_5: &str = "year5";

const YEARS: [(&str, &str); 5] = [
    (YEAR_1, "5 Year Plan, Year 1: Welfare"),
    (YEAR_2, "5 Year Plan, Year 2: Agricultural"),
    (YEAR_3, "5 Year Plan, Year 3: Economy"),
    (YEAR_4, "5 Year Plan, Year 4: Innovation"),
    (YEAR_5, "5 Year Plan, Year 5: Security"),
];

const FRUITS_KEY: &str = "fruits";
const NEXT_MANA_KEY: &str = "nextMana";

const FUSED_COSTS: [i32; 2] = [1, 2];
const RADIANT_FUSED_COSTS: [i32; 2] = [2, 3];

fn stored(ctx: &EffectContext<'_>, key: &str) -> Option<i32> {
    ctx.data
        .get(key)
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
}

/// `overloads_twice`: R9280006, the second Overload, paid as the first year begins.
fn plan(radiant: bool, overloads_twice: bool) -> Script {
    let [low, high] = if radiant { RADIANT_FUSED_COSTS } else { FUSED_COSTS };
    Script {
        cry: Some(hook(move |ctx| {
            let fruits = param(&*ctx, "fruits");
            let data = if overloads_twice {
                json!({ FRUITS_KEY: fruits, NEXT_MANA_KEY: param(&*ctx, NEXT_MANA_KEY) })
            } else {
                json!({ FRUITS_KEY: fruits })
            };
            let mut effects = vec![next_turn_mana(json_as(
                json!({ "amount": -param(&*ctx, "mana") }),
            ))];
            for (turns, (step, label)) in (1..).zip(YEARS) {
                effects.push(delay(json_as(json!({
                    "at": { "phase": "start", "player": "self" },
                    "step": step,
                    "hook": RESUME_HOOK,
                    "turns": turns,
                    "label": label,
                    "data": data.clone(),
                }))));
            }
            effects
        })),
        resume: IndexMap::from([
            (
                YEAR_1,
                hook(move |ctx| {
                    let coin = add_to_hand(json_as(json!({ "defId": COIN_DEF_ID, "radiant": radiant })));
                    stored(ctx, NEXT_MANA_KEY)
                        .map(|mana| next_turn_mana(json_as(json!({ "amount": -mana }))))
                        .into_iter()
                        .chain([coin])
                        .collect()
                }),
            ),
            (
                YEAR_2,
                hook(move |ctx| {
                    let Some(fruits) = stored(ctx, FRUITS_KEY) else {
                        return Vec::new();
                    };
                    vec![add_random_from_catalog(json_as(json!({
                        "query": { "tags": ["Fruit"] },
                        "count": fruits,
                        "radiant": radiant,
                    })))]
                }),
            ),
            (
                YEAR_3,
                hook(move |_ctx| vec![summon(json_as(json!({ "defId": MANA_WELL, "radiant": radiant })))]),
            ),
            (
                YEAR_4,
                hook(move |_ctx| {
                    vec![fuse_generated(json_as(json!({
                        "pools": [{ "type": "Unit", "cost": low }, { "type": "Unit", "cost": high }],
                        "radiant": true,
                        "handPrice": "fused",
                        "simplest": true,
                    })))]
                }),
            ),
            (
                YEAR_5,
                hook(move |_ctx| vec![summon(json_as(json!({ "defId": FIGHTER, "radiant": radiant })))]),
            ),
        ]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: plan(false, true),
        radiant: plan(true, true),
    }
}

pub fn script_before_9280() -> CardScripts {
    CardScripts {
        base: plan(false, false),
        radiant: plan(true, false),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    use super::{ID, script_before_9280};

    const COIN: &str = "core-t-coin";
    const MANA_WELL: &str = "core-006";
    const FIGHTER: &str = "stinkyscapeplusplus-043";
    const OVERLOAD: i32 = 2;
    const NEXT_OVERLOAD: i32 = 3;
    const FRUITS: usize = 3;
    const YEARS: usize = 5;
    const SEEDS: usize = 3;
    const BASE_FUSION: [i32; 2] = [1, 2];
    const RADIANT_FUSION: [i32; 2] = [2, 3];

    /// What one start of the caster's turn brought: new hand cards (the draw aside), new cards on the field.
    type Arrived = (Vec<CardInstance>, Vec<CardInstance>);

    fn plan(seed: &str, radiant: bool) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": { "hand": [card_spec(ID, radiant)], "library": filler(8) },
            "p2": { "library": filler(8) },
        }));
        for player in [P1, P2] {
            s.state_mut().players[player].auto_end_turn = Some(false);
        }
        s
    }

    fn cast(seed: &str, radiant: bool) -> Scenario {
        let mut s = plan(seed, radiant);
        s.play(ID, json!({}));
        s
    }

    fn field_of(s: &Scenario, player: PlayerId) -> Vec<CardInstance> {
        let mut cards: Vec<CardInstance> = Vec::new();
        let standing = (1..=UNIT_ZONES)
            .filter_map(|lane| s.unit(player, lane))
            .chain((1..=BACKROW_ZONES).filter_map(|lane| s.backrow(player, lane)));
        for card in standing {
            if !cards.iter().any(|known| known.id == card.id) {
                cards.push(card);
            }
        }
        cards
    }

    fn next_year(s: &mut Scenario) -> Arrived {
        let held: Vec<String> = s.hand(P1).into_iter().map(|card| card.id).collect();
        let stood: Vec<String> = field_of(s, P1).into_iter().map(|card| card.id).collect();
        crate::next_turn_of(s, P1);
        let hand = s
            .hand(P1)
            .into_iter()
            .filter(|card| card.def_id != FILLER && !held.contains(&card.id))
            .collect();
        let field = field_of(s, P1)
            .into_iter()
            .filter(|card| !stood.contains(&card.id))
            .collect();
        (hand, field)
    }

    fn walk(seed: &str, radiant: bool, years: usize) -> (Scenario, Vec<Arrived>) {
        let mut s = cast(seed, radiant);
        let arrived: Vec<Arrived> = (0..years).map(|_| next_year(&mut s)).collect();
        (s, arrived)
    }

    fn is_fruit(s: &Scenario, card: &CardInstance) -> bool {
        def_of(Some(s.state()), &card.def_id).tags.contains(&Tag::Fruit)
    }

    /// The fusion's ingredients' printed costs, low to high; each ingredient a Unit.
    fn fused_costs(s: &Scenario, card: &CardInstance) -> Vec<i32> {
        let parts = def_of(Some(s.state()), &card.def_id)
            .ingredients
            .clone()
            .unwrap_or_default();
        let mut costs: Vec<i32> = parts
            .iter()
            .map(|part| {
                let def = crate::card_def(&part.def_id);
                assert_eq!(def.type_, CardType::Unit, "{} is a Unit", part.def_id);
                query_cost(&def)
            })
            .collect();
        costs.sort_unstable();
        costs
    }

    fn fused_radiant(s: &Scenario, card: &CardInstance) -> bool {
        let parts = def_of(Some(s.state()), &card.def_id)
            .ingredients
            .clone()
            .unwrap_or_default();
        card.radiant || (!parts.is_empty() && parts.iter().all(|part| part.radiant == Some(true)))
    }

    fn year_4_fusion(seed: &str, radiant: bool) -> (Scenario, CardInstance) {
        let (s, arrived) = walk(seed, radiant, 4);
        let [fusion] = arrived[3].0.clone().try_into().expect("Year 4 adds one card");
        (s, fusion)
    }

    #[test]
    fn it_is_a_quickdraw_card() {
        assert!(crate::card_def(ID).tags.contains(&Tag::Quickdraw));
    }

    mod base {
        use super::*;

        #[test]
        fn the_cast_adds_and_summons_nothing_at_once() {
            let s = cast("spp-042-at-once", false);
            assert!(s.hand(P1).is_empty(), "nothing reaches the hand");
            assert!(field_of(&s, P1).is_empty(), "nothing reaches the field");
        }

        #[test]
        fn r4751000_it_overloads_2_so_the_casters_next_turn_has_2_less_mana() {
            let mut s = cast("spp-042-overload", false);
            assert_eq!(s.state().players.p1.mana.next_turn_mod, -OVERLOAD);
            crate::next_turn_of(&mut s, P1);
            let mana = s.state().players.p1.mana;
            assert_eq!(mana.current, mana.max - OVERLOAD);
        }

        #[test]
        fn r9280006_the_turn_after_has_3_less_and_no_later_turn_any() {
            let numbers = crate::card_def(MANA_WELL).params.unwrap_or_default();
            let gain = numbers.iter().find(|param| param.key == "mana").expect("the Mana Well's mana");
            for radiant in [false, true] {
                // No Overload is left from Year 3 on, when its Mana Well gives its own mana on top of the refresh.
                let well = if radiant { gain.radiant } else { gain.base };
                let mut s = cast("spp-042-overload-2", radiant);
                let spent: Vec<i32> = (0..YEARS)
                    .map(|_| {
                        crate::next_turn_of(&mut s, P1);
                        let mana = s.state().players.p1.mana;
                        mana.max - mana.current
                    })
                    .collect();
                assert_eq!(spent, [OVERLOAD, NEXT_OVERLOAD, -well, -well, -well], "radiant {radiant}");
            }
        }

        #[test]
        fn r9280006_the_second_overload_is_the_one_read_at_the_cast() {
            let mut s = plan("spp-042-next-mana", false);
            set_param(s.card_mut(ID), "nextMana", 1);
            s.play(ID, json!({}));
            crate::next_turn_of(&mut s, P1);
            assert_eq!(s.state().players.p1.mana.next_turn_mod, -1);
        }

        #[test]
        fn r767000_the_script_kept_before_9280_overloads_once() {
            crate::under_kept(ID, script_before_9280(), || {
                let mut s = cast("spp-042-kept", false);
                assert_eq!(s.state().players.p1.mana.next_turn_mod, -OVERLOAD);
                crate::next_turn_of(&mut s, P1);
                assert_eq!(s.state().players.p1.mana.next_turn_mod, 0);
            });
        }

        #[test]
        fn r4751000_the_overload_is_the_casters_alone() {
            let mut s = cast("spp-042-theirs", false);
            assert_eq!(s.state().players.p2.mana.next_turn_mod, 0);
            s.end_turn();
            let mana = s.state().players.p2.mana;
            assert_eq!(mana.current, mana.max);
        }

        #[test]
        fn reads_its_mana_param() {
            let mut s = plan("spp-042-mana", false);
            set_param(s.card_mut(ID), "mana", 1);
            s.play(ID, json!({}));
            assert_eq!(s.state().players.p1.mana.next_turn_mod, -1);
        }

        #[test]
        fn r126_no_year_comes_at_the_start_of_the_opponents_turn() {
            let mut s = cast("spp-042-their-turn", false);
            s.end_turn();
            assert!(s.hand(P1).is_empty());
            assert!(field_of(&s, P1).is_empty());
        }

        #[test]
        fn r126_year_1_adds_the_coin_at_the_start_of_the_casters_next_turn() {
            let (_, arrived) = walk("spp-042-year-1", false, 1);
            let (hand, field) = &arrived[0];
            assert_eq!(crate::def_ids(hand), [COIN]);
            assert!(field.is_empty());
        }

        #[test]
        fn r126_year_2_adds_three_random_fruit() {
            for n in 0..SEEDS {
                let (s, arrived) = walk(&format!("spp-042-year-2-{n}"), false, 2);
                let (hand, field) = &arrived[1];
                assert_eq!(hand.len(), FRUITS, "seed {n}");
                for card in hand {
                    let def_id = &card.def_id;
                    assert!(is_fruit(&s, card), "seed {n}: {def_id} is a Fruit");
                }
                assert!(field.is_empty(), "seed {n}");
            }
        }

        #[test]
        fn r126_year_3_summons_a_mana_well() {
            let (_, arrived) = walk("spp-042-year-3", false, 3);
            let (hand, field) = &arrived[2];
            assert!(hand.is_empty());
            assert_eq!(crate::def_ids(field), [MANA_WELL]);
        }

        #[test]
        fn r102_year_4_adds_a_radiant_fusion_of_a_1_and_a_2_cost_unit() {
            for n in 0..SEEDS {
                let (s, fusion) = year_4_fusion(&format!("spp-042-year-4-{n}"), false);
                assert_eq!(fused_costs(&s, &fusion), BASE_FUSION, "seed {n}");
                assert!(fused_radiant(&s, &fusion), "seed {n}: the fusion is Radiant");
            }
        }

        #[test]
        fn r126_year_5_summons_a_cn_c35_fighter() {
            let (_, arrived) = walk("spp-042-year-5", false, YEARS);
            let (hand, field) = &arrived[4];
            assert!(hand.is_empty());
            assert_eq!(crate::def_ids(field), [FIGHTER]);
        }

        #[test]
        fn r126_each_year_comes_once_in_its_turn_and_never_early() {
            let (s, arrived) = walk("spp-042-order", false, YEARS);
            let brought: Vec<(usize, usize)> = arrived
                .iter()
                .map(|(hand, field)| (hand.len(), field.len()))
                .collect();
            assert_eq!(brought, [(1, 0), (FRUITS, 0), (0, 1), (1, 0), (0, 1)]);
            let coins = s.hand(P1).iter().filter(|card| card.def_id == COIN).count();
            assert_eq!(coins, 1, "one Coin in all");
        }

        #[test]
        fn r126_after_year_5_nothing_more_comes() {
            let (mut s, _) = walk("spp-042-after", false, YEARS);
            let (hand, field) = next_year(&mut s);
            assert!(hand.is_empty(), "{:?}", crate::def_ids(&hand));
            assert!(field.is_empty(), "{:?}", crate::def_ids(&field));
        }

        #[test]
        fn the_base_years_cards_are_not_radiant_but_year_4s() {
            let (_, arrived) = walk("spp-042-plain", false, YEARS);
            for (at, (hand, field)) in arrived.iter().enumerate() {
                let year = at + 1;
                if year == 4 {
                    continue;
                }
                for card in hand.iter().chain(field) {
                    let def_id = &card.def_id;
                    assert!(!card.radiant, "year {year}: {def_id}");
                }
            }
        }

        #[test]
        fn its_summons_land_on_the_casters_side_only() {
            let (s, _) = walk("spp-042-sides", false, YEARS);
            let theirs = crate::def_ids(&field_of(&s, P2));
            assert!(
                !theirs
                    .iter()
                    .any(|def_id| def_id == MANA_WELL || def_id == FIGHTER),
                "{theirs:?}"
            );
        }

        #[test]
        fn reads_its_fruits_param() {
            let mut s = plan("spp-042-fruits", false);
            set_param(s.card_mut(ID), "fruits", 2);
            s.play(ID, json!({}));
            next_year(&mut s);
            let (hand, _) = next_year(&mut s);
            assert_eq!(hand.len(), 2);
            assert!(hand.iter().all(|card| is_fruit(&s, card)));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn each_years_card_is_radiant() {
            let (s, arrived) = walk("spp-042-radiant", true, YEARS);
            for (at, (hand, field)) in arrived.iter().enumerate() {
                let year = at + 1;
                let cards: Vec<&CardInstance> = hand.iter().chain(field).collect();
                assert!(!cards.is_empty(), "year {year} brings a card");
                for card in cards {
                    let def_id = &card.def_id;
                    assert!(card.radiant || fused_radiant(&s, card), "year {year}: {def_id}");
                }
            }
        }

        #[test]
        fn r102_year_4_fuses_a_2_and_a_3_cost_unit() {
            for n in 0..SEEDS {
                let (s, fusion) = year_4_fusion(&format!("spp-042-radiant-year-4-{n}"), true);
                assert_eq!(fused_costs(&s, &fusion), RADIANT_FUSION, "seed {n}");
                assert!(fused_radiant(&s, &fusion), "seed {n}");
            }
        }
    }

    #[test]
    fn r5684002_fruits_is_read_at_the_cast_and_year_4_costs_its_fused_price() {
        let mut s = cast("spp-042-r5684002", false);
        set_param(s.card_mut(ID), "fruits", 1);
        let arrived: Vec<Arrived> = (0..4).map(|_| next_year(&mut s)).collect();
        let fruit = arrived[1].0.iter().filter(|card| is_fruit(&s, card)).count();
        assert_eq!(fruit, FRUITS, "the count the cast read");
        let [fusion] = arrived[3].0.clone().try_into().expect("Year 4 adds one card");
        let price: i32 = BASE_FUSION.iter().sum();
        assert_eq!(jackioh_engine::mana::play_cost(s.state(), &fusion), price);
    }
}
