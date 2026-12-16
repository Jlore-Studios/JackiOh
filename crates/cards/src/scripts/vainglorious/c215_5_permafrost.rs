//! SPEC §8.16 VG #215.5 Permafrost (R7781002, R1848000, R1174000).
//! A hand trigger on its holder's `turnEnded` adds minus {step} to its `costMod` for good (as Float's
//! discount, R1563000); its play is S #2 Absolute Zero's `freeze` with `forever` on a chosen Unit, the one
//! permanent a Freeze reaches (R1174000, R7781001).

use jackioh_engine::prelude::*;

pub const ID: &str = "vainglorious-215-5";

fn thaws(ctx: &mut EffectContext<'_>, event: &GameEvent) -> Vec<Effect> {
    match event {
        GameEvent::TurnEnded { player, .. } if *player == ctx.controller => {
            vec![set_cost_mod(json_as(json!({
                "target": { "of": "self" },
                "amount": -param(&*ctx, "step"),
                "inHandOnly": true,
            })))]
        }
        _ => vec![],
    }
}

fn face() -> Script {
    Script {
        targets: vec![TargetDecl::target(1, 1, json!({ "side": "any", "of": ["unit"] }))],
        hand_triggers: vec![TriggerDef::new("permafrost-thaw", &[GameEventType::TurnEnded], thaws)],
        cry: Some(hook(|_ctx| {
            vec![freeze(json_as(json!({ "target": { "of": "chosen" }, "forever": true })))]
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    // One script: the Radiant face's (2) a turn is the declared `step`.
    let base = face();
    let radiant = base.clone();
    CardScripts { base, radiant }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::*;

    const BODY: &str = "stand-in (1) 3/3";

    fn held(radiant: bool) -> Scenario {
        scenario(json!({
            "p1": { "hand": [{ "def": ID, "radiant": radiant }, FILLER], "library": filler(6) },
            "p2": { "field": [BODY], "hand": [FILLER], "library": filler(6) },
        }))
    }

    fn price(s: &Scenario) -> i32 {
        let card = s.hand(P1).into_iter().find(|card| card.def_id == ID).expect("Permafrost in hand");
        cost_now(s.state(), &card)
    }

    #[test]
    fn r7781002_base_it_costs_1_less_at_each_of_its_holders_turn_ends() {
        let mut s = held(false);
        assert_eq!(price(&s), 10);
        s.end_turn();
        assert_eq!(price(&s), 9);
        s.end_turn();
        assert_eq!(price(&s), 9, "the opponent's turn end moves nothing");
        s.end_turn();
        assert_eq!(price(&s), 8);
    }

    #[test]
    fn r7781002_radiant_it_costs_2_less_a_turn() {
        let mut s = held(true);
        s.end_turn();
        assert_eq!(price(&s), 8);
    }

    #[test]
    fn r1848000_it_freezes_a_unit_forever() {
        let mut s = scenario(json!({
            "p1": { "hand": [{ "def": ID, "costMod": -10 }], "library": filler(4) },
            "p2": { "field": [BODY], "library": filler(4) },
        }));
        let body = s.unit(P2, 1).expect("p2's unit").id;
        s.play(ID, pick::targets(pick::id(&body)));
        assert_eq!(s.card(body.as_str()).frozen, Some(FROZEN_FOREVER));
    }
}
