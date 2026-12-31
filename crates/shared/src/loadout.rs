//! Which cosmetics of a seat's deck a receiver may be told, and when (SPEC §10.8, §14.2; R1834003,
//! R3013002), and what a seat wears to begin with (R1834002).
//!
//! R1834002: when a match starts, each seat's loadout is frozen on its row ([`Loadout`], by
//! [`freeze_loadout`] and [`SeatPicks::freeze`]). R1834003: a card's own picks travel only once a card dealt
//! from that seat's deck, still showing as dealt, is in the receiver's view ([`shown_defs`]), and once per
//! receiver ([`cards_due`]): no decklist can be read from the frames (§10.8). R3013002: a card's proficiency
//! stamp (§14.14) is frozen ([`freeze_stamps`], [`worn_stamps`]) and travels the same way.
//!
//! Cosmetic only: nothing here enters `PlayerView`, an action, the log, a replay hash or a game record, and
//! the engine never reads it (CLAUDE.md rule 7). The server calls these functions natively; a client
//! reaches them through [`LoadoutCall`] and [`LoadoutAnswer`], the one JSON in and out of
//! [`apply`] (README.md, the host contract). The caller owns the `sent` set: it
//! is an argument and part of the answer. Nothing here draws.

use std::collections::{BTreeMap, BTreeSet};

use jackioh_engine::rng::Rng;
use jackioh_engine::wire::emotes::{PortraitId, portrait_or_default};
use jackioh_engine::{BackrowView, EMOTE_HAND_SIZE, GameState, PLAYER_IDS, PlayerId, PlayerView, SideView};
use serde::{Deserialize, Serialize};

use crate::cosmetics::{
    Cosmetic, CosmeticKind, LevelLookups, OwnedCosmetics, default_of, is_still_full_art, level_of_pick_in,
    offered, owned_emote_hand, owns, owns_portrait, portrait_of, registry, worn_level,
};
use crate::deck::DeckSlots;

/// The settings group the client keeps the account's picks in (R633, R1295000).
pub const COSMETICS_GROUP: &str = "cosmetics";
/// The settings group of the card display, and its Full-art cards switch (R1313000).
pub const CARDS_GROUP: &str = "cards";
pub const FULL_ART_SETTING: &str = "fullArt";
/// R10041001: the settings group of the hand of emotes the account brings: an `EmoteId` under each of
/// [`EMOTE_HAND_KEYS`], or none of them, which deals it one.
pub const EMOTES_GROUP: &str = "emotes";
/// R10041001: a voice line's slots, then an emoji's. The slot is the picker's; a hand is judged as a set.
pub const EMOTE_HAND_KEYS: [&str; EMOTE_HAND_SIZE] = [
    "voice1", "voice2", "voice3", "emoji1", "emoji2", "emoji3", "emoji4", "emoji5",
];
/// R2725000: a card pick's key for the augments it layers on its version.
pub const AUGMENTS_KEY: &str = "augments";

/// The kinds a deck carries a pick of (R1297000).
pub const DECK_SLOT_KINDS: [CosmeticKind; 3] =
    [CosmeticKind::Table, CosmeticKind::Field, CosmeticKind::CardBack];
pub const CARD_SLOT_KINDS: [CosmeticKind; 3] =
    [CosmeticKind::Foil, CosmeticKind::Finish, CosmeticKind::Border];
/// R10043000: the kinds an account may mark several favorites of, one of them drawn for each game.
pub const FAVORITE_KINDS: [CosmeticKind; 4] = [
    CosmeticKind::Portrait,
    CosmeticKind::Table,
    CosmeticKind::Field,
    CosmeticKind::CardBack,
];
/// R3335000: the kinds that dress the Starships a seat launches, picked on the account alone.
pub const STARSHIP_SLOT_KINDS: [CosmeticKind; 4] = CosmeticKind::STARSHIP;

/// R10040000: every kind the `cosmetics` settings group may hold a pick of. The portrait is the account's
/// favorite hero, absent while it has none, so it is no kind with a default to fall back on
/// (`CosmeticKind::PICKED`).
pub fn account_pick_kinds() -> impl Iterator<Item = CosmeticKind> {
    CARD_SLOT_KINDS
        .into_iter()
        .chain(DECK_SLOT_KINDS)
        .chain(STARSHIP_SLOT_KINDS)
        .chain([CosmeticKind::Portrait])
}
/// R10039003: the kinds that dress the account beside its name, picked on its profile (R10039001) and never
/// frozen with a match. A ladder bot's are drawn among its account picks.
pub const FACE_SLOT_KINDS: [CosmeticKind; 2] = [CosmeticKind::ProfilePicture, CosmeticKind::ProfileFrame];

