//! SPEC §8.16 VG #64 Void Battery (R5865660, R384, R1748001, R1859005, R5236000).
//! Activate once a turn (R384), spending a Durability (R5236000): Discover (§10.6) a damaging Spell
//! (R1748001, R1859005's pool) of the pool's sets (R380) costing at most its controller's mana; the pick goes
//! to the hand (Radiant: made Radiant).

use jackioh_engine::effects::{add_to_hand, discover_from_catalog};
use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-064";

const PICKED: &str = "picked";
const USES: i32 = 1;

fn face(radiant: bool) -> Script {
    let charge = ActivationDecl {
        id: "discover".to_string(),
        label: if radiant {
            "Discover a Radiant damaging Spell you can play"
        } else {
            "Discover a damaging Spell you can play"
        }
        .to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(move |ctx| {
            let mana = unspent_mana_of(&*ctx.state, ctx.controller);
            vec![discover_from_catalog(json_as(json!({
                "step": PICKED,
                "query": { "type": "Spell", "dealsDamage": true, "costRange": { "min": 0, "max": mana } },
                "prompt": if radiant {
                    "Discover a Radiant damaging Spell you can play"
                } else {
                    "Discover a damaging Spell you can play"
                },
                "radiant": radiant,
            })))]
        }),
    };
    Script {
        activations: vec![charge],
        resume: IndexMap::from([(
            PICKED,
            hook(move |ctx| {
                let Some(picked) = chosen_options(ctx).into_iter().next() else {
                    return vec![];
                };
                vec![add_to_hand(json_as(json!({ "defId": picked, "radiant": radiant })))]
            }),
        )]),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::*;

    fn battery(seed: &str, radiant: bool, mana: i32) -> Scenario {
        let mut s = scenario(json!({
            "seed": seed,
            "p1": {
                "hand": [FILLER],
                "backrow": [{ "def": super::ID, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
            },
            "p2": { "hand": [FILLER], "library": filler(6) },
        }));
        s.state_mut().players.p1.mana.current = mana;
        s
    }

    fn printed(id: &str) -> i32 {
        match card_def(id).cost {
            CardCost::Fixed(cost) | CardCost::Embiggen { base: cost, .. } => cost,
            // "X" is paid at a choice from 0 (R348).
            CardCost::X => 0,
        }
    }

    fn discover(s: &mut Scenario) -> String {
        s.activate(super::ID, json!({ "ability": "discover" }));
        let options = s.prompt_modes();
        assert!(!options.is_empty());
        for option in &options {
            let def = card_def(option);
            assert_eq!(def.type_, CardType::Spell, "{option}");
            assert_eq!(def.deals_damage, Some(true), "{option}");
            assert!(!def.token, "{option}");
        }
        s.answer(json!(options[0]));
        options[0].clone()
    }

    #[test]
    fn r5236000_three_uses_spend_its_durability() {
        for radiant in [false, true] {
            let mut s = battery("void-battery-durability", radiant, 10);
            for _ in 0..3 {
                discover(&mut s);
                s.end_turn().end_turn();
            }
            s.expect_in_zone(super::ID, "graveyard");
        }
    }

    mod base {
        use super::*;

        #[test]
        fn r5865660_discovers_a_damaging_spell_it_can_pay_for_into_the_hand() {
            for n in 0..8 {
                let mut s = battery(&format!("void-battery-{n}"), false, 2);
                let picked = discover(&mut s);
                assert!(printed(&picked) <= 2, "seed {n}: {picked}");
                let added = s.hand(P1).last().expect("the pick").clone();
                assert_eq!(added.def_id, picked);
                assert!(!added.radiant);
                assert_eq!(unspent_mana_of(s.state(), P1), 2, "the Activate costs nothing");
                s.expect_refused(|s| s.activate(super::super::ID, json!({ "ability": "discover" })));
            }
        }

        #[test]
        fn r5865660_with_no_mana_it_offers_only_zero_cost_damaging_spells() {
            for n in 0..4 {
                let mut s = battery(&format!("void-battery-zero-{n}"), false, 0);
                s.activate(super::super::ID, json!({ "ability": "discover" }));
                let options = s.prompt_modes();
                assert!(!options.is_empty(), "seed {n}: (0) damaging Spells exist, C+ #21 Whirlwind among them");
                for option in &options {
                    assert_eq!(printed(option), 0, "{option}");
                    assert_eq!(card_def(option).deals_damage, Some(true), "{option}");
                }
            }
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865660_the_pick_is_made_radiant() {
            let mut s = battery("void-battery-radiant", true, 5);
            let picked = discover(&mut s);
            assert!(printed(&picked) <= 5, "{picked}");
            let added = s.hand(P1).last().expect("the pick").clone();
            assert_eq!(added.def_id, picked);
            assert!(added.radiant);
        }
    }
}
