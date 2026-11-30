//! Card definitions and the vocabulary every package shares (SPEC §5, §6.1, §10.6).
//! Script and Effect types live in `crate::script`: they need GameState, which lives in the engine.
//!
//! Port of `packages/shared/src/catalog-types.ts` (part 1's type freeze, SURFACE §6.4), plus the
//! two per-seat containers of SURFACE §4.3/§6.4 (`PerPlayer`, `PerPlayerOpt`), which sit beside
//! `PlayerId` so every wire module can use them.

use indexmap::IndexMap;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::wire::string_union;

string_union! {
    /// "p1" | "p2".
    pub enum PlayerId {
        P1 = "p1",
        P2 = "p2",
    }
}

/// Both seats, in seat order.
pub const PLAYER_IDS: [PlayerId; 2] = [PlayerId::P1, PlayerId::P2];

pub fn opponent_of(player: PlayerId) -> PlayerId {
    match player {
        PlayerId::P1 => PlayerId::P2,
        PlayerId::P2 => PlayerId::P1,
    }
}

impl PlayerId {
    /// `opponent_of(self)`.
    pub fn opponent(self) -> PlayerId {
        opponent_of(self)
    }

    /// The seat index: 0 for p1, 1 for p2 (TS `PLAYER_IDS.indexOf(player)`).
    pub fn seat(self) -> usize {
        match self {
            PlayerId::P1 => 0,
            PlayerId::P2 => 1,
        }
    }
}

/// `Record<PlayerId, T>` (SURFACE §4.3, §6.4): one value per seat, serialized `{ "p1": …, "p2": … }`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
pub struct PerPlayer<T> {
    pub p1: T,
    pub p2: T,
}

impl<T> PerPlayer<T> {
    pub fn new(p1: T, p2: T) -> PerPlayer<T> {
        PerPlayer { p1, p2 }
    }

    /// Both seats' values, in seat order.
    pub fn iter(&self) -> impl Iterator<Item = (PlayerId, &T)> {
        [(PlayerId::P1, &self.p1), (PlayerId::P2, &self.p2)].into_iter()
    }

    pub fn map<U>(&self, mut f: impl FnMut(PlayerId, &T) -> U) -> PerPlayer<U> {
        PerPlayer {
            p1: f(PlayerId::P1, &self.p1),
            p2: f(PlayerId::P2, &self.p2),
        }
    }
}

impl<T> std::ops::Index<PlayerId> for PerPlayer<T> {
    type Output = T;

    fn index(&self, player: PlayerId) -> &T {
        match player {
            PlayerId::P1 => &self.p1,
            PlayerId::P2 => &self.p2,
        }
    }
}

impl<T> std::ops::IndexMut<PlayerId> for PerPlayer<T> {
    fn index_mut(&mut self, player: PlayerId) -> &mut T {
        match player {
            PlayerId::P1 => &mut self.p1,
            PlayerId::P2 => &mut self.p2,
        }
    }
}

/// `Partial<Record<PlayerId, T>>` (SURFACE §4.3): only a seat with a value has a key. (The serde
/// `bound` stops `#[serde(default)]` from asking `T: Default`, which a missing `Option` never needs.)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
pub struct PerPlayerOpt<T> {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub p1: Option<T>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub p2: Option<T>,
}

impl<T> Default for PerPlayerOpt<T> {
    fn default() -> Self {
        PerPlayerOpt { p1: None, p2: None }
    }
}

impl<T> PerPlayerOpt<T> {
    pub fn get(&self, player: PlayerId) -> Option<&T> {
        match player {
            PlayerId::P1 => self.p1.as_ref(),
            PlayerId::P2 => self.p2.as_ref(),
        }
    }

    pub fn get_mut(&mut self, player: PlayerId) -> Option<&mut T> {
        match player {
            PlayerId::P1 => self.p1.as_mut(),
            PlayerId::P2 => self.p2.as_mut(),
        }
    }

    /// The seat's slot itself, to set or clear (`delete record[player]` is `*slot = None`).
    pub fn slot(&mut self, player: PlayerId) -> &mut Option<T> {
        match player {
            PlayerId::P1 => &mut self.p1,
            PlayerId::P2 => &mut self.p2,
        }
    }

    /// No seat has a value (TS: `Object.keys(record).length === 0`).
    pub fn is_empty(&self) -> bool {
        self.p1.is_none() && self.p2.is_none()
    }
}

/// R2702000: one card of a seat's deck list changed at setup, as a dungeon run's deck arrives with
/// its upgraded cards: the card at `index` of the list `createGame` is given (before the shuffle),
/// dealt on its Radiant face when `radiant`, and Buffed `upgrades` times.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct DeckMark {
    pub index: usize,
    pub radiant: bool,
    pub upgrades: i32,
}

string_union! {
    /// §5.1
    pub enum CardType {
        Unit = "Unit",
        Spell = "Spell",
        FieldSpell = "Field Spell",
        Trap = "Trap",
        FieldTrap = "Field Trap",
    }
}

string_union! {
    /// §5: tribes and tags. "Jlockeed" is Core #13 and #14's and the Classic+ Jlockeed cards' (R278);
    /// patch v0.2.0 adds Book (every "Book of …" card), Pancake (Classic+ #12, #13 and the eight Pancake
    /// tokens) and AI (the ten AI generated cards); the v0.2.x mechanics patch adds Plague (every card
    /// that uses Plague Counters); patch v0.2.Y adds Catalyst (Classic+ #38 Solarius and #46 Felinor
    /// Flagbearer), Prime (their Prime tokens, Classic+ #38.1 Solarius Prime and #46.1 Felinor
    /// Flagbearer Prime) and Acclaimed (Classic #80 BOOM! Big Max and Classic+ #37 Wardrum); the
    /// Meditative set adds Wincon (its #8 Reach the Summit and #20 Aestheticize the Game, which win the
    /// game another way, R1420's set); the Meditative+ set adds Potion (its #11, #12 and #13 Living
    /// Potions and the potions its #16 Jazakus crafts, R1178000), which no rule reads and two pools
    /// name (M+ #14, #15). Ahead of the Stinkyscape set, #1837 adds Terminus (Core #100 Ceaseless
    /// Void), Quest (Classic #90 In Too Deep), Otherworldly (Classic+ #32 Otherworldly Removal),
    /// Other-Origins (its three tokens, #32.1 to #32.3) and Jelly Bean (Core #26 to #29, the Glowy
    /// Jelly Beans): family tags, not tribes, which no shipped rule or pool reads (R1837000). The
    /// Stinkyscape set adds Drone Core (its #27 to #36), Weapon (#50 to #61 and #140 to #143),
    /// War Doctrine (the four #137 tokens) and Swarm (its Swarm Units, #91 and #92): family tags that
    /// no rule reads, which the server admits since the set's release (R1857000). Legacy marks the
    /// Training Grounds set's twenty Legacy cards, #41 to #60, frozen copies of Core cards: a family
    /// tag no rule reads (R2511000). Issue #2521 adds Resource (the six Stinkyscape Resources:
    /// Reknite, Korrelite, Gellium, Axnit, Narcor and Red Narcor, tokens all) and Faction (the five
    /// Faction cards, #95 and #159 to #162), which the server admits from migration 0070.
    /// Issue #3038 adds Starship (the Stinkyscape set's Dormant Starship, on both faces, so every
    /// Starship, Dormant or launched): a family tag with a rule, a card holding it having Flying and
    /// Ranged through the layers (R3038000), which the server admits from migration 0080.
    /// Issue #3535 adds Mindustrial, Mineral, Automa-α, Automa-β, Automa-γ, Automa-δ, Automa-Ω,
    /// Automa-ζ and Paperclip (the Stinkyscape+ set's family tags, R3535002), which the server
    /// admits from migration 0087.
    /// Issue #4577 adds the Infinite Assault set's eight doctrine tags, Hallucination, Overclock,
    /// Batch, Recursion, Jailbreak, Firewall, Scraper and Singularity, and Commander (its boss
    /// cards): family tags no rule reads, declared before their cards for the set's later parts,
    /// which the server admits from migration 0099 (R4577001).
    /// Issue #5235 adds the Felinors vs Humans set's three: Plagiarized (its 82 reprints of
    /// Infinite Assault cards, FvH #116 to #197, a provenance tag like Legacy that is never a random
    /// deck's theme), Roblox-Tool (FvH #19 Trowel and #20 Bomb) and Golem (FvH #100.1 Felinor Golem
    /// and #100.2 Human Golem), which the server admits from migration 0102 (R5235002).
    /// Issue #5382 adds Losecon (the cards that lose their controller the game, S #4.4 Last Word, S+
    /// Alnilam and FvH #82 The Last Meow, Wincon's mirror) and gives Golem to the Golem tokens of the
    /// earlier sets, which the server admits from migration 0103 (R5382000).
    pub enum Tag {
        Human = "Human",
        Felinor = "Felinor",
        Ky = "KY",
        Cn = "CN",
        Fruit = "Fruit",
        CallToChaos = "Call to Chaos",
        Quickdraw = "Quickdraw",
        Jlockeed = "Jlockeed",
        Book = "Book",
        Pancake = "Pancake",
        Ai = "AI",
        Plague = "Plague",
        Catalyst = "Catalyst",
        Prime = "Prime",
        Acclaimed = "Acclaimed",
        Wincon = "Wincon",
        Potion = "Potion",
        Terminus = "Terminus",
        Quest = "Quest",
        Otherworldly = "Otherworldly",
        OtherOrigins = "Other-Origins",
        JellyBean = "Jelly Bean",
        DroneCore = "Drone Core",
        Weapon = "Weapon",
        WarDoctrine = "War Doctrine",
        Swarm = "Swarm",
        Legacy = "Legacy",
        Resource = "Resource",
        Faction = "Faction",
        Starship = "Starship",
        Mindustrial = "Mindustrial",
        Mineral = "Mineral",
        AutomaAlpha = "Automa-α",
        AutomaBeta = "Automa-β",
        AutomaGamma = "Automa-γ",
        AutomaDelta = "Automa-δ",
        AutomaOmega = "Automa-Ω",
        AutomaZeta = "Automa-ζ",
        Paperclip = "Paperclip",
        Hallucination = "Hallucination",
        Overclock = "Overclock",
        Batch = "Batch",
        Recursion = "Recursion",
        Jailbreak = "Jailbreak",
        Firewall = "Firewall",
        Scraper = "Scraper",
        Singularity = "Singularity",
        Commander = "Commander",
        Plagiarized = "Plagiarized",
        RobloxTool = "Roblox-Tool",
        Golem = "Golem",
        Losecon = "Losecon",
        Token = "Token",
    }
}

