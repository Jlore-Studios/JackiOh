//! What a ticket, a room or a series freezes of a player's decks, and the seat a match starts from (R259,
//! R642, R1834002): shapes the server stores, so a change to one changes a stored row.

use jackioh_engine::PlayerId;
use serde::{Deserialize, Serialize};

/// R1834002: a deck's playmat, backdrop and card back as frozen with it: each an id or absent.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DeckSlots {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub table: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub card_back: Option<String>,
}

/// One deck as a match or a series freezes it. `portrait` (R642) and `slots` (R1834002) are absent on rows
/// frozen before they existed or on a deck with none, and stay absent (`portrait` reads as `vanilla`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FrozenDeck {
    pub name: String,
    pub cards: Vec<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "crate::absent_or_null"
    )]
    #[cfg_attr(feature = "ts", ts(optional, type = "string | null"))]
    pub portrait: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub slots: Option<DeckSlots>,
}

/// R259: a Conquest player's trio, frozen at enqueue or room create/join.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FrozenTrio {
    pub name: String,
    pub decks: (FrozenDeck, FrozenDeck, FrozenDeck),
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct MatchSeat {
    pub profile_id: String,
    pub player: PlayerId,
    pub deck: Vec<String>,
    /// R642: the portrait dealt at match creation. Absent reads as `vanilla`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub portrait: Option<String>,
    /// R1834002: the slots of the deck this seat plays, frozen with it; absent for none and for an All Random
    /// seat, which wears the account's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deck_slots: Option<DeckSlots>,
}
