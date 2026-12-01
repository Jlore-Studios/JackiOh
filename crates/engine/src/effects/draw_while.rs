//! "Draw until …" (Classic #46, SPEC §8.6 row 46): draw while the condition holds, stopping at the first draw
//! adding no card to the hand (fatigue, a burn, a cast on draw (R58), a draw limit (§2.4)) or a cast that
//! asks (R113). The hand cap (`hand_cap_of`, R1143) bounds it.

use std::sync::Arc;

use crate::draw::DrawOutcome;
use crate::effects::targets::{PlayerSpec, player_of};
use crate::script::{Effect, EffectContext};

/// `drawWhile`'s condition, asked before each draw.
pub type DrawWhileMore = Arc<dyn Fn(&mut EffectContext<'_>) -> bool + Send + Sync>;

/// `drawWhile`'s argument.
#[derive(Clone)]
pub struct DrawWhileArgs {
    pub more: DrawWhileMore,
    pub player: Option<PlayerSpec>,
}

pub fn draw_while(args: DrawWhileArgs) -> Effect {
    Effect::new("drawWhile", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        // A prompt's id names it alone.
        let asked = ctx.sink.state.pending.as_ref().map(|pending| pending.id.clone());
        let cap = crate::query::hand_cap_of(ctx.sink.state, player);
        for _draws in 0..=cap {
            if ctx.sink.state.result.is_some() || !(args.more)(ctx) {
                return;
            }
            let held = ctx.sink.state.players[player].hand.len();
            let outcomes = crate::draw::draw(ctx, player, 1);
            let now = ctx.sink.state.pending.as_ref().map(|pending| pending.id.clone());
            if now != asked {
                return;
            }
            let added = matches!(
                outcomes.first(),
                Some(DrawOutcome::Drawn) | Some(DrawOutcome::Token)
            );
            if !added || ctx.sink.state.players[player].hand.len() <= held {
                return;
            }
        }
    })
}
