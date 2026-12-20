//! Meditative+ #3 Wondrous Wand (SPEC §8.9 row 3, §6.3, §2.4, R58, R386, R1748003, R767000).
//! C #79 Risky Die pattern: library noted in remember, draws run (R81, R58, §2.4), then drawn cards get
//! costOverride (R766). Declared parameters via param (R386, R1748003). Since issue #8341 (Stinkyscape++
//! Balance Changes VI) both faces draw `draw` at `setCost`, Embiggened (+3) `embiggenedDraw` at
//! `embiggenedSetCost` instead, and the Radiant face makes each drawn card Radiant; kept for
//! replays (R767000): `script_before_balance_vi`, and `script_v0_4_4b` before it.

use jackioh_engine::effects::{ForEachCardArgs, draw, for_each_card, remember, set_cost_override};
use jackioh_engine::prelude::*;
use indexmap::IndexSet;

pub const ID: &str = "meditativeplus-003";

const LIBRARY_KEY: &str = "wandLibrary";

/// The drawn cards' price: (0) as v0.4.4b printed it, before the declared `setCost` (R1748003).
const DRAWN_COST: i32 = 0;

/// Which version of the face runs.
#[derive(Clone, Copy, PartialEq)]
enum Era {
    /// Through v0.4.4b: the printed (0).
    Printed,
    /// Until issue #8341: `setCost` whether Embiggened or not, nothing made Radiant.
    Declared,
    /// Since issue #8341.
    BalanceVi,
}

fn drawn_into_hand(ctx: &EffectContext<'_>) -> Vec<CardInstance> {
    let noted = recalled(ctx, LIBRARY_KEY);
    let library: IndexSet<String> = noted
        .as_ref()
        .and_then(|value| value.as_array())
        .map(|ids| ids.iter().filter_map(|id| id.as_str().map(String::from)).collect())
        .unwrap_or_default();
    zone_cards(&*ctx.state, ctx.controller, OffFieldZone::Hand)
        .iter()
        .filter(|card| library.contains(&card.id))
        .map(CardInstance::clone)
        .collect()
}

fn cry(ctx: &mut EffectContext<'_>, era: Era, radiant: bool) -> Vec<Effect> {
    let library: Vec<String> = zone_cards(&*ctx.state, ctx.controller, OffFieldZone::Library)
        .iter()
        .map(|card| card.id.clone())
        .collect();
    let key = if ctx.embiggened { "embiggenedDraw" } else { "draw" };
    let count = param(&*ctx, key);
    let cost = match era {
        Era::Printed => DRAWN_COST,
        Era::BalanceVi if ctx.embiggened => param(&*ctx, "embiggenedSetCost"),
        _ => param(&*ctx, "setCost"),
    };
    let radiates = radiant && era == Era::BalanceVi;
    vec![
        remember(json_as(json!({ "key": LIBRARY_KEY, "value": library }))),
        draw(json_as(json!({ "count": count }))),
        for_each_card(ForEachCardArgs {
            cards: Arc::new(|now: &mut EffectContext<'_>| {
                drawn_into_hand(now).into_iter().map(|card| card.id).collect()
            }),
            each: Arc::new(move |instance_id: &str| {
                set_cost_override(json_as(json!({
                    "target": { "of": "instance", "instanceId": instance_id },
                    "cost": cost,
                })))
            }),
        }),
        for_each_card(ForEachCardArgs {
            cards: Arc::new(move |now: &mut EffectContext<'_>| {
                if !radiates {
                    return Vec::new();
                }
                drawn_into_hand(now).into_iter().map(|card| card.id).collect()
            }),
            each: Arc::new(|instance_id: &str| set_radiant(json_as(json!({ "instanceId": instance_id })))),
        }),
    ]
}

fn face(era: Era, radiant: bool) -> Script {
    Script {
        cry: Some(hook(move |ctx| cry(ctx, era, radiant))),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(Era::BalanceVi, false),
        radiant: face(Era::BalanceVi, true),
    }
}

/// R767000: before Stinkyscape++ Balance Changes VI, the declared counts and `setCost` alone.
pub fn script_before_balance_vi() -> CardScripts {
    CardScripts {
        base: face(Era::Declared, false),
        radiant: face(Era::Declared, true),
    }
}