string_union! {
    /// R980: a card's element (Meditative #40 Feng Shui), in Hetu (河图) order 1–5. No tag (R986).
    pub enum CardElement {
        Water = "水",
        Fire = "火",
        Wood = "木",
        Metal = "金",
        Earth = "土",
    }
}

string_union! {
    /// §8: Core's by mechanical complexity, Classic's and Classic+'s the designer's; every token carries "Token".
    pub enum Rarity {
        Common = "Common",
        Rare = "Rare",
        Epic = "Epic",
        Legendary = "Legendary",
        Mythic = "Mythic",
        Token = "Token",
    }
}

string_union! {
    /// A rarity a card prints: every rarity but Token. A token's printed one is display only (B2.5).
    /// (TS `Exclude<Rarity, "Token">`.)
    pub enum PrintedRarity {
        Common = "Common",
        Rare = "Rare",
        Epic = "Epic",
        Legendary = "Legendary",
        Mythic = "Mythic",
    }
}

string_union! {
    /// R1437000: what kind of thing a card is, which picks its animations and nothing else
    /// (`https://github.com/Jlore-Studios/JackiOh/blob/9c9bcbd99ad3e395f5e98cd62309f5993e6f438a/docs/polish/8-flavor.md`). No rule, pool or AI reads it.
    pub enum Flavor {
        Physical = "Physical",
        Brute = "Brute",
        Beast = "Beast",
        Fire = "Fire",
        Dark = "Dark",
        Holy = "Holy",
        Nerd = "Nerd",
        Tech = "Tech",
        Nature = "Nature",
        Toxic = "Toxic",
        Snack = "Snack",
        Hustle = "Hustle",
        Clout = "Clout",
        Spirit = "Spirit",
        Chaos = "Chaos",
    }
}

/// #3114, R3114000: where a set stands. The lists every caller reads (`CATALOG_SETS`,
/// `SHIPPED_SETS`, `SINGLE_PLAYER_SETS`, `HELD_SINGLE_PLAYER_SETS`) are the set table's rows of a
/// stage, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetStage {
    /// A set that ships (R380, R1420): in the catalog order and in every pool that names no set.
    Shipped,
    /// A set the catalog holds and orders before it ships (R1420): in no deck, no pool that names
    /// no set and no list a player reads until its row says `Shipped`.
    Held,
    /// A set made for single-player modes (R1846001): never shipped, never in the catalog order,
    /// reached only by a catalog query's `everySet`.
    SinglePlayer,
    /// A single-player set the catalog holds while it is built card by card, before its mode ships
    /// (R4577000, amending R1846001): never shipped, never in the catalog order and in no pool that
    /// names no set, `everySet` included; only a pool that names the set (`set`) or its cards
    /// (`defId`) reaches it, and a thread the testkit previews it on (`preview_sets`,
    /// `preview_every_set`). The release that opens its mode turns its row to `SinglePlayer`.
    HeldSinglePlayer,
}

/// #3114, R3114000: one row of the set table, every fact the code reads per set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetRow {
    pub set: SetName,
    pub stage: SetStage,
    /// B2.2: the set's segment of a card id (`meditativeplus-011`). Its scripts folder,
    /// `crates/cards/src/scripts/<folder>/`, is the segment with `_` between its words
    /// (`meditative_plus`).
    pub segment: &'static str,
    /// What `spec check` reads before a `#` as the set's (`M+ #14`); the set's own name reads too.
    pub abbreviation: Option<&'static str>,
    /// R3114001: the share of the set's non-token cards the shadow ban may hold, `(part, whole)`
    /// (§9.9, R732000); `None` when the shadow ban holds none of the set's cards.
    pub shadow_ban_share: Option<(usize, usize)>,
}

/// Generates `SetName` and `SET_TABLE` from the set table's rows, one per set, in `SetName`'s order.
macro_rules! set_table {
    ($( $variant:ident = $name:literal { stage: $stage:ident, segment: $segment:literal, abbreviation: $abbreviation:expr, shadow_ban_share: $share:expr $(,)? } ),+ $(,)?) => {
        string_union! {
            /// §5: Core, Classic, Classic+ (R380), Meditative (v0.3.5, R1420) and Meditative+ (v0.3.15,
            /// issue #1173, R1178000), Stinkyscape (issue #1836, R1857000; released by #1884) and
            /// Training Grounds (issue #2193, R2194000; released by #2204) and Stinkyscape+ (issue #3535,
            /// R3535000; released by #3573) ship; Boss and Boss-X are reserved; the Infinite Assault
            /// (tracker #4576, R4577000) is a single-player set, held while it was built and open since
            /// its release (#4597); Felinors vs Humans (tracker #5220, R5235000; released by #5222,
            /// R5222000) ships.
            pub enum SetName { $( $variant = $name ),+ }
        }

        /// #3114, R3114000: every set's row, in `SetName`'s order (`set_row` indexes it).
        pub const SET_TABLE: &[SetRow] = &[
            $( SetRow {
                set: SetName::$variant,
                stage: SetStage::$stage,
                segment: $segment,
                abbreviation: $abbreviation,
                shadow_ban_share: $share,
            } ),+
        ];
    };
}

/// Whether `stage` is one of `stages` (a `const fn`, so `as u8` stands in for `==`).
const fn stage_in(stage: SetStage, stages: &[SetStage]) -> bool {
    let mut at = 0;
    while at < stages.len() {
        if stage as u8 == stages[at] as u8 {
            return true;
        }
        at += 1;
    }
    false
}

/// How many of the set table's rows are at one of `stages`.
const fn count_in(stages: &[SetStage]) -> usize {
    let mut count = 0;
    let mut at = 0;
    while at < SET_TABLE.len() {
        if stage_in(SET_TABLE[at].stage, stages) {
            count += 1;
        }
        at += 1;
    }
    count
}

/// The sets of the set table's rows at one of `stages`, in its order.
const fn sets_in<const N: usize>(stages: &[SetStage]) -> [SetName; N] {
    let mut sets = [SetName::Core; N];
    let mut count = 0;
    let mut at = 0;
    while at < SET_TABLE.len() {
        if stage_in(SET_TABLE[at].stage, stages) {
            sets[count] = SET_TABLE[at].set;
            count += 1;
        }
        at += 1;
    }
    assert!(count == N);
    sets
}

const CATALOG_STAGES: &[SetStage] = &[SetStage::Shipped, SetStage::Held];
const SHIPPED_STAGES: &[SetStage] = &[SetStage::Shipped];
const SINGLE_PLAYER_STAGES: &[SetStage] = &[SetStage::SinglePlayer];
const HELD_SINGLE_PLAYER_STAGES: &[SetStage] = &[SetStage::HeldSinglePlayer];

/// Every set the catalog orders, shipped or not, in catalog order (B2.2): a set keeps its place
/// when it ships, so a seeded pick over a pool replays the same before and after (R1420).
/// Meditative+ follows Meditative (issue #1173, R1178000), and the Stinkyscape set follows
/// Meditative+ (issue #1857, R1857000; shipped by issue #1884), and the Training Grounds set
/// follows Stinkyscape (issue #2194, R2194000; shipped by issue #2204), and the Stinkyscape+
/// set follows Training Grounds (issue #3535, R3535000), and the Felinors vs Humans set follows
/// Stinkyscape+ (issue #5235, R5235000; shipped by issue #5222, R5222000). The set table's
/// `Shipped` and `Held` rows, in its order (R3114000).
pub const CATALOG_SETS: [SetName; count_in(CATALOG_STAGES)] = sets_in(CATALOG_STAGES);

/// R1420: whether a set ships, i.e. whether `SHIPPED_SETS` lists it.
pub fn set_ships(set: SetName) -> bool {
    SHIPPED_SETS.contains(&set)
}

/// R1846001: the sets made for single-player modes (dungeon runs and their bosses, planned), reserved
/// in `SetName` and holding no card yet. `SHIPPED_SETS` never lists one, so no deck holds its cards
/// and no pool that names no set reaches them, but a catalog query's `everySet` ("every set,
/// single-player ones too") does. The set table's `SinglePlayer` rows (R3114000).
pub const SINGLE_PLAYER_SETS: [SetName; count_in(SINGLE_PLAYER_STAGES)] = sets_in(SINGLE_PLAYER_STAGES);

/// R4577000: the single-player sets held while they are built card by card (the Infinite Assault,
/// tracker #4576), which no deck holds and no pool that names no set reaches, `everySet` included:
/// a pool that names the set, or the testkit's preview, is the only way in. The set table's
/// `HeldSinglePlayer` rows (R3114000).
pub const HELD_SINGLE_PLAYER_SETS: [SetName; count_in(HELD_SINGLE_PLAYER_STAGES)] =
    sets_in(HELD_SINGLE_PLAYER_STAGES);

/// R1371: the newest set that ships, the last entry of `SHIPPED_SETS` (catalog order): Classic+
/// until the Meditative set shipped, Meditative until Meditative+ did, then whichever set ships
/// after it. "More cards from the newest
/// set" (R1372, R1373) leans a random deck on it, and every caller asks this function at deal time
/// rather than naming a set. A set previewed under the testkit (R1420) is not shipped, so it is
/// never the newest: a test that leans on one names it.
pub fn newest_shipped_set() -> SetName {
    SHIPPED_SETS[SHIPPED_SETS.len() - 1]
}

/// R3114000: a set's row of the set table.
pub const fn set_row(set: SetName) -> &'static SetRow {
    &SET_TABLE[set as usize]
}

/// R3114001: the most of a set's `cards` non-token cards the shadow ban may hold, its share of
/// them rounded down; `None` for a set whose cards it holds none of.
pub fn shadow_ban_ceiling(set: SetName, cards: usize) -> Option<usize> {
    set_row(set)
        .shadow_ban_share
        .map(|(part, whole)| cards * part / whole)
}

/// The sets that ship, in catalog order. A pool that names no set draws from all of them (R380),
/// and only from them: a set the catalog holds that is not listed here is in no such pool, in no
/// deck and on no list a player reads until it is (R1420). The set table's `Shipped` rows, in its
/// order (R3114000).
pub const SHIPPED_SETS: [SetName; count_in(SHIPPED_STAGES)] = sets_in(SHIPPED_STAGES);