/// The key a kind's pick has in the `cosmetics` settings group: its camel-case name. A version is picked as
/// a card's `fullArt` and an augment in its `augments` (R2725000); an emote is picked in the `emotes` group,
/// under [`EMOTE_HAND_KEYS`] (R10041000).
pub fn setting_key(kind: CosmeticKind) -> &'static str {
    match kind {
        CosmeticKind::Foil => "foil",
        CosmeticKind::Finish => "finish",
        CosmeticKind::Border => "border",
        CosmeticKind::Table => "table",
        CosmeticKind::Field => "field",
        CosmeticKind::CardBack => "cardBack",
        CosmeticKind::FullArt => "fullArt",
        CosmeticKind::Portrait => "portrait",
        CosmeticKind::Emote => "emote",
        CosmeticKind::Version => FULL_ART_SETTING,
        CosmeticKind::Augment => AUGMENTS_KEY,
        CosmeticKind::StarshipHull => "starshipHull",
        CosmeticKind::StarshipLivery => "starshipLivery",
        CosmeticKind::StarshipTrail => "starshipTrail",
        CosmeticKind::StarshipPieceSkin => "starshipPieceSkin",
        CosmeticKind::ProfilePicture => "profilePicture",
        CosmeticKind::ProfileFrame => "profileFrame",
    }
}

/// R2655000: a card's own full-art pick, re-exported so `loadout::FullArtPick` still names it.
pub use crate::cosmetics::FullArtPick;

/// R1834000: one row of `public.card_cosmetic_picks` (migration 0061): what one card of the account
/// wears of its own: a foil, a finish, a border, its full-art pick ([`FullArtPick`], R2655000) and the
/// augments layered on it (migration 0079, R2725000). A kind with no pick is absent and wears its default
/// (R1953001; the Full-art cards setting, for `full_art`). An id is kept as written, an unknown one too, and
/// judged only where it is worn ([`freeze_loadout`], R1834002).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CardPicks {
    pub card_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub foil: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub finish: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub border: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub full_art: Option<FullArtPick>,
    /// R2725000: the augments the card layers on its version, by id, as written: none is no pick.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub augments: Vec<String>,
}

impl CardPicks {
    pub fn get(&self, kind: CosmeticKind) -> Option<&str> {
        match kind {
            CosmeticKind::Foil => self.foil.as_deref(),
            CosmeticKind::Finish => self.finish.as_deref(),
            CosmeticKind::Border => self.border.as_deref(),
            _ => None,
        }
    }

    pub fn set(&mut self, kind: CosmeticKind, id: Option<String>) {
        match kind {
            CosmeticKind::Foil => self.foil = id,
            CosmeticKind::Finish => self.finish = id,
            CosmeticKind::Border => self.border = id,
            _ => {}
        }
    }

    pub fn is_empty(&self) -> bool {
        self.foil.is_none()
            && self.finish.is_none()
            && self.border.is_none()
            && self.full_art.is_none()
            && self.augments.is_empty()
    }
}

/// R3013002: the proficiency stamp a card of its deck wears (§14.14), unlocked by its level (R3013001).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CardStamp {
    pub card_id: String,
    /// The stamp's level, 1 to 5. An existing stored shape: its width is not changed (README.md,
    /// host contract).
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub stamp: i64,
}

/// R1834002: what a seat wears on its side and on every card with no pick of its own, each a registry id of
/// its kind: the `loadouts` frame's half for one seat. Its foil, finish and border are their kinds' defaults
/// (R1953001). R3335000: and what dresses its Starships; a loadout frozen before #3335 reads each default.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SeatLoadout {
    pub table: String,
    pub field: String,
    pub card_back: String,
    pub foil: String,
    pub finish: String,
    pub border: String,
    #[serde(default = "default_starship_hull")]
    pub starship_hull: String,
    #[serde(default = "default_starship_livery")]
    pub starship_livery: String,
    #[serde(default = "default_starship_trail")]
    pub starship_trail: String,
    #[serde(default = "default_starship_piece_skin")]
    pub starship_piece_skin: String,
}

// R3335000: what a seat frozen before #3335 wears on its Starships.
fn default_starship_hull() -> String {
    default_of(registry(), CosmeticKind::StarshipHull).to_string()
}
fn default_starship_livery() -> String {
    default_of(registry(), CosmeticKind::StarshipLivery).to_string()
}
fn default_starship_trail() -> String {
    default_of(registry(), CosmeticKind::StarshipTrail).to_string()
}
fn default_starship_piece_skin() -> String {
    default_of(registry(), CosmeticKind::StarshipPieceSkin).to_string()
}

