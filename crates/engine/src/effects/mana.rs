//! Mana effects: temporary mana now, and a change to a player's next refresh (§2.3).
//!
//! The engine's own `crate::mana::gain_mana` is reached by its full path; `prelude.rs` resolves a
//! card's bare `gain_mana`/`refresh_mana` to these verbs.

use serde::{Deserialize, Serialize};

use crate::effects::targets::{PlayerSpec, player_of};
use crate::mana::{NEXT_REFRESH_MODIFIER_ID, mana_event, refresh_some_mana};
use crate::script::Effect;
use crate::wire::{GameEvent, opponent_of};

/// `gainMana`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GainManaArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// Temporary mana, which may take current above max (§2.3).
pub fn gain_mana(args: GainManaArgs) -> Effect {
    Effect::new("gainMana", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let side = &mut ctx.sink.state.players[player];
        crate::mana::gain_mana(side, args.amount);
        let event = mana_event(player, side);
        ctx.sink.events.push(event);
    })
}

/// `loseMaxMana`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct LoseMaxManaArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R3569008 (S+ #82 Endless Expedition): "For the rest of the game lose N mana": the player's persistent
/// modifier to max mana falls by `amount` (§2.3), so max mana is lower at every refresh from now on,
/// floored at 0 as §2.3's formula is. Current mana falls as far as max does, spent crystals going first
/// (an empty crystal is the one lost), never below 0. A loss that moves nothing announces nothing.
pub fn lose_max_mana(args: LoseMaxManaArgs) -> Effect {
    Effect::new("loseMaxMana", move |ctx| {
        if args.amount <= 0 {
            return;
        }
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let side = &mut ctx.sink.state.players[player];
        let (max_before, current_before) = (side.mana.max, side.mana.current);
        side.mana.perm_mod -= args.amount;
        side.mana.max = crate::mana::max_mana_for(side);
        let lost = (max_before - side.mana.max).max(0);
        let empty = (max_before - current_before).max(0);
        side.mana.current = (current_before - (lost - empty).max(0)).max(0);
        if side.mana.max != max_before || side.mana.current != current_before {
            let event = mana_event(player, side);
            ctx.sink.events.push(event);
        }
    })
}

/// `refreshMana`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RefreshManaArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// §6.3 Refresh, R364 (#78 /fullsend): give back up to `amount` spent mana, never past max; a refresh
/// that gives nothing announces nothing.
pub fn refresh_mana(args: RefreshManaArgs) -> Effect {
    Effect::new("refreshMana", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let side = &mut ctx.sink.state.players[player];
        let before = side.mana.current;
        refresh_some_mana(side, args.amount);
        if side.mana.current != before {
            let event = mana_event(player, side);
            ctx.sink.events.push(event);
        }
    })
}

/// `nextTurnMana`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct NextTurnManaArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// Hinder and Efficiency Dividend: change a player's next refresh, which floors at 0 (§2.3).
///
/// §6.3 Mana stores it as a modifier, so it is a badge (R169) under `NEXT_REFRESH_MODIFIER_ID` while
/// not 0, which `modifierChanged` names as it appears, changes or goes (here, or at the refresh that
/// spends it, `turn::start_turn`). A change of 0 (#24 with X of 1 or less) announces nothing.
pub fn next_turn_mana(args: NextTurnManaArgs) -> Effect {
    Effect::new("nextTurnMana", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let side = &mut ctx.sink.state.players[player];
        let before = side.mana.next_turn_mod;
        side.mana.next_turn_mod += args.amount;
        if side.mana.next_turn_mod == before {
            return;
        }
        let added = side.mana.next_turn_mod != 0;
        ctx.sink.events.push(GameEvent::ModifierChanged {
            player,
            modifier_id: NEXT_REFRESH_MODIFIER_ID.to_string(),
            added,
        });
    })
}

/// `changeMaxMana`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct ChangeMaxManaArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R3538006 (S+ #95 JC Backed): "lose N mana for the rest of the game" lowers max mana: `amount`
/// onto the seat's persistent modifier, max mana recomputed, and a loss comes off current mana too,
/// never below 0, as `move_mana_crystals` takes it. A change that moves nothing announces nothing.
pub fn change_max_mana(args: ChangeMaxManaArgs) -> Effect {
    Effect::new("changeMaxMana", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let side = &mut ctx.sink.state.players[player];
        let before = (side.mana.max, side.mana.current);
        side.mana.perm_mod += args.amount;
        side.mana.max = crate::mana::max_mana_for(side);
        let lost = (before.0 - side.mana.max).max(0);
        side.mana.current = (side.mana.current - lost).max(0);
        if (side.mana.max, side.mana.current) != before {
            let event = crate::mana::mana_event(player, side);
            ctx.sink.events.push(event);
        }
    })
}