// The set table (#3114, R3114000): one row per set, every fact the code reads per set. It sits
// directly under `SHIPPED_SETS` and closes with a `];` of its own line: the sweep workflow
// (`.github/workflows/sweep.yml`, R1678000) compares this file's lines from `pub const
// SHIPPED_SETS` to the first `];` between a push's base and its head, to see whether a set
// shipped. Rows are only appended, never moved or removed: a row's place is its set's place in
// `SetName`, in the catalog order (R1420) and in the deck codes' card numbers (R1410). A set is
// added as a `Held` row and ships when its row says `Shipped`; a single-player set built card by
// card is added as a `HeldSinglePlayer` row and opens to `SinglePlayer` with its mode (R4577000).
set_table![
    Core = "Core" { stage: Shipped, segment: "core", abbreviation: None, shadow_ban_share: None },
    Classic = "Classic" { stage: Shipped, segment: "classic", abbreviation: Some("C"), shadow_ban_share: None },
    ClassicPlus = "Classic+" { stage: Shipped, segment: "classicplus", abbreviation: Some("C+"), shadow_ban_share: None },
    Meditative = "Meditative" { stage: Shipped, segment: "meditative", abbreviation: Some("M"), shadow_ban_share: Some((1, 2)) },
    MeditativePlus = "Meditative+" { stage: Shipped, segment: "meditativeplus", abbreviation: Some("M+"), shadow_ban_share: Some((1, 2)) },
    Stinkyscape = "Stinkyscape" { stage: Shipped, segment: "stinkyscape", abbreviation: Some("S"), shadow_ban_share: Some((1, 5)) },
    TrainingGrounds = "Training Grounds" { stage: Shipped, segment: "traininggrounds", abbreviation: Some("TG"), shadow_ban_share: Some((1, 2)) },
    Boss = "Boss" { stage: SinglePlayer, segment: "boss", abbreviation: None, shadow_ban_share: None },
    BossX = "Boss-X" { stage: SinglePlayer, segment: "bossx", abbreviation: None, shadow_ban_share: None },
    StinkyscapePlus = "Stinkyscape+" { stage: Shipped, segment: "stinkyscapeplus", abbreviation: Some("S+"), shadow_ban_share: Some((1, 5)) },
    InfiniteAssault = "Infinite Assault" { stage: SinglePlayer, segment: "infiniteassault", abbreviation: Some("IA"), shadow_ban_share: None },
    FelinorsVsHumans = "Felinors vs Humans" { stage: Shipped, segment: "felinorsvshumans", abbreviation: Some("FvH"), shadow_ban_share: Some((1, 5)) },
];

/// R924000: what "More cards from" picks for a player's dealt Random deck (R1372, R1373): the newest
/// set that ships, resolved when the deck is dealt (R1371), or one shipped set by name. No lean at all
/// is the pick's absence (`Option<LeanPick>`'s `None`).
///
/// Serialized as a string, `"newest"` or the set's name: TS's `LeanPick` (`apps/web/src/wire/
/// catalog.ts`), which no wire struct carries, so it is written there beside `SHIPPED_SETS` rather
/// than generated. Only a set that ships (R1420) reads: a client cannot lean a deck on a set no
/// player may hold yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LeanPick {
    /// "Newest": whichever set ships newest when the deck is dealt.
    Newest,
    /// One shipped set.
    Set(SetName),
}

/// R924000: the word `LeanPick::Newest` is written as.
pub const LEAN_NEWEST: &str = "newest";

impl LeanPick {
    /// R924000: the picker's choices after "none", in its order: "newest" first, then every set that
    /// ships, in catalog order.
    pub fn choices() -> Vec<LeanPick> {
        std::iter::once(LeanPick::Newest)
            .chain(SHIPPED_SETS.iter().map(|set| LeanPick::Set(*set)))
            .collect()
    }

    /// The pick a string names: `"newest"` or a shipped set's name; anything else is none of them.
    pub fn parse(text: &str) -> Option<LeanPick> {
        if text == LEAN_NEWEST {
            return Some(LeanPick::Newest);
        }
        SHIPPED_SETS
            .iter()
            .find(|set| set.as_str() == text)
            .map(|set| LeanPick::Set(*set))
    }

    /// The string the pick is written as, `parse`'s inverse.
    pub fn as_str(self) -> &'static str {
        match self {
            LeanPick::Newest => LEAN_NEWEST,
            LeanPick::Set(set) => set.as_str(),
        }
    }

    /// The set the deck leans on, asked when it is dealt: "newest" follows `newest_shipped_set`.
    pub fn resolve(self) -> SetName {
        match self {
            LeanPick::Newest => newest_shipped_set(),
            LeanPick::Set(set) => set,
        }
    }
}

impl Serialize for LeanPick {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for LeanPick {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        LeanPick::parse(&text).ok_or_else(|| {
            D::Error::custom(format!(
                "a lean is \"newest\" or a set that ships ({}), got {text:?}",
                SHIPPED_SETS.map(SetName::as_str).join(", ")
            ))
        })
    }
}

/// §5: 0 to 6, 100 (Ceaseless Void), X, or "A embiggen B".
///
/// TS `number | "X" | { base: number; embiggen: number }`, serialized exactly so (a number, the
/// string `"X"`, or the object).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(
        export,
        export_to = "../../../apps/web/src/wire/generated/",
        type = "number | \"X\" | { base: number, embiggen: number, }"
    )
)]
pub enum CardCost {
    /// A printed number.
    Fixed(i32),
    /// "X": the player chooses X (R348), or the card says what X is.
    X,
    /// "A embiggen B": pay `base`, or `embiggen` for the embiggened play (R81).
    Embiggen { base: i32, embiggen: i32 },
}

impl CardCost {
    /// R5109000: "A embiggen B"'s Embiggen premium, B − A, which the Embiggened version costs on top of
    /// the normal version's finished price; `None` for a card of one price.
    pub const fn embiggen_premium(&self) -> Option<i32> {
        match *self {
            CardCost::Embiggen { base, embiggen } => Some(embiggen - base),
            CardCost::Fixed(_) | CardCost::X => None,
        }
    }
}

impl Serialize for CardCost {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Embiggen {
            base: i32,
            embiggen: i32,
        }
        match *self {
            CardCost::Fixed(n) => serializer.serialize_i32(n),
            CardCost::X => serializer.serialize_str("X"),
            CardCost::Embiggen { base, embiggen } => Embiggen { base, embiggen }.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for CardCost {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Fixed(i32),
            Text(String),
            Embiggen { base: i32, embiggen: i32 },
        }
        match Raw::deserialize(deserializer)? {
            Raw::Fixed(n) => Ok(CardCost::Fixed(n)),
            Raw::Text(text) if text == "X" => Ok(CardCost::X),
            Raw::Text(text) => Err(D::Error::custom(format!(
                "a card cost is a number, \"X\" or {{ base, embiggen }}, got {text:?}"
            ))),
            Raw::Embiggen { base, embiggen } => Ok(CardCost::Embiggen { base, embiggen }),
        }
    }
}

/// A unit keyword (§6.1). Armor and Lucky carry a number; Armor sums across sources (§10.4).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "kind")]
pub enum Keyword {
    Taunt,
    Rush,
    Charge,
    #[serde(rename = "First Strike")]
    FirstStrike,
    Poisonous,
    Lifesteal,
    Reborn,
    #[serde(rename = "Divine Shield")]
    DivineShield,
    Trample,
    Cleave,
    /// R346: its damage ignores Armor (§4.4 step 2), on a unit or on a spell.
    Pierce,
    Indestructible,
    Immutable,
    Stack,
    #[serde(rename = "Can't attack")]
    CantAttack,
    Armor {
        n: i32,
    },
    Lucky {
        n: i32,
    },
    /// R383: a Field Spell, Trap or Field Trap that steps into a unit zone as a Unit (B3.1).
    Animated,
    /// R383: animated at its controller's start of turn, back in its backrow zone at their cleanup.
    #[serde(rename = "Animated on your turn")]
    AnimatedOnYourTurn,
    /// R385: printed Brittle N — the count starts when the card enters the field (B3.3).
    Brittle {
        n: i32,
    },
    /// §4.4: a Spell its controller casts deals N more damage per hit (E6). Printed "Spell Damage +N".
    #[serde(rename = "Spell Damage")]
    SpellDamage {
        n: i32,
    },
    /// E35: a Spell can't target this and doesn't affect it.
    #[serde(rename = "Immune to Spells")]
    ImmuneToSpells,
    /// R940: retired, now `StaticFlags::immune_to_tribal_hate`; see `KeywordKind::RETIRED`.
    #[serde(rename = "Immune to tribal tag based hate")]
    #[cfg_attr(feature = "ts", ts(skip))]
    ImmuneToTribalHate,
    /// R636: a Unit may attack twice each turn.
    Windfury,
    /// R637: a card discarded from its owner's hand at the end of their turn. Not temporary mana (§2.3).
    /// R2179001: Temporary X counts down by 1 at each end of its owner's turn it spends in their hand,
    /// and the card is discarded at 0. A plain Temporary (no number) is Temporary 1, written without
    /// one, so the catalogs and logs from before the number read and hash as they did.
    Temporary {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        n: Option<i32>,
    },
    /// A Unit may attack and switch position in the same turn (R49).
    Deft,
    /// R1220: no Tribute cost may take this card, and every Sacrifice of it does nothing.
    Untributable,
    /// R1086: a Unit may be played onto one of its controller's Units, resolving on top of it
    /// before fusing into it (ME-EQUIP). In no random keyword pool (R21). It was called Magnetic,
    /// and a shipped snapshot's or a stored log's old name still reads as it (R781000).
    #[serde(alias = "Magnetic")]
    Equip,
    /// R783000: a Unit that takes no damage back when it attacks, unless the defender is Ranged.
    Ranged,
    /// R783002: a Unit only a Flying or Ranged Unit may attack, unless it is in Defense Position.
    Flying,
    /// R783004: a card that is not a Trap may be played face-down as one, and revealed by its Activate.
    Cloaked,
    /// R783010: a Unit Locks its zone as it arrives, a Trap its backrow zone as it is revealed.
    Crater,
    /// R783012: a card that may be played once from its owner's graveyard, at its cost.
    Flashback,
    /// R1838000: a card its owner may Trade from their hand in their main phase — put into their deck
    /// at a random position for a draw, at `TRADE_COST` — up to their Trades a turn (`trade.rs`).
    Tradable,
    /// R1852000: Stinkyscape's Starship Piece — no rule of its own until the card dies, when a copy
    /// of it fuses into its owner's Dormant Starship (`starship.rs`). Never passed on by a Fuse onto a
    /// card that is not one, so an Equip does not pass it on (R1852001).
    #[serde(rename = "Starship Piece")]
    StarshipPiece,
    /// R3038001: kept for the shipped catalog snapshots (`crates/cards/patches/*.json`), which
    /// print it on the Drone Battleships, and the replays that fold under them (R767000). No current
    /// card prints or gains it: a launched Starship takes the Starship tag (R3038000) instead.
    Starship,
    /// R2657000: a Unit that can't be in Defense Position, by its own switch or an effect's, the
    /// keyword that took over from "Can't be in Defense Position" (`StaticFlags::never_defense`).
    #[serde(rename = "Can't Defend")]
    CantDefend,
    /// R3535002: declared for SP3 E1; no rule yet.
    Evolve,
    /// R3535002: declared for SP3 E2; no rule yet.
    Burn {
        n: i32,
    },
    /// R3535002: declared for SP3 E2; no rule yet.
    Toxic {
        n: i32,
    },
    /// R3535002: declared for SP3 E4. R3546000: two lanes wide in both rows, four zones (`giga.rs`).
    #[serde(rename = "GIGA")]
    Giga,
    /// R3535002: declared for SP3 E3. R3543000: a Unit's backrow placement, which Flying has
    /// innately; R3828000: a Unit's alone, no other card reading it.
    Flexible,
    /// R3535002: declared for SP3 E3. R3543003: after it attacks and destroys a Unit, it may attack again.
    Frenzy,
    /// R3535002: declared for SP3 E3. R3543002: "Can't be attacked" as a keyword, implying Can't Defend.
    Evasive,
    /// R3535002: declared for SP3 E5; R3548000: the Woozy counter. It was called Tipsy, and a shipped
    /// snapshot's old name still reads as it (R5181000).
    #[serde(alias = "Tipsy")]
    Woozy {
        n: i32,
    },
    /// R5236000: one counter of uses shared by every Activate on the card (`durability_left`); at 0 its
    /// Activates are refused (R5236001), and a card that is no Unit goes to its graveyard (R5236002).
    Durability {
        n: i32,
    },
    /// R5236010: a hit that lowers this Unit's Health destroys it, as if every source were Poisonous.
    Fragile,
    /// R5236020: each luck roll of the card counts this much less Lucky (`query::lucky_on`).
    Unlucky {
        n: i32,
    },
}