impl SeatLoadout {
    /// The deck slots as a deck would carry them: what a rematch replays (R672).
    pub fn deck_slots(&self) -> DeckSlots {
        DeckSlots {
            table: Some(self.table.clone()),
            field: Some(self.field.clone()),
            card_back: Some(self.card_back.clone()),
        }
    }

    pub fn defaults_of(registry: &[Cosmetic]) -> SeatLoadout {
        SeatLoadout {
            table: default_of(registry, CosmeticKind::Table).to_string(),
            field: default_of(registry, CosmeticKind::Field).to_string(),
            card_back: default_of(registry, CosmeticKind::CardBack).to_string(),
            foil: default_of(registry, CosmeticKind::Foil).to_string(),
            finish: default_of(registry, CosmeticKind::Finish).to_string(),
            border: default_of(registry, CosmeticKind::Border).to_string(),
            starship_hull: default_of(registry, CosmeticKind::StarshipHull).to_string(),
            starship_livery: default_of(registry, CosmeticKind::StarshipLivery).to_string(),
            starship_trail: default_of(registry, CosmeticKind::StarshipTrail).to_string(),
            starship_piece_skin: default_of(registry, CosmeticKind::StarshipPieceSkin).to_string(),
        }
    }

    pub fn get(&self, kind: CosmeticKind) -> &str {
        match kind {
            CosmeticKind::Table => &self.table,
            CosmeticKind::Field => &self.field,
            CosmeticKind::CardBack => &self.card_back,
            CosmeticKind::Foil => &self.foil,
            CosmeticKind::Finish => &self.finish,
            CosmeticKind::Border => &self.border,
            CosmeticKind::StarshipHull => &self.starship_hull,
            CosmeticKind::StarshipLivery => &self.starship_livery,
            CosmeticKind::StarshipTrail => &self.starship_trail,
            CosmeticKind::StarshipPieceSkin => &self.starship_piece_skin,
            CosmeticKind::FullArt
            | CosmeticKind::Portrait
            | CosmeticKind::Version
            | CosmeticKind::Augment
            | CosmeticKind::ProfilePicture
            | CosmeticKind::ProfileFrame
            | CosmeticKind::Emote => "",
        }
    }

    fn set(&mut self, kind: CosmeticKind, id: String) {
        match kind {
            CosmeticKind::Table => self.table = id,
            CosmeticKind::Field => self.field = id,
            CosmeticKind::CardBack => self.card_back = id,
            CosmeticKind::Foil => self.foil = id,
            CosmeticKind::Finish => self.finish = id,
            CosmeticKind::Border => self.border = id,
            CosmeticKind::StarshipHull => self.starship_hull = id,
            CosmeticKind::StarshipLivery => self.starship_livery = id,
            CosmeticKind::StarshipTrail => self.starship_trail = id,
            CosmeticKind::StarshipPieceSkin => self.starship_piece_skin = id,
            CosmeticKind::FullArt
            | CosmeticKind::Portrait
            | CosmeticKind::Version
            | CosmeticKind::Augment
            | CosmeticKind::ProfilePicture
            | CosmeticKind::ProfileFrame
            | CosmeticKind::Emote => {}
        }
    }
}

/// R1834002: one seat's frozen loadout: its seat-level half, and the cards of its deck that wear something
/// of their own, by card id (a card left out wears the seat's picks and no full art). R3013002: and the
/// cards that wear a stamp; a loadout frozen before #3013, and a bot's, has none.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Loadout {
    pub seat: SeatLoadout,
    #[serde(default)]
    pub cards: Vec<CardPicks>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stamps: Vec<CardStamp>,
    /// R7859002: a bot token drives this seat, frozen with the loadout at the match's start; left out when
    /// not, so every loadout frozen before #7859, a person's and a ladder bot's, reads `false`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub automated: bool,
    /// R10041000: the hand of emotes the account picked, as `EmoteId`s in the pool's order, frozen as the match
    /// starts; none when it picked none, and the match deals one (R1341). Its own account alone is told it
    /// (R1342), so it is never on [`SeatLoadout`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emotes: Vec<String>,
}

impl Loadout {
    pub fn defaults() -> Loadout {
        Loadout {
            seat: SeatLoadout::defaults_of(registry()),
            cards: Vec::new(),
            stamps: Vec::new(),
            automated: false,
            emotes: Vec::new(),
        }
    }

    pub fn card(&self, card_id: &str) -> Option<&CardPicks> {
        self.cards.iter().find(|card| card.card_id == card_id)
    }

