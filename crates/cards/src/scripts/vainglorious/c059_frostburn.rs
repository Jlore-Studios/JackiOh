//! SPEC §8.16 VG #59 Frostburn (R5865901, R767000). A Field Spell Crystal-Item, Spell Damage +1 (Radiant +2). Activate,
//! once a turn (R384): a random opponent's hand card costing less than its declared `costLimit` (R396; (5) since R10343000) costs (1) more,
//! Improved by Spell Damage (R5865308), never past the cap; with none, nothing (R129).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-059";

const USES: i32 = 1;
/// The printed step, (1), before Spell Damage improves it.
const STEP: i32 = 1;
/// The cap of a definition from before `costLimit` was declared: no card is taxed past it.
const FROSTBURN_CAP: i32 = 4;

fn face() -> Script {
    let chill = ActivationDecl {
        id: "chill".to_string(),
        label: "Tax a random enemy hand card".to_string(),
        uses: ActivationUses::Count(USES),
        cost: None,
        targets: Vec::new(),
        modes: Vec::new(),
        can_activate: None,
        has: None,
        run: hook(|ctx| {
            let rival = opponent_of(ctx.controller);
            let cap = param_or(&*ctx, "costLimit", FROSTBURN_CAP);
            let taxable: Vec<CardInstance> = zone_cards(ctx.state, rival, OffFieldZone::Hand)
                .into_iter()
                .filter(|card| !is_x_cost(ctx.state, card) && cost_now(ctx.state, card) < cap)
                .collect();
            let Some(card) = ctx.rng.pick(&taxable).cloned() else {
                return vec![];
            };
            let step = improved_by_spell_damage(ctx.state, ctx.controller, param_or(&*ctx, "surcharge", STEP));
            let amount = step.min(cap - cost_now(ctx.state, &card));
            vec![set_cost_mod(json_as(json!({
                "target": { "of": "instance", "instanceId": card.id },
                "amount": amount,
                "inHandOnly": true,
            })))]
        }),
    };
    Script {
        activations: vec![chill],
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    let base = face();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const CHEAP: &str = "stand-in (1) Spell";
    const DEAR: &str = "stand-in (5) 8/8";
    const CAP: i32 = 5;
    const AMPLIFIER: &str = "stand-in (0) 0/1 Spell Damage 1, Temporary";

    fn lit(radiant: bool, field: Value, enemy_hand: Value) -> Scenario {
        scenario(json!({
            "p1": {
                "hand": [CHEAP],
                "field": field,
                "backrow": [{ "def": ID, "radiant": radiant, "faceUp": true }],
                "library": filler(6),
            },
            "p2": { "hand": enemy_hand, "library": filler(6) },
        }))
    }

    fn enemy_cost(s: &Scenario, def: &str) -> i32 {
        let card = s.hand(P2).into_iter().find(|card| card.def_id == def).expect("in hand");
        cost_now(s.state(), &card)
    }

    mod base {
        use super::*;

        #[test]
        fn r5865901_a_cheap_enemy_card_costs_its_step_improved_by_spell_damage() {
            let mut s = lit(false, json!([]), json!([CHEAP]));
            s.activate(ID, json!({}));
            assert_eq!(enemy_cost(&s, CHEAP), 1 + STEP + 1, "(1) more, plus its own Spell Damage +1");
        }

        #[test]
        fn r5865901_the_cap_does_not_move() {
            let mut s = lit(false, json!([AMPLIFIER, AMPLIFIER, AMPLIFIER]), json!([CHEAP]));
            s.activate(ID, json!({}));
            assert_eq!(enemy_cost(&s, CHEAP), CAP, "1 + (1 + 1 + 3), at the cap");
        }

        #[test]
        fn r5865901_a_card_at_the_cap_is_never_picked() {
            let mut s = lit(false, json!([]), json!([DEAR, CHEAP]));
            s.activate(ID, json!({}));
            assert_eq!(enemy_cost(&s, DEAR), CAP);
            assert_eq!(enemy_cost(&s, CHEAP), 3);
        }

        #[test]
        fn r384_it_activates_once_a_turn() {
            let mut s = lit(false, json!([]), json!([CHEAP]));
            s.activate(ID, json!({}));
            s.expect_refused(|s| s.activate(ID, json!({})));
        }
    }

    mod radiant {
        use super::*;

        #[test]
        fn r5865901_its_spell_damage_2_improves_the_step() {
            let mut s = lit(true, json!([]), json!([CHEAP]));
            s.activate(ID, json!({}));
            assert_eq!(enemy_cost(&s, CHEAP), 1 + STEP + 2, "(1) more, plus its own Spell Damage +2");
        }
    }
}