string_union! {
    /// `Keyword["kind"]`.
    pub enum KeywordKind {
        Taunt = "Taunt",
        Rush = "Rush",
        Charge = "Charge",
        FirstStrike = "First Strike",
        Poisonous = "Poisonous",
        Lifesteal = "Lifesteal",
        Reborn = "Reborn",
        DivineShield = "Divine Shield",
        Trample = "Trample",
        Cleave = "Cleave",
        Pierce = "Pierce",
        Indestructible = "Indestructible",
        Immutable = "Immutable",
        Stack = "Stack",
        CantAttack = "Can't attack",
        Armor = "Armor",
        Lucky = "Lucky",
        Animated = "Animated",
        AnimatedOnYourTurn = "Animated on your turn",
        Brittle = "Brittle",
        SpellDamage = "Spell Damage",
        ImmuneToSpells = "Immune to Spells",
        /// R940: retired, see `KeywordKind::RETIRED`.
        #[cfg_attr(feature = "ts", ts(skip))]
        ImmuneToTribalHate = "Immune to tribal tag based hate",
        Windfury = "Windfury",
        Temporary = "Temporary",
        Deft = "Deft",
        Untributable = "Untributable",
        /// R1086: ME-EQUIP's keyword; the old name reads as it, never written (R781000).
        #[serde(alias = "Magnetic")]
        Equip = "Equip",
        /// #783's five keywords (R783000, R783002, R783004, R783010, R783012).
        Ranged = "Ranged",
        Flying = "Flying",
        Cloaked = "Cloaked",
        Crater = "Crater",
        Flashback = "Flashback",
        /// R1838000: the Trade's keyword (`trade.rs`).
        Tradable = "Tradable",
        /// Stinkyscape's Starship (R1852000, R1852003).
        StarshipPiece = "Starship Piece",
        Starship = "Starship",
        CantDefend = "Can't Defend",
        /// R3535002: declared for SP3 E1; no rule yet.
        Evolve = "Evolve",
        /// R3535002: declared for SP3 E2; no rule yet. R3540001: the `via` of its tick's hit; the counter
        /// is `Counters.burn`, not this keyword.
        Burn = "Burn",
        /// R3535002: declared for SP3 E2; no rule yet. R3540001: the `via` of its tick's hit; the counter
        /// is `Counters.toxic`, not this keyword.
        Toxic = "Toxic",
        /// R3535002: declared for SP3 E4. R3546000: two lanes wide in both rows, four zones (`giga.rs`).
        Giga = "GIGA",
        /// R3535002: declared for SP3 E3. R3543000: a Unit's backrow placement, which Flying has
        /// innately; R3828000: a Unit's alone, no other card reading it.
        Flexible = "Flexible",
        /// R3535002: declared for SP3 E3. R3543003: after it attacks and destroys a Unit, it may attack again.
        Frenzy = "Frenzy",
        /// R3535002: declared for SP3 E3. R3543002: "Can't be attacked" as a keyword, implying Can't Defend.
        Evasive = "Evasive",
        /// R3535002: declared for SP3 E5; the old name reads as it, never written (R5181000).
        #[serde(alias = "Tipsy")]
        Woozy = "Woozy",
        /// R5236000: the card's lifetime uses of its Activates.
        Durability = "Durability",
        /// R5236010: any hit that lowers its Health destroys it.
        Fragile = "Fragile",
        /// R5236020: less Lucky on each luck roll (net luck may go below 0).
        Unlucky = "Unlucky",
    }
}

impl KeywordKind {
    /// Kinds no card carries any more, each now an ability of its card's script. They stay in `ALL` and in
    /// `Keyword`, and out of the client's types (`ts(skip)`): a shipped catalog (R767000, `patches/*.json`)
    /// that printed one still reads, and the AI's dense features, one per kind of `ALL`, keep the length the
    /// learned weights were fitted on. Immune to tribal tag based hate left with #1816.
    pub const RETIRED: &'static [KeywordKind] = &[KeywordKind::ImmuneToTribalHate];
}

/// Every keyword kind, the retired ones included. R21's random pool is the narrower list in engine config.
pub const KEYWORD_KINDS: &[KeywordKind] = KeywordKind::ALL;

impl Keyword {
    /// `keyword.kind`.
    pub fn kind(&self) -> KeywordKind {
        match self {
            Keyword::Taunt => KeywordKind::Taunt,
            Keyword::Rush => KeywordKind::Rush,
            Keyword::Charge => KeywordKind::Charge,
            Keyword::FirstStrike => KeywordKind::FirstStrike,
            Keyword::Poisonous => KeywordKind::Poisonous,
            Keyword::Lifesteal => KeywordKind::Lifesteal,
            Keyword::Reborn => KeywordKind::Reborn,
            Keyword::DivineShield => KeywordKind::DivineShield,
            Keyword::Trample => KeywordKind::Trample,
            Keyword::Cleave => KeywordKind::Cleave,
            Keyword::Pierce => KeywordKind::Pierce,
            Keyword::Indestructible => KeywordKind::Indestructible,
            Keyword::Immutable => KeywordKind::Immutable,
            Keyword::Stack => KeywordKind::Stack,
            Keyword::CantAttack => KeywordKind::CantAttack,
            Keyword::Armor { .. } => KeywordKind::Armor,
            Keyword::Lucky { .. } => KeywordKind::Lucky,
            Keyword::Animated => KeywordKind::Animated,
            Keyword::AnimatedOnYourTurn => KeywordKind::AnimatedOnYourTurn,
            Keyword::Brittle { .. } => KeywordKind::Brittle,
            Keyword::SpellDamage { .. } => KeywordKind::SpellDamage,
            Keyword::ImmuneToSpells => KeywordKind::ImmuneToSpells,
            Keyword::ImmuneToTribalHate => KeywordKind::ImmuneToTribalHate,
            Keyword::Windfury => KeywordKind::Windfury,
            Keyword::Temporary { .. } => KeywordKind::Temporary,
            Keyword::Deft => KeywordKind::Deft,
            Keyword::Untributable => KeywordKind::Untributable,
            Keyword::Equip => KeywordKind::Equip,
            Keyword::Ranged => KeywordKind::Ranged,
            Keyword::Flying => KeywordKind::Flying,
            Keyword::Cloaked => KeywordKind::Cloaked,
            Keyword::Crater => KeywordKind::Crater,
            Keyword::Flashback => KeywordKind::Flashback,
            Keyword::Tradable => KeywordKind::Tradable,
            Keyword::StarshipPiece => KeywordKind::StarshipPiece,
            Keyword::Starship => KeywordKind::Starship,
            Keyword::CantDefend => KeywordKind::CantDefend,
            Keyword::Evolve => KeywordKind::Evolve,
            Keyword::Burn { .. } => KeywordKind::Burn,
            Keyword::Toxic { .. } => KeywordKind::Toxic,
            Keyword::Giga => KeywordKind::Giga,
            Keyword::Flexible => KeywordKind::Flexible,
            Keyword::Frenzy => KeywordKind::Frenzy,
            Keyword::Evasive => KeywordKind::Evasive,
            Keyword::Woozy { .. } => KeywordKind::Woozy,
            Keyword::Durability { .. } => KeywordKind::Durability,
            Keyword::Fragile => KeywordKind::Fragile,
            Keyword::Unlucky { .. } => KeywordKind::Unlucky,
        }
    }

    /// R2179001: a plain Temporary, Temporary 1 with no number written.
    pub const TEMPORARY: Keyword = Keyword::Temporary { n: None };

    /// `"n" in keyword ? keyword.n : undefined`: the number a numbered keyword carries. A Temporary
    /// carries one only where it prints or is given one (R2179001).
    pub fn n(&self) -> Option<i32> {
        match *self {
            Keyword::Armor { n }
            | Keyword::Lucky { n }
            | Keyword::Brittle { n }
            | Keyword::Burn { n }
            | Keyword::Toxic { n }
            | Keyword::Woozy { n }
            | Keyword::Durability { n }
            | Keyword::Unlucky { n }
            | Keyword::SpellDamage { n } => Some(n),
            Keyword::Temporary { n } => n,
            _ => None,
        }
    }

