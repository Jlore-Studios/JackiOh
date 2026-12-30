//! Jlore Jlards (§19, issue #10369): a duel whose decks are bought from one shared shop during the game, won at
//! `JLARDS_GOAL` Valor or as a duel is. `GameState.jlards` holds all of it; without it a game hashes as before.
//!
//! - `pool`: the cards a shop is dealt from, and the counts and prices of its piles.
//! - `deal`: the shop dealt from the seed, and the starting decks.
//! - `shop`: the one purchase check, and the purchase.
//! - `turn`: the hand played out and drawn anew at a turn's end, and the library that comes around.
//! - `glory`: Valor, Prophet and the win.
//! - `reward`: the Glory rewards, paid as a turn starts.
//! - `view`: what a seat sees, premoves included.

pub mod deal;
pub mod glory;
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
}

impl Default for JlardsSetup {
    fn default() -> JlardsSetup {
        JlardsSetup {
            edition: crate::config::JLARDS_EDITION,
        }
    }
}

/// `GameState.jlards`. All of it is public but where a player's own cards are, which the state's piles hold.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Jlards {
    pub edition: u32,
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

/// One player's side of the mode.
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
    /// Every purchase, in order.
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
    /// Mana off its price.
    pub discount: i32,
    /// It goes to the buyer's hand.
    pub to_hand: bool,
}

pub fn is_jlards(state: &GameState) -> bool {
    state.jlards.is_some()
}

/// `player`'s side of the mode; `None` in any other game.
pub fn side_of(state: &GameState, player: PlayerId) -> Option<&JlardsSide> {
    state.jlards.as_ref().map(|jlards| &jlards.sides[player])
}

pub(crate) fn side_mut(state: &mut GameState, player: PlayerId) -> Option<&mut JlardsSide> {
    state.jlards.as_mut().map(|jlards| &mut jlards.sides[player])
}

/// `player`'s Valor; 0 in any other game, as `prophet_of` and `buys_of`.
pub fn valor_of(state: &GameState, player: PlayerId) -> i32 {
    side_of(state, player).map_or(0, |side| side.valor)
}

pub fn prophet_of(state: &GameState, player: PlayerId) -> i32 {
    side_of(state, player).map_or(0, |side| side.prophet)
}

pub fn buys_of(state: &GameState, player: PlayerId) -> i32 {
    side_of(state, player).map_or(0, |side| side.buys)
}

/// Every card of `player`'s deck, wherever it is but exile: library, hand, graveyard, both fields (a stolen Unit
/// is still its owner's) and what is resolving.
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
            .chain(side.carried.iter().flatten().flatten())
            .chain(&side.resolving)
    });
    piles.chain(played.filter(|card| card.owner == player)).collect()
}

/// Sets the state of a new game of the mode: the shop and both sides, before anything is drawn.
pub(crate) fn open(state: &mut GameState, setup: JlardsSetup) {
    let side = JlardsSide {
        buys: crate::config::JLARDS_BUYS_PER_TURN,
        ..JlardsSide::default()
    };
    state.jlards = Some(Jlards {
        edition: setup.edition,
        piles: deal::deal_shop(state),
        sides: PerPlayer::new(side.clone(), side),
    });
    for player in PLAYER_IDS {
        state.players[player].resource_mana = Some(0);
        state.players[player].mana.max = crate::mana::max_mana_for(&state.players[player]);
    }
}

/// Emits `buysChanged` for `player`.
pub(crate) fn report_buys(sink: &mut EngineSink<'_>, player: PlayerId) {
    let buys = buys_of(sink.state, player);
    sink.events
        .push(crate::wire::GameEvent::BuysChanged { player, buys });
}
