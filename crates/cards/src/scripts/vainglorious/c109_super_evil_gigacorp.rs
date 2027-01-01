//! SPEC §8.16 VG #109 Super Evil GIGAcorp (R5865100, R7775004, R7775007, R7769005, R387, R129, R9455000).
//! In hand, each `resourceGained` of its holder's (R7769005) lowers its cost by 1 for good (R7775007).
//! Activate, once a turn: three `summon_random` draws from the Vainglorious Units (`query::vainglorious_units`,
//! R7775004), itself left out (R387), each into R64's leftmost free zone (R129: none fits, none is summoned);
//! the Radiant face's are Radiant.

use jackioh_engine::effects::{SetCostModArgs, set_cost_mod};
use jackioh_engine::market_auras::{RESOURCE_GAINED_ON, gained_other_resource};
use jackioh_engine::prelude::*;

use crate::query::vainglorious_units;

pub const ID: &str = "vainglorious-109";

const SUMMONS: i32 = 3;
const DISCOUNT: i32 = 1;

fn cheapens() -> TriggerDef {
    TriggerDef::new("gigacorp-cheapens", RESOURCE_GAINED_ON, |ctx, _event| {
        vec![set_cost_mod(SetCostModArgs {
            amount: -param_or(&*ctx, "discount", DISCOUNT),
            in_hand_only: Some(true),
            ..SetCostModArgs::default()
        })]
    })
    .with_when(|ctx, event| gained_other_resource(event, ctx.controller))
}

fn gigacorp(radiant: bool) -> Script {
    let label = if radiant {
        "Activate: Summon {units|random Radiant Vainglorious Unit|random Radiant Vainglorious Units}"
    } else {
        "Activate: Summon {units|random Vainglorious Unit|random Vainglorious Units}"
    };
    Script {
        activations: vec![ActivationDecl {
            id: "summon".to_string(),
            label: label.to_string(),
            uses: ActivationUses::Count(1),
            cost: None,
            targets: vec![],
            modes: vec![],
            can_activate: None,
            has: None,
            run: hook(move |ctx| {
                let query = CatalogQueryArgs {
                    exclude_def_id: Some(OneOrMany::One(ID.to_string())),
                    ..vainglorious_units()
                };
                (0..param_or(&*ctx, "units", SUMMONS))
                    .map(|_| {
                        summon_random(SummonRandomArgs {
                            query: Some(query.clone()),
                            radiant: radiant.then_some(true),
                            ..SummonRandomArgs::default()
                        })
                    })
                    .collect()
            }),
        }],
        hand_triggers: vec![cheapens()],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: gigacorp(false),
        radiant: gigacorp(true),
    }
}

#[cfg(test)]
mod tests {
    use super::ID;
    use crate::testing::*;

    /// VG #141: its Radiant face's Death gains its controller Credits, its base face's their opponent.
    const GOLD_TREANT: &str = "vainglorious-141";

    fn summons_three_vainglorious_units(radiant: bool) {
        for seed in 0..6 {
            let mut s = scenario(json!({
                "seed": format!("gigacorp-{seed}"),
                "p1": { "hand": [FILLER], "field": [card_spec(ID, radiant)], "library": crate::filler(3) },
                "p2": { "hand": [FILLER], "library": crate::filler(3) },
            }));
            let gigacorp = s.card(ID).id.clone();
            s.activate(ID, json!({}));
            let mut summoned: Vec<CardInstance> = (1..=jackioh_engine::config::UNIT_ZONES)
                .filter_map(|lane| s.unit(P1, lane))
                .filter(|unit| unit.id != gigacorp)
                .collect();
            summoned.dedup_by(|a, b| a.id == b.id);
            let giga = summoned.iter().any(|unit| has_keyword(&card_def(&unit.def_id).base.keywords, KeywordKind::Giga));
            let expected = if giga { 2 } else { 3 };
            assert_eq!(summoned.len(), expected, "seed {seed}: {:?}", def_ids(&summoned));
            for unit in &summoned {
                let def = card_def(&unit.def_id);
                assert_eq!(def.set, SetName::Vainglorious, "{}", unit.def_id);
                assert_eq!(def.type_, CardType::Unit, "{}", unit.def_id);
                assert!(!def.token, "{}", unit.def_id);
                assert_ne!(unit.def_id, ID);
                assert_eq!(unit.radiant, radiant, "{}", unit.def_id);
            }
            assert!(s.activations_of(ID).is_empty(), "seed {seed}: once a turn");
        }
    }

    fn cheapens_in_hand(radiant: bool) {
        let mut s = scenario(json!({
            "p1": {
                "hand": [card_spec(ID, radiant), HIT_JOB, HIT_JOB, FILLER],
                "field": [{ "def": GOLD_TREANT, "radiant": true }, GOLD_TREANT],
                "library": crate::filler(3),
                "mana": 10,
            },
            "p2": { "hand": [FILLER], "library": crate::filler(3) },
        }));
        let cost = |s: &Scenario| effective_cost(s.state(), s.card(ID), Default::default());
        assert_eq!(cost(&s), 8);
        let mine = s.unit_at(P1, 1).id;
        s.play(HIT_JOB, pick::targets(pick::id(&mine)));
        assert_eq!(market_credits_of(s.state(), P1), 40);
        assert_eq!(cost(&s), 7, "one gain, one less");
        let gift = s.unit_at(P1, 2).id;
        s.play(HIT_JOB, pick::targets(pick::id(&gift)));
        assert_eq!(market_credits_of(s.state(), P2), 40);
        assert_eq!(cost(&s), 7, "the opponent's gain lowers nothing");
    }

    #[test]
    fn r7775007_base_each_resource_you_gain_lowers_its_cost_by_1() {
        cheapens_in_hand(false);
    }

    #[test]
    fn r7775007_radiant_each_resource_you_gain_lowers_its_cost_by_1() {
        cheapens_in_hand(true);
    }

    #[test]
    fn r7775004_base_activate_summons_3_random_vainglorious_units() {
        summons_three_vainglorious_units(false);
    }

    #[test]
    fn r7775004_radiant_activate_summons_3_random_radiant_vainglorious_units() {
        summons_three_vainglorious_units(true);
    }

    #[test]
    fn r9455000_a_fused_gigacorp_in_hand_hears_credits_gained() {
        for fused in [false, true] {
            let mut s = scenario(json!({
                "p1": {
                    "hand": [ID, HIT_JOB, FILLER], "field": [{ "def": GOLD_TREANT, "radiant": true }],
                    "library": crate::filler(3), "mana": 10,
                },
                "p2": { "hand": [FILLER], "library": crate::filler(3) },
            }));
            let gigacorp = s.card(ID).id.clone();
            if fused {
                s.fuse_in(gigacorp.as_str(), MENACE);
            }
            let cost = |s: &Scenario| effective_cost(s.state(), s.card(gigacorp.as_str()), Default::default());
            assert_eq!(cost(&s), 8);
            let treant = s.unit_at(P1, 1).id;
            s.play(HIT_JOB, pick::targets(pick::id(&treant)));
            assert_eq!(cost(&s), 7, "fused: {fused}");
        }
    }
}
