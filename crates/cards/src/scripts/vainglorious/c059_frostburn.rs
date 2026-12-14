//! SPEC §8.16 VG #59 Frostburn (R5865901). A Field Spell, Item and Crystal-Item; Spell Damage +1 (Radiant +2)
//! is a catalog keyword. Activate (once a turn, R384): a random card of the opponent's hand that costs less
//! than `FROSTBURN_CAP` now (R396's cost, not X) costs more by its step, (1) Improved by Spell Damage
//! (R5865308, its own included), and never past the cap, which does not move; with none, nothing (R129). The
//! faces differ only in their Spell Damage.

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-059";

const USES: i32 = 1;
/// The printed step, (1), before Spell Damage improves it.
const STEP: i32 = 1;
/// The printed cap, (4): no card is taxed past it.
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
            let taxable: Vec<CardInstance> = ctx.state.players[rival]
                .hand
                .iter()
                .filter(|card| !is_x_cost(ctx.state, card) && cost_now(ctx.state, card) < FROSTBURN_CAP)
                .cloned()
                .collect();
            let Some(card) = ctx.rng.pick(&taxable).cloned() else {
                return vec![];
            };
            let step = improved_by_spell_damage(ctx.state, ctx.controller, STEP);
            let amount = step.min(FROSTBURN_CAP - cost_now(ctx.state, &card));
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
    const DEAR: &str = "stand-in (4) 7/7 Armor 7";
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
            let mut s = lit(false, json!([AMPLIFIER, AMPLIFIER]), json!([CHEAP]));
            s.activate(ID, json!({}));
            assert_eq!(enemy_cost(&s, CHEAP), FROSTBURN_CAP);
        }

        #[test]
        fn r5865901_a_card_at_the_cap_is_never_picked() {
            let mut s = lit(false, json!([]), json!([DEAR, CHEAP]));
            s.activate(ID, json!({}));
            assert_eq!(enemy_cost(&s, DEAR), 4);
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
            assert_eq!(enemy_cost(&s, CHEAP), FROSTBURN_CAP, "1 + (1 + 2), at the cap");
        }
    }
}