/// `raiseManaCap`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RaiseManaCapArgs {
    pub amount: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R5237003 (FvH #18 Villa-D Moneybags): "Your mana cap rises by N for the rest of the game": the
/// player's `mana_cap_bonus` rises by `amount`, so every refresh from now on fills up to the higher cap
/// (§2.3, `mana::mana_cap_of`). Max mana is worked out again now: crystals the player had already earned
/// past the old cap (turns started beyond it) come in empty, current mana unchanged. Never above
/// `MANA_CEILING` (R5148000). A raise of 0 or less does nothing; one that moves no maximum announces
/// nothing.
pub fn raise_mana_cap(args: RaiseManaCapArgs) -> Effect {
    Effect::new("raiseManaCap", move |ctx| {
        if args.amount <= 0 {
            return;
        }
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let side = &mut ctx.sink.state.players[player];
        side.mana_cap_bonus = Some(side.mana_cap_bonus.unwrap_or(0) + args.amount);
        let before = side.mana.max;
        side.mana.max = crate::mana::max_mana_for(side);
        if side.mana.max != before {
            let event = mana_event(player, side);
            ctx.sink.events.push(event);
        }
    })
}

/// R1854003: "Steal your enemy's mana crystals" (Stinkyscape #7 The Greatest Heist's last reward),
/// by `mana::move_mana_crystals`, the thief's gain standing past the cap (R4331001). Each side whose
/// mana changed is announced; a steal from a player with no maximum mana announces nothing.
pub fn steal_mana_crystals() -> Effect {
    steal_mana_crystals_with(crate::mana::CrystalGain::PastTheCap)
}

/// R767000: the steal v0.6.9c and before ran (R1854003), the thief gaining only up to the cap, for The
/// Greatest Heist's kept script.
pub fn steal_mana_crystals_to_cap() -> Effect {
    steal_mana_crystals_with(crate::mana::CrystalGain::ToTheCap)
}

/// `stealSomeManaCrystals`'s arguments.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StealSomeManaCrystalsArgs {
    /// How many crystals to steal (IA #135 Mana Leech: 1, its Radiant face 2).
    pub count: i32,
}

/// R4590002 (IA #135 Mana Leech): "Steal N of your opponent's mana crystals", by
/// `mana::move_some_mana_crystals`, the thief's gain standing past the cap (R4331001). Each side
/// whose mana changed is announced; a steal that moves nothing announces nothing.
pub fn steal_some_mana_crystals(args: StealSomeManaCrystalsArgs) -> Effect {
    steal_some_with(args, true)
}

/// R5382002 (FvH #152 Plagiarized: Mana Leech, since issue #5382): `steal_some_mana_crystals`, the
/// stolen crystals arriving empty: the thief's max mana grows by them and their mana this turn does not.
pub fn steal_some_empty_mana_crystals(args: StealSomeManaCrystalsArgs) -> Effect {
    steal_some_with(args, false)
}

fn steal_some_with(args: StealSomeManaCrystalsArgs, filled: bool) -> Effect {
    Effect::new("stealSomeManaCrystals", move |ctx| {
        let thief = ctx.controller;
        let victim = opponent_of(thief);
        let (lost, gained) =
            crate::mana::move_some_mana_crystals_filled(ctx.sink.state, thief, victim, args.count, filled);
        if lost > 0 {
            let event = mana_event(victim, &ctx.sink.state.players[victim]);
            ctx.sink.events.push(event);
        }
        if gained > 0 {
            let event = mana_event(thief, &ctx.sink.state.players[thief]);
            ctx.sink.events.push(event);
        }
    })
}

fn steal_mana_crystals_with(gain: crate::mana::CrystalGain) -> Effect {
    Effect::new("stealManaCrystals", move |ctx| {
        let thief = ctx.controller;
        let victim = opponent_of(thief);
        let (lost, gained) = crate::mana::move_mana_crystals(ctx.sink.state, thief, victim, gain);
        if lost > 0 {
            let event = mana_event(victim, &ctx.sink.state.players[victim]);
            ctx.sink.events.push(event);
        }
        if gained > 0 {
            let event = mana_event(thief, &ctx.sink.state.players[thief]);
            ctx.sink.events.push(event);
        }
    })
}
