//! Win effects (§2.5, ME-WIN, R848–R850), vote out and flight (R1843000–R1843002; Meditative #8, #20,
//! Stinkyscape #18.1–#18.3, #148.1). Each records; `win_conditions::win_check` ends the game.

use serde::{Deserialize, Serialize};

use crate::effects::targets::{PlayerSpec, player_of};
use crate::script::{Effect, EffectContext};
use crate::state::{AltWinCondition, ModifierExpiry, ModifierKind};
use crate::win_conditions::{ClaimKey, record_win_card};
use crate::wire::{Ballot, FleeOpponent, PlayerId};

/// `winGame`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct WinGameArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R1870000 (Stinkyscape #4 Olivian Expanse): `true` under this `memory` key wins as the card is played or
/// cast (R70, §10.5 step 4); that instance only, gone with its memory (R215).
pub const WIN_ON_PLAY_KEY: &str = "winOnPlay";

/// R7053001: the card whose script `ctx` runs (R5696000, R127, R1850000).
fn winning_card(ctx: &EffectContext<'_>) -> Option<String> {
    crate::grants::granter_of(ctx)
        .map(|(card, _)| card)
        .or_else(|| ctx.def_id.clone())
        .or_else(|| {
            ctx.self_
                .as_ref()
                .map(|card| crate::subsystems::unit_text::text_def_of(card).0.to_string())
        })
}

/// R850: win at the closing state check (R59); a hero at 0 loses first.
pub fn win_game(args: WinGameArgs) -> Effect {
    Effect::new("winGame", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        claim_won_by_effect(ctx, player);
    })
}

/// R850, R7053001: `player` wins at the closing state check, the first such claim naming `ctx`'s card.
fn claim_won_by_effect(ctx: &mut EffectContext<'_>, player: PlayerId) {
    let fresh = ctx.sink.state.players[player].won_by_effect != Some(true);
    ctx.sink.state.players[player].won_by_effect = Some(true);
    if fresh {
        let card = winning_card(ctx);
        record_win_card(ctx.sink.state, ClaimKey::WonByEffect(player), card);
    }
}

/// `loseGame`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LoseGameArgs {
    /// Who loses; default the controller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R5865305 (VG #82 DC Glitch's ban): the player loses, their opponent winning as `winGame` makes them (R850),
/// naming the card (R7053001).
pub fn lose_game(args: LoseGameArgs) -> Effect {
    Effect::new("loseGame", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        claim_won_by_effect(ctx, crate::wire::opponent_of(player));
    })
}

/// `altWin`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AltWinArgs {
    pub condition: AltWinCondition,
    pub threshold: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R848: an alternative win for the game (R458); several stack.
pub fn alt_win(args: AltWinArgs) -> Effect {
    Effect::new("altWin", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let card = winning_card(ctx);
        let modifier = crate::modifiers::add_modifier(
            &mut ctx.sink,
            player,
            ModifierExpiry::Never,
            ModifierKind::AltWin {
                condition: args.condition,
                threshold: args.threshold,
            },
        );
        record_win_card(ctx.sink.state, ClaimKey::AltWin(modifier.id), card);
    })
}

/// `voteOut`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct VoteOutArgs {
    /// Whom to remove; default the controller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R1843000: vote the player out; each definition counts once a turn per player, and `VOTE_TALLY_SIZE` votes
/// remove them, a loss (R1843001).
pub fn vote_out(args: VoteOutArgs) -> Effect {
    Effect::new("voteOut", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let Some(card) = ctx.self_.as_ref() else {
            return;
        };
        let ballot = Ballot {
            instance_id: card.id.clone(),
            def_id: card.def_id.clone(),
        };
        crate::win_conditions::cast_vote(&mut ctx.sink, player, ballot);
    })
}

/// `flee`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct FleeArgs {
    /// Who flees; default the controller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// Default a draw (`fled`); Edge of the Universe's Radiant passes a choice (R1843003).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent: Option<FleeOpponent>,
}

/// R1843002: escape and win, the other drawing or losing (`opponent`), at the closing state check (R59,
/// R850).
pub fn flee(args: FleeArgs) -> Effect {
    Effect::new("flee", move |ctx| {
        if ctx.sink.state.result.is_some() {
            return;
        }
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let fresh = ctx.sink.state.players[player].fled.is_none();
        ctx.sink.state.players[player].fled = Some(args.opponent.unwrap_or(FleeOpponent::Draw));
        if fresh {
            let card = winning_card(ctx);
            record_win_card(ctx.sink.state, ClaimKey::Fled(player), card);
        }
    })
}