/// R767000: through v0.4.4b its drawn cards' (0) was printed; `KEPT_SCRIPTS`.
pub fn script_v0_4_4b() -> CardScripts {
    CardScripts {
        base: face(Era::Printed, false),
        radiant: face(Era::Printed, true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    const WAND: &str = "meditativeplus-003";
    const STOCKPILE: &str = "core-073";
    const SUPER_VIRUS: &str = "core-090-1";

    fn drawn_ids(events: &[GameEvent], player: PlayerId) -> Vec<String> {
        collect_events!(events, GameEvent::Drawn { player: p, instance_id, .. } if *p == player => instance_id.clone())
    }

    mod base {
        use super::*;

    #[test]
    fn draws_1_and_the_drawn_card_costs_1() {
        let mut s = scenario(json!({ "p1": { "hand": [WAND, VANILLA], "library": [FILLER, FILLER, FILLER] } }));
        s.play(WAND, json!({}));
        assert_eq!(drawn_ids(s.last_events(), P1).len(), 1);
        s.expect_in_zone(FILLER, "hand");
        let drawn = s.card(FILLER);
        assert_eq!(drawn.cost_override, Some(1));
        assert_eq!(effective_cost(s.state(), drawn, Default::default()), 1);
    }

    #[test]
    fn played_embiggened_at_4_draws_2_both_cost_0() {
        crate::register_all();
        // Mana to spare, so the (1) cards leave a turn something to do (R82).
        let mut s = scenario(json!({ "p1": { "hand": [WAND, VANILLA], "library": [FILLER, FILLER, FILLER], "mana": 10 } }));
        s.play(WAND, json!({ "embiggen": true }));
        s.expect_mana(P1, 6);
        assert_eq!(drawn_ids(s.last_events(), P1).len(), 2);
        for card in s.hand(P1) {
            if card.def_id == FILLER {
                assert_eq!(card.cost_override, Some(0));
                assert!(!card.radiant);
            }
        }
        assert_eq!(s.hand(P1).into_iter().filter(|card| card.def_id == FILLER).count(), 2);
    }

    #[test]
    fn r58_a_card_cast_on_draw_is_not_discounted_and_the_draw_repeats() {
        let mut s = scenario(json!({ "p1": { "hand": [WAND, VANILLA], "library": [SUPER_VIRUS, MENACE, FILLER] } }));
        s.play(WAND, json!({}));
        assert_eq!(drawn_ids(s.last_events(), P1).len(), 2);
        s.expect_in_zone(SUPER_VIRUS, "graveyard").expect_in_zone(MENACE, "hand");
        assert_eq!(s.card(SUPER_VIRUS).cost_override, None);
        assert_eq!(s.card(MENACE).cost_override, Some(1));
    }

    #[test]
    fn s2_4_a_card_burned_at_a_full_hand_is_not_discounted() {
        crate::register_all();
        let mut hand = vec![json!(WAND)];
        hand.extend((0..HAND_CAP - 1).map(|_| json!(VANILLA)));
        let mut s = scenario(json!({ "p1": { "hand": hand, "library": [FILLER, MENACE] } }));
        s.play(WAND, json!({ "embiggen": true }));
        s.expect_in_zone(FILLER, "hand");
        s.expect_in_zone(MENACE, "graveyard");
        assert_eq!(s.card(FILLER).cost_override, Some(0));
        assert_eq!(s.card(MENACE).cost_override, None);
    }

    #[test]
    fn a_card_already_in_your_hand_keeps_its_cost() {
        let mut s = scenario(json!({ "p1": { "hand": [WAND, STOCKPILE], "library": [FILLER, FILLER] } }));
        let held = s.card(STOCKPILE).clone();
        s.play(WAND, json!({}));
        s.expect_in_zone(&held, "hand");
        assert_eq!(s.card(&held).cost_override, None);
    }

    #[test]
    fn r386_both_counts_read_through_param() {
        let mut s = scenario(json!({ "p1": { "hand": [WAND, VANILLA], "library": [FILLER, FILLER, FILLER] } }));
        step_param(s.card_mut(WAND), "draw", 1);
        s.play(WAND, json!({}));
        assert_eq!(drawn_ids(s.last_events(), P1).len(), 2);

        let mut s = scenario(json!({ "p1": { "hand": [WAND, VANILLA], "library": [FILLER, FILLER, FILLER, FILLER], "mana": 10 } }));
        step_param(s.card_mut(WAND), "embiggenedDraw", 1);
        s.play(WAND, json!({ "embiggen": true }));
        assert_eq!(drawn_ids(s.last_events(), P1).len(), 3);
    }

    #[test]
    fn r1748003_set_cost_moves_with_a_buff_or_a_nerf() {
        let mut s = scenario(json!({ "p1": { "hand": [WAND, VANILLA], "library": [FILLER, FILLER, FILLER] } }));
        // A Nerf makes the drawn card cost (2) on the base face; a Buff (0), its floor.
        assert_eq!(crate::degrade_number(&mut s, WAND, "setCost"), 2);
        s.play(WAND, json!({}));
        assert_eq!(s.card(FILLER).cost_override, Some(2));

        let mut buffed = scenario(json!({ "p1": { "hand": [WAND, VANILLA], "library": [FILLER, FILLER, FILLER] } }));
        assert_eq!(crate::upgrade_number(&mut buffed, WAND, "setCost"), 0);
        assert!(!crate::can_upgrade_number(&buffed, WAND, "setCost"));
        buffed.play(WAND, json!({}));
        assert_eq!(buffed.card(FILLER).cost_override, Some(0));
    }

    #[test]
    fn r1748003_r767000_the_v0_4_4b_kept_script_keeps_its_printed_set_cost() {
        crate::under_kept(WAND, super::super::script_v0_4_4b(), || {
            let mut s = scenario(json!({ "p1": { "hand": [WAND, VANILLA], "library": [FILLER, FILLER, FILLER] } }));
            crate::degrade_number(&mut s, WAND, "setCost");
            s.play(WAND, json!({}));
            assert_eq!(s.card(FILLER).cost_override, Some(0), "the kept script prints (0)");
        });
    }
    }

    mod radiant {
        use super::*;

    #[test]
    fn radiant_draws_1_costing_1_and_makes_it_radiant() {
        let mut s = scenario(json!({ "p1": { "hand": [card_spec(WAND, true), VANILLA], "library": [FILLER, FILLER, FILLER] } }));
        s.play(WAND, json!({}));
        assert_eq!(drawn_ids(s.last_events(), P1).len(), 1);
        let drawn: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id == FILLER).collect();
        assert_eq!(drawn.len(), 1);
        assert!(drawn.iter().all(|card| card.cost_override == Some(1) && card.radiant));
        assert!(s.hand(P1).iter().all(|card| card.def_id == FILLER || !card.radiant), "only the drawn card");
    }

    #[test]
    fn radiant_embiggened_draws_2_costing_0_both_radiant() {
        let mut s = scenario(json!({
            "p1": {
                "hand": [card_spec(WAND, true), VANILLA],
                "library": [FILLER, FILLER, FILLER, FILLER, FILLER, FILLER],
            },
        }));
        s.play(WAND, json!({ "embiggen": true }));
        assert_eq!(drawn_ids(s.last_events(), P1).len(), 2);
        let drawn: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id == FILLER).collect();
        assert_eq!(drawn.len(), 2);
        assert!(drawn.iter().all(|card| card.cost_override == Some(0) && card.radiant));
    }

    #[test]
    fn r767000_kept_before_balance_vi_radiant_draws_4_at_set_cost_without_making_radiant() {
        // The params as they were: Radiant drew 2, Embiggened 4, at `setCost` 0 either way.
        let old = |def: &mut CardDef| {
            def.params = serde_json::from_value(json!([
                { "key": "draw", "base": 1, "radiant": 2, "better": "up", "step": 1, "min": 1 },
                { "key": "embiggenedDraw", "base": 2, "radiant": 4, "better": "up", "step": 1, "min": 1 },
                { "key": "setCost", "base": 1, "radiant": 0, "better": "down", "step": 1, "min": 0 },
            ]))
            .unwrap();
        };
        crate::under_kept_as(WAND, super::super::script_before_balance_vi(), old, || {
            let library = vec![FILLER; 6];
            let mut s = scenario(json!({ "p1": { "hand": [card_spec(WAND, true), VANILLA], "library": library } }));
            s.play(WAND, json!({ "embiggen": true }));
            let drawn: Vec<CardInstance> = s.hand(P1).into_iter().filter(|card| card.def_id == FILLER).collect();
            assert_eq!(drawn.len(), 4);
            for card in drawn {
                assert_eq!(card.cost_override, Some(0), "the kept script reads setCost Embiggened too");
                assert!(!card.radiant);
            }
        });
    }
    }
}