    /// The keyword of `kind` carrying `n` when the kind is numbered (`n` is ignored otherwise):
    /// TS's `{ kind, n }` / `{ kind }` literal.
    pub fn of_kind(kind: KeywordKind, n: i32) -> Keyword {
        match kind {
            KeywordKind::Taunt => Keyword::Taunt,
            KeywordKind::Rush => Keyword::Rush,
            KeywordKind::Charge => Keyword::Charge,
            KeywordKind::FirstStrike => Keyword::FirstStrike,
            KeywordKind::Poisonous => Keyword::Poisonous,
            KeywordKind::Lifesteal => Keyword::Lifesteal,
            KeywordKind::Reborn => Keyword::Reborn,
            KeywordKind::DivineShield => Keyword::DivineShield,
            KeywordKind::Trample => Keyword::Trample,
            KeywordKind::Cleave => Keyword::Cleave,
            KeywordKind::Pierce => Keyword::Pierce,
            KeywordKind::Indestructible => Keyword::Indestructible,
            KeywordKind::Immutable => Keyword::Immutable,
            KeywordKind::Stack => Keyword::Stack,
            KeywordKind::CantAttack => Keyword::CantAttack,
            KeywordKind::Armor => Keyword::Armor { n },
            KeywordKind::Lucky => Keyword::Lucky { n },
            KeywordKind::Animated => Keyword::Animated,
            KeywordKind::AnimatedOnYourTurn => Keyword::AnimatedOnYourTurn,
            KeywordKind::Brittle => Keyword::Brittle { n },
            KeywordKind::SpellDamage => Keyword::SpellDamage { n },
            KeywordKind::ImmuneToSpells => Keyword::ImmuneToSpells,
            KeywordKind::ImmuneToTribalHate => Keyword::ImmuneToTribalHate,
            KeywordKind::Windfury => Keyword::Windfury,
            KeywordKind::Temporary => Keyword::TEMPORARY,
            KeywordKind::Deft => Keyword::Deft,
            KeywordKind::Untributable => Keyword::Untributable,
            KeywordKind::Equip => Keyword::Equip,
            KeywordKind::Ranged => Keyword::Ranged,
            KeywordKind::Flying => Keyword::Flying,
            KeywordKind::Cloaked => Keyword::Cloaked,
            KeywordKind::Crater => Keyword::Crater,
            KeywordKind::Flashback => Keyword::Flashback,
            KeywordKind::Tradable => Keyword::Tradable,
            KeywordKind::StarshipPiece => Keyword::StarshipPiece,
            KeywordKind::Starship => Keyword::Starship,
            KeywordKind::CantDefend => Keyword::CantDefend,
            KeywordKind::Evolve => Keyword::Evolve,
            KeywordKind::Burn => Keyword::Burn { n },
            KeywordKind::Toxic => Keyword::Toxic { n },
            KeywordKind::Giga => Keyword::Giga,
            KeywordKind::Flexible => Keyword::Flexible,
            KeywordKind::Frenzy => Keyword::Frenzy,
            KeywordKind::Evasive => Keyword::Evasive,
            KeywordKind::Woozy => Keyword::Woozy { n },
            KeywordKind::Durability => Keyword::Durability { n },
            KeywordKind::Fragile => Keyword::Fragile,
            KeywordKind::Unlucky => Keyword::Unlucky { n },
        }
    }
}

pub fn keyword_key(keyword: &Keyword) -> String {
    match keyword.n() {
        Some(n) => format!("{} {}", keyword.kind().as_str(), n),
        None => keyword.kind().as_str().to_string(),
    }
}

pub fn has_keyword(keywords: &[Keyword], kind: KeywordKind) -> bool {
    keywords.iter().any(|k| k.kind() == kind)
}

/// Total Armor across every source (§10.4).
pub fn armor_of(keywords: &[Keyword]) -> i32 {
    keywords.iter().fold(0, |sum, k| match k {
        Keyword::Armor { n } => sum + n,
        _ => sum,
    })
}

/// `{ attack: number; health: number }`: the shape of `CardFace.xStats`, `CardInstance.buffs` and
/// `CardInstance.statsOverride` (TS writes it inline each time).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct AttackHealth {
    pub attack: i32,
    pub health: i32,
}

/// One side of a card: the base form or the radiant form (§5). Spells have no stats; an Animated
/// backrow card (B3.1) prints the attack and health of the Unit it becomes.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CardFace {
    /// B2.7: the face's own type, when it differs from the card's (Classic+ #22 Blood Moon's Radiant
    /// face is a Field Trap). The card's type is its running face's (§5.2). Absent: the card's `type`.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub type_: Option<CardType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub attack: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub health: Option<i32>,
    /// B2.7: "[3X/3X]" stats (Classic+ #69 Buff Billy): the Unit is summoned with `statsOverride` of
    /// these multiples of the X it was played for. The printed `attack`/`health` are then 0/0, as the
    /// Ghoul Token's are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub x_stats: Option<AttackHealth>,
    pub keywords: Vec<Keyword>,
    /// The face's printed text: the base face's §8 cell, or the Radiant face's cell read by §8's
    /// Conventions and written out in full (R277), so a client can print it whole and mark what differs.
    /// A tunable number (`CardDef.params`, B3.4) is written `{key}`, filled in by `fill_params`.
    pub text: String,
    /// ME-GRANT (MD-D13): the Death abilities this face grants, by key, holding the quoted ability of
    /// the face — `meditative-058`'s faces carry `bookDeath`, `meditative-059`'s `fusedBookDeath`.
    /// The instance carries the name and the numbers as plain data; `grants::grant_texts` fills the
    /// text for the view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub grants: Option<IndexMap<String, String>>,
}

string_union! {
    /// Which way a declared number is better for the card's controller (`Param.better`).
    pub enum ParamBetter {
        Up = "up",
        Down = "down",
    }
}

string_union! {
    /// `Param.tunedOn`, the one face a tuning may move a number on: the Radiant face for a number
    /// only it prints (R749), the base face for a number only it prints (R1431).
    pub enum ParamTunedOn {
        Radiant = "radiant",
        Base = "base",
    }
}

string_union! {
    /// `Param.read`, when a declared number is read (R1748000, R3888001): only by a line that runs
    /// once — the card's Cry, its Combo, its Cast on draw, its "When awoken:" or its Evolve — or only
    /// while the card is in a hand or a deck, or in a graveyard. R3888000's table says where a Buff or
    /// a Nerf of such a number is live.
    pub enum ParamRead {
        Cry = "cry",
        Combo = "combo",
        CastOnDraw = "castOnDraw",
        Awaken = "awaken",
        Evolve = "evolve",
        HandOrDeck = "handOrDeck",
        Graveyard = "graveyard",
    }
}

string_union! {
    /// `"base" | "radiant"`: which face of a card (`fillParams`'s `face`, and every reader that
    /// indexes `def[face]`).
    pub enum FaceKind {
        Base = "base",
        Radiant = "radiant",
    }
}

/// B3.4 rule 5: a number on a card that Degrade, Upgrade and KY's Constant may move. The face texts
/// write it as `{key}`; the view carries an instance's current values; scripts read `param(ctx, key)`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Param {
    /// The name the texts write as `{key}`, unique within the card.
    pub key: String,
    /// Its printed value on the base face.
    pub base: i32,
    /// Its printed value on the Radiant face.
    pub radiant: i32,
    /// Which way is better for the card's controller: an Upgrade moves it this way, a Degrade the other.
    pub better: ParamBetter,
    /// How far one Degrade or Upgrade moves it (B3.4: 1 up to 5, 2 for 6–12, a quarter above).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub step: Option<i32>,
    /// It never goes below this (an amount never drops below 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub min: Option<i32>,
    /// It never goes above this (100 for a percentage).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub max: Option<i32>,
    /// R749, R1431: the one face a Degrade, an Upgrade or KY's Constant may move it on, for a number only
    /// that face prints; on the other face it always reads its printed value. Absent, both faces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tuned_on: Option<ParamTunedOn>,
    /// R1430: the power the number belongs to, named by the id of the card's Activate ability that is
    /// that power (#98's stored power name, R103, R752). A Degrade, an Upgrade or KY's Constant reaches
    /// it only while the card has that ability (`ActivationDecl.has`); while it has another, the number
    /// keeps whatever tuning it has, so the power brings it back. Absent, the card's number whatever
    /// power it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub power: Option<String>,
    /// R3888001 (after R1748000's `cry`): when the number is read, where only one kind of line reads
    /// it, so a Nerf or a Buff draws it only where R3888000's table calls that live (KY's Constant
    /// still may). Absent, the card's lasting text reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub read: Option<ParamRead>,
    /// R3888001 (after R2261001): the one face `read` holds on, for a number that face's one kind of
    /// line reads while the other face's lasting text reads it too; on the other face it is read as
    /// lasting text. Absent, every face that writes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub read_on: Option<FaceKind>,
}

impl Param {
    /// `param[face]`: its printed value on that face.
    pub fn on(&self, face: FaceKind) -> i32 {
        match face {
            FaceKind::Base => self.base,
            FaceKind::Radiant => self.radiant,
        }
    }

    /// R3888001: when the number is read on the face `radiant` says the card shows — `read`, unless
    /// `read_on` names the other face, where its lasting text reads it (`None`).
    pub fn read_on_face(&self, radiant: bool) -> Option<ParamRead> {
        match self.read_on {
            Some(FaceKind::Base) if radiant => None,
            Some(FaceKind::Radiant) if !radiant => None,
            _ => self.read,
        }
    }
}

// A tunable number in a face's text (B3.4 rule 5, R482): `{key}` is the number alone ("Deal {damage}
// damage."); `{key|singular|plural}` is the number and the words that agree with it ("Draw
// {draw|card|cards}." prints "Draw 1 card." and "Draw 2 cards."), so a text reads right at every
// value a Degrade or an Upgrade can move it to. `param_placeholders` and `fill_params` scan for
// exactly what the client's regular expression `PARAM_PLACEHOLDER` matches (there is no regex crate
// in the pure crates, SURFACE §3).

/// One placeholder `paramPlaceholders` found: its key and, for the agreeing form, both wordings.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ParamPlaceholder {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub one: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub many: Option<String>,
}

/// One match of `PARAM_PLACEHOLDER` at byte `start` of `text`: its byte span and its groups.
struct PlaceholderMatch<'t> {
    end: usize,
    key: &'t str,
    words: Option<(&'t str, &'t str)>,
}

/// `PARAM_PLACEHOLDER` anchored at `start` (which holds `{`). The key class excludes `|` and `}`, so
/// the key is maximal and needs no backtracking; the agreeing group's two classes exclude `|{}`.
fn placeholder_at(text: &str, start: usize) -> Option<PlaceholderMatch<'_>> {
    let bytes = text.as_bytes();
    let mut at = start + 1;
    if !bytes.get(at).is_some_and(u8::is_ascii_alphabetic) {
        return None;
    }
    let key_start = at;
    at += 1;
    while bytes.get(at).is_some_and(u8::is_ascii_alphanumeric) {
        at += 1;
    }
    let key = &text[key_start..at];
    match bytes.get(at) {
        Some(b'}') => Some(PlaceholderMatch {
            end: at + 1,
            key,
            words: None,
        }),
        Some(b'|') => {
            let word = |from: usize| {
                let mut to = from;
                while bytes.get(to).is_some_and(|b| !matches!(b, b'|' | b'{' | b'}')) {
                    to += 1;
                }
                to
            };
            let one_start = at + 1;
            let one_end = word(one_start);
            if bytes.get(one_end) != Some(&b'|') {
                return None;
            }
            let many_start = one_end + 1;
            let many_end = word(many_start);
            if bytes.get(many_end) != Some(&b'}') {
                return None;
            }
            Some(PlaceholderMatch {
                end: many_end + 1,
                key,
                words: Some((&text[one_start..one_end], &text[many_start..many_end])),
            })
        }
        _ => None,
    }
}

