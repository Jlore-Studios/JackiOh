//! The logic the server and its clients share (#2956, Part B), pure by CLAUDE.md rule 4: the server calls it
//! natively, the browser and Roblox through a body in `jackioh-wasm-core`. `README.md` is the contract (the
//! host contract among it); this file is the map.
//!
//! - [`series`], [`deck`], [`config`]: Conquest series rows and transitions (SPEC §9.5, R330–R337, #3098),
//!   what a ticket, room or series freezes of a player's decks, and their numbers.
//! - [`host`] (#3101): the match host's clocks, disconnect grace, rematch offers and relays as one state
//!   machine, `step(host, event, now) -> (host, outputs)`.
//! - [`loadout`] (SPEC §10.8, R1834003, #3102): what a seat wears when its match starts (R1834002) and when a
//!   card's cosmetics may be shown without leaking a decklist.
//! - [`battlegrounds_loadout`] (SPEC §18.10, #9962): the same for a Battlegrounds lobby's seats.
//! - [`ranked`] (#3105): Glicko-2 ratings, the visible ladder, seasons, one rated game as data, the
//!   leaderboard's sort key.
//! - [`bots`] (#3103): a ladder bot is a seat of that machine: its moves, pace, aim, emotes, habits, loadout
//!   (R1834005), the queue's and pool's decisions.
//! - [`cosmetics`] (data compiled in, SPEC §14.2) and [`economy`] (#3104): pack rolls, pity, token bars, the
//!   set-track curve and reward table (SPEC §14.3 to §14.7), each `decide(records, inputs, seed, now_ms) ->
//!   outcome`, grants and new records as data.
//! - [`face`] (#3106): what a card face prints; [`log`] (#3108): the game log's lines.
//! - Daily games (#3727, SPEC §9.13): `host::daily` is their clock, [`notify`] their "your move" emails and
//!   pushes.
//! - [`formats`] (R6368000, §9.9): which format picks pair and the format a pair plays.
//! - [`bot_api`] (SPEC §9.14, #7858): a bot token's scopes and the `/api/bot/v1` routes' answers;
//!   [`bot_conduct`] (#7860): its conduct standing; [`bot_arena`] (#7861): the qualifier and the Bot Arena.

pub mod battlegrounds_loadout;
pub mod bot_api;
pub mod bot_arena;
pub mod bot_conduct;
pub mod bot_people;
pub mod bot_play;
pub mod bots;
pub mod config;
pub mod cosmetics;
pub mod deck;
pub mod economy;
pub mod face;
pub mod formats;
pub mod host;
pub mod loadout;
pub mod log;
pub mod notify;
pub mod puzzle;
pub mod ranked;
pub mod series;

/// A field with three states (absent, `null`, a value) kept apart: `None` is absent, `Some(None)` is
/// `null`, `Some(Some(x))` is `x`. Used with
/// `#[serde(default, skip_serializing_if = "Option::is_none", with = "absent_or_null")]`.
pub mod absent_or_null {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer, T: Serialize>(
        value: &Option<Option<T>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match value {
            Some(inner) => inner.serialize(serializer),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
        deserializer: D,
    ) -> Result<Option<Option<T>>, D::Error> {
        Option::<T>::deserialize(deserializer).map(Some)
    }
}