    pub fn stamp(&self, card_id: &str) -> Option<&CardStamp> {
        self.stamps.iter().find(|stamp| stamp.card_id == card_id)
    }
}

/// R1834003: one seat's cards, as the `cardLoadouts` frame and a replay page carry them. R3013002: with
/// their stamps, left out when none.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct SeatCards {
    pub seat: PlayerId,
    pub cards: Vec<CardPicks>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stamps: Vec<CardStamp>,
}

/// The account's own picks as its settings hold them (R633): one text per kind in the `cosmetics` group, by
/// its key ([`setting_key`]), and the Full-art cards switch, on unless it is off. A ladder bot keeps its own
/// the same way (R1834005).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AccountPicks {
    #[serde(default)]
    pub picks: BTreeMap<String, String>,
    pub full_art: bool,
    /// R10041001: the hand of emotes, as its slots hold it; judged where it is frozen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emotes: Vec<String>,
    /// R10043000: the ids marked as favorites, by kind ([`FAVORITE_KINDS`]' [`setting_key`]). A kind's list
    /// counts only while that kind's pick is on it; judged where one is drawn ([`SeatPicks::draw`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub favorites: BTreeMap<String, Vec<String>>,
}

impl Default for AccountPicks {
    fn default() -> AccountPicks {
        AccountPicks {
            picks: BTreeMap::new(),
            full_art: true,
            emotes: Vec::new(),
            favorites: BTreeMap::new(),
        }
    }
}

/// What a host reads of an account's settings for its picks, as a plain record: the `cosmetics` group's text
/// values by key ([`COSMETICS_GROUP`]) and the [`FULL_ART_SETTING`] switch of the [`CARDS_GROUP`] group.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AccountSettings {
    #[serde(default)]
    pub cosmetics: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub full_art: Option<bool>,
    /// R10041001: the [`EMOTES_GROUP`] group's text values by key.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub emotes: BTreeMap<String, String>,
    /// R10043000: the row's favorites, by kind. They sit beside the groups, not in one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub favorites: BTreeMap<String, Vec<String>>,
}

impl AccountPicks {
    /// What `settings` hold of the account's picks; the switch is on unless they turn it off.
    pub fn of_settings(settings: Option<&AccountSettings>) -> AccountPicks {
        let Some(settings) = settings else {
            return AccountPicks::default();
        };
        let mut picks = BTreeMap::new();
        for kind in account_pick_kinds() {
            if let Some(id) = settings.cosmetics.get(setting_key(kind)) {
                picks.insert(setting_key(kind).to_string(), id.clone());
            }
        }
        AccountPicks {
            picks,
            full_art: settings.full_art != Some(false),
            emotes: EMOTE_HAND_KEYS
                .iter()
                .filter_map(|key| settings.emotes.get(*key).cloned())
                .collect(),
            favorites: settings.favorites.clone(),
        }
    }

    pub fn get(&self, kind: CosmeticKind) -> Option<&str> {
        self.picks.get(setting_key(kind)).map(String::as_str)
    }
}

impl DeckSlots {
    pub fn get(&self, kind: CosmeticKind) -> Option<&str> {
        match kind {
            CosmeticKind::Table => self.table.as_deref(),
            CosmeticKind::Field => self.field.as_deref(),
            CosmeticKind::CardBack => self.card_back.as_deref(),
            _ => None,
        }
    }
}

/// R3013000: one row of an account's card proficiency (migration 0081, §14.14): plays from hand in games
/// that pay rewards, the level they reached, and the stamp the card wears (R3013001). An existing stored
/// shape: its widths are not changed (README.md, host contract).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CardProficiency {
    pub card_id: String,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub plays: i64,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub level: i64,
    #[cfg_attr(feature = "ts", ts(type = "number | null"))]
    pub stamp: Option<i64>,
}

/// R1834002: what one seat's loadout is frozen from, read as its match starts. A ladder bot's are its
/// wardrobe and the picks it drew (R1834005); it has no stamps (R1454, R3013002).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", default)]
pub struct SeatPicks {
    pub owned: OwnedCosmetics,
    pub account: AccountPicks,
    pub cards: Vec<CardPicks>,
    pub stamps: Vec<CardStamp>,
}