/// Every non-overlapping match, left to right, as `String.prototype.matchAll` with the `g` flag finds them.
fn placeholders(text: &str) -> Vec<(usize, PlaceholderMatch<'_>)> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(offset) = text[at..].find('{') {
        let start = at + offset;
        match placeholder_at(text, start) {
            Some(found) => {
                at = found.end;
                out.push((start, found));
            }
            None => at = start + 1,
        }
    }
    out
}

/// Every placeholder a text writes, in order: its key and, for the agreeing form, both wordings.
pub fn param_placeholders(text: &str) -> Vec<ParamPlaceholder> {
    placeholders(text)
        .into_iter()
        .map(|(_, found)| match found.words {
            None => ParamPlaceholder {
                key: found.key.to_string(),
                one: None,
                many: None,
            },
            Some((one, many)) => ParamPlaceholder {
                key: found.key.to_string(),
                one: Some(one.to_string()),
                many: Some(many.to_string()),
            },
        })
        .collect()
}

/// A face's text with its placeholders filled in: from `values` when given (an instance's current
/// numbers), else from the face's printed values; `{key|singular|plural}` takes the singular wording
/// at 1 and the plural at any other value. Unknown keys are left as written. Pure, so the client, the
/// tests and R277's diff all fill a text the same way.
pub fn fill_params(def: &CardDef, face: FaceKind, values: Option<&IndexMap<String, i32>>) -> String {
    let text = match face {
        FaceKind::Base => &def.base.text,
        FaceKind::Radiant => &def.radiant.text,
    };
    fill_text(text, def, face, values)
}

/// ME-GRANT: `fill_params` over a text that is not the face's own — a granted ability's quoted text,
/// filled with the grant's numbers against the granting card's declarations.
pub fn fill_text(
    text: &str,
    def: &CardDef,
    face: FaceKind,
    values: Option<&IndexMap<String, i32>>,
) -> String {
    let params = match &def.params {
        Some(params) if !params.is_empty() => params,
        _ => return text.to_string(),
    };
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for (start, found) in placeholders(text) {
        out.push_str(&text[copied..start]);
        copied = found.end;
        let Some(param) = params.iter().find(|p| p.key == found.key) else {
            out.push_str(&text[start..found.end]);
            continue;
        };
        let value = values
            .and_then(|v| v.get(found.key).copied())
            .unwrap_or_else(|| param.on(face));
        match found.words {
            None => out.push_str(&value.to_string()),
            Some((one, many)) => {
                out.push_str(&value.to_string());
                out.push(' ');
                out.push_str(if value == 1 { one } else { many });
            }
        }
    }
    out.push_str(&text[copied..]);
    out
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CardDef {
    /// Catalog id, e.g. "core-043"; transient defs (Fuse, Craft a Card) use "t-<n>".
    pub id: String,
    /// §5: "43", token "51.1", shared token "T-rush".
    pub index: String,
    pub name: String,
    pub set: SetName,
    #[serde(rename = "type")]
    pub type_: CardType,
    pub tags: Vec<Tag>,
    pub rarity: Rarity,
    /// B2.5: the rarity a token prints (the Classic+ tokens the designer rated), for the card frame and
    /// the summon sting only. A token's `rarity` stays "Token", so no pool ever finds one by rarity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub printed_rarity: Option<PrintedRarity>,
    /// R1437000: what kind of thing the card is, for its animations only: no rule, pool, query,
    /// validator or AI reads it. A transient definition carries none, so a state that
    /// holds one serializes as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub flavor: Option<Flavor>,
    pub token: bool,
    pub cost: CardCost,
    /// R279: the cards and tokens this card's text names, by id — a name in its base or Radiant text,
    /// alone or plural, or a name before its parenthesis (#95's "Call to Chaos"). A client links each
    /// such name to the card it names. Absent when the text names none. A fused definition's is the
    /// union of its ingredients' (R102).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub refs: Option<Vec<String>>,
    /// B3.4 rule 5: the numbers on this card Degrade, Upgrade and KY's Constant may move.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub params: Option<Vec<Param>>,
    /// R1748001: this Spell or Field Spell deals damage, so a Buff may give it Pierce or Lifesteal
    /// (`TUNE_DAMAGE_KEYWORDS`). Absent on every other card, a fused or crafted definition included.
    /// Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deals_damage: Option<bool>,
    /// R1748002: this Field Spell uses the Plague Counters on itself, so on the field a Buff places one
    /// on it and a Nerf removes one (`TUNE_PLAGUE_STEP`). Absent on every other card, a fused or
    /// crafted definition included. Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub uses_plague: Option<bool>,
    /// R1840000, R2250000: this card is a Resource, a (0) Spell token gained into its player's hand,
    /// with its rarity and its prices. The roll (R1840002) reads `resource.rarity`;
    /// `printedRarity` stays the card frame's alone. Absent on every other card, a fused or crafted
    /// definition included, so a catalog without Resources serializes as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub resource: Option<ResourceDef>,
    /// E36: the non-blank, non-comment lines of this card's script file, imports excluded. Frozen
    /// gameplay data since v0.3.0 (SURFACE §7.5): C+ #44, C+ #45 and Classic #48 read it. Public (the
    /// inspect overlay prints it) and part of the card's patch history (B4.2). Absent while the card
    /// has no script.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub loc: Option<i32>,
    /// R349: this card prints no Radiant form of its own (the Ghoul Token, §7). Its `radiant` face is
    /// the fallback the rule gives it — the base face with its attack and health doubled, the same
    /// keywords and text — and a summon's X/X (`statsOverride`) doubles with it at runtime. Absent on
    /// every card that prints a Radiant form, a fused definition included (R77 sums the ingredients'
    /// Radiant forms). Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub radiant_fallback: Option<bool>,
    /// R179, R468, R469: a fused definition's ingredients, in ingredient order — the definition each
    /// was, and `radiant` when it went into both of the fused forms on its Radiant face ("fuse a random
    /// Radiant card"). Only a Fuse writes it. While the list is short the id spells it out too; past
    /// `FUSED_ID_CAP` the id is a digest of it, and this list is what rebuilds the scripts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub ingredients: Option<Vec<FusedIngredient>>,
    /// R882: a crafted definition's recipe (Meditative #17 True Craft a Card) — what its scripts
    /// rebuild from, as `ingredients` is for a fused one. Only the crafter writes it. Optional and
    /// skipped when absent, so a game that never crafts one serializes, hashes and replays as
    /// before (D14: no golden trace moves).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub craft: Option<crate::wire::craft::CraftRecipe>,
    /// R2195000, R2511001: the Core card a Training Grounds snapshot copied, in the catalogs shipped
    /// from v0.5.5 to v0.5.7 ("core-002" for #41), where one Discover offered at most one of the two
    /// (R2204001). The build's catalog sets it on no card, since a Legacy card is its own card
    /// (R2511001); a replay of a game from those versions folds under its carried catalog (R767000),
    /// which still sets it, so the game's offers are the same. Absent on every other card, so a state
    /// that never holds one serializes, hashes and replays as before (TG4 D11).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub snapshot_of: Option<String>,
    pub base: CardFace,
    pub radiant: CardFace,
}

impl CardDef {
    /// §5.1: a token, by the printed flag or by the tag. §2.6 L3 bans both spellings from a deck.
    pub fn is_token(&self) -> bool {
        self.token || self.tags.contains(&Tag::Token)
    }

    /// `def[face]`.
    pub fn face(&self, face: FaceKind) -> &CardFace {
        match face {
            FaceKind::Base => &self.base,
            FaceKind::Radiant => &self.radiant,
        }
    }
}

/// R179, R469: one ingredient of a fused definition (`CardDef.ingredients`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct FusedIngredient {
    pub def_id: String,
    /// Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub radiant: Option<bool>,
}

/// R1840001: one face's prices for a Resource: what a sale of it fetches, a whole number drawn
/// uniformly from `sell_min` to `sell_max`, and what the Marketplace (#1853) asks for it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ResourcePrice {
    pub sell_min: i32,
    pub sell_max: i32,
    pub buy: i32,
}

/// R1840000–R1840002: what makes a card a Resource (`CardDef.resource`): the rarity the roll reads,
/// and each face's prices.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ResourceDef {
    pub rarity: PrintedRarity,
    pub base: ResourcePrice,
    pub radiant: ResourcePrice,
}

/// `Readonly<Record<string, CardDef>>`, by catalog id, in catalog order.
pub type CardDefs = IndexMap<String, CardDef>;

/// TS `T | T[]`: a query or filter field that takes one value or several.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(untagged)]
pub enum OneOrMany<T> {
    One(T),
    Many(Vec<T>),
}

impl<T: PartialEq> OneOrMany<T> {
    /// The values as a list (`[x].flat()`).
    pub fn as_slice(&self) -> &[T] {
        match self {
            OneOrMany::One(one) => std::slice::from_ref(one),
            OneOrMany::Many(many) => many,
        }
    }

    /// Whether `value` is the one value or among the several (`[x].flat().includes(value)`).
    pub fn includes(&self, value: &T) -> bool {
        self.as_slice().contains(value)
    }
}

/// `{ min?: number; max?: number }`: `TargetFilter.costRange`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct CostRange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub min: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub max: Option<i32>,
}

string_union! {
    /// §10.6. E18 adds: `number` (a number from a fixed range, Classic #18), `answer` (one of a
    /// multiple-choice problem's options, Classic+ #42), `cell` (a board cell, Classic+ #62), `reward`
    /// (a completed quest's reward, Classic #90) and `pick` (a budgeted pick of several cards from a pile,
    /// Classic #44). A mode prompt the other player holds is a `mode` prompt with their id.
    pub enum PromptKind {
        Discover = "discover",
        Target = "target",
        Mode = "mode",
        Mulligan = "mulligan",
        Hand = "hand",
        Zone = "zone",
        Tribute = "tribute",
        Direction = "direction",
        X = "x",
        Embiggen = "embiggen",
        Number = "number",
        Answer = "answer",
        Cell = "cell",
        Reward = "reward",
        Pick = "pick",
        /// ME-CRAFT (Meditative #17, R880): the block editor's answer, a `Selection::Craft`.
        Craft = "craft",
        /// ME-MARKET (Meditative #42, R1000): a night market's deals, one buy, barter or Leave an answer.
        Market = "market",
    }
}

