//! SPEC §8.15 S++ T-heavy-water Heavy Water (R5681002, R5680002): bounce a permanent, (1) more up to (4).

use jackioh_engine::effects::{BoardScope, BounceArgs, TargetSpec, adjacent_permanents_to_aimed, bounce};
use jackioh_engine::prelude::*;

pub const ID: &str = "stinkyscapeplusplus-t-heavy-water";

const RAISE: i32 = 1;

const CAP: i32 = 4;

const FACE_UP: &str = "faceUp";

/// R5681000: neither Cloaked-set nor an armed Trap, revealed or not.
fn face_up(state: &GameState, card: &CardInstance) -> bool {
    let trap = matches!(card_type_of(state, card), CardType::Trap | CardType::FieldTrap);
    card.set_as.is_none() && (!trap || card.face_up == Some(true))
}

fn back(target: TargetSpec, cap: Option<i32>) -> Effect {
    bounce(BounceArgs {
        target,
        cost_mod: Some(RAISE),
        cost_mod_up_to: cap,
    })
}

fn face(radiant: bool) -> Script {
    Script {
        targets: vec![TargetDecl::target(
            1,
            1,
            json!({ "side": "any", "of": ["unit", "backrow"], "check": FACE_UP }),
        )],
        target_checks: IndexMap::from([(
            FACE_UP,
            target_check(|args| args.candidate.is_some_and(|card| face_up(args.state, card))),
        )]),
        cry: Some(hook(move |ctx| {
            let chosen = TargetSpec::Chosen { index: None };
            if !radiant {
                return vec![back(chosen, Some(CAP))];
            }
            let scope = BoardScope::default();
            let beside = adjacent_permanents_to_aimed(&*ctx, &chosen, &scope, TargetAim::Harm);
            let mut effects = vec![back(chosen, None)];
            for card in beside {
                if face_up(&*ctx.state, &card) {
                    effects.push(back(TargetSpec::Instance { instance_id: card.id }, None));
                }
            }
            effects
        })),
        ..Script::default()
    }
}

pub fn script() -> CardScripts {
    CardScripts {
        base: face(false),
        radiant: face(true),
    }
}