impl SeatPicks {
    /// R10043000: the picks this seat plays one game with: of each kind whose favorites hold the account's
    /// pick, one owned favorite, drawn from the match's `seed`. Each kind of each `seat` has a stream of its
    /// own and none is the game's, so no draw moves another or a replay hash. Drawn once, as the match
    /// starts: what it wears after that is what was frozen.
    #[must_use]
    pub fn draw(mut self, seed: &str, seat: &str) -> SeatPicks {
        for kind in FAVORITE_KINDS {
            let key = setting_key(kind);
            // An account that never picked wears the kind's default; with no hero picked it has no favorite one.
            let pick = match (self.account.get(kind), kind) {
                (Some(pick), _) => pick,
                (None, CosmeticKind::Portrait) => continue,
                (None, _) => default_of(registry(), kind),
            };
            let Some(marked) = self
                .account
                .favorites
                .get(key)
                .filter(|marked| marked.iter().any(|id| id == pick))
            else {
                continue;
            };
            // In the registry's order, so the order they were marked in changes nothing.
            let owned: Vec<&str> = registry()
                .iter()
                .filter(|cosmetic| cosmetic.kind == kind && marked.contains(&cosmetic.id))
                .filter(|cosmetic| owns(cosmetic, None, &self.owned))
                .map(|cosmetic| cosmetic.id.as_str())
                .collect();
            let mut rng = Rng::new(&format!("{seed}:favorite:{key}:{seat}"), 0);
            if let Some(drawn) = rng.pick(&owned) {
                self.account.picks.insert(key.to_string(), (*drawn).to_string());
            }
        }
        self
    }

    /// R10040000: the account's favorite hero, if it picked one and owns it.
    pub fn favorite(&self) -> Option<PortraitId> {
        let id = self.account.get(CosmeticKind::Portrait)?;
        portrait_of(id).filter(|portrait| owns_portrait(*portrait, &self.owned.account))
    }

    /// R10040000: the hero a seat wears. `seated` is what its match was made with: its deck's own pick, which
    /// the favorite never replaces, or in All Random (`dealt`) the seed's deal, which it does. With neither,
    /// `vanilla`.
    pub fn hero(&self, seated: Option<&str>, dealt: bool) -> PortraitId {
        match (seated, self.favorite()) {
            (None, Some(favorite)) => favorite,
            (Some(_), Some(favorite)) if dealt => favorite,
            _ => portrait_or_default(seated),
        }
    }

    pub fn freeze(&self, deck: Option<&DeckSlots>, deck_cards: &[String]) -> Loadout {
        Loadout {
            stamps: freeze_stamps(&self.stamps, deck_cards),
            // R10041000: a hand that is not one, or holds an emote the account does not own, is none.
            emotes: owned_emote_hand(&self.account.emotes, &self.owned.account)
                .unwrap_or_default()
                .into_iter()
                .map(|emote| emote.to_string())
                .collect(),
            ..freeze_loadout(
                registry(),
                &self.owned,
                &self.account,
                deck,
                &self.cards,
                deck_cards,
            )
        }
    }
}

/// The registry as [`freeze_loadout`] looks it up, for every card of a deck. Each map keeps the registry's first
/// match, as a scan does. Private to this module: a build costs over a hundred scans, so nothing that looks up
/// one card or one default may make one.
struct FreezeIndex<'r> {
    entries: BTreeMap<(CosmeticKind, &'r str), &'r Cosmetic>,
    by_id: BTreeMap<&'r str, &'r Cosmetic>,
    levels: BTreeMap<&'r str, &'r Cosmetic>,
    defaults: BTreeMap<CosmeticKind, &'r str>,
    full_arts: BTreeMap<&'r str, &'r Cosmetic>,
}

impl<'r> FreezeIndex<'r> {
    fn of(registry: &'r [Cosmetic]) -> Self {
        let mut index = FreezeIndex {
            entries: BTreeMap::new(),
            by_id: BTreeMap::new(),
            levels: BTreeMap::new(),
            defaults: BTreeMap::new(),
            full_arts: BTreeMap::new(),
        };
        for cosmetic in registry {
            let id = cosmetic.id.as_str();
            index.entries.entry((cosmetic.kind, id)).or_insert(cosmetic);
            index.by_id.entry(id).or_insert(cosmetic);
            if cosmetic.level.is_some() {
                index.levels.entry(id).or_insert(cosmetic);
            }
            if cosmetic.default {
                index.defaults.entry(cosmetic.kind).or_insert(id);
            }
            if let Some(card) = cosmetic.card.as_deref()
                && is_still_full_art(cosmetic)
            {
                index.full_arts.entry(card).or_insert(cosmetic);
            }
        }
        index
    }

    fn entry(&self, kind: CosmeticKind, id: &str) -> Option<&'r Cosmetic> {
        self.entries.get(&(kind, id)).copied()
    }

    /// What [`default_of`] answers for `kind`.
    fn default(&self, kind: CosmeticKind) -> &'r str {
        self.defaults.get(&kind).copied().unwrap_or("")
    }
}