string_union! {
    /// A field row (§3).
    pub enum Row {
        Units = "units",
        Backrow = "backrow",
    }
}

string_union! {
    /// `Zone["z"]`: the name of a zone, without its side, row or lane.
    pub enum ZoneName {
        Hand = "hand",
        Library = "library",
        Graveyard = "graveyard",
        Exile = "exile",
        Field = "field",
        Resolving = "resolving",
        Gone = "gone",
    }
}

/// A zone a card can sit in. Field zones name a side, a row and a lane (§3).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "z", rename_all = "camelCase")]
pub enum Zone {
    Hand {
        player: PlayerId,
    },
    Library {
        player: PlayerId,
    },
    Graveyard {
        player: PlayerId,
    },
    Exile {
        player: PlayerId,
    },
    Field {
        player: PlayerId,
        row: Row,
        lane: i32,
    },
    Resolving {
        player: PlayerId,
    },
    /// R11: a unit token that left the field, or any card that ceased to exist (R86).
    Gone {
        player: PlayerId,
    },
}

impl Zone {
    /// `zone.z`.
    pub fn z(&self) -> ZoneName {
        match self {
            Zone::Hand { .. } => ZoneName::Hand,
            Zone::Library { .. } => ZoneName::Library,
            Zone::Graveyard { .. } => ZoneName::Graveyard,
            Zone::Exile { .. } => ZoneName::Exile,
            Zone::Field { .. } => ZoneName::Field,
            Zone::Resolving { .. } => ZoneName::Resolving,
            Zone::Gone { .. } => ZoneName::Gone,
        }
    }

    /// `zone.player`.
    pub fn player(&self) -> PlayerId {
        match *self {
            Zone::Hand { player }
            | Zone::Library { player }
            | Zone::Graveyard { player }
            | Zone::Exile { player }
            | Zone::Field { player, .. }
            | Zone::Resolving { player }
            | Zone::Gone { player } => player,
        }
    }

    /// The pile zone `{ z, player }` for a name other than "field" (which needs a row and a lane:
    /// `None`).
    pub fn pile(z: ZoneName, player: PlayerId) -> Option<Zone> {
        match z {
            ZoneName::Hand => Some(Zone::Hand { player }),
            ZoneName::Library => Some(Zone::Library { player }),
            ZoneName::Graveyard => Some(Zone::Graveyard { player }),
            ZoneName::Exile => Some(Zone::Exile { player }),
            ZoneName::Resolving => Some(Zone::Resolving { player }),
            ZoneName::Gone => Some(Zone::Gone { player }),
            ZoneName::Field => None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ZoneRef {
    pub player: PlayerId,
    pub row: Row,
    pub lane: i32,
}

string_union! {
    /// `TargetFilter.side`.
    pub enum FilterSide {
        Ally = "ally",
        Enemy = "enemy",
        Any = "any",
    }
}

string_union! {
    /// `TargetFilter.of`: what kind of thing a pick may be.
    pub enum FilterOf {
        Unit = "unit",
        Hero = "hero",
        Backrow = "backrow",
        Hand = "hand",
        Zone = "zone",
        Graveyard = "graveyard",
    }
}

/// Which cards a declared choice may pick (§10.6, R81).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct TargetFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub side: Option<FilterSide>,
    /// `graveyard`: a card in a graveyard on the named side (Classic #54's "on the field or in your graveyard").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub of: Option<Vec<FilterOf>>,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub type_: Option<OneOrMany<CardType>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tags: Option<Vec<Tag>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub not_tags: Option<Vec<Tag>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub exclude_self: Option<bool>,
    /// The card's cost as R65 reads it where it is now (a hand card at its hand cost).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub cost_range: Option<CostRange>,
    /// A unit with damage above 0 (Classic+ #32.1 Execute).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub damaged: Option<bool>,
    /// A card with at least one Plague Counter on it (Classic #78 Mutate Spell).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub plague: Option<bool>,
    /// The name of a predicate in the declaring script's `targetChecks`, for a filter no field above
    /// can say (Classic #32's lane rule, #48's lines of code). Data, so a declaration stays JSON.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub check: Option<String>,
}

string_union! {
    /// `TargetDecl.aim`: whether the pick is beneficial ("help") or harmful ("harm").
    pub enum TargetAim {
        Harm = "harm",
        Help = "help",
    }
}

/// What a card asks for as part of its own play (R81).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct TargetDecl {
    /// `Extract<PromptKind, "target" | "hand" | "zone" | "tribute">`.
    #[cfg_attr(feature = "ts", ts(type = "\"target\" | \"hand\" | \"zone\" | \"tribute\""))]
    pub kind: PromptKind,
    pub min: i32,
    pub max: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub filter: Option<TargetFilter>,
    /// For Tribute: how many tributes the play costs (Sheep Tokens count 2, §6.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub amount: Option<i32>,
    /// The modes this declaration belongs to, when it belongs to some only: the play asks for it only
    /// when one of its chosen modes is listed here, and takes nothing for it otherwise (R90). #24
    /// Efficiency Dividend's target is its damage and heal modes' — "deal X damage to a target; heal a
    /// target 2X" — and its mana mode names none (§8 Conventions).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub for_modes: Option<Vec<String>>,
    /// Whether the target pick is beneficial ("help") or harmful ("harm").
    /// Defaults to "harm". Used by random casts with `targetEnemies` to aim at
    /// friendly targets when beneficial and enemies when harmful (R656).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub aim: Option<TargetAim>,
    /// The play needs this pick: while the board offers fewer than `min` options for it, the play is
    /// refused and `legalActions` never offers it, where R90 would let it play and fizzle (R703, #63
    /// Plastic Surgery). A cast is never refused (R70), so a cast with no option still fizzles.
    /// Only ever `Some(true)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "true"))]
    pub required: Option<bool>,
}

impl TargetDecl {
    /// A declaration of `kind` with `min`/`max` and the filter written as the TS object literal
    /// (`json!({ "side": "enemy", "of": ["unit"] })`; `Value::Null` for none). Panics, naming the
    /// JSON, when the literal is not a `TargetFilter`: a card file's mistake, found by its tests.
    pub fn new(kind: PromptKind, min: i32, max: i32, filter: serde_json::Value) -> TargetDecl {
        let filter = if filter.is_null() {
            None
        } else {
            match serde_json::from_value::<TargetFilter>(filter.clone()) {
                Ok(parsed) => Some(parsed),
                Err(error) => panic!("not a TargetFilter ({error}): {filter}"),
            }
        };
        TargetDecl {
            kind,
            min,
            max,
            filter,
            amount: None,
            for_modes: None,
            aim: None,
            required: None,
        }
    }

    /// `{ kind: "target", min, max, filter }` (SURFACE §7.1).
    pub fn target(min: i32, max: i32, filter: serde_json::Value) -> TargetDecl {
        TargetDecl::new(PromptKind::Target, min, max, filter)
    }

    /// `{ kind: "hand", min, max, filter }`.
    pub fn hand(min: i32, max: i32, filter: serde_json::Value) -> TargetDecl {
        TargetDecl::new(PromptKind::Hand, min, max, filter)
    }

    /// `{ kind: "zone", min, max, filter }`.
    pub fn zone(min: i32, max: i32, filter: serde_json::Value) -> TargetDecl {
        TargetDecl::new(PromptKind::Zone, min, max, filter)
    }

    /// `{ kind: "tribute", min, max, filter }`.
    pub fn tribute(min: i32, max: i32, filter: serde_json::Value) -> TargetDecl {
        TargetDecl::new(PromptKind::Tribute, min, max, filter)
    }
}

/// A choice among fixed options that travels in the play (R81): a mode, a direction, or E18's number
/// (Classic #18's 0 to 10, whose options are the numbers themselves).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct ModeDecl {
    /// `Extract<PromptKind, "mode" | "direction" | "number">`.
    #[cfg_attr(feature = "ts", ts(type = "\"mode\" | \"direction\" | \"number\""))]
    pub kind: PromptKind,
    pub options: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def_with(text: &str, params: Vec<Param>) -> CardDef {
        let face = CardFace {
            type_: None,
            attack: None,
            health: None,
            x_stats: None,
            keywords: vec![],
            text: text.into(),
            grants: None,
        };
        CardDef {
            id: "core-999".into(),
            index: "999".into(),
            name: "Test".into(),
            set: SetName::Core,
            type_: CardType::Spell,
            tags: vec![],
            rarity: Rarity::Common,
            printed_rarity: None,
            flavor: None,
            token: false,
            cost: CardCost::Fixed(1),
            refs: None,
            params: Some(params),
            deals_damage: None,
            uses_plague: None,
            resource: None,
            loc: None,
            radiant_fallback: None,
            ingredients: None,
            craft: None,
            snapshot_of: None,
            base: face.clone(),
            radiant: face,
        }
    }

    fn param(key: &str, base: i32, radiant: i32) -> Param {
        Param {
            key: key.into(),
            base,
            radiant,
            better: ParamBetter::Up,
            step: None,
            min: None,
            max: None,
            tuned_on: None,
            power: None,
            read: None,
            read_on: None,
        }
    }

    #[test]
    fn fill_params_fills_numbers_and_agreeing_words() {
        let def = def_with(
            "Draw {draw|card|cards}. Deal {damage} damage. {nope} {x|a}",
            vec![param("draw", 1, 2), param("damage", 3, 6)],
        );
        assert_eq!(
            fill_params(&def, FaceKind::Base, None),
            "Draw 1 card. Deal 3 damage. {nope} {x|a}"
        );
        assert_eq!(
            fill_params(&def, FaceKind::Radiant, None),
            "Draw 2 cards. Deal 6 damage. {nope} {x|a}"
        );
        let values: IndexMap<String, i32> = [("damage".to_string(), 9)].into_iter().collect();
        assert_eq!(
            fill_params(&def, FaceKind::Base, Some(&values)),
            "Draw 1 card. Deal 9 damage. {nope} {x|a}"
        );
    }

    #[test]
    fn param_placeholders_reads_every_match_in_order() {
        let found = param_placeholders("{a|b{c} {d1} {e|f|g} {9x}");
        assert_eq!(
            found,
            vec![
                ParamPlaceholder {
                    key: "c".into(),
                    one: None,
                    many: None
                },
                ParamPlaceholder {
                    key: "d1".into(),
                    one: None,
                    many: None
                },
                ParamPlaceholder {
                    key: "e".into(),
                    one: Some("f".into()),
                    many: Some("g".into())
                },
            ]
        );
    }

