//! Player modifiers as a verb (§2.2's cleanup, §2.3, §6.3 Cost, §10.1, R30, R48, R65), so card files never
//! write player state (CLAUDE.md rule 5); `mana.rs` reads them in R65's order, `modifiers` assigns ids and
//! expires them at cleanup.
//!
//! `PlayerModifier` in `state.rs` is the one shape (its §2.2 expiry ladder included).

use serde::{Deserialize, Serialize};

use crate::config::HAND_CAP_MAX;
use crate::modifiers::add_modifier;
use crate::script::Effect;
use crate::state::{GameState, ModifierExpiry, ModifierKind};
use crate::wire::{Keyword, PlayerId, opponent_of};

use super::targets::{PlayerSpec, player_of};

/// `PlayerModifier` without the id, fields flattened beside `expiry`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct PlayerModifierSpec {
    pub expiry: ModifierExpiry,
    #[serde(flatten)]
    pub kind: ModifierKind,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct AddPlayerModifierArgs {
    /// Relative to the controller; default "self".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    #[serde(rename = "mod")]
    pub mod_: PlayerModifierSpec,
}

/// §6.3's cost and draw riders; the id is the engine's (replay-deterministic). Never fizzles.
pub fn add_player_modifier(args: AddPlayerModifierArgs) -> Effect {
    Effect::new("addPlayerModifier", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        add_modifier(ctx, player, args.mod_.expiry.clone(), args.mod_.kind.clone());
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SetHandCapArgs {
    /// Held to 0..=`HAND_CAP_MAX`.
    pub cap: i32,
    /// Default "self".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// ME-HANDCAP, R1143 (Meditative #79): for the game, latest wins (`query::hand_cap_of`); a larger hand keeps
/// its cards. Public (`SideView.handCap`): no event.
pub fn set_hand_cap(args: SetHandCapArgs) -> Effect {
    Effect::new("setHandCap", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        ctx.state.players[player].hand_cap = Some(args.cap.clamp(0, HAND_CAP_MAX));
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GainWoozyArgs {
    /// Default "self".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// 0 or less does nothing.
    pub amount: i32,
}

/// R5238011: raises the Woozy counter outside a play, as a played Woozy X does (R3548000).
pub fn gain_woozy(args: GainWoozyArgs) -> Effect {
    Effect::new("gainWoozy", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        crate::woozy::raise(&mut ctx.sink, player, args.amount);
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct MakeHeroImmuneArgs {
    /// Default "self".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    /// R5865305 (VG #82): through this many of the player's own next turns instead, the opponent's between
    /// included.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_turns: Option<i32>,
}

/// R757's Armor Up expiry: made on the player's turn, through the opponent's next; else at this turn's
/// cleanup.
pub(crate) fn armor_up_expiry(state: &GameState, player: PlayerId) -> ModifierExpiry {
    if state.active == player {
        ModifierExpiry::NextTurnOf {
            player: opponent_of(player),
            from_turn: state.turn,
        }
    } else {
        ModifierExpiry::ThisTurn { turn: state.turn }
    }
}

/// MD-C21 (Meditative #48): no damage to the hero (a cap of 0, §4.4 step 3), by default under R757's expiry.
pub fn make_hero_immune(args: MakeHeroImmuneArgs) -> Effect {
    Effect::new("makeHeroImmune", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let expiry = match args.own_turns {
            Some(turns) if turns > 0 => ModifierExpiry::ThroughOwnTurn {
                player,
                turns_started: ctx.state.players[player].turns_started + turns,
            },
            _ => armor_up_expiry(ctx.state, player),
        };
        add_modifier(ctx, player, expiry, ModifierKind::HeroImmune);
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct HealthPriceArgs {
    /// Health per mana of cost.
    pub multiple: i32,
    /// Echo gained (Radiant Bloodbloom's 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub echo: Option<i32>,
}

/// R1180004 (Meditative+ #6): the next face-up Spell from hand costs `multiple` times its cost in health
/// (`mana::health_price_rule`) plus `echo` Echo; the newest replaces older.
pub fn price_next_spell_in_health(args: HealthPriceArgs) -> Effect {
    Effect::new("priceNextSpellInHealth", move |ctx| {
        let player = ctx.controller;
        let older: Vec<String> = ctx.sink.state.players[player]
            .mods
            .iter()
            .filter(|modifier| matches!(modifier.kind, ModifierKind::HealthPrice { .. }))
            .map(|modifier| modifier.id.clone())
            .collect();
        for id in &older {
            crate::modifiers::remove_modifier(ctx, player, id);
        }
        add_modifier(
            ctx,
            player,
            ModifierExpiry::Used,
            ModifierKind::HealthPrice {
                multiple: args.multiple.max(0),
                echo: args.echo.filter(|echo| *echo > 0),
            },
        );
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct RandomTargetsNextSpellsArgs {
    /// How many Spells.
    pub count: i32,
    /// Default "self".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R4590001 (IA #130): the next `count` face-up Spells draw targets at random, a modifier each, spent at
/// §10.5 step 4; a countered play spends none (R90).
pub fn random_targets_next_spells(args: RandomTargetsNextSpellsArgs) -> Effect {
    Effect::new("randomTargetsNextSpells", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        for _ in 0..args.count.max(0) {
            add_modifier(
                ctx,
                player,
                ModifierExpiry::Used,
                ModifierKind::RandomTargetsNextSpell,
            );
        }
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GiveNextSpellKeywordArgs {
    /// Stinkyscape #13's is Poisonous.
    pub keyword: Keyword,
    /// Default "self".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R1848002 (Stinkyscape #13): the next face-up Spell this turn, casts included (R70), has `keyword` as it
/// resolves (spent at §10.5 step 4); the card's own is printed (R346).
pub fn give_next_spell_keyword(args: GiveNextSpellKeywordArgs) -> Effect {
    Effect::new("giveNextSpellKeyword", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let turn = ctx.sink.state.turn;
        add_modifier(
            ctx,
            player,
            ModifierExpiry::ThisTurn { turn },
            ModifierKind::KeywordNextSpell {
                keyword: args.keyword.clone(),
            },
        );
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct StarshipLaunchCostArgs {
    /// #144's is 0.
    pub cost: i32,
}

/// R1852006 (Stinkyscape #144): the next Activate launch costs N (`starship::launch_cost`, never below 0); an
/// awakening spends none.
pub fn starship_launch_costs(args: StarshipLaunchCostArgs) -> Effect {
    Effect::new("starshipLaunchCosts", move |ctx| {
        let player = ctx.controller;
        add_modifier(
            ctx,
            player,
            ModifierExpiry::Used,
            ModifierKind::StarshipLaunchCost {
                cost: args.cost.max(0),
            },
        );
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GiveUnitsKeywordArgs {
    /// War Doctrines'; #4.4's Charge.
    pub keyword: Keyword,
}

/// R1859007 (Stinkyscape #137.1–#137.4): lends `keyword` to all their Units for the game, arrivals too
/// (`layers::lent_by_player`); R4508000 below.
pub fn give_units_keyword(args: GiveUnitsKeywordArgs) -> Effect {
    Effect::new("giveUnitsKeyword", move |ctx| {
        let player = ctx.controller;
        // R4508000: a Spell's lend spares Immune to Spells.
        let from_spell = crate::restrictions::effect_is_from_spell(ctx).then_some(true);
        add_modifier(
            ctx,
            player,
            ModifierExpiry::Never,
            ModifierKind::UnitsHaveKeyword {
                keyword: args.keyword.clone(),
                from_spell,
            },
        );
    })
}

/// R1870004 (Stinkyscape #4.4): R1859007's modifier for their next turn only (`mana::modifier_is_live`);
/// R4508000 too.
pub fn give_units_keyword_next_turn(args: GiveUnitsKeywordArgs) -> Effect {
    Effect::new("giveUnitsKeywordNextTurn", move |ctx| {
        let player = ctx.controller;
        let turn = ctx.sink.state.turn;
        let from_spell = crate::restrictions::effect_is_from_spell(ctx).then_some(true);
        add_modifier(
            ctx,
            player,
            ModifierExpiry::NextTurnOf {
                player,
                from_turn: turn,
            },
            ModifierKind::UnitsHaveKeyword {
                keyword: args.keyword.clone(),
                from_spell,
            },
        );
    })
}

/// R5237008 (FvH #95 Radiant): for the game, lends the keyword to its player's cards on the field or
/// resolving, arrivals too (`layers::lent_to_cards`), not Vanilla, Dormant or buried; R4508000 too.
pub fn give_cards_keyword(args: GiveUnitsKeywordArgs) -> Effect {
    Effect::new("giveCardsKeyword", move |ctx| {
        let player = ctx.controller;
        let from_spell = crate::restrictions::effect_is_from_spell(ctx).then_some(true);
        add_modifier(
            ctx,
            player,
            ModifierExpiry::Never,
            ModifierKind::CardsHaveKeyword {
                keyword: args.keyword.clone(),
                from_spell,
            },
        );
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GiveUnitsStatsArgs {
    /// Default "self".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    pub attack: i32,
    pub health: i32,
    /// A Unit needs one; absent, every Unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<crate::wire::Tag>>,
    pub expiry: ModifierExpiry,
}

/// R5237007 (FvH #73): stats for each of the player's Units with one of `tags`, arrivals too
/// (`layers::stats_lent_by_player`), until `expiry`; R4508000: Spells spare Immune to Spells.
pub fn give_units_stats(args: GiveUnitsStatsArgs) -> Effect {
    Effect::new("giveUnitsStats", move |ctx| {
        if args.attack == 0 && args.health == 0 {
            return;
        }
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let from_spell = crate::restrictions::effect_is_from_spell(ctx).then_some(true);
        add_modifier(
            ctx,
            player,
            args.expiry.clone(),
            ModifierKind::UnitsStats {
                attack: args.attack,
                health: args.health,
                tags: args.tags.clone(),
                from_spell,
            },
        );
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GiveUnitsAttackArgs {
    /// Default "self".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
    pub amount: i32,
}

/// R4586006 (IA #33): more Attack (negative cuts) on the affected player's Units, arrivals too, with R757's
/// expiry for the caster: on their turn, through the affected side's next; else this turn.
pub fn give_units_attack(args: GiveUnitsAttackArgs) -> Effect {
    Effect::new("giveUnitsAttack", move |ctx| {
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        let turn = ctx.sink.state.turn;
        let expiry = if ctx.sink.state.active == ctx.controller {
            ModifierExpiry::NextTurnOf {
                player,
                from_turn: turn,
            }
        } else {
            ModifierExpiry::ThisTurn { turn }
        };
        add_modifier(
            ctx,
            player,
            expiry,
            ModifierKind::UnitsAttack {
                amount: args.amount,
                from_spell: None,
            },
        );
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct GiveNextCardLuckyArgs {
    /// 0 or less does nothing.
    pub amount: i32,
    /// Default "self".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R5865301 (VG #19 Minion's Foot): "Your next card has Lucky +N"; each use adds its own modifier, and the
/// next face-up play from hand takes their sum.
pub fn give_next_card_lucky(args: GiveNextCardLuckyArgs) -> Effect {
    Effect::new("giveNextCardLucky", move |ctx| {
        if args.amount <= 0 {
            return;
        }
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        add_modifier(
            ctx,
            player,
            ModifierExpiry::Used,
            ModifierKind::LuckyNextCard { amount: args.amount },
        );
    })
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct UnlowerableHeroArmorArgs {
    pub amount: i32,
    /// Default "self".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<PlayerSpec>,
}

/// R5865312 (VG #80.3 Mechanic Break mk1): "+N Armor, it cannot be lowered": R757's `heroArmor` for the game,
/// counted at §4.4 step 2 on every hit and never worn (R5183000 wears only the hero's own).
pub fn gain_unlowerable_hero_armor(args: UnlowerableHeroArmorArgs) -> Effect {
    Effect::new("gainUnlowerableHeroArmor", move |ctx| {
        if args.amount <= 0 {
            return;
        }
        let player = player_of(ctx, args.player.unwrap_or(PlayerSpec::SelfSide));
        add_modifier(
            ctx,
            player,
            ModifierExpiry::Never,
            ModifierKind::HeroArmor { amount: args.amount },
        );
    })
}

/// R5865312 (VG #80.5): for the rest of the game.
pub fn gain_infinite_luck() -> Effect {
    Effect::new("gainInfiniteLuck", move |ctx| {
        let player = ctx.controller;
        if crate::query::has_infinite_luck(ctx.state, player) {
            return;
        }
        add_modifier(ctx, player, ModifierExpiry::Never, ModifierKind::InfiniteLuck);
    })
}