impl<'r> LevelLookups<'r> for FreezeIndex<'r> {
    fn by_id(&self, id: &str) -> Option<&'r Cosmetic> {
        self.by_id.get(id).copied()
    }

    fn level(&self, id: &str) -> Option<&'r Cosmetic> {
        self.levels.get(id).copied()
    }

    fn full_art(&self, card: &str) -> Option<&'r Cosmetic> {
        self.full_arts.get(card).copied()
    }
}

/// R1834002: a seat's loadout as its match starts, from the account's ledger (`owned`), its settings'
/// picks (`account`), the deck's slots (`deck`, none for an All Random seat), its cards' own picks
/// (`card_picks`) and its deck's cards (`deck_cards`). Every id that leaves is one of `registry`, of its
/// slot's kind, owned where it is worn; anything else is the kind's default:
///
///  - a deck slot wears the deck's pick when there is one and it is owned (the deck's word is final);
///    with no pick, the account's if owned;
///  - a card slot wears its kind's default, never the account's foil, finish or border;
///  - R3335000: a Starship slot wears the account's pick if owned (no deck carries one);
///  - each card of the deck wears its own pick of a kind when owned on the card (R1655000, R1953001);
///  - R3015005: it wears one level, frozen by its id with no augments: the level its own pick names, an older
///    shape mapped as [`level_of_pick_in`] maps it, else Full art's first level on a full-art card while the
///    Full-art cards setting is on; the highest of that level and the ones below it that the card is offered
///    and owns ([`worn_level`]), and none when no level is.
pub fn freeze_loadout(
    registry: &[Cosmetic],
    owned: &OwnedCosmetics,
    account: &AccountPicks,
    deck: Option<&DeckSlots>,
    card_picks: &[CardPicks],
    deck_cards: &[String],
) -> Loadout {
    let index = FreezeIndex::of(registry);
    let entry_of = |kind: CosmeticKind, id: &str| index.entry(kind, id);
    let owned_pick = |kind: CosmeticKind, id: Option<&str>, card: Option<&str>| -> Option<String> {
        let cosmetic = entry_of(kind, id?)?;
        owns(cosmetic, card, owned).then(|| cosmetic.id.clone())
    };
    let default = |kind: CosmeticKind| index.default(kind).to_string();

    let mut seat = SeatLoadout::defaults_of(registry);
    for kind in DECK_SLOT_KINDS {
        let worn = match deck.and_then(|deck| deck.get(kind)) {
            Some(picked) => owned_pick(kind, Some(picked), None),
            None => owned_pick(kind, account.get(kind), None),
        };
        seat.set(kind, worn.unwrap_or_else(|| default(kind)));
    }
    for kind in STARSHIP_SLOT_KINDS {
        let worn = owned_pick(kind, account.get(kind), None);
        seat.set(kind, worn.unwrap_or_else(|| default(kind)));
    }

    let distinct: BTreeSet<&str> = deck_cards.iter().map(String::as_str).collect();
    let mut cards = Vec::new();
    for card in distinct {
        let own = card_picks.iter().find(|picks| picks.card_id == card);
        let mut entry = CardPicks {
            card_id: card.to_string(),
            ..CardPicks::default()
        };
        for kind in CARD_SLOT_KINDS {
            let worn = own
                .and_then(|picks| owned_pick(kind, picks.get(kind), Some(card)))
                .unwrap_or_else(|| default(kind));
            if worn != seat.get(kind) {
                entry.set(kind, Some(worn));
            }
        }
        let pick = own
            .and_then(|picks| picks.full_art.clone())
            .unwrap_or(FullArtPick::On(account.full_art));
        let augments = own.map_or(&[][..], |picks| picks.augments.as_slice());
        let named = level_of_pick_in(&index, registry, card, Some(&pick), augments);
        if let Some(level) = worn_level(registry, named, |level| {
            offered(level, Some(card)) && owns(level, Some(card), owned)
        }) {
            entry.full_art = Some(FullArtPick::Id(level.id.clone()));
        }
        if !entry.is_empty() {
            cards.push(entry);
        }
    }
    Loadout {
        seat,
        cards,
        stamps: Vec::new(),
        automated: false,
        emotes: Vec::new(),
    }
}

pub fn freeze_stamps(stamps: &[CardStamp], deck_cards: &[String]) -> Vec<CardStamp> {
    let distinct: BTreeSet<&str> = deck_cards.iter().map(String::as_str).collect();
    distinct
        .into_iter()
        .filter_map(|card| stamps.iter().find(|stamp| stamp.card_id == card).cloned())
        .collect()
}