    #[test]
    fn card_costs_and_keywords_round_trip_as_ts_writes_them() {
        for (json, cost) in [
            ("3", CardCost::Fixed(3)),
            ("\"X\"", CardCost::X),
            (
                "{\"base\":2,\"embiggen\":4}",
                CardCost::Embiggen { base: 2, embiggen: 4 },
            ),
        ] {
            assert_eq!(serde_json::from_str::<CardCost>(json).unwrap(), cost);
            assert_eq!(serde_json::to_string(&cost).unwrap(), json);
        }
        let armor: Keyword = serde_json::from_str("{\"kind\":\"Armor\",\"n\":2}").unwrap();
        assert_eq!(armor, Keyword::Armor { n: 2 });
        assert_eq!(keyword_key(&armor), "Armor 2");
        assert_eq!(
            serde_json::to_string(&Keyword::CantAttack).unwrap(),
            "{\"kind\":\"Can't attack\"}"
        );
        assert_eq!(serde_json::to_string(&PlayerId::P2).unwrap(), "\"p2\"");
        let zone = Zone::Field {
            player: PlayerId::P1,
            row: Row::Units,
            lane: 3,
        };
        assert_eq!(
            serde_json::to_string(&zone).unwrap(),
            "{\"z\":\"field\",\"player\":\"p1\",\"row\":\"units\",\"lane\":3}"
        );
    }

    // R1437000: a def with no flavor (every transient one) reads and writes as before.
    #[test]
    fn r1437000_a_def_with_no_flavor_reads_and_writes_without_the_key() {
        let def = def_with("Draw a card.", vec![]);
        let json = serde_json::to_string(&def).unwrap();
        assert!(!json.contains("\"flavor\""), "{json}");
        let read: CardDef = serde_json::from_str(&json).unwrap();
        assert_eq!(read.flavor, None);
        assert_eq!(read, def);
        let fire = CardDef {
            flavor: Some(Flavor::Fire),
            ..def
        };
        let json = serde_json::to_string(&fire).unwrap();
        assert!(json.contains("\"flavor\":\"Fire\""), "{json}");
        assert_eq!(serde_json::from_str::<CardDef>(&json).unwrap(), fire);
        let names: Vec<&str> = Flavor::ALL.iter().map(|flavor| flavor.as_str()).collect();
        assert_eq!(
            names,
            [
                "Physical", "Brute", "Beast", "Fire", "Dark", "Holy", "Nerd", "Tech", "Nature", "Toxic",
                "Snack", "Hustle", "Clout", "Spirit", "Chaos",
            ]
        );
    }

    // R3114000: the set table holds one row per set, in `SetName`'s order, each with its id segment.
    #[test]
    fn r3114000_the_set_table_holds_one_row_per_set_in_set_name_order() {
        assert_eq!(SET_TABLE.len(), SetName::ALL.len());
        for (at, set) in SetName::ALL.iter().enumerate() {
            let row = set_row(*set);
            assert_eq!(row.set, *set, "row {at}");
            assert_eq!(SET_TABLE[at], *row, "row {at}");
            let segment = set
                .as_str()
                .to_lowercase()
                .replace('+', "plus")
                .replace([' ', '-'], "");
            assert_eq!(row.segment, segment, "{set}");
        }
        let mut segments: Vec<&str> = SET_TABLE.iter().map(|row| row.segment).collect();
        segments.sort_unstable();
        segments.dedup();
        assert_eq!(segments.len(), SET_TABLE.len(), "two sets share a segment");
    }

    // R1420, R3114000: the lists read from the set table keep every set's place (appending a row
    // leaves these prefixes as they are), so a seeded pick and an old game's replay stay the same.
    #[test]
    fn r1420_r3114000_every_set_keeps_its_place_in_the_catalog_order() {
        use SetName::*;
        assert_eq!(
            CATALOG_SETS[..7],
            [
                Core,
                Classic,
                ClassicPlus,
                Meditative,
                MeditativePlus,
                Stinkyscape,
                TrainingGrounds
            ]
        );
        assert_eq!(
            SetName::ALL[..9],
            [
                Core,
                Classic,
                ClassicPlus,
                Meditative,
                MeditativePlus,
                Stinkyscape,
                TrainingGrounds,
                Boss,
                BossX
            ]
        );
        let shipped: Vec<SetName> = CATALOG_SETS
            .iter()
            .copied()
            .filter(|set| set_row(*set).stage == SetStage::Shipped)
            .collect();
        assert_eq!(SHIPPED_SETS.to_vec(), shipped);
        assert!(
            CATALOG_SETS
                .iter()
                .all(|set| set_row(*set).stage != SetStage::Held || !set_ships(*set))
        );
        assert_eq!(SINGLE_PLAYER_SETS, [Boss, BossX, InfiniteAssault]);
    }

    // R3535002: the new kinds and tags read and write their printed names (CLAUDE.md rule 3).
    #[test]
    fn r3535002_the_new_kinds_and_tags_read_and_write_their_printed_names() {
        let kinds: Vec<Keyword> = vec![
            Keyword::Evolve,
            Keyword::Burn { n: 2 },
            Keyword::Toxic { n: 3 },
            Keyword::Giga,
            Keyword::Flexible,
            Keyword::Frenzy,
            Keyword::Evasive,
            Keyword::Woozy { n: 1 },
        ];
        let names = [
            "Evolve", "Burn", "Toxic", "GIGA", "Flexible", "Frenzy", "Evasive", "Woozy",
        ];
        for (keyword, name) in kinds.iter().zip(names) {
            assert_eq!(keyword.kind().as_str(), name);
            let json = serde_json::to_value(keyword).expect("keyword serializes");
            assert_eq!(json["kind"], name);
            let back: Keyword = serde_json::from_value(json).expect("keyword reads back");
            assert_eq!(&back, keyword);
        }
        assert_eq!(Keyword::Burn { n: 2 }.n(), Some(2));
        assert_eq!(Keyword::Toxic { n: 3 }.n(), Some(3));
        assert_eq!(Keyword::Woozy { n: 1 }.n(), Some(1));
        assert_eq!(Keyword::Evolve.n(), None);
        assert_eq!(Keyword::Giga.n(), None);
        for tag in [
            Tag::Mindustrial,
            Tag::Mineral,
            Tag::AutomaAlpha,
            Tag::AutomaBeta,
            Tag::AutomaGamma,
            Tag::AutomaDelta,
            Tag::AutomaOmega,
            Tag::AutomaZeta,
            Tag::Paperclip,
        ] {
            let json = serde_json::to_value(tag).expect("tag serializes");
            let back: Tag = serde_json::from_value(json).expect("tag reads back");
            assert_eq!(back, tag);
        }
        assert_eq!(Tag::AutomaAlpha.as_str(), "Automa-α");
        assert_eq!(Tag::AutomaOmega.as_str(), "Automa-Ω");
        assert_eq!(Tag::AutomaZeta.as_str(), "Automa-ζ");
    }

    // R4577000: the Infinite Assault is the set table's row after Stinkyscape+'s, a single-player set
    // held while it was built and opened to `SinglePlayer` by its release (#4597): an open
    // single-player set, in neither the catalog order nor the sets that ship, and no set is held for
    // single-player now. Rows are only appended, so the held Felinors vs Humans set (R5235000) follows it.
    #[test]
    fn r4577000_infinite_assault_opens_as_a_single_player_set() {
        let row = set_row(SetName::InfiniteAssault);
        assert_eq!(
            *row,
            SetRow {
                set: SetName::InfiniteAssault,
                stage: SetStage::SinglePlayer,
                segment: "infiniteassault",
                abbreviation: Some("IA"),
                shadow_ban_share: None,
            }
        );
        assert_eq!(SetName::InfiniteAssault.as_str(), "Infinite Assault");
        assert_eq!(
            SetName::InfiniteAssault as usize,
            SetName::StinkyscapePlus as usize + 1
        );
        assert!(HELD_SINGLE_PLAYER_SETS.is_empty());
        assert!(!CATALOG_SETS.contains(&SetName::InfiniteAssault));
        assert!(!SHIPPED_SETS.contains(&SetName::InfiniteAssault));
        assert!(SINGLE_PLAYER_SETS.contains(&SetName::InfiniteAssault));
        assert!(!set_ships(SetName::InfiniteAssault));
    }

    // R4577001: the Infinite Assault's doctrine tags and Commander read and write their printed
    // names, right after Paperclip; Token stays the union's last tag.
    #[test]
    fn r4577001_the_infinite_assault_tags_read_and_write_their_printed_names() {
        let tags = [
            (Tag::Hallucination, "Hallucination"),
            (Tag::Overclock, "Overclock"),
            (Tag::Batch, "Batch"),
            (Tag::Recursion, "Recursion"),
            (Tag::Jailbreak, "Jailbreak"),
            (Tag::Firewall, "Firewall"),
            (Tag::Scraper, "Scraper"),
            (Tag::Singularity, "Singularity"),
            (Tag::Commander, "Commander"),
        ];
        for (tag, name) in tags {
            assert_eq!(tag.as_str(), name);
            let json = serde_json::to_value(tag).expect("tag serializes");
            assert_eq!(json, name);
            let back: Tag = serde_json::from_value(json).expect("tag reads back");
            assert_eq!(back, tag);
        }
        let paperclip = Tag::ALL
            .iter()
            .position(|tag| *tag == Tag::Paperclip)
            .expect("Paperclip is a tag");
        let after: Vec<Tag> = Tag::ALL[paperclip + 1..paperclip + 1 + tags.len()].to_vec();
        let expected: Vec<Tag> = tags.iter().map(|(tag, _)| *tag).collect();
        assert_eq!(after, expected);
        assert_eq!(Tag::ALL.last(), Some(&Tag::Token));
    }

    // R3114001: a set's shadow-ban ceiling is its share of its non-token cards, rounded down.
    #[test]
    fn r3114001_a_ban_ceiling_is_its_sets_share_of_its_cards_rounded_down() {
        assert_eq!(shadow_ban_ceiling(SetName::Stinkyscape, 175), Some(35));
        assert_eq!(shadow_ban_ceiling(SetName::Stinkyscape, 178), Some(35));
        assert_eq!(shadow_ban_ceiling(SetName::Stinkyscape, 180), Some(36));
        assert_eq!(shadow_ban_ceiling(SetName::Meditative, 102), Some(51));
        assert_eq!(shadow_ban_ceiling(SetName::MeditativePlus, 31), Some(15));
        assert_eq!(shadow_ban_ceiling(SetName::TrainingGrounds, 60), Some(30));
        assert_eq!(shadow_ban_ceiling(SetName::Core, 100), None);
        assert_eq!(shadow_ban_ceiling(SetName::Boss, 10), None);
    }
}
