//! Jlore Jlards (§19): `GameState.jlards` holds all of it; without it a game hashes as before.

pub mod deal;
pub mod glory;
pub mod levels;
pub mod pool;
pub mod reward;
pub mod shop;
pub mod turn;
pub mod view;

use serde::{Deserialize, Serialize};

use crate::script::EngineSink;
use crate::state::{CardInstance, GameState};
use crate::wire::{PLAYER_IDS, PerPlayer, PlayerId};

/// Makes a game Jlore Jlards (`CreateGameOptions.jlards`, `ReplayInput.jlards`); its `decks` are empty, as the
/// mode deals them.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct JlardsSetup {
    /// `JLARDS_EDITION`: the pools and rules the shop was dealt under. Another edition is refused.
    pub edition: u32,
    /// §19.9: 1 to 4, and 4 when absent, as every game was before there were levels.
    #[serde(default = "whole_mode", skip_serializing_if = "is_whole_mode")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u8>", optional))]
    pub complexity: u8,
}

fn whole_mode() -> u8 {
    crate::config::JLARDS_COMPLEXITY_DEFAULT
}

/// Serde's `skip_serializing_if` passes a reference.
fn is_whole_mode(complexity: &u8) -> bool {
    *complexity == whole_mode()
}

impl JlardsSetup {
    /// This build's edition at `complexity`.
    pub fn at(complexity: u8) -> JlardsSetup {
        JlardsSetup {
            edition: crate::config::JLARDS_EDITION,
            complexity,
        }
    }
}

impl Default for JlardsSetup {
    fn default() -> JlardsSetup {
        JlardsSetup::at(whole_mode())
    }
}

/// All of it is public but where a player's own cards are, which the state's piles hold.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Jlards {
    pub edition: u32,
    /// `JlardsSetup.complexity`.
    #[serde(default = "whole_mode", skip_serializing_if = "is_whole_mode")]
    #[cfg_attr(feature = "ts", ts(as = "Option<u8>", optional))]
    pub complexity: u8,
    /// In the order they were dealt: Resource, Valor, draft (by price), Prophet. An empty pile stays.
    pub piles: Vec<Pile>,
    pub sides: PerPlayer<JlardsSide>,
}

/// One pile of the shop.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Pile {
    /// Its card's definition id, as no two piles sell the same card.
    pub id: String,
    pub kind: PileKind,
    pub def_id: String,
    /// The copies left to buy.
    pub left: i32,
    /// In mana, or in Prophet for a `Prophet` pile; a Radiant copy's is `shop::radiant_price_of` of it.
    pub price: i32,
    /// Locked: nobody buys from it until after this turn (`GameState.turn`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub locked_through: Option<i32>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum PileKind {
    Resource,
    Valor,
    Draft,
    Prophet,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct JlardsSide {
    pub valor: i32,
    pub prophet: i32,
    /// The Buys left this turn; between turns, those of the next one, as its hand is already drawn.
    pub buys: i32,
    /// How many of `JLARDS_GLORY_THRESHOLDS` this player's Valor has ever reached.
    pub glory: i32,
    /// How many of those rewards are paid.
    pub glory_paid: i32,
    pub bought: Vec<BoughtCard>,
    /// What the turn's next purchase with mana gets.
    pub next_buy: NextBuy,
    /// The rewards that cost (0) until this turn ends, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub free: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BoughtCard {
    pub def_id: String,
    pub radiant: bool,
    pub turn: i32,
}

/// What a card gave the next purchase; spent by it, and gone with the turn.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct NextBuy {
    pub discount: i32,
    pub to_hand: bool,
}

pub fn is_jlards(state: &GameState) -> bool {
    state.jlards.is_some()
}

/// §19.9: what this game's level plays with; everything outside the mode.
pub fn rules_in(state: &GameState) -> &'static levels::LevelRules {
    levels::rules_of(
        state
            .jlards
            .as_ref()
            .map_or_else(whole_mode, |jlards| jlards.complexity),
    )
}

pub fn side_of(state: &GameState, player: PlayerId) -> Option<&JlardsSide> {
    state.jlards.as_ref().map(|jlards| &jlards.sides[player])
}

pub(crate) fn side_mut(state: &mut GameState, player: PlayerId) -> Option<&mut JlardsSide> {
    state.jlards.as_mut().map(|jlards| &mut jlards.sides[player])
}

pub fn valor_of(state: &GameState, player: PlayerId) -> i32 {
    side_of(state, player).map_or(0, |side| side.valor)
}

pub fn prophet_of(state: &GameState, player: PlayerId) -> i32 {
    side_of(state, player).map_or(0, |side| side.prophet)
}

pub fn buys_of(state: &GameState, player: PlayerId) -> i32 {
    side_of(state, player).map_or(0, |side| side.buys)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManaPurchase<'a> {
    pub player: PlayerId,
    pub def_id: &'a str,
    pub radiant: bool,
    pub price: i32,
}

/// R10372000: `event` as a purchase with mana; `None` for any other, a Prophet pile's included.
pub fn mana_purchase<'a>(state: &GameState, event: &'a crate::wire::GameEvent) -> Option<ManaPurchase<'a>> {
    let crate::wire::GameEvent::Bought {
        player,
        pile,
        def_id,
        radiant,
        price,
        ..
    } = event
    else {
        return None;
    };
    let with_mana = shop::pile_by_id(state, pile).is_some_and(|pile| pile.kind != PileKind::Prophet);
    with_mana.then_some(ManaPurchase {
        player: *player,
        def_id,
        radiant: *radiant,
        price: *price,
    })
}

/// In the shop's order, those that still hold a copy.
pub fn draft_piles_of(state: &GameState) -> Vec<String> {
    let piles = state.jlards.iter().flat_map(|jlards| &jlards.piles);
    piles
        .filter(|pile| pile.kind == PileKind::Draft && pile.left > 0)
        .map(|pile| pile.id.clone())
        .collect()
}

/// Wherever each is but exile, a stolen Unit included.
pub fn owned_cards_of(state: &GameState, player: PlayerId) -> Vec<&CardInstance> {
    let own = &state.players[player];
    let piles = own.library.iter().chain(&own.hand).chain(&own.graveyard);
    let played = PLAYER_IDS.into_iter().flat_map(|side| {
        let side = &state.players[side];
        side.units
            .iter()
            .flatten()
            .flatten()
            .chain(side.backrow.iter().flatten())
            .chain(side.backrow_piles.iter().flatten().flatten())
            .chain(side.carried.iter().flatten().flatten())
            .chain(&side.resolving)
    });
    piles.chain(played.filter(|card| card.owner == player)).collect()
}

pub(crate) fn open(state: &mut GameState, setup: JlardsSetup) {
    let side = JlardsSide {
        buys: crate::config::JLARDS_BUYS_PER_TURN,
        ..JlardsSide::default()
    };
    state.jlards = Some(Jlards {
        edition: setup.edition,
        complexity: setup.complexity,
        piles: deal::deal_shop(state, setup.complexity),
        sides: PerPlayer::new(side.clone(), side),
    });
    for player in PLAYER_IDS {
        state.players[player].resource_mana = Some(0);
        state.players[player].mana.max = crate::mana::max_mana_for(&state.players[player]);
    }
}

pub(crate) fn report_buys(sink: &mut EngineSink<'_>, player: PlayerId) {
    let buys = buys_of(sink.state, player);
    sink.events
        .push(crate::wire::GameEvent::BuysChanged { player, buys });
}