pub fn worn_stamps(rows: &[CardProficiency]) -> Vec<CardStamp> {
    rows.iter()
        .filter_map(|row| {
            let stamp = row.stamp.filter(|stamp| *stamp <= row.level)?;
            Some(CardStamp {
                card_id: row.card_id.clone(),
                stamp,
            })
        })
        .collect()
}

/// R1834003: every card dealt from a deck in a pristine game, by instance id, seat and dealt card id.
/// Minted cards (R943 Created tokens/copies) are excluded. Owner can change later (R12).
pub fn dealt_cards(state: &GameState) -> BTreeMap<String, (PlayerId, String)> {
    let mut dealt = BTreeMap::new();
    for seat in [PlayerId::P1, PlayerId::P2] {
        let side = &state.players[seat];
        let field = side
            .units
            .iter()
            .flatten()
            .flatten()
            .chain(side.backrow.iter().flatten())
            .chain(side.carried.iter().flatten().flatten());
        let cards = side
            .library
            .iter()
            .chain(&side.hand)
            .chain(&side.graveyard)
            .chain(&side.exile)
            .chain(&side.resolving)
            .chain(field);
        for card in cards.filter(|card| card.created.is_none()) {
            dealt.insert(card.id.clone(), (card.owner, card.def_id.clone()));
        }
    }
    dealt
}

fn shown_cards(side: &SideView) -> impl Iterator<Item = (&str, &str)> {
    let units = side
        .units
        .iter()
        .flatten()
        .chain(side.carried.iter().flatten().flatten())
        .map(|unit| (unit.instance_id.as_str(), unit.def_id.as_str()));
    let backrow = side.backrow.iter().flatten().filter_map(|card| match card {
        BackrowView::Public(card) => Some((card.instance_id.as_str(), card.def_id.as_str())),
        BackrowView::FaceDown(_) => None,
    });
    // R7599000: a card revealed one at a time is shown too.
    let piles = side
        .face_up_hand()
        .into_iter()
        .chain(&side.graveyard)
        .chain(&side.exile)
        .chain(&side.resolving)
        .map(|card| (card.instance_id.as_str(), card.def_id.as_str()));
    units.chain(backrow).chain(piles)
}

/// R1834003: the `(seat, card)` pairs `view` shows: each card in it dealt from `seat`'s deck (`dealt`) and
/// still shown as the card it was dealt as. A card minted later or transformed names no pair.
pub fn shown_defs(
    view: &PlayerView,
    dealt: &BTreeMap<String, (PlayerId, String)>,
) -> BTreeSet<(PlayerId, String)> {
    [&view.you, &view.opponent]
        .into_iter()
        .flat_map(shown_cards)
        .filter_map(|(instance, def)| {
            let (seat, dealt_as) = dealt.get(instance)?;
            (dealt_as == def).then(|| (*seat, def.to_string()))
        })
        .collect()
}

/// R1834003: the cards' own picks `shown` makes due to a receiver that has been sent `sent` already: each
/// new pair's entry in its seat's loadout (`loadouts`, seat order), by seat, the pairs then marked sent. A
/// pair whose card has no entry of its own is marked and sends nothing. R3013002: its stamp goes with it.
pub fn cards_due(
    shown: &BTreeSet<(PlayerId, String)>,
    loadouts: &(Loadout, Loadout),
    sent: &mut BTreeSet<(PlayerId, String)>,
) -> Vec<SeatCards> {
    let mut due: Vec<SeatCards> = Vec::new();
    for pair in shown {
        if !sent.insert(pair.clone()) {
            continue;
        }
        let (seat, card) = pair;
        let loadout = match seat {
            PlayerId::P1 => &loadouts.0,
            PlayerId::P2 => &loadouts.1,
        };
        let (entry, stamp) = (loadout.card(card), loadout.stamp(card));
        if entry.is_none() && stamp.is_none() {
            continue;
        }
        let at = match due.iter().position(|cards| cards.seat == *seat) {
            Some(at) => at,
            None => {
                due.push(SeatCards {
                    seat: *seat,
                    cards: Vec::new(),
                    stamps: Vec::new(),
                });
                due.len() - 1
            }
        };
        let Some(cards) = due.get_mut(at) else {
            continue;
        };
        cards.cards.extend(entry.cloned());
        cards.stamps.extend(stamp.cloned());
    }
    due.sort_by_key(|cards| PLAYER_IDS.iter().position(|seat| *seat == cards.seat));
    due
}

