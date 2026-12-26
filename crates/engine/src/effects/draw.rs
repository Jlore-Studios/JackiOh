//! Draw: the top card (cast-on-draw, fatigue, hand cap, R58's chain cap; §2.4) or a named one (#30, #94). The
//! engine's draw is `crate::draw::draw`.

use serde::{Deserialize, Serialize};

use crate::draw::{DrawOutcome, complete_draw, draw_blocked};
use crate::effects::targets::{PlayerSpec, player_of};
use crate::script::Effect;

/// `draw`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DrawArgs {
    pub count: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

pub fn draw(args: DrawArgs) -> Effect {
    Effect::new("draw", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        crate::draw::draw(ctx, player, args.count);
    })
}

/// `drawFromLibrary`'s argument.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct DrawFromLibraryArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub def_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// R1061: made Radiant once in hand; a burned or cast-on-draw card is not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radiant: Option<bool>,
    /// R3555002: once in hand it gets these keywords as R1878003's rider does, kept onto the field; a burned
    /// or cast-on-draw card gets none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keywords: Option<Vec<crate::wire::Keyword>>,
}

/// §6.3 Draw of a card a script NAMED: not `addToHand`'s copy but `crate::draw`'s pipeline (R55's counter,
/// `drawn`, the hand cap §2.4, R4, cast on draw R58). `defId` takes the first match from the top; none
/// fizzles; each card is its own draw (R135).
pub fn draw_from_library(args: DrawFromLibraryArgs) -> Effect {
    Effect::new("drawFromLibrary", move |ctx| {
        if args.instance_id.is_none() && args.def_id.is_none() {
            return;
        }

        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let at = ctx.sink.state.players[player]
            .library
            .iter()
            .position(|card| match &args.instance_id {
                None => args
                    .def_id
                    .as_deref()
                    .is_some_and(|id| crate::catalog::is_card(&card.def_id, id)),
                Some(instance_id) => &card.id == instance_id,
            });
        let Some(at) = at else {
            return;
        };
        // B5 E3, R457: a draw past this turn's limit does not happen.
        if draw_blocked(ctx, player) {
            return;
        }

        // Out of the pile first, so a cast-on-draw card resolves against a library without it.
        let card = ctx.sink.state.players[player].library.remove(at);
        let drawn_id = card.id.clone();
        let outcome = complete_draw(ctx, player, card, None);
        if outcome != DrawOutcome::Drawn {
            return;
        }
        if args.radiant == Some(true)
            && let Some(drawn) = crate::state::find_instance(ctx.state, &drawn_id).cloned()
        {
            crate::effects::radiant::make_radiant(ctx, &drawn);
        }
        // R3555002: as R1878003 gives them, with no event (R1438, R1878003). R5113000: an Immutable card
        // takes them too.
        if let Some(keywords) = args.keywords.clone()
            && let Some(live) = crate::state::find_instance_mut(ctx.state, &drawn_id)
        {
            live.granted_keywords.extend(keywords);
            // R6554000: a given Lucky or Unlucky cancels its opposite at once.
            crate::luck::settle(ctx.state, &drawn_id);
        }
    })
}
