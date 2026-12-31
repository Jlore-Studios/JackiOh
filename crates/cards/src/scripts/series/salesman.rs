//! JJ #23 and #24, the Salesmen's one script (SPEC §8.20): a card of the hand exiled, then what it was sold for.
//! The card is declared with the play (R81); one that has left the hand by then is not sold, and pays nothing.
//! No mod tests: proven by c023_daylight_salesman.rs and c024_moonlight_salesman.rs.

use jackioh_engine::effects::exile;
use jackioh_engine::prelude::*;

pub fn sells(pays: impl Fn(&EffectContext<'_>) -> Effect + Send + Sync + 'static) -> Script {
    Script {
        targets: vec![TargetDecl::hand(1, 1, json!({ "of": ["hand"], "excludeSelf": true }))],
        cry: Some(hook(move |ctx| {
            let target = TargetSpec::Chosen { index: None };
            let sold = instance_of(ctx, &target);
            if !sold.is_some_and(|card| matches!(card.zone, Zone::Hand { .. })) {
                return Vec::new();
            }
            vec![exile(ExileArgs { target }), pays(&*ctx)]
        })),
        ..Script::default()
    }
}