/// One call of this module as a host makes it through [`apply`]: one JSON
/// object, `{ "call": "shownDefs", "view": …, "dealt": … }`. The host holds what is long-lived and hands it
/// back on every call (README.md, the host contract).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "call", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum LoadoutCall {
    /// [`dealt_cards`]: read once, off the state a match begins from.
    DealtCards { state: Box<GameState> },
    ShownDefs {
        view: Box<PlayerView>,
        #[cfg_attr(feature = "ts", ts(type = "{ [instanceId: string]: [PlayerId, string] }"))]
        dealt: BTreeMap<String, (PlayerId, String)>,
    },
    CardsDue {
        shown: BTreeSet<(PlayerId, String)>,
        loadouts: Box<(Loadout, Loadout)>,
        #[serde(default)]
        sent: BTreeSet<(PlayerId, String)>,
    },
    FreezeSeat {
        picks: Box<SeatPicks>,
        #[serde(default)]
        deck: Option<DeckSlots>,
        deck_cards: Vec<String>,
    },
    /// [`Loadout::defaults`]: what a seat wears when nothing is frozen for it.
    DefaultLoadout,
    AccountPicks {
        #[serde(default)]
        settings: Option<AccountSettings>,
    },
    /// [`worn_stamps`]: the stamps an account's proficiency rows wear.
    WornStamps { rows: Vec<CardProficiency> },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum LoadoutAnswer {
    Dealt(
        #[cfg_attr(feature = "ts", ts(type = "{ [instanceId: string]: [PlayerId, string] }"))]
        BTreeMap<String, (PlayerId, String)>,
    ),
    Shown(BTreeSet<(PlayerId, String)>),
    Due(CardsDue),
    Frozen(Box<Loadout>),
    Account(AccountPicks),
    Stamps(Vec<CardStamp>),
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CardsDue {
    pub cards: Vec<SeatCards>,
    pub sent: BTreeSet<(PlayerId, String)>,
}

/// Makes `call`: the function it names, over its arguments, answered as data. Nothing is read but the
/// call, and nothing is kept: the next call carries the `sent` set this one answered.
pub fn apply(call: &LoadoutCall) -> LoadoutAnswer {
    match call {
        LoadoutCall::DealtCards { state } => LoadoutAnswer::Dealt(dealt_cards(state)),
        LoadoutCall::ShownDefs { view, dealt } => LoadoutAnswer::Shown(shown_defs(view, dealt)),
        LoadoutCall::CardsDue {
            shown,
            loadouts,
            sent,
        } => {
            let mut sent = sent.clone();
            let cards = cards_due(shown, loadouts, &mut sent);
            LoadoutAnswer::Due(CardsDue { cards, sent })
        }
        LoadoutCall::FreezeSeat {
            picks,
            deck,
            deck_cards,
        } => LoadoutAnswer::Frozen(Box::new(picks.freeze(deck.as_ref(), deck_cards))),
        LoadoutCall::DefaultLoadout => LoadoutAnswer::Frozen(Box::new(Loadout::defaults())),
        LoadoutCall::AccountPicks { settings } => {
            LoadoutAnswer::Account(AccountPicks::of_settings(settings.as_ref()))
        }
        LoadoutCall::WornStamps { rows } => LoadoutAnswer::Stamps(worn_stamps(rows)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_freeze_index_answers_what_a_scan_of_the_registry_answers() {
        // Every entry twice, the second a changed copy: a map that kept the last match would answer the copy.
        let mut cosmetics = registry().to_vec();
        cosmetics.extend(registry().iter().map(|cosmetic| Cosmetic {
            name: format!("{} again", cosmetic.name),
            ..cosmetic.clone()
        }));
        let scan = cosmetics.as_slice();
        let index = FreezeIndex::of(scan);
        let same = |indexed: Option<&Cosmetic>, scanned: Option<&Cosmetic>, what: &str| {
            assert_eq!(indexed, scanned, "{what}");
        };
        let mut full_arts = 0;
        for cosmetic in registry() {
            let id = cosmetic.id.as_str();
            same(index.by_id(id), scan.by_id(id), id);
            same(index.level(id), scan.level(id), id);
            same(
                index.entry(cosmetic.kind, id),
                scan.iter()
                    .find(|entry| entry.kind == cosmetic.kind && entry.id == id),
                id,
            );
            assert_eq!(
                index.default(cosmetic.kind),
                default_of(scan, cosmetic.kind),
                "{id}"
            );
            if let Some(card) = cosmetic.card.as_deref() {
                same(index.full_art(card), scan.full_art(card), card);
                full_arts += usize::from(index.full_art(card).is_some());
            }
        }
        assert!(full_arts > 0, "the registry lists full arts");
        assert!(index.by_id("unheard-of").is_none() && index.full_art("core-unheard-of").is_none());
    }
}
