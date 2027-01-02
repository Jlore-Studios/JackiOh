//! Every rules constant (BUILD §2); the engine hard-codes none. SPEC §11's "decide" rows (R1, R2, R4, R5,
//! R14, R26, R39) flip here; one played at one value only (R1, R9, R14, R36, R39) is asserted at compile time
//! where played, and `crates/scans/tests/acceptance.rs` fails on one no code reads.
//!
//! From `config.ts` (SURFACE §6.4), TS's other numbers (research A §4, rule 9) and the training lanes' gate
//! (SURFACE §14.2); TS constant objects are structs (SURFACE §4.2). Game quantities are `i32` (SURFACE §4.3),
//! Rust bounds `usize`.

use std::ops::Index;

use serde::{Deserialize, Serialize};

use crate::state::MarketShop;
use crate::wire::{
    CardElement, CardType, CraftHatKind, CraftHatPrice, CraftItemKind, CraftItemRow, CraftKeywordPrice,
    CraftVerb, CraftVerbPrice, DuosTeamRules, GlitchOutcome, Keyword, KeywordKind, PrintedRarity, Rarity,
    ResourcePrice, SetName, StarscapeReward, Tag, string_union,
};

/// §2.6, R1705000
pub const DECK_SIZE: i32 = 25;
/// R1705003: §2.6's earlier deck size, for refolding older games.
pub const EARLIER_DECK_SIZE: i32 = 20;
/// R1705000: for an AI seat (§9.9).
pub const MEDIUM_EXTRA_DECK_CARDS: i32 = 5;
/// R1705000: for an AI seat (§9.9).
pub const HARD_EXTRA_DECK_CARDS: i32 = 10;
/// §2.6, §9.4
pub const MAX_COPIES: i32 = 1;
/// §9.4 L1, R252: a Conquest trio; the web's trio editor reads it.
pub const LOADOUT_DECKS: usize = 3;
/// §2.3, R9280000
pub const MAX_MANA: i32 = 5;
/// R9280000: §2.3's before #9280, for refolding older games.
pub const EARLIER_MAX_MANA: i32 = 4;
/// §2.3, R7372001: the most X chosen, or an X-cost card counts; costs are uncapped.
pub const X_CEILING: i32 = 10;
/// R7372001: mana held is uncapped; this only prevents overflow.
pub const MANA_OVERFLOW_GUARD: i32 = 1_000_000_000;
/// §2
pub const HERO_HEALTH: i32 = 30;

/// BUILD M1-T1: §2.1's setup turn, no player's (p1 takes the first, §2.1 step 5), so nothing played then is
/// on its controller's turn (R155, R241).
pub const SETUP_TURN: i32 = 0;
/// §2.5, R2, R389 (B4.3): 30 each, a backstop past idle decks' fatigue (turn 58, §2.4, R3, R2368000) for
/// games that heal or refill.
pub const TURN_CAP_PLAYER_TURNS: i32 = 60;
/// §2.4, R4 (decide): a card drawn or added to a full hand burns; a set hand size (Meditative #79, R1143)
/// replaces it (`query::hand_cap_of`); test fullness with `query::room_in`.
pub const HAND_CAP: i32 = 10;
/// R1143: the largest set hand size (Meditative #79) and the client's layout max.
pub const HAND_CAP_MAX: i32 = 14;

/// §2.1, R2368000: by seat, Hearthstone's split (R1156000 gave both four).
pub const OPENING_DRAW: &[i32] = &[3, 4];

/// §2.1, R244: by seat, dealt after both mulligans, as in Hearthstone.
pub const OPENING_COINS: &[i32] = &[0, 1];
/// §7, R245: The Coin, the one token a rule deals.
pub const COIN_DEF_ID: &str = "core-t-coin";

/// R2652001: a flip reports as a two-sided die (`rolled.sides`).
pub const ROLL_COIN_SIDES: i32 = 2;
/// R2652001: a coin's heads face.
pub const ROLL_HEADS: i32 = 1;
/// R2652001: a coin's tails face.
pub const ROLL_TAILS: i32 = 2;

/// MD-D1 (Meditative #50): a card's games to lead the win-rate table, so new patches crown none; Meditative+
/// #2 shares it (R1183000).
pub const CN_TECH_MIN_GAMES: i32 = 20;

/// R3049001: the 95% Wilson bound's quantile, `STATS_INTERVAL_Z`'s 1.96 in integers.
pub const WIN_RATE_BOUND_Z_NUM: u128 = 49;

/// R3049001: its denominator (49/25 = 1.96).
pub const WIN_RATE_BOUND_Z_DEN: u128 = 25;

/// R3049001: a Wilson bound's unit, rounded down.
pub const WIN_RATE_BOUND_SCALE: u128 = 1_000_000;

/// R3049000: rows kept per end: one past the most a pick passes over, so picks match the whole table's.
pub const WIN_RATE_SNAPSHOT_ENDS: usize = 4;

/// R3538000 (S+ #164): games a row needs, so a new patch's first move no tier.
pub const WIN_RATE_RECORD_MIN_GAMES: i32 = CN_TECH_MIN_GAMES;

/// R3538000 (S+ #164): counted as even.
pub const NO_RECORD_WIN_RATE: f64 = ADJUSTED_WIN_RATE_CENTER;

/// R1183004 (Meditative+ #25): the most shown; `crates/cards/build.rs` reads this line.
pub const CODE_BLOCK_MAX_LINES: usize = 12;

/// R1846000: BUSTED past this (Stinkyscape #109); `crates/cards/build.rs` reads this line.
pub const BUSTED_CODE_LINES: usize = 100;

/// R1846000: complicated past this (S #111); `crates/cards/build.rs` reads this line.
pub const COMPLICATED_CODE_LINES: usize = 60;

/// R5558000: a Simple card's most script code lines (`catalog::Complexity`), counted as
/// `COMPLICATED_CODE_LINES` counts them. `crates/tools/src/card_lists.rs` reads this line.
pub const SIMPLE_LEVEL_CODE_LINES: usize = 20;

/// R5558000: a Standard card's most. Involved runs to `COMPLICATED_CODE_LINES`, Complicated to
/// `BUSTED_CODE_LINES`, Busted past it.
pub const STANDARD_LEVEL_CODE_LINES: usize = 40;

/// R5239009 (FvH #114): a simple card's most (`catalog::is_simple`).
pub const SIMPLE_CODE_LINES: usize = 10;

/// R1183003 (Meditative+ #18): the autopilot's most per turn, an answer counting one, then the turn times out
/// (R79); keeps refilling hands and searches finite.
pub const AUTOPILOT_MAX_ACTIONS: i32 = 30;

/// R1183003: per prompt, on its board copy, in `legal_actions` order.
pub const AUTOPILOT_ANSWERS_TRIED: usize = 8;

/// R1421: these tags' pools also hold their tokens (Prime: a Catalyst's Death shuffles them in; AI:
/// generated). Not Fruit: its five Grapes (`GRAPE_ODDS`, R382) are only in `withTokens`. R1837000: #1837's
/// five tags await a card drawing their pool (Other-Origins is only tokens, Classic+ #32.1 to #32.3).
pub const POOL_TOKEN_TAGS: &[Tag] = &[Tag::Prime, Tag::Ai];

/// R1424: peoples or factions; a card with all is "All Tribes" (Meditative #87). Not tribes: Book, …, Potion
/// (R1178000), Jelly Bean (R1837000), Swarm (R1857000), Resource and Faction (#2521), Token.
pub const TRIBAL_TAGS: &[Tag] = &[Tag::Human, Tag::Felinor, Tag::Ky, Tag::Cn, Tag::Jlockeed];

/// R1176000: granted (R923) with `chinese` set (R1300).
pub const CHINESE_TAG: Tag = Tag::Cn;

/// §3
pub const UNIT_ZONES: i32 = 5;
/// §3
pub const BACKROW_ZONES: i32 = 5;
/// R3546000: lanes a GIGA permanent spans.
pub const GIGA_LANES: i32 = 2;
/// R5865215: unit zones a wide Unit stands in.
pub const WIDE_LANES: i32 = 3;
/// §4.1: the Armor a Unit in Defense Position gains, stacking with printed Armor and auras.
pub const DEFENSE_POSITION_ARMOR: i32 = 1;
/// Classic #18's choices (SPEC §8.6 row 18, BUILD §2), fixed so they reveal no hand or deck.
pub const GLITCH_NUMBERS: &[i32] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

// The Glitch Easter egg (SPEC §7, issue #170; R673–R679).
/// R673: the "… in the System" cards, Classic #18 and #25.
pub const SYSTEM_CARD_DEF_IDS: &[&str] = &["classic-018", "classic-025"];
/// R673, R674: the hidden token a generated card may become.
pub const GLITCH_DEF_ID: &str = "classic-t-glitch";
/// R673: chances of a generated Glitch, in GLITCH_ODDS_DENOMINATOR.
pub const GLITCH_ODDS_PER_SYSTEM_PLAY: i32 = 1;
/// R673: "a 1/10000 chance".
pub const GLITCH_ODDS_DENOMINATOR: i32 = 10000;
// The rare rolls (#8190).
/// R8190001: 0 is GIGA Felinor, 1 a Felinor Token, the rest its pick.
pub const FELINOR_COMPANION_ODDS_DENOMINATOR: i32 = 200;
/// R8190001: its roll's rare summons, in roll order.
pub const FELINOR_COMPANION_RARE_DEF_IDS: [&str; 2] = ["felinorsvshumans-089", "core-t-felinor"];
/// R8190002: Wardrum Blob's odds of Edge of the Universe.
pub const WARDRUM_ESCAPE_ODDS_DENOMINATOR: i32 = 1000;
/// R8190002: Edge of the Universe.
pub const EDGE_OF_THE_UNIVERSE_DEF_ID: &str = "stinkyscape-148-1";
/// R8190003: a Rush Token's odds of being GIGA.
pub const GIGA_RUSH_ODDS_DENOMINATOR: i32 = 1000;
/// R8190003: T-rush.
pub const RUSH_TOKEN_DEF_ID: &str = "core-t-rush";
/// R8190004: an offering's odds of Glitches.
pub const MARKET_GLITCH_ODDS_DENOMINATOR: i32 = 10000;
/// R8190005: a Warhero Token's odds of a Tag.
pub const WARHERO_TAG_ODDS_DENOMINATOR: i32 = 100;
/// R8190005, R8190008: a hidden token.
pub const WARHERO_TAG_DEF_ID: &str = "stinkyscapeplus-t-warhero-token-tag";
/// R8190006: an Auspicious Rock's odds.
pub const COSMIC_JADE_ODDS_DENOMINATOR: i32 = 1000;
/// R8190006, R8190008: the hidden Cosmic Jade.
pub const COSMIC_JADE_DEF_ID: &str = "meditative-039-6";
/// R8190007: the Jade Counter that makes its player a Jade Beauty.
pub const JADE_BECOME_AT: i32 = 100;
/// R8190000: the engine rolls' side streams.
pub const GIGA_RUSH_STREAM: &str = ":giga-rush";
pub const MARKET_GLITCH_STREAM: &str = ":market-glitch";
pub const WARHERO_TAG_STREAM: &str = ":warhero-tag";
/// R8566018.
pub const DRONE_CORE_XXX_STREAM: &str = ":drone-core-xxx";
/// R676: in the issue's order, drawn uniformly.
pub const GLITCH_OUTCOMES: &[GlitchOutcome] = &[
    GlitchOutcome::Reset,
    GlitchOutcome::Swap,
    GlitchOutcome::Boards,
    GlitchOutcome::Void,
];

/// R5 (decide): any unit may attack any enemy unit or hero, subject to Taunt.
pub const LANE_RESTRICTED_ATTACKS: bool = false;
/// R1 (decide): Cry fires only when played from hand or cast by an effect.
pub const CRY_ON_PLAY_ONLY: bool = true;
/// R14 (decide): units and backrow, independent.
pub const ROTATION_RING: &str = "two-rings";
/// R26 (decide): by current cost.
pub const GENN_GREED_EXILES: &str = "odd";
/// R39 (decide): printed stats plus your Felinors' sum.
pub const FIENDER_STATS_MODE: &str = "printed-plus-sum";

/// R3: the Nth draw from an empty library.
pub const FATIGUE_DAMAGE: fn(i32) -> i32 = |n| n;

/// §2.5, R36: per player.
pub const DRAW_OFFERS_PER_TURN: i32 = 1;
/// §2.5, R36: own turns a declined offer blocks its player.
pub const DRAW_OFFER_BLOCK_TURNS: i32 = 3;

/// §6.1 Tradable, R1838000: per player over all Tradable cards, unless an effect sets it
/// (`trade::trades_per_turn_of`).
pub const TRADES_PER_TURN: i32 = 1;
/// §6.1 Tradable, R1838000: in mana, none as designed.
pub const TRADE_COST: i32 = 0;
/// §2.5, R79: prompts one `timeout` answers, so it returns despite a card that keeps asking; the turn runs on
/// to the next expiry.
pub const TIMEOUT_ANSWER_CAP: usize = 500;
/// R5710000: off-turn prompts one action answers.
pub const OFF_TURN_ANSWER_CAP: usize = 500;

/// R28
pub const CALL_TO_CHAOS_CHAIN_CAP: i32 = 20;
/// R58: per draw; the next such card goes to hand uncast.
pub const CAST_ON_DRAW_CHAIN_CAP: i32 = 20;
/// R2067000: per action over all chains, then draws go to hand uncast (as R58's 21st). Each trigger's draw
/// starts a chain (R217), so Classic #64 under #21 with a self-refilling #33 never ended; a library's worth
/// spares the rest.
pub const CAST_ON_DRAW_ACTION_CAP: i32 = LIBRARY_CAP;
/// R3558007: bounded as above: a card returning to its deck casts once per card it could hold.
pub const DECK_CAST_ACTION_CAP: i32 = LIBRARY_CAP;
/// R9131024: per action until nothing it began waits, its answers included; past it a trigger does nothing.
/// Two Units running Radiant Classic #54's Cry otherwise asked for ever.
pub const CRY_TRIGGER_ACTION_CAP: i32 = LIBRARY_CAP;
/// R5865010: Cast on Discard casts per action.
pub const CAST_ON_DISCARD_ACTION_CAP: i32 = LIBRARY_CAP;

/// A number by the face that prints it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ByFace {
    pub base: i32,
    pub radiant: i32,
}

impl ByFace {
    /// `value[radiant ? "radiant" : "base"]`.
    pub const fn on(&self, radiant: bool) -> i32 {
        if radiant { self.radiant } else { self.base }
    }
}

/// §8 #73: the largest hit an Anti-oneshot Armor hero takes.
pub const ANTI_ONESHOT_CAP: ByFace = ByFace { base: 4, radiant: 3 };

/// #84's Armor by version played (R1175000).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HeroArmorPrice {
    pub normal: i32,
    pub embiggened: i32,
}

impl HeroArmorPrice {
    pub const fn on(&self, embiggened: bool) -> i32 {
        if embiggened { self.embiggened } else { self.normal }
    }
}

/// `HERO_ARMOR`'s shape.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HeroArmor {
    pub base: HeroArmorPrice,
    pub radiant: HeroArmorPrice,
}

impl HeroArmor {
    /// `HERO_ARMOR[radiant ? "radiant" : "base"]`.
    pub const fn on(&self, radiant: bool) -> HeroArmorPrice {
        if radiant { self.radiant } else { self.base }
    }
}

/// §8 #84: its hero's Armor (§4.4 step 2) by face and version (R1175000, R81): `normal` at cost 2,
/// `embiggened` at 4.
pub const HERO_ARMOR: HeroArmor = HeroArmor {
    base: HeroArmorPrice {
        normal: 2,
        embiggened: 5,
    },
    radiant: HeroArmorPrice {
        normal: 4,
        embiggened: 10,
    },
};
/// §8 #38, R281: X's multiple per granted Combo to the enemy hero, by the granter's face; one hit.
pub const QUICKSTRIKER_COMBO_MULTIPLE: ByFace = ByFace { base: 1, radiant: 2 };

/// R636: per turn (other Units have one).
pub const WINDFURY_ATTACKS: i32 = 2;

/// R1200 (Meditative #86, ME-RANDOMTARGETS): an `attack`'s target under a Mayor; the engine draws the real
/// one.
pub const RANDOM_ATTACK_TARGET: &str = "random";

/// R21: the pool of Plastic Surgery, Zao Gao, …, never one a unit has; built by R346, R636, R49, R781005
/// (order picks a seeded draw's), R1025000, R1615000, R3551004. No Temporary (R637): fielded cards are never
/// in hand. Keys per `keyword_key`.
pub const RANDOM_KEYWORD_POOL: &[&str] = &[
    "Taunt",
    "Rush",
    "First Strike",
    "Flying",
    "Ranged",
    "Poisonous",
    "Reborn",
    "Divine Shield",
    "Windfury",
    "Cleave",
    "Deft",
    "Lifesteal",
    "Pierce",
    "Trample",
    "Frenzy",
];

/// R349: on a Radiant Unit's base stats when it prints no Radiant form, a summon's X/X too (§7).
pub const RADIANT_FALLBACK_FACTOR: i32 = 2;

/// R348: Heroic Power's X is never chosen (R43).
pub const MIN_CHOSEN_X: i32 = 1;

/// R5482005: with `StaticFlags.x_can_be_zero` (FvH #112), below R348's `MIN_CHOSEN_X`.
pub const LEAST_X_CAN_BE_ZERO: i32 = 0;

/// R25: KY's Math Equation; the index clamps at 11.
pub const FIB: &[i32] = &[0, 1, 1, 2, 3, 5, 8, 13, 21, 34, 55, 89];

pub fn fib(index: i32) -> i32 {
    let clamped = index.clamp(0, FIB.len() as i32 - 1);
    FIB.get(clamped as usize).copied().unwrap_or(0)
}

/// FvH #91: ⌊N·√(log₂ N)⌋ by points N, precomputed so no float runs (FV2 #91).
pub const KY_FFT_DAMAGE: &[i32] = &[0, 0, 2, 3, 5, 7, 9, 11, 13, 16, 18, 20, 22, 25, 27, 29, 32];

/// FvH #91: a larger X reads this row of `KY_FFT_DAMAGE`.
pub const KY_FFT_MAX_POINTS: i32 = 16;

// The table holds one row for each point count from 0 to the cap.
const _: () = assert!(KY_FFT_DAMAGE.len() == KY_FFT_MAX_POINTS as usize + 1);

/// FvH #91: clamped to the table like `fib`.
pub fn ky_fft_damage(points: i32) -> i32 {
    let clamped = points.clamp(0, KY_FFT_MAX_POINTS);
    KY_FFT_DAMAGE.get(clamped as usize).copied().unwrap_or(0)
}

/// R80: rules test fullness via `query::room_in`.
pub const LIBRARY_CAP: i32 = 60;

/// §6.3
pub const FUSE_COST_CAP: i32 = 5;
/// R10343000: `FUSE_COST_CAP`, `TUNE_COST_CAP` and `CRAFT_MAX_COST` before #10343, for refolding older games.
pub const EARLIER_CARD_COST_CAP: i32 = 4;
/// R9157001: then the word its ingredients share ("Fused Felinor").
pub const FUSED_NAME_PREFIX: &str = "Fused ";
/// R9: replacements are drawn before the returned cards are shuffled back.
pub const MULLIGAN_ORDER: &str = "draw-then-shuffle";
/// §10.7: the random policy's, when other actions exist.
pub const AI_END_TURN_PROBABILITY: f64 = 0.1;
/// R90: the most `legalActions` lists per play.
pub const MAX_CHOICE_COMBINATIONS: usize = 64;
/// §9.3: answered nonces remembered for dedupe.
pub const NONCE_HISTORY: usize = 64;

/// §2.4: at start of turn, before any handicap (R183).
pub const DRAWS_PER_TURN: i32 = 1;
/// R3582000: the fewest `fewerOpeningCards` deals, leaving a hand to mulligan (§2.1 step 3).
pub const MIN_OPENING_HAND: i32 = 1;
/// R3582000: `drawEvery`'s default and least.
pub const DRAW_EVERY_TURN: i32 = 1;

/// §9.9, R180: integers ≥ 0 (`drawEvery` > 0). Absent options hash as before.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct Handicap {
    /// R184: exactly what `createGame` requires.
    pub deck_size: i32,
    /// R181: added to the turns-started count before the cap.
    pub mana_bonus: i32,
    /// R181: the most a refresh gives, before persistent modifiers.
    pub mana_cap: i32,
    /// R182: cards added to §2.1's opening draw.
    pub extra_opening_cards: i32,
    /// R183: separate draws after DRAWS_PER_TURN.
    pub extra_draws_per_turn: i32,
    /// R290: in place of HERO_HEALTH; set (lower) only by `AI_TUTORIAL`, so practice tiers hash as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hero_health: Option<i32>,
    /// R2201000: this seat's hero's health floor, set only by `TUTORIAL_HUMAN`; absent, hashes as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hero_floor: Option<i32>,
    /// R2201001: set on either seat, random pools leave out Legendary and Mythic; a pre-final lesson's
    /// (§9.10); absent, hashes as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub pool_hold: Option<bool>,
    /// R2533000 (replacing R2433000's `coreOnly`): plays, sets or casts only TUTORIAL_CARD_SET cards outside
    /// TUTORIAL_BARRED_RARITIES, however obtained; the tutorial opponent's; absent, hashes as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tutorial_cards_only: Option<bool>,
    /// R2433001: copies per card id, for MAX_COPIES; a lesson's seats' (`TUTORIAL_HUMAN`, `AI_TUTORIAL` since
    /// R2533001); absent, hashes as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub deck_copies: Option<i32>,
    /// R2922000: starting Armor, worn as any (§4.4 step 2, R124, R5183000); a dungeon fight's human
    /// (R2922001) and Hardened Shell enemy (§16.3) set it; absent or 0, hashes as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub hero_armor: Option<i32>,
    /// R3582000: cards off the opening draw (§2.1's plus `extraOpeningCards`), down to MIN_OPENING_HAND, for
    /// early dungeon enemies (#3581); absent or 0, hashes as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub fewer_opening_cards: Option<i32>,
    /// R3582000: start-of-turn draws (R183) only when `turnsStarted` is a multiple of this, for early dungeon
    /// enemies (#3581); absent or DRAW_EVERY_TURN, hashes as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub draw_every: Option<i32>,
}

/// R180: a seat with no handicap.
pub const HUMAN_HANDICAP: Handicap = Handicap {
    deck_size: DECK_SIZE,
    mana_bonus: 0,
    mana_cap: MAX_MANA,
    extra_opening_cards: 0,
    extra_draws_per_turn: 0,
    hero_health: None,
    hero_floor: None,
    pool_hold: None,
    tutorial_cards_only: None,
    deck_copies: None,
    hero_armor: None,
    fewer_opening_cards: None,
    draw_every: None,
};

string_union! {
    /// §9.9: the three practice tiers.
    pub enum Difficulty {
        Easy = "easy",
        Medium = "medium",
        Hard = "hard",
    }
}

pub const DIFFICULTIES: &[Difficulty] = &[Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];

/// `AI_DIFFICULTY`'s shape.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct AiDifficulty {
    pub easy: Handicap,
    pub medium: Handicap,
    pub hard: Handicap,
}

impl Index<Difficulty> for AiDifficulty {
    type Output = Handicap;

    fn index(&self, difficulty: Difficulty) -> &Handicap {
        match difficulty {
            Difficulty::Easy => &self.easy,
            Difficulty::Medium => &self.medium,
            Difficulty::Hard => &self.hard,
        }
    }
}

/// §9.9's table (R180), one AI throughout; Easy's is a human's, so stored as none, hashing like any game.
pub const AI_DIFFICULTY: AiDifficulty = AiDifficulty {
    easy: HUMAN_HANDICAP,
    medium: Handicap {
        deck_size: DECK_SIZE + MEDIUM_EXTRA_DECK_CARDS,
        mana_bonus: 1,
        mana_cap: MAX_MANA + 1,
        extra_opening_cards: 1,
        extra_draws_per_turn: 0,
        hero_health: None,
        hero_floor: None,
        pool_hold: None,
        tutorial_cards_only: None,
        deck_copies: None,
        hero_armor: None,
        fewer_opening_cards: None,
        draw_every: None,
    },
    hard: Handicap {
        deck_size: DECK_SIZE + HARD_EXTRA_DECK_CARDS,
        mana_bonus: 1,
        mana_cap: MAX_MANA + 3,
        extra_opening_cards: 1,
        extra_draws_per_turn: 1,
        hero_health: None,
        hero_floor: None,
        pool_hold: None,
        tutorial_cards_only: None,
        deck_copies: None,
        hero_armor: None,
        fewer_opening_cards: None,
        draw_every: None,
    },
};

/// §9.10, R290: the tutorial opponent's, below Easy (R180), dealt by the tutorial, not in `DIFFICULTIES`: its
/// deck (R291), Training Grounds cards bar Legendary and Mythic (R2533000), copies (R2533001), the hand eval
/// (R1012003).
pub const AI_TUTORIAL: Handicap = Handicap {
    deck_size: 12,
    mana_bonus: 0,
    mana_cap: 3,
    extra_opening_cards: 0,
    extra_draws_per_turn: 0,
    hero_health: Some(20),
    hero_floor: None,
    pool_hold: None,
    // R2533000: Training Grounds cards only, no Legendary or Mythic.
    tutorial_cards_only: Some(true),
    // R2533001: of the set's vanilla units, as its human holds.
    deck_copies: Some(TUTORIAL_DECK_COPIES),
    hero_armor: None,
    fewer_opening_cards: None,
    draw_every: None,
};

/// §9.10, R1705005: a human's resources but for its fixed deal's deck (R291), hero floor (R2201000) and
/// copies (R2433001), stored on the seat so a lesson folds as played.
pub const TUTORIAL_HUMAN: Handicap = Handicap {
    deck_size: EARLIER_DECK_SIZE,
    hero_floor: Some(TUTORIAL_HERO_FLOOR),
    deck_copies: Some(TUTORIAL_DECK_COPIES),
    ..HUMAN_HANDICAP
};

/// §9.10, R2433001, R2533001: lesson 1 is mostly Training Grounds' three vanilla Units.
pub const TUTORIAL_DECK_COPIES: i32 = 4;

/// R2533000: what a `tutorialCardsOnly` seat plays from.
pub const TUTORIAL_CARD_SET: SetName = SetName::TrainingGrounds;

/// R2533000: never played by such a seat, tokens by printed rarity (TG #39.1: Legendary).
pub const TUTORIAL_BARRED_RARITIES: &[Rarity] = &[Rarity::Legendary, Rarity::Mythic];

/// §9.10, R2201000: of a lesson's human hero.
pub const TUTORIAL_HERO_FLOOR: i32 = 1;

// ---- Patch v0.2.0 (classic-sets B3–B5), by workstream ----

// ---- v0.2.0: instance data (B3.3 Brittle, B3.4 Degrade and Upgrade) ----

/// B3.3, R385 (B9 #41: t + 2): a Brittle count from player-turn t first ticks at its controller's turn start
/// from t + this, outliving the opponent's next.
pub const BRITTLE_FIRST_TICK_TURNS: i32 = 2;
/// B3.3 rule 2: per start of turn.
pub const BRITTLE_TICK: i32 = 1;
/// B3.3 rule 5, B3.4: one tune of a numbered keyword, Brittle count or X.
pub const TUNE_X_STEP: i32 = 1;
/// B3.4 rule 3: one tune's `costMod` move.
pub const TUNE_COST_STEP: i32 = 1;
/// B3.4 rule 3, R10343000: the most a Degrade lifts a cost to.
pub const TUNE_COST_CAP: i32 = 5;
/// B3.4 rule 3: the least an Upgrade takes a cost to.
pub const TUNE_COST_FLOOR: i32 = 0;
/// B3.4 rule 3 ("by a total of 4"): k from 0 to this goes to attack, the rest to health.
pub const TUNE_STAT_TOTAL: i32 = 4;
/// B3.4 rule 3: "attack floors at 0".
pub const TUNE_ATTACK_FLOOR: i32 = 0;
/// B3.4 rule 3: the least current health a Degrade leaves.
pub const TUNE_HEALTH_FLOOR: i32 = 1;
/// B3.4 rule 3: never removed by a Degrade, as losing them helps: Untributable (R1220), Can't Defend (§8
/// #65.1), Crater (R2657005), Durability, Fragile and Unlucky (R5236005, R5236011, R5236021), Wide
/// (R10308002). Two-Man is no harm, but §6.1 (R10343020) keeps it from every tune.
pub const TUNE_HARMFUL_KEYWORDS: &[KeywordKind] = &[
    KeywordKind::CantAttack,
    KeywordKind::Brittle,
    KeywordKind::Untributable,
    KeywordKind::CantDefend,
    KeywordKind::Crater,
    KeywordKind::Durability,
    KeywordKind::Fragile,
    KeywordKind::Unlucky,
    KeywordKind::Wide,
    KeywordKind::TwoManL,
    KeywordKind::TwoManR,
];
/// R2657005: harmful keywords a Buff may remove, in order; a Nerf never adds the first two. R5236011: a Nerf
/// may add Fragile to a Unit.
pub const TUNE_BUFF_REMOVES: &[KeywordKind] = &[
    KeywordKind::CantAttack,
    KeywordKind::CantDefend,
    KeywordKind::Fragile,
];
/// R5236011: harmful keywords a Nerf may add where live (R3888000), after `TUNE_NERF_HAND_KEYWORDS`; never in
/// R21's pool.
pub const TUNE_NERF_UNIT_KEYWORDS: &[KeywordKind] = &[KeywordKind::Fragile];
/// R2657005: after the row's others.
pub const TUNE_BUFF_ANY_KEYWORDS: &[KeywordKind] = &[KeywordKind::Flashback];
/// R2657005: added to a Unit, Field Spell, Trap or Field Trap, where live (R3888000).
pub const TUNE_NERF_HAND_KEYWORDS: &[KeywordKind] = &[KeywordKind::Crater];
/// R2727000: added to a Unit, Spell or Field Spell (never a Trap or Field Trap) where live (R3888000), after
/// the row's others.
pub const TUNE_BUFF_HAND_KEYWORDS: &[KeywordKind] = &[KeywordKind::Cloaked];
/// R2727001: removed from any card where live (R3888000), beside `TUNE_BUFF_REMOVES`.
pub const TUNE_BUFF_HAND_REMOVES: &[KeywordKind] = &[KeywordKind::Crater];
/// R3888000: act only from a hand (Cloaked, R2577000; a Trade; a Disenchant, R7760020; Temporary), so tuned
/// only in a deck or hand.
pub const TUNE_ACTS_IN_HAND: &[KeywordKind] = &[
    KeywordKind::Cloaked,
    KeywordKind::Tradable,
    KeywordKind::Disenchant,
    KeywordKind::Temporary,
];
/// R3888000: act only at play or entry (Crater's Lock, an Equip, …), so tuned only before it is face-up on
/// the field.
pub const TUNE_ACTS_AT_PLAY: &[KeywordKind] = &[
    KeywordKind::Crater,
    KeywordKind::Equip,
    KeywordKind::Stack,
    KeywordKind::Giga,
    KeywordKind::Woozy,
    KeywordKind::Flexible,
    KeywordKind::TwoManL,
    KeywordKind::TwoManR,
];
/// R3888000: act only on a Unit's entry turn (§4.1), so tuned on the field then, or if Reborn returns it sick
/// (R83).
pub const TUNE_ACTS_ON_ENTRY_TURN: &[KeywordKind] = &[KeywordKind::Rush, KeywordKind::Charge];
/// R3888000: act only from a graveyard (Flashback, R783012), so tuned outside an exile pile, never on a unit
/// token (R11).
pub const TUNE_ACTS_FROM_GRAVEYARD: &[KeywordKind] = &[KeywordKind::Flashback];
/// R1748001: added by a Buff, in order (R2436000 added Immutable).
pub const TUNE_FIELD_SPELL_KEYWORDS: &[KeywordKind] = &[KeywordKind::Indestructible, KeywordKind::Immutable];
/// R1748001: added by a Buff to a Spell or Field Spell with `CardDef.deals_damage`.
pub const TUNE_DAMAGE_KEYWORDS: &[KeywordKind] = &[KeywordKind::Pierce, KeywordKind::Lifesteal];
/// R1748002: a Buff adds, a Nerf takes, on a `CardDef.uses_plague` card.
pub const TUNE_PLAGUE_STEP: i32 = 1;

/// One band of `PARAM_DEFAULT_STEP`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct ParamStepBand {
    pub up_to: i32,
    pub step: i32,
}

/// `PARAM_DEFAULT_STEP`'s shape.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct ParamDefaultStep {
    pub small: ParamStepBand,
    pub medium: ParamStepBand,
    pub large_divisor: i32,
}

/// B3.4 rule 5: by size: 1 to `small.upTo`, 2 to `medium.upTo`, then a rounded quarter (`largeDivisor`), at
/// least 1.
pub const PARAM_DEFAULT_STEP: ParamDefaultStep = ParamDefaultStep {
    small: ParamStepBand { up_to: 5, step: 1 },
    medium: ParamStepBand { up_to: 12, step: 2 },
    large_divisor: 4,
};
/// B3.4 rule 5, R386: the floor of a declared number naming no `min`, an X, a numbered keyword or a Brittle
/// count.
pub const TUNE_MIN_AMOUNT: i32 = 1;
/// R8854000: a set cost's floor, a percentage's cap and the most one step moves a percentage.
pub const TUNE_SET_COST_FLOOR: i32 = 0;
pub const TUNE_PERCENT_MAX: i32 = 100;
pub const TUNE_PERCENT_STEP_MOST: i32 = 10;
/// R5236021: other numbered keywords use `TUNE_MIN_AMOUNT`.
pub const UNLUCKY_TUNED_FLOOR: i32 = 0;
/// R5236000: a use is an `activate`, or a `run_activation` with `spend_use`.
pub const DURABILITY_PER_USE: i32 = 1;
/// R5236001: Activates are refused and a non-Unit leaves the field (R5236002).
pub const DURABILITY_SPENT_OUT: i32 = 0;
/// R5865000, R5865001: Crit X is a chance out of this, less the misses spent.
pub const CRIT_SURE_AT: i32 = 100;
/// R5865000: a crit's multiplier.
pub const CRIT_MULTIPLIER: i32 = 2;

// The Vainglorious rank system (issue #7771, E29; `ranks.rs`)

/// R7771000: "Unranked rk0 {min}".
pub const RANK_MIN: i32 = 0;
/// R7771000: drawn from this to `NATURAL_RANK_MAX`, both included.
pub const NATURAL_RANK_MIN: i32 = 1;
/// R7771000: "A naturally assigned rank is 1-10".
pub const NATURAL_RANK_MAX: i32 = 10;
/// R7771001: "Your units are BOOSTED N ranks": a ranked Field Spell's, by face (VG #209 to #213).
pub const RANK_BOOST: ByFace = ByFace { base: 1, radiant: 3 };
/// R7771004: VG #211's, down on the highest-ranked Unit and up on each other.
pub const RANK_SHIFT_STEP: i32 = 1;
/// R7771003: "Rock Solid rk3": Armor 3.
pub const RANK_BONUS_ARMOR: i32 = 3;
/// R7771003: "Worthy Foe rk4": "Can only take (1) damage at a time", on each hit (§4.4 step 3).
pub const RANK_BONUS_HIT_CAP: i32 = 1;
/// R7771003: "Vainglorious rk10": "All Previous Bonus Effects"; every rank past keeps it.
pub const RANK_BONUS_TOP: i32 = 10;
/// R7771003: where rank 10's "all previous" start (Unranked's is no rank's bonus).
pub const RANK_BONUS_TOP_FROM: i32 = 1;

/// R7771003: held while a bonus aura stands (VG #210 Unit Mastery, #213 Ranked Lobby).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RankBonus {
    /// The keywords the Unit has.
    pub keywords: &'static [Keyword],
    /// "End of turn: Destroy this": its controller's.
    pub destroyed_at_end_of_turn: bool,
    /// "Can only take (N) damage at a time".
    pub hit_cap: Option<i32>,
    /// "After damaging an enemy they are allured".
    pub allures_damaged: bool,
    /// "Always Radiant".
    pub always_radiant: bool,
}

const NO_RANK_BONUS: RankBonus = RankBonus {
    keywords: &[],
    destroyed_at_end_of_turn: false,
    hit_cap: None,
    allures_damaged: false,
    always_radiant: false,
};

/// R7771003: the designer's table by rank; 10 and past are `RANK_BONUS_TOP`'s, every bonus from
/// `RANK_BONUS_TOP_FROM` on (`ranks::bonus_at`).
pub const RANK_BONUSES: [RankBonus; 10] = [
    // Unranked rk0.
    RankBonus {
        destroyed_at_end_of_turn: true,
        ..NO_RANK_BONUS
    },
    // Just Beginning rk1.
    RankBonus {
        keywords: &[Keyword::Fragile],
        ..NO_RANK_BONUS
    },
    // Getting There rk2.
    RankBonus {
        keywords: &[Keyword::Rush],
        ..NO_RANK_BONUS
    },
    // Rock Solid rk3.
    RankBonus {
        keywords: &[Keyword::Armor { n: RANK_BONUS_ARMOR }],
        ..NO_RANK_BONUS
    },
    // Worthy Foe rk4.
    RankBonus {
        hit_cap: Some(RANK_BONUS_HIT_CAP),
        ..NO_RANK_BONUS
    },
    // Got Swagger rk5.
    RankBonus {
        keywords: &[Keyword::Frenzy, Keyword::FirstStrike],
        ..NO_RANK_BONUS
    },
    // Credible Threat rk6.
    RankBonus {
        keywords: &[Keyword::Poisonous, Keyword::Ranged],
        ..NO_RANK_BONUS
    },
    // The Hotness rk7.
    RankBonus {
        allures_damaged: true,
        ..NO_RANK_BONUS
    },
    // Simply Amazing rk8.
    RankBonus {
        keywords: &[
            Keyword::Ranged,
            Keyword::Lifesteal,
            Keyword::Pierce,
            Keyword::Windfury,
        ],
        ..NO_RANK_BONUS
    },
    // Pinnacle of Awesomeness rk9.
    RankBonus {
        always_radiant: true,
        ..NO_RANK_BONUS
    },
];
/// R1160 (Meditative #84, ME-TUNEMULT): no multiplier, each row moves once.
pub const TUNE_MULTIPLIER_NONE: i32 = 1;
/// R1160: the base face's, on Buffs and Nerfs.
pub const VOLATILITY_TUNE_MULTIPLIER: i32 = 2;
/// R1160: the Radiant face's (Nerfs plain).
pub const VOLATILITY_RADIANT_BUFF_MULTIPLIER: i32 = 3;

// ---- v0.2.0: field (B3.1 Animated, E20, E21, E22) ----

// ---- v0.2.0: play pipeline (E1, E11, E12, E15) ----

// play pipeline B (E11, E12, E15; R452–R455): a cast's X is its caster's mana, at least MIN_CHOSEN_X (R348,
// R453); the rest are `params`.

/// B5 E11, R454: for a token-paid graveyard play (Classic #74).
pub const MIN_PLAGUE_PAYMENT: i32 = 1;
/// B5 E11, R454: in mana, per Plague Counter.
pub const PLAGUE_TOKEN_MANA: i32 = 1;
/// §6.1 Flashback, R4285000: a Flashback play's floor after discounts, per embiggen price (#4285); field
/// permission and `graveyardPrice` plays have none.
pub const FLASHBACK_MIN_PRICE: i32 = 1;
/// B5 E12, R452: per random cast, nested casts included (Classic+ #47, #38.1), as R28 and R58 cap theirs.
pub const RANDOM_CAST_CHAIN_CAP: i32 = 20;

/// B5 E4, R451: skipped by the "last face-up card played" record (AI cards, B8), so two Autocompletes can't
/// copy each other forever.
pub const LAST_FACE_UP_SKIPPED_TAGS: &[Tag] = &[Tag::Ai];

// ---- v0.2.0: activate and turn (B3.2, B4.3, E3, E10) ----

/// B3.2 rule 7, R384: "Activate ♾️" uses per ability per turn, so fuzz games end (each ♾️ card also spends a
/// resource); R884000: a tuned "Activate N" past it counts this.
pub const ACTIVATE_UNLIMITED_CAP: i32 = 100;

/// R4079000: caps a doubled or tripled stat (S #119, S #10.2), Core #89's and TG #56's gains (R4423001) and
/// VG+ #22.3's (R9966009).
pub const MULTIPLIED_STAT_CAP: i32 = 999;

// ---- v0.2.0: damage and combat (E5, E6, E35, E37) ----

/// B5 E5, E9, R460: per hit. Traps are spent firing, so backrows bound their chains; this caps a Field Trap.
/// `u32`, as the `EngineSink::converting` counter.
pub const DAMAGE_REDIRECT_CAP: u32 = 2 * BACKROW_ZONES as u32;

/// A mark and its color key (R437).
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct MarkSpec {
    pub mark: &'static str,
    pub color: &'static str,
}

/// B5 E35: in both views (R437).
pub const BERSERK_MARK: MarkSpec = MarkSpec {
    mark: "berserk",
    color: "red",
};

/// R1174000: for Frozen (`added: true`) and thawed (`added: false`), public (R437).
pub const FROZEN_MARK: MarkSpec = MarkSpec {
    mark: "frozen",
    color: "cyan",
};

// ---- Stinkyscape's spell verbs (issue #1848, R1848000–R1848006) ----

/// R1848000 (Stinkyscape #2): a thaw turn (`CardInstance.frozen`) past R2's `TURN_CAP_PLAYER_TURNS`, so only
/// leaving the field or a Vanilla thaws it.
pub const FROZEN_FOREVER: i32 = i32::MAX;
/// R8341003: player-turns from one seat's turn to its next, "Freeze for N turns"'s step.
pub const TURNS_PER_ROUND: i32 = 2;
/// R1848005 (Stinkyscape #120): per melee.
pub const MELEE_MAX_ATTACKS: i32 = 20;
/// R1848006 (Stinkyscape #153): as printed, in percent.
pub const INFLATION_CHANCE: i32 = 15;
/// R1848006, R3142000: per Stimmycheck copy.
pub const INFLATION_CHANCE_STEP: i32 = 5;
/// R3142000, R767000: through v0.5.11r, for the script kept for those replays.
pub const INFLATION_CHANCE_STEP_V0_5_11O: i32 = 10;
/// R1848006: a chance in percent.
pub const INFLATION_ROLL_SIDES: i32 = 100;
/// R1848006: added on a hit.
pub const INFLATION_COST: i32 = 1;

// ---- Stinkyscape's staged Quests (issue #1854, R1854000–R1854004) ----

/// R1854000: open on entry (`QuestMemory.stage` counts from it).
pub const FIRST_QUEST_STAGE: u32 = 1;

// ---- v0.2.0: prompts and generation (E18, E19, E23–E25) ----

// generation (E19, E23–E25):
/// R468: the longest ingredient list a fused id spells (`t-<n>:<a>+<b>`, R179) after `t-<n>:`; past it
/// (Classic+ #74) the id is a digest (`t-<n>:#<hex>`), the definition keeping the list.
pub const FUSED_ID_CAP: usize = 120;
/// R471: the placement multiplier doubling nothing.
pub const PLAGUE_MULTIPLIER_NONE: i32 = 1;
/// R820: no trigger multiplier (Meditative #9, #10).
pub const TRIGGER_EXTRA_NONE: i32 = 0;

// ---- v0.2.0: Core patches (R423, R426–R431) ----
/// R423: distinct, in list order (Core #95, Classic+ #73); the base face rolls one.
pub const CALL_TO_CHAOS_RADIANT_EFFECTS: i32 = 3;

// ---- v0.2.0: Classic+ cards #1–#39 (cards-plus-c) ----
/// R59, §8.7 C+ #32.3: the declared `rounds` (R386), which a tune moves on that card only.
pub const BLADE_STORM_ROUNDS: i32 = 30;
/// C+ #35 (R419): in player-turns.
pub const ROLLBACK_MAX_TURNS: i32 = 3;
/// R419: this turn's snapshot included.
pub const BOARD_HISTORY_DEPTH: i32 = ROLLBACK_MAX_TURNS + 1;

// ---- v0.2.0: Classic+ cards #40–#78 and the AI cards (cards-plus-d) ----

// Classic+ #42 KY's Test (SPEC §8.7, R420, BUILD §2).
string_union! {
    /// R420: a KY's Test difficulty.
    pub enum KyTestDifficulty {
        Easy = "Easy",
        Medium = "Medium",
        Hard = "Hard",
    }
}

/// R420: in the first prompt's order.
pub const KY_TEST_DIFFICULTIES: &[KyTestDifficulty] = &[
    KyTestDifficulty::Easy,
    KyTestDifficulty::Medium,
    KyTestDifficulty::Hard,
];
/// R420: per problem, exactly one right.
pub const KY_TEST_OPTIONS: i32 = 4;
/// R420: per difficulty (a `jackioh-cards` test).
pub const KY_TEST_MIN_PROBLEMS: i32 = 30;

/// `{ min, max }`: an inclusive range.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IntRange {
    pub min: i32,
    pub max: i32,
}

/// R420: a + b's addends, inclusive.
pub const KY_TEST_EASY_ADDENDS: IntRange = IntRange { min: 10, max: 99 };
/// R420: three of these move a + b to its three wrong sums.
pub const KY_TEST_EASY_MISSES: &[i32] = &[1, -1, 2, -2, 10, -10];
/// R2179003: an Easy problem's, for a + b or a − b, inclusive.
pub const KY_TEST_FOUR_DIGIT_OPERANDS: IntRange = IntRange { min: 1000, max: 9999 };
/// R2179003: three of these move its three wrong answers (a column slip).
pub const KY_TEST_FOUR_DIGIT_MISSES: &[i32] = &[1, -1, 10, -10, 100, -100];

// Meditative+ #20 KY's Competition (SPEC §8.9 row 20, R1184000).

/// R1184000: right answers counted; reaching it ends the sequence, summoning the Kenny.
pub const KY_COMPETITION_MAX: i32 = 30;
/// R1563006: from a sequence's first question in a hosted game; then the host answers Stop (R1184001).
pub const KY_COMPETITION_SECONDS: i32 = 60;
/// R1184000: base-face operands, three-digit.
pub const KY_COMPETITION_OPERANDS: IntRange = IntRange { min: 100, max: 999 };
/// R1184000: the Radiant face's, one- and two-digit.
pub const KY_COMPETITION_EASY_OPERANDS: IntRange = IntRange { min: 1, max: 99 };
/// R1184000: three of these move the base face's wrong options (a column slip), never below 0.
pub const KY_COMPETITION_MISSES: &[i32] = &[1, -1, 10, -10, 100, -100];
/// R1184000: the Radiant face's, C+ #42's (R580), never below 0.
pub const KY_COMPETITION_EASY_MISSES: &[i32] = KY_TEST_EASY_MISSES;

/// `KyTestReward.pool`: non-token cards of every set (R380).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KyTestRewardPool {
    pub tags: Option<&'static [Tag]>,
    /// Only ever `Rarity::Legendary`.
    pub rarity: Option<Rarity>,
    pub cost: Option<i32>,
}

/// `KyTestReward.count`: how many, or `"fill"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KyTestRewardCount {
    N(i32),
    /// Up to the hand's room under its cap (`hand_cap_of`).
    Fill,
}

/// R420: a reward a difficulty may roll (BUILD §2 `KY_TEST_REWARDS`): `count` (or `"fill"`) cards, `defId` or
/// random from `pool` (R380; never KY's Test, R387; repeats allowed, R60), at `costOverride`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KyTestReward {
    pub id: &'static str,
    pub label: &'static str,
    pub def_id: Option<&'static str>,
    pub pool: Option<KyTestRewardPool>,
    pub count: KyTestRewardCount,
    pub cost_override: Option<i32>,
}

/// `KY_TEST_REWARDS`'s shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KyTestRewards {
    pub easy: &'static [KyTestReward],
    pub medium: &'static [KyTestReward],
    pub hard: &'static [KyTestReward],
}

impl KyTestRewards {
    /// `KY_TEST_REWARDS[difficulty]`.
    pub const fn of(&self, difficulty: KyTestDifficulty) -> &'static [KyTestReward] {
        match difficulty {
            KyTestDifficulty::Easy => self.easy,
            KyTestDifficulty::Medium => self.medium,
            KyTestDifficulty::Hard => self.hard,
        }
    }
}

const fn pool_of(
    tags: Option<&'static [Tag]>,
    rarity: Option<Rarity>,
    cost: Option<i32>,
) -> Option<KyTestRewardPool> {
    Some(KyTestRewardPool { tags, rarity, cost })
}

/// R420: in printed order, one rolled.
pub const KY_TEST_REWARDS: KyTestRewards = KyTestRewards {
    easy: &[
        KyTestReward {
            id: "coins",
            label: "3 The Coins",
            def_id: Some("core-t-coin"),
            pool: None,
            count: KyTestRewardCount::N(3),
            cost_override: None,
        },
        KyTestReward {
            id: "ky",
            label: "a random (2) Cost KY card",
            def_id: None,
            pool: pool_of(Some(&[Tag::Ky]), None, Some(2)),
            count: KyTestRewardCount::N(1),
            cost_override: None,
        },
        KyTestReward {
            id: "legendary",
            label: "a random Legendary card, which costs (0)",
            def_id: None,
            pool: pool_of(None, Some(Rarity::Legendary), None),
            count: KyTestRewardCount::N(1),
            cost_override: Some(0),
        },
        KyTestReward {
            id: "books",
            label: "2 random Books",
            def_id: None,
            pool: pool_of(Some(&[Tag::Book]), None, None),
            count: KyTestRewardCount::N(2),
            cost_override: None,
        },
    ],
    medium: &[
        KyTestReward {
            id: "fours",
            label: "2 random (4) Cost cards, which cost (1)",
            def_id: None,
            pool: pool_of(None, None, Some(4)),
            count: KyTestRewardCount::N(2),
            cost_override: Some(1),
        },
        KyTestReward {
            id: "books",
            label: "5 random Books",
            def_id: None,
            pool: pool_of(Some(&[Tag::Book]), None, None),
            count: KyTestRewardCount::N(5),
            cost_override: None,
        },
        KyTestReward {
            id: "ky",
            label: "5 random KY cards",
            def_id: None,
            pool: pool_of(Some(&[Tag::Ky]), None, None),
            count: KyTestRewardCount::N(5),
            cost_override: None,
        },
        KyTestReward {
            id: "fill",
            label: "fill your hand with random Books",
            def_id: None,
            pool: pool_of(Some(&[Tag::Book]), None, None),
            count: KyTestRewardCount::Fill,
            cost_override: None,
        },
    ],
    hard: &[KyTestReward {
        id: "gift",
        label: "KY's Gift",
        def_id: Some("classicplus-042-1"),
        pool: None,
        count: KyTestRewardCount::N(1),
        cost_override: None,
    }],
};

// Classic+ #62 KY's Papaya (SPEC §8.7, R422, BUILD §2).
/// R422: y 0 (your backrow) to 3 (their backrow).
pub const PAPAYA_ROWS: i32 = 4;
/// R422: per curve; four fix a cubic, its top degree.
pub const PAPAYA_MAX_CELLS: i32 = 4;
/// R831003: cells per Discover of the curve on the Radiant face.
pub const PAPAYA_OFFERS: i32 = 3;
/// R1704000: random cells per Discover on the base face.
pub const PAPAYA_BASE_OFFERS: i32 = 2;

// Classic+ #65 Two Grapes and #66 Vine of Grapes (SPEC §8.7, R382, BUILD §2).
/// One Grape's chance (`GRAPE_ODDS`).
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub struct GrapeOdds {
    pub def_id: &'static str,
    pub percent: i32,
}

/// R960: tables run worst to best, so Lucky keeps the later draw.
pub type RollOdds = GrapeOdds;

/// R960: Auspicious Rock's (Meditative #39.1, MD-C1); config, not params, adding to 100.
pub const AUSPICIOUS_ROCK_ODDS: &[RollOdds] = &[
    RollOdds {
        def_id: "meditative-039-3",
        percent: 20,
    },
    RollOdds {
        def_id: "meditative-039-2",
        percent: 75,
    },
    RollOdds {
        def_id: "meditative-039-4",
        percent: 5,
    },
];

/// R1106 (MD-D10): the card Meditative #54 shuffles in; unprinted like R673's Glitch odds, adding to 100.
pub const MONEY_MACHINE_ODDS: &[RollOdds] = &[
    RollOdds {
        def_id: "core-t-coin",
        percent: 89,
    },
    RollOdds {
        def_id: "meditative-039-2",
        percent: 10,
    },
    RollOdds {
        def_id: "meditative-039-4",
        percent: 1,
    },
];

/// R5680002 (Stinkyscape++ #17 and #18, the Ice Miners): the Water or Heavy Water an Ice Miner gains, worst to
/// best, so a positive net luck keeps Heavy Water; config, not params, adding to 100. Neither rolls over all
/// Resources (`ResourceDef.rolls`), so this table is the only roll that gives one.
pub const ICE_MINER_ODDS: &[RollOdds] = &[
    RollOdds {
        def_id: "stinkyscapeplusplus-t-water",
        percent: 75,
    },
    RollOdds {
        def_id: "stinkyscapeplusplus-t-heavy-water",
        percent: 25,
    },
];

/// R7776000 (Vainglorious #180.1 to #180.4, the Minions): the Minion every "random Minion" summons, the designer's
/// odds, worst to best (Stabby, Shooty, Big, Captain), so a positive net luck keeps the rarer; config, not
/// params, adding to 100.
pub const MINION_ODDS: &[RollOdds] = &[
    RollOdds {
        def_id: "vainglorious-180-1",
        percent: 40,
    },
    RollOdds {
        def_id: "vainglorious-180-2",
        percent: 40,
    },
    RollOdds {
        def_id: "vainglorious-180-3",
        percent: 15,
    },
    RollOdds {
        def_id: "vainglorious-180-4",
        percent: 5,
    },
];

/// R1180003 (Meditative+ #7 Radiant): per "healing is twice as effective" on a side.
pub const HEAL_MULTIPLIER: i32 = 2;

/// R1180006 (Meditative+ #17): answers per R1180005 chain, then targeted resolutions call nothing; bounds a
/// self-refilling deck.
pub const SPELL_ANSWER_CHAIN_CAP: i32 = 20;

/// R1870002 (Stinkyscape #4.2): Echo repeats one play may give itself (`effects::gain_echo`), bounding a
/// Spell that gains one per resolution.
pub const SELF_ECHO_GAIN_CAP: i32 = 20;

/// R962 (ME-JADE): the Jade Counter summoning Meditative #39.5.
pub const JADE_BEAUTY_AT: i32 = 5;
/// R962: the Jade Counter making its player's Jade Beauties Radiant (ME-JADE).
pub const JADE_ASCEND_AT: i32 = 10;
/// R962: what ME-JADE summons and ascends (Meditative #39.5).
pub const JADE_BEAUTY_DEF_ID: &str = "meditative-039-5";

/// R382: each Grape's chance in percent, worst to best (Rotten < … < Mythic), so Lucky keeps the later.
pub const GRAPE_ODDS: &[GrapeOdds] = &[
    GrapeOdds {
        def_id: "classicplus-065-1",
        percent: 12,
    },
    GrapeOdds {
        def_id: "classicplus-065-2",
        percent: 60,
    },
    GrapeOdds {
        def_id: "classicplus-065-3",
        percent: 20,
    },
    GrapeOdds {
        def_id: "classicplus-065-4",
        percent: 7,
    },
    GrapeOdds {
        def_id: "classicplus-065-5",
        percent: 1,
    },
];

// Classic+ #73 Call to Chaos (SPEC §8.7 row 73, R423).
/// §8.7 row 73 entry 1.
pub const CHAOS_PLUS_FRUITS: i32 = 5;
/// R5700052: §8.7 row 73 entry 2's, before #5700 (`CHAOS_PLUS_EFFECTS_BEFORE_5700`).
pub const CHAOS_PLUS_BOOKS: i32 = 3;
/// §8.7 row 73 entry 4.
pub const CHAOS_PLUS_CLASSIC_CARDS: i32 = 3;
/// §8.7 row 73 entries 1, 2, 4 and 9: a `costOverride`.
pub const CHAOS_PLUS_COST: i32 = 0;
/// §8.7 row 73 entry 5: Buffs (R1320) on each card in hand and deck.
pub const CHAOS_PLUS_UPGRADES: i32 = 2;
/// §8.7 row 73 entry 7: Nerfs (R1320) on each card on the opponent's field and hand.
pub const CHAOS_PLUS_DEGRADES: i32 = 3;

// Meditative #95 Call to Chaos (SPEC §8.8 row 95, R423).
/// §8.8 row 95 entry 1: added to hand (R1242, R3135001).
pub const CHAOS_MED_FUSE_COPIES: i32 = 1;
/// §8.8 row 95 entry 2: random, to hand.
pub const CHAOS_MED_CN_CARDS: i32 = 2;
/// §8.8 row 95 entry 3: random, to hand (R1421).
pub const CHAOS_MED_PRIME_CARDS: i32 = 2;
/// §8.8 row 95 entry 4 (earlier: R3135001, R4154305, R4285005, R5700054).
pub const CHAOS_MED_HERO_ARMOR: i32 = 10;
/// R5700054: before #5700, entry 4's Armor and heal and entry 2's price (`CHAOS_MED_EFFECTS_BEFORE_5700`).
pub const CHAOS_MED_HERO_ARMOR_BEFORE_5700: i32 = 3;
pub const CHAOS_MED_HEAL_BEFORE_5700: i32 = 3;
pub const CHAOS_MED_CN_COST_BEFORE_5700: i32 = 1;
/// R4285005, R767000: entry 4's (`CHAOS_MED_EFFECTS_V0_6_7K`).
pub const CHAOS_MED_HERO_ARMOR_V0_6_7K: i32 = 4;
/// R4285005, R767000: entry 4's (`CHAOS_MED_EFFECTS_V0_6_7K`).
pub const CHAOS_MED_HEAL_V0_6_7K: i32 = 4;
/// R4154305, R767000: entry 4's (`CHAOS_MED_EFFECTS_V0_6_6H`).
pub const CHAOS_MED_HERO_ARMOR_V0_6_6H: i32 = 5;
/// R4154305, R767000: entry 4's (`CHAOS_MED_EFFECTS_V0_6_6H`).
pub const CHAOS_MED_HEAL_V0_6_6H: i32 = 5;
/// §8.8 row 95 entry 6: random, summoned (R1243, R3135001).
pub const CHAOS_MED_ACCLAIMED: i32 = 2;
/// §8.8 row 95 entry 7: on each card bounced (R1244).
pub const CHAOS_MED_NERFS: i32 = 1;
/// §8.8 row 95 entry 1's `costOverride` (R4285005), then entry 2's; entry 3 adds at the printed price
/// (R5700054).
pub const CHAOS_MED_COST: i32 = 1;
pub const CHAOS_MED_CN_COST: i32 = 0;
/// R4285005, R767000: entries 1 to 3's (`CHAOS_MED_EFFECTS_V0_6_7K`, `CHAOS_MED_EFFECTS_V0_6_6H`).
pub const CHAOS_MED_COST_V0_6_7K: i32 = 0;
/// §8.8 row 95 entry 9, R1241: rest-of-game "cast a random Call to Chaos" effects held; a roll at the cap
/// does nothing.
pub const CALL_TO_CHAOS_ETERNAL_CAP: i32 = 3;

// Stinkyscape #150 and #151 Call to Chaos (SPEC §8.10 rows 150 and 151).
/// §8.10 row 151 entries 5 and 8, and row 150 entry 2 before #5700 (R5700057): a `costOverride`.
pub const CHAOS_STINKYSCAPE_COST: i32 = 0;
/// §8.10 row 150 entry 3: random Quests or Wincons summoned (R1882001).
pub const CHAOS_STINKY_FIELD_SPELLS: i32 = 3;
/// §8.10 row 150 entry 8, R1882004: rest-of-game Acclaimed death rules held, as `CALL_TO_CHAOS_ETERNAL_CAP`
/// (R1241).
pub const CHAOS_STINKY_DEATH_WATCH_CAP: i32 = 3;
/// §8.10 row 150 entry 8, R2176001: per player, its terminator (REVIEW A3.6): R28 caps each cast, but each
/// Acclaimed kill starts another.
pub const CHAOS_STINKY_DEATH_WATCH_CASTS_PER_TURN: i32 = 5;
/// §8.10 row 150 entry 6, R5700057: random Human Stinkyscape Units summoned.
pub const CHAOS_STINKY_HUMANS: i32 = 5;
/// §8.10 row 150 entry 8, R5700057: Siva 1s (S #87), before the watch.
pub const CHAOS_STINKY_SIVAS: i32 = 2;
/// §8.10 row 151 entry 2: Drone Corvettes (R3135001; 2 before R5700058).
pub const CHAOS_SCAPE_CORVETTES: i32 = 1;
/// §8.10 row 151 entry 2, R5700058: summoned after the Corvette.
pub const CHAOS_SCAPE_CORVETTE_INTERCEPTORS: i32 = 1;
/// R9131006, R767000: that count before #9131.
pub const CHAOS_SCAPE_CORVETTE_INTERCEPTORS_BEFORE_9131: i32 = 2;
/// §8.10 row 151 entry 6, R9131006: summoned over its caster's zones.
pub const CHAOS_SCAPE_STACKED_INTERCEPTORS: i32 = 8;
/// §8.10 row 151 entry 4: different ones, to hand (R1882006, R9131006).
pub const CHAOS_SCAPE_SYSTEMS: i32 = 2;
/// §8.10 row 151 entry 5: random Starship Pieces (R3135001).
pub const CHAOS_SCAPE_HAND_PIECES: i32 = 3;
/// §8.10 row 151 entry 7: into the Dormant Starship (R1882008, R5700058).
pub const CHAOS_SCAPE_FUSED_PIECES: i32 = 2;
/// §8.10 row 151 entry 8: random, to hand (2 Radiant ones before R5700058).
pub const CHAOS_SCAPE_WEAPONS: i32 = 3;
/// §8.10 row 151 entry 9, R5700058: at the start of each of its caster's turns.
pub const CHAOS_SCAPE_CREDITS: i32 = 20;
/// R5700058, R767000: entries 2, 7 and 8's before #5700.
pub const CHAOS_SCAPE_CORVETTES_BEFORE_5700: i32 = 2;
pub const CHAOS_SCAPE_FUSED_PIECES_BEFORE_5700: i32 = 3;
pub const CHAOS_SCAPE_WEAPONS_BEFORE_5700: i32 = 2;
/// §8.10 row 151 entry 9, R1882009: the Marketplace's Call to Chaos, fixed (R1853005).
pub const CHAOS_SCAPE_LOT_PRICE: i32 = 20;

// Training Grounds #39 Call to Chaos (SPEC §8.11 row 39): printed numbers (R3135000); the `_V0_6_6H` ones are
// `CHAOS_TG_EFFECTS_V0_6_6H`'s (R4154304, R767000).
/// §8.11 row 39 entry 1: base faces.
pub const CHAOS_TG_RUSH_TOKENS: i32 = 2;
/// §8.11 row 39 entry 2: mana (§6.3 Replenish, R364).
pub const CHAOS_TG_REFRESH: i32 = 2;
/// §8.11 row 39 entry 3: random, to hand (R2200000).
pub const CHAOS_TG_CARDS: i32 = 3;
/// §8.11 row 39 entries 3 and 6: a `costOverride`; entry 9's adds cost what they print (R3135000).
pub const CHAOS_TG_CARD_COST: i32 = 1;
/// §8.11 row 39 entry 3: gained after the cards (R3135000).
pub const CHAOS_TG_CARDS_MANA: i32 = 2;
/// §8.11 row 39 entry 4: past max allowed (§2.3; 5 before R5347013).
pub const CHAOS_TG_MANA: i32 = 4;
/// §8.11 row 39 entry 4: cards drawn.
pub const CHAOS_TG_DRAW: i32 = 2;
/// §8.11 row 39 entry 5: random, summoned (R2200000, R5347013).
pub const CHAOS_TG_PERMANENTS: i32 = 3;
/// §8.11 row 39 entry 6: random, to hand.
pub const CHAOS_TG_RADIANT_CARDS: i32 = 2;
/// §8.11 row 39 entry 6: gained after the cards (R3135000).
pub const CHAOS_TG_RADIANT_MANA: i32 = 1;
/// §8.11 row 39 entry 7: Rush Tokens, base faces (2 before R5700055).
pub const CHAOS_TG_ARMY_TOKENS: i32 = 3;
/// R5700055, R767000: entry 7's before #5700 (`CHAOS_TG_EFFECTS_BEFORE_5700`).
pub const CHAOS_TG_ARMY_TOKENS_BEFORE_5700: i32 = 2;
/// §8.11 row 39 entry 9, R2200002, R3135000: adds on caster turns whose count since it resolved is a multiple
/// of this.
pub const CHAOS_TG_EVERY: i32 = 1;
/// §8.11 row 39 entry 9, R2200002: rest-of-game turn-start adds held, its terminator (REVIEW A3.6), as
/// `CALL_TO_CHAOS_ETERNAL_CAP` (R1241).
pub const CHAOS_TG_ALTERNATE_CAP: i32 = 3;
/// R4154304, R767000: entry 1's.
pub const CHAOS_TG_RUSH_TOKENS_V0_6_6H: i32 = 3;
/// R4154304, R767000: entry 2's.
pub const CHAOS_TG_REFRESH_V0_6_6H: i32 = 3;
/// R4154304, R767000: entry 3's.
pub const CHAOS_TG_CARDS_V0_6_6H: i32 = 4;
/// R4154304, R767000: entry 4's.
pub const CHAOS_TG_MANA_V0_6_6H: i32 = 6;
/// R4154304, R767000: entry 5's.
pub const CHAOS_TG_PERMANENTS_V0_6_6H: i32 = 5;
/// R4154304, R767000: entry 7's.
pub const CHAOS_TG_ARMY_TOKENS_V0_6_6H: i32 = 3;
/// R5347013, R767000: entry 4's before #5347 (`CHAOS_TG_EFFECTS_BEFORE_5347`).
pub const CHAOS_TG_MANA_BEFORE_5347: i32 = 5;
/// R5347013, R767000: entry 5's before #5347.
pub const CHAOS_TG_PERMANENTS_BEFORE_5347: i32 = 4;

// §8.12 row 142 S+ #142 Call to Chaos (Mindustrial-Swarm), R3570000–R3570005.
/// §8.12 row 142 entries 1, 2 and 6, R3570000: a `costOverride` (R65), entry 6's absent a `toxopidCost`
/// (R4783032).
pub const CHAOS_MS_CARD_COST: i32 = 0;
/// §8.12 row 142 entry 1: mana, after the Paperclip cards (§6.3 Refresh, R364).
pub const CHAOS_MS_PAPERCLIP_REPLENISH: i32 = 2;
/// §8.12 row 142 entry 3: random Radiant ones, made GIGA.
pub const CHAOS_MS_GIGA_UNITS: i32 = 2;
/// §8.12 row 142 entry 3, R5700056: the least printed cost of those Units (any before #5700).
pub const CHAOS_MS_GIGA_MIN_COST: i32 = 3;
/// §8.12 row 142 entry 5: mana, after the Terminus cards (§6.3 Refresh, R364), absent a `replenish`
/// (R4783032).
pub const CHAOS_MS_TERMINUS_REPLENISH: i32 = 4;
/// §8.12 row 142 entry 8: the launch watch's.
pub const CHAOS_MS_WEAPON_COST: i32 = 2;
/// §8.12 row 142 entry 2, R7619004: of the Units it adds.
pub const CHAOS_MS_UNIT_PRINTED_COST: i32 = 2;
/// §8.12 row 142 entry 2, R7619004: on each added Unit (R1320).
pub const CHAOS_MS_UNIT_BUFFS: i32 = 2;
/// §8.12 row 142 entry 8, R3570004: held for the rest of the game, as `CHAOS_STINKY_DEATH_WATCH_CAP`
/// (R1882004).
pub const CHAOS_MS_LAUNCH_WATCH_CAP: i32 = 3;
/// §8.12 row 142 entry 8, R3570004: per player, its terminator (REVIEW A3.6, R2176001's shape).
pub const CHAOS_MS_LAUNCH_WATCH_ANSWERS_PER_TURN: i32 = 5;

// T-AI-4 Chain of Thought (SPEC §8.7, BUILD §2).
/// T-AI-4: after the first draw, a termination bound.
pub const CHAIN_OF_THOUGHT_REPEATS: i32 = 4;

// ---- TS's numbers outside `config.ts` (rule 9; research A §4), by TS name, each naming its reader ----

/// §10.8, §10.10: recent events carried for animation (`view_for`).
pub const VIEW_EVENT_LIMIT: usize = 32;

/// §7: in Tributes (`play_choices`).
pub const RADIANT_SHEEP_TRIBUTE_VALUE: i32 = 4;
pub const SHEEP_TRIBUTE_VALUE: i32 = 2;

/// §6.3 Discover (`effects::choose`, `effects::last_board`, `subsystems::scorer`).
pub const DISCOVER_OPTIONS: i32 = 3;
/// #2646, R2739000, R7962000: the most a `mode`, `reward` or `answer` prompt may have to be drawn as cards
/// (`view_for`'s `optionCount`).
pub const PROMPT_CARD_OPTION_LIMIT: usize = 6;
/// C+ #29: a `costOverride` (R65) (`effects::last_board`).
pub const LAST_BOARD_CARD_COST: i32 = 0;

/// R3925000, §10.3: events (every `GameEvent`) one interaction (a seat's action, a timeout answer, an
/// autopilot or AI action, an engine-ended turn) may emit before the loop cap stops it (`loop_cap.rs`).
/// Peaks, 2026-11-21 (`JACKIOH_LOOP_PEAK`):
///  - `fuzz --seeds 200`: 455 (Stinkyscape #4.6, seed 23), also `perf --smoke`'s;
///  - `fuzz --handicap` 285, `fuzz --duos` 220, `gate` 278, `golden check` 16.
///
/// R2067000's sixty-cast end of turn emits 523; this is about four times a loopless game's most.
pub const RESOLUTION_EVENT_CAP: usize = 2_000;

/// §4.5 loops until nothing changes; a check still going at `RESOLUTION_EVENT_CAP` passes hits the loop cap
/// first (R3925000), so this is unreachable (`state_check`).
pub const STATE_CHECK_PASS_CAP: usize = RESOLUTION_EVENT_CAP + 1;

/// A drain still parking work hits the loop cap (R3925000) at `RESOLUTION_EVENT_CAP` steps, then drains
/// text-off; past that is unreachable (`work`).
pub const MAX_WORK_STEPS: usize = 2 * RESOLUTION_EVENT_CAP;

/// As `legalActions`'s other combinations (R90) (`prompts`).
pub const MAX_PROMPT_ANSWERS: usize = 256;

/// The most `legalActions` lists for one mulligan (`reduce`).
pub const MAX_MULLIGAN_SUBSETS: usize = 256;

/// R77's, as `FUSE_MIN_INGREDIENTS` (`subsystems::last_boards`).
pub const FUSED_MIN_PARTS: usize = 2;

/// §8 #95: random Units (`subsystems::call_to_chaos`).
pub const CHAOS_UNIT_COUNT: i32 = 3;
pub const CHAOS_UNIT_COST: i32 = 3;
/// §8 #95: since #7203 (R7203008); a hero heal has no cap (§6.3 Heal).
pub const CHAOS_HEAL: i32 = 35;
/// R7203008: its 50 before #7203 (`CHAOS_EFFECTS_BEFORE_7203`), as the Rush Tokens' 3.
pub const CHAOS_HEAL_BEFORE_7203: i32 = 50;
pub const CHAOS_RUSH_TOKENS_BEFORE_7203: i32 = 3;
/// R5700053: its 30 before #5700 (`CHAOS_EFFECTS_BEFORE_5700`), as the next.
pub const CHAOS_HEAL_BEFORE_5700: i32 = 30;
pub const CHAOS_RUSH_TOKENS_BEFORE_5700: i32 = 5;
/// §8 #95: after "draw your whole library".
pub const CHAOS_MANA: i32 = 4;
/// §8 #95: random, to hand, costing 0.
pub const CHAOS_ADDED_CARDS: i32 = 3;
/// §8 #95 and §7: since #7203 (R7203008), of the token's own Radiant face.
pub const CHAOS_RUSH_TOKENS: i32 = 2;
/// §8 #95: for every card in your hand and library.
pub const CHAOS_COST_DISCOUNT: i32 = 2;
/// §8 #95: random Field Spells or Traps, summoned.
pub const CHAOS_BACKROW_CARDS: i32 = 5;

/// Per candidate, each at its strongest price in its first zone, varying targets heroes first (`targetRank`)
/// (`subsystems::scorer`).
pub const SCORER_DRY_RUN_PLAYS: usize = 8;

/// R9665000: about how many cards of its pool one ranking dry-runs in a search's world, evenly spread
/// (`subsystems::scorer::dry_runs_in`): the hundred or so steps `AI_SEARCH.expensive_def_nodes` charges.
pub const SCORER_SEARCH_SAMPLE: usize = 200;

/// R9991000: `SCORER_SEARCH_SAMPLE` inside a dry run or the autopilot's search (R1183003), which no clock ends.
pub const SCORER_NESTED_SAMPLE: usize = 40;

/// R9991002: how far below the best play is still Pareto Optimal, in the judge's points (`AI_EVAL`).
pub const PARETO_CLOSE: f64 = 5.0;

/// R753: Radiant draws this from each deck (`subsystems::hero_power`).
pub const LIFE_TAP_DRAW: i32 = 1;
pub const LIFE_TAP_DAMAGE: i32 = 2;
/// R754: the Radiant face's, to its `"shot"` per use.
pub const STEADY_SHOT_RAISE: i32 = 2;
/// R756: Ping's damage.
pub const PING_DAMAGE: i32 = 1;
/// R757, R5183001: Tank Up is Armor Up's Radiant face.
pub const ARMOR_UP_ARMOR: i32 = 1;
pub const TANK_UP_ARMOR: i32 = 2;
/// R5183001: through #5183, `armor_up_kept_5183`'s defaults for Heroic Power's kept scripts.
pub const ARMOR_UP_ARMOR_KEPT_5183: i32 = 2;
pub const TANK_UP_ARMOR_KEPT_5183: i32 = 4;
/// R758: Lucky is the Radiant face's.
pub const DIE_INSECT_DAMAGE: i32 = 8;
pub const DIE_INSECT_LUCKY: i32 = 1;
/// R759: on each Spell in your hand.
pub const BRAINSTORM_DISCOUNT: i32 = 1;
/// R760: what Pluck's Fruit costs.
pub const PLUCK_COST: i32 = 0;
/// R352: "Discover two (2) Cost or less Units".
pub const STITCHING_INGREDIENTS: i32 = 2;
pub const STITCHING_MAX_COST: i32 = 2;
/// R3551002 (S01): each of the thirteen powers costs (1) less than the kept v0.5.13g script's; End Times
/// costs (10), its End of Turn cut (1), Radiant (2).
pub const HERO_POWER_DISCOUNT: i32 = 1;
pub const POWERS_THROUGH_V0_5_13G: usize = 13;
pub const END_TIMES_COST: i32 = 10;
pub const END_TIMES_CUT: i32 = 1;
pub const END_TIMES_RADIANT_CUT: i32 = 2;

/// A playout is one turn, so this sits far above any, stopping a hand-refilling card spinning forever (BUILD
/// M3-T7) (`subsystems::ai_policy`).
pub const AI_PLAYOUT_STEP_CAP: usize = 500;

/// E: a Combo-Index's start (§8 #93) (`subsystems::combo_index`).
pub const FIRST_GRADE: i32 = 1;
/// Random different hand cards (§8 #93).
pub const GRADE_D_CARDS: i32 = 2;
pub const GRADE_D_DISCOUNT: i32 = 1;
/// To the enemy hero, with Lifesteal (§8 #93).
pub const GRADE_A_DAMAGE: i32 = 8;

/// R77: Craft a Card fuses two or three, #85 two (`subsystems::fuse`).
pub const FUSE_MIN_INGREDIENTS: usize = 2;
/// R874000: per fusion, ingredients counting their parts (`subsystems::fuse::fused_card_count`). Meditative
/// #95's hand plus two copies (R1242) triples on re-fusing; past this none is made, as R28 caps Call to
/// Chaos. A full `HAND_CAP` hand fused, then with its copies and seven more, holds 37.
pub const FUSED_CARDS_CAP: usize = 64;
/// R5560000: the fewest cards a `simplest` fuse draws from (`catalog::simplest_level`).
pub const FUSE_SIMPLEST_MIN_POOL: usize = 1;

/// §8 #99: the result's `costOverride` (R65) (`subsystems::fuse`).
pub const CRAFTED_CARD_COST: i32 = 0;

// ---- Meditative #42's night market (ME-MARKET, `subsystems::night_market`) ----

/// R1000: per printed mana out of play (R65: X counts 0, an embiggen card its base).
pub const YUAN_PER_COST: i32 = 10;
/// R1000: per step of `YUAN_RARITY_RANKS`.
pub const YUAN_PER_RARITY: i32 = 5;
/// R1000, R1001: on a Radiant card's price, bought or bartered.
pub const YUAN_RADIANT_MULTIPLIER: i32 = 2;
/// R1000: tokens by printed rarity, unprinted AI cards Common.
pub const YUAN_RARITY_RANKS: &[(Rarity, i32)] = &[
    (Rarity::Common, 1),
    (Rarity::Rare, 2),
    (Rarity::Epic, 3),
    (Rarity::Legendary, 4),
    (Rarity::Mythic, 5),
];
/// R1000: random CN cards, all different.
pub const NIGHT_MARKET_CN_LOTS: i32 = 3;
/// R1000: Auspicious Rocks (M #39.1).
pub const NIGHT_MARKET_ROCK_LOTS: i32 = 2;
/// R1000: the stall's random AI generated card.
pub const NIGHT_MARKET_AI_LOTS: i32 = 1;
/// R7780005.
pub const ITEM_SHOP_ITEM_LOTS: i32 = 5;
pub const ITEM_SHOP_REFORGER_LOTS: i32 = 1;
pub const ITEM_SHOP_REFORGER_PRICE: i32 = 5;

// ---- Stinkyscape's Resources and Credits (#1840, `resources`) ----

/// R1840002: "Gain a random Resource" rolls a pool rarity by these (of 100), then a Resource of it uniformly.
pub const RESOURCE_RARITY_ODDS: &[(PrintedRarity, i32)] = &[
    (PrintedRarity::Common, 55),
    (PrintedRarity::Rare, 25),
    (PrintedRarity::Epic, 14),
    (PrintedRarity::Legendary, 5),
    (PrintedRarity::Mythic, 1),
];

// ---- Stinkyscape's Marketplace (#1853, R1853000–R1853005; docs/stinkyscape-set.md ST3) ----

/// R1853001: what one `MarketLot` draws from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarketPool {
    /// The ids named, those the catalog holds.
    Ids(&'static [&'static str]),
    /// R3571001: those the catalog holds of an open set (`catalog::set_is_open`, R1420): the AI lot's.
    OpenIds(&'static [&'static str]),
    /// Its non-token cards, in catalog order.
    Set(SetName),
    /// R1881006, R7580000: the non-token cards printing `keyword` on their base face, in catalog order.
    SetsKeyword {
        sets: &'static [SetName],
        keyword: KeywordKind,
    },
    /// R3869004: cards of open `sets` (`catalog::set_is_open`, R1420), tokens only if `tokens` else none, in
    /// catalog order; with `name`, those whose English name holds (`(text, true)`) or lacks (`(text, false)`)
    /// it, as `nameContains` (R3558005). Later printings join.
    Tagged {
        sets: &'static [SetName],
        tag: Tag,
        tokens: bool,
        name: Option<(&'static str, bool)>,
    },
}

/// R1853001, R2250002: `count` is its draw weight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketLot {
    pub pool: MarketPool,
    pub count: i32,
}

/// R7580000: the three Stinkyscape sets.
pub const MARKETPLACE_STINKYSCAPE_SETS: &[SetName] = &[
    SetName::Stinkyscape,
    SetName::StinkyscapePlus,
    SetName::StinkyscapePlusPlus,
];
/// R7580000: the sets that print Launchers and Miners.
pub const MARKETPLACE_LAUNCHER_AND_MINER_SETS: &[SetName] =
    &[SetName::Stinkyscape, SetName::StinkyscapePlusPlus];
/// R3869004, R7580000: Weapon-tagged cards bar Launchers.
pub const MARKETPLACE_WEAPONS: MarketPool = MarketPool::Tagged {
    sets: MARKETPLACE_STINKYSCAPE_SETS,
    tag: Tag::Weapon,
    tokens: false,
    name: Some((MARKETPLACE_LAUNCHER_NAME, false)),
};
/// R1881006, R7580000: Stinkyscape #23, #24, then #166, #167.
pub const MARKETPLACE_DISRUPTORS_AND_PROBES: &[&str] = &[
    "stinkyscape-023",
    "stinkyscape-024",
    "stinkyscape-166",
    "stinkyscape-167",
];
/// R1881006, R7580000: cards printing it on their base face.
pub const MARKETPLACE_STARSHIP_PIECES: MarketPool = MarketPool::SetsKeyword {
    sets: MARKETPLACE_STINKYSCAPE_SETS,
    keyword: KeywordKind::StarshipPiece,
};
/// R5680001, R7580000: S #62 to #66, S++ #13 to #18.
pub const MARKETPLACE_MINERS: MarketPool = MarketPool::Tagged {
    sets: MARKETPLACE_LAUNCHER_AND_MINER_SETS,
    tag: Tag::Miner,
    tokens: false,
    name: None,
};
/// R3869004: Stinkyscape's (#27 to #36).
pub const MARKETPLACE_DRONE_CORES: MarketPool = MarketPool::Tagged {
    sets: &[SetName::Stinkyscape],
    tag: Tag::DroneCore,
    tokens: false,
    name: None,
};
/// R3869004: held by a Launcher's name (Stinkyscape #140 to #143).
pub const MARKETPLACE_LAUNCHER_NAME: &str = "Launcher";
/// R3869004, R7580000: Weapons with `MARKETPLACE_LAUNCHER_NAME` (S #140 to #143, S++ #4 to #6).
pub const MARKETPLACE_LAUNCHERS: MarketPool = MarketPool::Tagged {
    sets: MARKETPLACE_LAUNCHER_AND_MINER_SETS,
    tag: Tag::Weapon,
    tokens: false,
    name: Some((MARKETPLACE_LAUNCHER_NAME, true)),
};
/// R1881006, R3571001, R3869004: tokens of Stinkyscape (ST15) and Stinkyscape+ (SP7), each once its set is
/// open.
pub const MARKETPLACE_AI_CARDS: MarketPool = MarketPool::Tagged {
    sets: &[SetName::Stinkyscape, SetName::StinkyscapePlus],
    tag: Tag::Ai,
    tokens: true,
    name: None,
};
/// R1881006: an S21 lot.
const fn card_lot(pool: MarketPool, count: i32) -> MarketLot {
    MarketLot { pool, count }
}

/// R1853001, R2250002, R7580000: ten lots, weighted by count (21 in all) in each turn-start offer draw: each
/// set's catch-all by its size, so a plain card of any of the three is as likely, then the families. Tests
/// swap it (`testkit::register_marketplace_table`).
pub const MARKETPLACE_TABLE: &[MarketLot] = &[
    card_lot(MarketPool::Set(SetName::Stinkyscape), 4),
    card_lot(MarketPool::Set(SetName::StinkyscapePlus), 4),
    card_lot(MarketPool::Set(SetName::StinkyscapePlusPlus), 1),
    card_lot(MARKETPLACE_STARSHIP_PIECES, 3),
    card_lot(MARKETPLACE_WEAPONS, 3),
    card_lot(MARKETPLACE_LAUNCHERS, 1),
    card_lot(MARKETPLACE_DRONE_CORES, 1),
    card_lot(MARKETPLACE_MINERS, 1),
    card_lot(MarketPool::Ids(MARKETPLACE_DISRUPTORS_AND_PROBES), 2),
    card_lot(MARKETPLACE_AI_CARDS, 1),
];
/// R2250002, R3047000: rolled per player at turn start.
pub const MARKETPLACE_OFFERS_PER_TURN: i32 = 4;
/// R10343017: a Marketplace contract, which Discovers a card costing `least_cost` to `most_cost` (`None`: or more).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketContract {
    pub def_id: &'static str,
    /// Credits; `MARKETPLACE_RADIANT_PRICE_MULTIPLIER` times as many in Radiant mode.
    pub price: i32,
    /// How many of it each turn offers, a lot each.
    pub lots: i32,
    pub least_cost: i32,
    pub most_cost: Option<i32>,
}

/// R10343017: one shop of the Marketplace: its page, its contracts' sets and those it offers every turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketShelf {
    pub shop: MarketShop,
    pub sets: &'static [SetName],
    pub contracts: [MarketContract; 4],
}

/// R10343017: a cheap, a professional, an elite and a supreme one.
const fn market_contracts(def_ids: [&'static str; 4]) -> [MarketContract; 4] {
    const fn contract(
        def_id: &'static str,
        price: i32,
        lots: i32,
        least_cost: i32,
        most_cost: Option<i32>,
    ) -> MarketContract {
        MarketContract {
            def_id,
            price,
            lots,
            least_cost,
            most_cost,
        }
    }
    [
        contract(def_ids[0], 18, 2, 0, Some(1)),
        contract(def_ids[1], 36, 1, 2, Some(3)),
        contract(def_ids[2], 60, 1, 4, Some(5)),
        contract(def_ids[3], 100, 1, 6, None),
    ]
}

/// R10343017: the Marketplace's shops: Stinkyscape's, always open, and Vainglorious's, open to a player once a
/// card adds a set of its to their Marketplace (R7769003, R7769004).
pub const MARKETPLACE_SHELVES: [MarketShelf; 2] = [
    MarketShelf {
        shop: MarketShop::Stinkyscape,
        sets: MARKETPLACE_STINKYSCAPE_SETS,
        contracts: market_contracts([
            "stinkyscape-t-cheap-contract",
            "stinkyscape-t-professional-contract",
            "stinkyscape-t-elite-contract",
            "stinkyscape-t-supreme-contract",
        ]),
    },
    MarketShelf {
        shop: MarketShop::Vainglorious,
        sets: &[SetName::Vainglorious, SetName::VaingloriousPlus],
        contracts: market_contracts([
            "vainglorious-t-cheap-covenant",
            "vainglorious-t-professional-covenant",
            "vainglorious-t-elite-covenant",
            "vainglorious-t-supreme-covenant",
        ]),
    },
];
/// R10343018: how many times as likely as another card a Stinkyscape contract offers a Starship Piece.
pub const MARKETPLACE_PIECE_WEIGHT: i32 = 3;
/// R10343018: and a Warp Disruptor.
pub const MARKETPLACE_DISRUPTOR_WEIGHT: i32 = 15;
/// S #23, #24.
pub const MARKETPLACE_DISRUPTORS: &[&str] = &["stinkyscape-023", "stinkyscape-024"];
/// R10343018: a cheap contract offers one at most.
pub const MARKETPLACE_PROBES: &[&str] = &["stinkyscape-166", "stinkyscape-167"];
/// R10343018: the percent chance a cheap contract offers one of them.
pub const MARKETPLACE_PROBE_PERCENT: i32 = 50;
/// R10232001: a rolled offer asks no less than its player's Credits less this.
pub const MARKETPLACE_OFFER_FLOOR_GAP: i32 = 30;
/// R7769020 (VG #98 ICE), §14.3: `jackioh-shared`'s `PACK_SLOTS`, which its test holds equal (the engine
/// cannot reach the economy, CLAUDE.md rule 4).
pub const CARD_PACK_SLOTS: usize = 5;
/// R7769020, §14.3, R1339000: what a slot's weights are out of: one draw below it (`TIER_WEIGHT_TOTAL`).
pub const CARD_PACK_TIER_TOTAL: i32 = 1000;
/// R7769020, §14.3: rarest first, Common the fallback taking what is left, so 600 (`CARD_TIER_WEIGHTS`).
pub const CARD_PACK_TIER_WEIGHTS: &[(PrintedRarity, i32)] = &[
    (PrintedRarity::Mythic, 10),
    (PrintedRarity::Legendary, 20),
    (PrintedRarity::Epic, 70),
    (PrintedRarity::Rare, 300),
];
/// R7769020, §14.3: `PACK_FLOORED_SLOT`.
pub const CARD_PACK_FLOORED_SLOT: usize = 0;
/// R7769020, §14.3 (`PACK_FLOOR_RARITY`): every pack holds a Rare or better.
pub const CARD_PACK_FLOOR_RARITY: PrintedRarity = PrintedRarity::Rare;
/// R7769021, §14.4: thresholds in packs, Mythic first, the order forces are made in (`PITY_MYTHIC_PACKS`,
/// `PITY_LEGENDARY_PACKS`, `PITY_EPIC_PACKS`).
pub const CARD_PACK_PITY_PACKS: &[(PrintedRarity, i32)] = &[
    (PrintedRarity::Mythic, 30),
    (PrintedRarity::Legendary, 20),
    (PrintedRarity::Epic, 10),
];

/// R7769004 (VG #172 Crystal Miner): what a set added to a player's Marketplace rolls as, a set catch-all's
/// (Stinkyscape's and Stinkyscape+'s).
pub const MARKETPLACE_ADDED_SET_LOT_COUNT: i32 = 4;
/// R2250002: copies of each rolled offer, its owner's to buy.
pub const MARKETPLACE_OFFER_STOCK: i32 = 1;
/// R1853002, R3047000: up to `MARKETPLACE_FULL_PRICE_MANA`.
pub const MARKETPLACE_CREDITS_PER_MANA: i32 = 10;
/// R1853002: the cost through which mana is priced at `MARKETPLACE_CREDITS_PER_MANA`.
pub const MARKETPLACE_FULL_PRICE_MANA: i32 = 4;
/// R1853002, R3047000: past `MARKETPLACE_FULL_PRICE_MANA`.
pub const MARKETPLACE_CREDITS_PER_MANA_PAST: i32 = 15;
/// R3047000: Credits a card costing (1) or more asks before its mana: (1) is 5 + 10 = 15.
pub const MARKETPLACE_PRICE_BASE: i32 = 5;
/// R1853002, R3047000: the price of a (0) card.
pub const MARKETPLACE_ZERO_COST_PRICE: i32 = 8;
/// R3951003: of the price above, on a rolled card, to the nearest Credit ("~8% more").
pub const MARKETPLACE_MARKUP_PERCENT: i32 = 108;
/// R3047001: a cost override (R65), as Credits paid for it.
pub const MARKETPLACE_BOUGHT_COST: i32 = 0;
/// R1853001: per lot.
pub const MARKETPLACE_RADIANT_CHANCE: f64 = 0.2;
/// R1853002: a Radiant lot's price, as a multiple of its base face's.
pub const MARKETPLACE_RADIANT_PRICE_MULTIPLIER: i32 = 2;
/// R1853002: the per-turn drift is the base over this, rounded down.
pub const MARKETPLACE_PRICE_SPREAD_DIVISOR: i32 = 10;
/// R3047002: per offer, rerolled per Buff that lands.
pub const MARKETPLACE_BUFF_CHANCE: f64 = 0.2;
/// R3047002: Buffs per offer (R7580001: none is Nerfed).
pub const MARKETPLACE_TUNE_MAX: i32 = 8;
/// R3047002: per Buff, of the price before it.
pub const MARKETPLACE_BUFF_PRICE_PERCENT: i32 = 120;
/// R1853005, R2250002: of an effect-added lot, renewed at its owner's turn start.
pub const MARKETPLACE_FIXED_LOT_STOCK: i32 = 1;
/// R4410000, R4154206: a Credits-paying card's (`paysCredits`, Stinkyscape #89) per-turn quote range on its
/// base face, also drawn by its play or discard while the Marketplace is closed: a Rare Resource's 3 to 10,
/// raised three times (#4154, R4440001, R5347011). Named for its old hand sale (R1861000); `buy` is unread.
pub const HAND_SALE_PRICE: ResourcePrice = ResourcePrice {
    sell_min: 7,
    sell_max: 21,
    buy: 0,
};
/// R4410000, R4154206, R4440001, R5347011, R5524001: twice the base face's at each end.
pub const HAND_SALE_RADIANT_PRICE: ResourcePrice = ResourcePrice {
    sell_min: 14,
    sell_max: 42,
    buy: 0,
};

// ---- Stinkyscape #148's starscape map (#1847, R1847000–R1847002, `subsystems::starscape`) ----

/// R1847000, R1847001: a map's nodes, the edge last.
pub const STARSCAPE_EDGE_TRAVELS: i32 = 20;
/// R1847002: the Radiant face's first each turn is free.
pub const STARSCAPE_TRAVEL_MANA: i32 = 1;
/// R1847000, R1847001: each reward before the edge and its amount; `STARSCAPE_CHART` picks them, Mana only on
/// maps charted before #5347 (R5347010).
pub const STARSCAPE_REWARDS: &[(StarscapeReward, i32)] = &[
    (StarscapeReward::Heal, 3),
    (StarscapeReward::Draw, 1),
    (StarscapeReward::Mana, 1),
    (StarscapeReward::Damage, 2),
    (StarscapeReward::Asteroid, STARSCAPE_ASTEROID_RESOURCES),
];
/// R1847000, R5347010: drawn uniformly by a node before the edge; no mana since #5347.
pub const STARSCAPE_CHART: &[StarscapeReward] = &[
    StarscapeReward::Heal,
    StarscapeReward::Draw,
    StarscapeReward::Damage,
];
/// R8566017: per map; they sum to `STARSCAPE_EDGE_TRAVELS` − 1.
pub const STARSCAPE_DEALT_NODES: &[(StarscapeReward, i32)] = &[
    (StarscapeReward::Empty, 7),
    (StarscapeReward::Asteroid, 3),
    (StarscapeReward::Heal, 3),
    (StarscapeReward::Draw, 3),
    (StarscapeReward::FriendlyDrone, 1),
    (StarscapeReward::JadeComet, 1),
    (StarscapeReward::SpiceCrate, 1),
];
/// R8566017.
pub const STARSCAPE_ANCIENT_FLEET_ODDS_DENOMINATOR: i32 = 1000;
/// R8566017: Asteroids.
pub const STARSCAPE_ASTEROID_RESOURCES: i32 = 1;
/// R8566017: Spice Crate.
pub const STARSCAPE_SPICE_COST: i32 = 0;
/// R8566017: Friendly Drone.
pub const STARSCAPE_DRONE_DEF_ID: &str = "stinkyscape-t-drone-interceptor";
/// R8566017: Jade Comet.
pub const STARSCAPE_JADE_COMET_DEF_ID: &str = "meditative-039-1";
/// R8566017: Spice Crate.
pub const STARSCAPE_SPICE_DEF_ID: &str = "stinkyscape-089";
/// R8566017, R8566018.
pub const ANCIENT_FLEET_MAP_DEF_ID: &str = "stinkyscape-t-map-to-the-ancient-fleet";
/// R8566018.
pub const DRONE_CORE_XXX_DEF_ID: &str = "stinkyscape-t-drone-core-xxx";
/// R8566018.
pub const DRONE_CORE_XXX_ODDS_DENOMINATOR: i32 = 10000;
/// R1847000, R767000: before #5347, Mana included, for kept replay scripts.
pub const STARSCAPE_CHART_BEFORE_5347: &[StarscapeReward] = &[
    StarscapeReward::Heal,
    StarscapeReward::Draw,
    StarscapeReward::Mana,
    StarscapeReward::Damage,
];

/// R10440000: how many effects of one action a trail steps after (`trail.rs`); past it only each cast's end and
/// each turn's start keep a step.
pub const TRAIL_EFFECT_STEPS: usize = 128;

// ---- Replays (R768, issue #508) ----

/// R768: accepted actions per checkpoint, bounding `reduce` calls per step or page (`replay::replay_page`).
pub const REPLAY_CHECKPOINT_EVERY: usize = 16;
/// R768: the most one page gives.
pub const REPLAY_PAGE_STEPS: usize = 16;

/// R1371000: a file's catalog version naming (its `versions` marker); unmarked replay, game-record and
/// self-play files use pre-#1371 names, mapped via `patches/aliases.json`. R2532000: 3 since #2532 (marked 2
/// maps via `marked`). R3631001: 4 since #3631; marked 3 calls v0.5.12aa–ah v0.5.13 to v0.5.13h.
pub const VERSIONS_SCHEME: u32 = 4;

// ---- The testkit's seed search (issue #848) ----

/// Issue #848: seeds (`<prefix>-0` … `<prefix>-N-1`) or cursors (`0..N`) `seed_where` and `cursor_where` try
/// before panicking, so tests survive a pool growing; build a rarer roll directly.
pub const SEED_SEARCH_BOUND: usize = 4000;

/// Issue #3117: places `pool-probe` rotates each `catalog::query` pool, as if a card joined (R380), failing
/// tests leaning on where a roll lands (read content or order under `with_pool_shift(0, …)`); otherwise 0.
pub const POOL_PROBE_SHIFT: usize = 1;

/// R3563000 (Stinkyscape+ E9): unique per run until the pool runs out (`catalog::pick_unique`), on since
/// #3573 (SP8), making R60's repeats unique; tests use `with_unique_draws`.
pub const UNIQUE_RANDOM_DRAWS: bool = true;

// ---- ME-CRAFT (Meditative #17, docs/meditative-set.md M6 #17, R880–R883) ----

/// R10343000: from 0.
pub const CRAFT_MAX_COST: i32 = 5;
/// A Unit, a Spell, a Field Spell, a Trap; Potions in the potion frame (R1182000).
pub const CRAFT_PRESETS: usize = 4;
/// The point budget by cost (2, 7, 12, 17, 22, 27).
pub const CRAFT_POINTS_BASE: i32 = 2;
pub const CRAFT_POINTS_PER_MANA: i32 = 5;
/// Recipe lines at most, frame included (the catalog's 75th percentile).
pub const CRAFT_LOC_BUDGET: i32 = 24;
/// `pub const ID`, `pub fn script()`, `CardScripts` (Core #8's `loc` 3).
pub const CRAFT_LOC_SKELETON: i32 = 3;
/// The most effect blocks one recipe may hold.
pub const CRAFT_MAX_EFFECTS: usize = 8;
/// R1563007: what a `craft` offer (Meditative #17, Meditative+ #16 and #16.1; not Scratch Pad's) draws from
/// the match rng, the answer's only blocks.
pub const CRAFT_OFFER_KEYWORDS: usize = 4;
pub const CRAFT_OFFER_HATS: usize = 2;
pub const CRAFT_OFFER_VERBS: usize = 3;
/// R1563009: retired since #1563, keeping price rows so older recipes compile.
pub const CRAFT_RETIRED_VERBS: &[CraftVerb] = &[CraftVerb::GainArmor];
/// R881: what a Unit preset must hold before a 2-point keyword, leaving as many for stats.
pub const CRAFT_PRESET_KEYWORD_MIN_POINTS: i32 = 4;
/// R881: before a preset's points are spent.
pub const CRAFT_PRESET_BASE_HEALTH: i32 = 1;
/// The range of every block number: 1 to 10.
pub const CRAFT_MAX_N: i32 = 10;
/// On every number and stat (R275 by construction).
pub const CRAFT_RADIANT_MULTIPLIER: i32 = 2;
/// What one Echo costs, per N.
pub const CRAFT_ECHO_POINTS_PER_N: i32 = 4;
/// #4827 (R880): one over the largest budget (27; a 0/28 spends it whole); with `recipe_points` saturating,
/// nothing wraps.
pub const CRAFT_MAX_STAT: i32 = CRAFT_POINTS_BASE + CRAFT_POINTS_PER_MANA * CRAFT_MAX_COST + 1;
/// #4827 (R883): an unpriced keyword's, above any budget, beside the validator's "… is not a craft block".
pub const CRAFT_UNPRICED_POINTS: i32 = i32::MAX;
/// Before the recipe's digest (R882).
pub const CRAFT_ID_PREFIX: &str = "craft:";
/// The designer may replace them (R883).
pub const CRAFT_ADJECTIVES: &[&str] = &[
    "Pure",
    "Seeded",
    "Async",
    "Recursive",
    "Generic",
    "Static",
    "Lazy",
    "Mutable",
];
/// The designer may replace them (R883).
pub const CRAFT_NOUNS: &[&str] = &[
    "Closure", "Reducer", "Iterator", "Trait", "Crate", "Struct", "Macro", "Enum",
];

/// Scratch Pad's budget (R1182002); `true_craft_points_budget` scales it (R3043000).
pub fn craft_points_budget(cost: i32) -> i32 {
    CRAFT_POINTS_BASE + CRAFT_POINTS_PER_MANA * cost
}

/// R3043000: Meditative #17's share ("about 20% fewer points"); Scratch Pad's is whole.
pub const TRUE_CRAFT_POINTS_PERCENT: i32 = 80;

/// R3043000: Meditative #17's, rounded half up (2, 6, 10, 14, 18, 22).
pub fn true_craft_points_budget(cost: i32) -> i32 {
    (craft_points_budget(cost) * TRUE_CRAFT_POINTS_PERCENT + PERCENT / 2) / PERCENT
}

/// `docs/meditative-set.md` M6 #17: `points + per_n × N`, halved up with `halve`; `lines` counts a targeted
/// verb's `TargetDecl`.
pub const CRAFT_VERB_PRICES: &[CraftVerbPrice] = &[
    CraftVerbPrice {
        verb: CraftVerb::DamageTarget,
        points: 0,
        per_n: 1,
        halve: false,
        lines: 2,
        targeted: true,
        takes_n: true,
    },
    CraftVerbPrice {
        verb: CraftVerb::DamageEnemyHero,
        points: 0,
        per_n: 1,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: true,
    },
    CraftVerbPrice {
        verb: CraftVerb::DamageRandomEnemy,
        points: 0,
        per_n: 1,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: true,
    },
    CraftVerbPrice {
        verb: CraftVerb::DamageEachEnemy,
        points: 0,
        per_n: 3,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: true,
    },
    CraftVerbPrice {
        verb: CraftVerb::HealTarget,
        points: 0,
        per_n: 1,
        halve: true,
        lines: 2,
        targeted: true,
        takes_n: true,
    },
    CraftVerbPrice {
        verb: CraftVerb::HealYourHero,
        points: 0,
        per_n: 1,
        halve: true,
        lines: 1,
        targeted: false,
        takes_n: true,
    },
    CraftVerbPrice {
        verb: CraftVerb::HealYourSide,
        points: 0,
        per_n: 1,
        halve: false,
        lines: 2,
        targeted: false,
        takes_n: true,
    },
    CraftVerbPrice {
        verb: CraftVerb::Draw,
        points: 0,
        per_n: 3,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: true,
    },
    CraftVerbPrice {
        verb: CraftVerb::GainMana,
        points: 0,
        per_n: 3,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: true,
    },
    CraftVerbPrice {
        verb: CraftVerb::GainArmor,
        points: 0,
        per_n: 1,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: true,
    },
    CraftVerbPrice {
        verb: CraftVerb::SummonRush,
        points: 5,
        per_n: 0,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: false,
    },
    CraftVerbPrice {
        verb: CraftVerb::SummonFelinor,
        points: 2,
        per_n: 0,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: false,
    },
    CraftVerbPrice {
        verb: CraftVerb::SummonSheep,
        points: 2,
        per_n: 0,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: false,
    },
    CraftVerbPrice {
        verb: CraftVerb::BuffTarget,
        points: 0,
        per_n: 2,
        halve: false,
        lines: 2,
        targeted: true,
        takes_n: true,
    },
    CraftVerbPrice {
        verb: CraftVerb::BuffYourUnits,
        points: 0,
        per_n: 4,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: true,
    },
    CraftVerbPrice {
        verb: CraftVerb::GrantKeyword,
        points: 0,
        per_n: 0,
        halve: false,
        lines: 2,
        targeted: true,
        takes_n: false,
    },
    CraftVerbPrice {
        verb: CraftVerb::Destroy,
        points: 9,
        per_n: 0,
        halve: false,
        lines: 2,
        targeted: true,
        takes_n: false,
    },
    CraftVerbPrice {
        verb: CraftVerb::Bounce,
        points: 4,
        per_n: 0,
        halve: false,
        lines: 2,
        targeted: true,
        takes_n: false,
    },
    CraftVerbPrice {
        verb: CraftVerb::AddRandom,
        points: 4,
        per_n: 0,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: false,
    },
    CraftVerbPrice {
        verb: CraftVerb::Discover,
        points: 5,
        per_n: 0,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: false,
    },
    CraftVerbPrice {
        verb: CraftVerb::OpponentDiscards,
        points: 0,
        per_n: 3,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: true,
    },
    CraftVerbPrice {
        verb: CraftVerb::BuffRandomCard,
        points: 3,
        per_n: 0,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: false,
    },
    CraftVerbPrice {
        verb: CraftVerb::NerfRandomEnemyCard,
        points: 3,
        per_n: 0,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: false,
    },
    CraftVerbPrice {
        verb: CraftVerb::LockRandomZone,
        points: 2,
        per_n: 0,
        halve: false,
        lines: 1,
        targeted: false,
        takes_n: false,
    },
];

/// In palette order; Armor costs `per_n × N`; `spell`: a Spell may take it (R883).
pub const CRAFT_KEYWORD_PRICES: &[CraftKeywordPrice] = &[
    CraftKeywordPrice {
        kind: KeywordKind::Taunt,
        points: 2,
        per_n: 0,
        spell: false,
    },
    CraftKeywordPrice {
        kind: KeywordKind::Rush,
        points: 2,
        per_n: 0,
        spell: false,
    },
    CraftKeywordPrice {
        kind: KeywordKind::FirstStrike,
        points: 2,
        per_n: 0,
        spell: false,
    },
    CraftKeywordPrice {
        kind: KeywordKind::Cleave,
        points: 2,
        per_n: 0,
        spell: false,
    },
    CraftKeywordPrice {
        kind: KeywordKind::Trample,
        points: 2,
        per_n: 0,
        spell: false,
    },
    CraftKeywordPrice {
        kind: KeywordKind::Pierce,
        points: 2,
        per_n: 0,
        spell: true,
    },
    CraftKeywordPrice {
        kind: KeywordKind::Lifesteal,
        points: 2,
        per_n: 0,
        spell: true,
    },
    CraftKeywordPrice {
        kind: KeywordKind::Deft,
        points: 1,
        per_n: 0,
        spell: false,
    },
    CraftKeywordPrice {
        kind: KeywordKind::DivineShield,
        points: 3,
        per_n: 0,
        spell: false,
    },
    CraftKeywordPrice {
        kind: KeywordKind::Reborn,
        points: 3,
        per_n: 0,
        spell: false,
    },
    CraftKeywordPrice {
        kind: KeywordKind::Charge,
        points: 4,
        per_n: 0,
        spell: false,
    },
    CraftKeywordPrice {
        kind: KeywordKind::Poisonous,
        points: 4,
        per_n: 0,
        spell: false,
    },
    CraftKeywordPrice {
        kind: KeywordKind::Windfury,
        points: 4,
        per_n: 0,
        spell: false,
    },
    CraftKeywordPrice {
        kind: KeywordKind::Armor,
        points: 0,
        per_n: 2,
        spell: false,
    },
];

/// The hook's `lines`, a `multiplier` on its effects' points, the types that may take it (R883).
pub const CRAFT_HAT_PRICES: &[CraftHatPrice] = &[
    CraftHatPrice {
        hat: CraftHatKind::Cry,
        lines: 2,
        multiplier: 1,
        types: &[CardType::Unit, CardType::FieldSpell],
    },
    CraftHatPrice {
        hat: CraftHatKind::Death,
        lines: 2,
        multiplier: 1,
        types: &[CardType::Unit],
    },
    CraftHatPrice {
        hat: CraftHatKind::StartOfTurn,
        lines: 2,
        multiplier: 2,
        types: &[CardType::Unit, CardType::FieldSpell],
    },
    CraftHatPrice {
        hat: CraftHatKind::EndOfTurn,
        lines: 2,
        multiplier: 2,
        types: &[CardType::Unit, CardType::FieldSpell],
    },
    CraftHatPrice {
        hat: CraftHatKind::WhenCast,
        lines: 2,
        multiplier: 1,
        types: &[CardType::Spell],
    },
    CraftHatPrice {
        hat: CraftHatKind::OpponentPlaysUnit,
        lines: 4,
        multiplier: 1,
        types: &[CardType::Trap],
    },
    CraftHatPrice {
        hat: CraftHatKind::OpponentPlaysSpell,
        lines: 4,
        multiplier: 1,
        types: &[CardType::Trap],
    },
    CraftHatPrice {
        hat: CraftHatKind::OpponentAttacks,
        lines: 4,
        multiplier: 1,
        types: &[CardType::Trap],
    },
    // R1182000: a Potion's hat until #1563 (R1563008: now a When-cast Spell), kept so old recipes price.
    CraftHatPrice {
        hat: CraftHatKind::Activate,
        lines: 4,
        multiplier: 1,
        types: &[],
    },
];

/// R1182000: fixed (Meditative+ #16).
pub const CRAFT_POTION_COST: i32 = 1;
/// R1563008: statless, so below the crafter's budget at its cost (7; Meditative #17's 6, R3043000).
pub const CRAFT_POTION_POINTS: i32 = 4;
/// R1182001: fixed (Meditative+ #16.1).
pub const CRAFT_HUGE_POTION_COST: i32 = 3;
/// R1182001: of a Potion's points ("about 5 times better"), on a Potion's frame.
pub const CRAFT_HUGE_POTION_BUDGET_MULTIPLE: i32 = 5;

// ---- Meditative #40 Feng Shui (R980, R981, R985): hidden numbers, unprinted, untuned, not exported ----

/// R985: to a punished play's player once it resolves ("punished heavily", D10).
pub const FENG_SHUI_DAMAGE: ByFace = ByFace {
    base: 10,
    radiant: 20,
};
/// R985: a punished play's count at §10.5 step 3 (R638).
pub const FENG_SHUI_BRITTLE: i32 = 2;
/// R980: by an index's last digit (河图).
pub const HETU_ELEMENTS: [CardElement; 10] = [
    CardElement::Earth,
    CardElement::Water,
    CardElement::Fire,
    CardElement::Wood,
    CardElement::Metal,
    CardElement::Earth,
    CardElement::Water,
    CardElement::Fire,
    CardElement::Wood,
    CardElement::Metal,
];
/// R980: for T-rush, T-coin, …: 土, the center.
pub const ELEMENT_WITHOUT_DIGIT: CardElement = CardElement::Earth;
/// R981: 木→火→土→金→水→木.
pub const GENERATING_CYCLE: [CardElement; 5] = [
    CardElement::Wood,
    CardElement::Fire,
    CardElement::Earth,
    CardElement::Metal,
    CardElement::Water,
];
/// R981: 木→土→水→火→金→木.
pub const OVERCOMING_CYCLE: [CardElement; 5] = [
    CardElement::Wood,
    CardElement::Earth,
    CardElement::Water,
    CardElement::Fire,
    CardElement::Metal,
];

/// R923002: `sandbox.rs`'s, floored at 1 since 0 would end the game.
pub const SANDBOX_HERO_HEALTH_MAX: i32 = 99;
/// R923002: what its tools may give a hero.
pub const SANDBOX_ARMOR_MAX: i32 = 99;
/// R923002: current or maximum, above `MAX_MANA` to try big turns.
pub const SANDBOX_MANA_MAX: i32 = 10;
/// R923002: per draw.
pub const SANDBOX_DRAW_MAX: i32 = 10;

// ---- Puzzles (§17, issue #8352): one-turn games built from a position (`position.rs`, `puzzle.rs`) ----

/// R8352000: per side, past `MAX_MANA` as temporary mana is (§17.1).
pub const PUZZLE_MANA_MAX: i32 = 10;
/// R8352000: the lowest is 1, since 0 would end the game (§17.1).
pub const PUZZLE_HEALTH_MAX: i32 = 99;
/// R8352002: the most policy v1 takes in the enemy's turn before it ends the turn (§17.3), a guard past five
/// lanes of units with several attacks each.
pub const PUZZLE_POLICY_MAX_ACTIONS: i32 = 40;

// ---- A skirmish (`skirmish.rs`) ----

pub const SKIRMISH_TURN: i32 = 1;
/// R9264002: the percent of its own Attack and Health, rounded up, a piece brings to a skirmish's Starship.
pub const SKIRMISH_PIECE_SHARE: i32 = 50;
/// R9264002: what a skirmish's Starship needs to launch by itself.
pub const SKIRMISH_PIECES_LEAST: usize = 3;
/// R9948000: per side, however many of its zones are empty.
pub const SKIRMISH_BACKROW_UNITS: usize = 2;
/// No hero falls below it.
pub const SKIRMISH_HERO_FLOOR: i32 = 1;
/// Steps whose events it keeps: the client's `newEventsSince` needs the newest and the one before.
pub const SKIRMISH_HISTORY: usize = 2;
/// R9944000, R9968000, R9964002: keywords no card has there.
pub const SKIRMISH_LACKS: [KeywordKind; 9] = [
    KeywordKind::Immutable,
    KeywordKind::Lifesteal,
    KeywordKind::Rush,
    KeywordKind::Deft,
    KeywordKind::Evasive,
    KeywordKind::Frenzy,
    KeywordKind::Pierce,
    KeywordKind::Trample,
    KeywordKind::ImmuneToSpells,
];
/// R9968000: replaces `RANDOM_KEYWORD_POOL`, each of use to any Unit.
pub const SKIRMISH_KEYWORD_POOL: &[&str] = &[
    "Taunt",
    "Poisonous",
    "Reborn",
    "Divine Shield",
    "Windfury",
    "Cleave",
];

// ---- Duos co-op (#936, fullsend SPEC S1): duels whose teams share life and pass cards (`crate::duos`) ----

/// B12: per player, its duel hero's health.
pub const DUOS_OWN_HEALTH: i32 = 20;
/// B12: a team's, drawn on once a seat's own HP is spent (B13).
pub const DUOS_POOL_HEALTH: i32 = 20;
/// B30: the Hard AI team's pool.
pub const DUOS_POOL_HEALTH_HARD: i32 = 30;
/// B19, B20: the mana a pass costs its passer.
pub const DUOS_PASS_COST: i32 = 1;
/// B30: to the Medium and Hard AI teams.
pub const DUOS_FREE_PASS_COST: i32 = 0;
/// B19: per seat per round.
pub const DUOS_PASS_CAP: i32 = 10;
/// Also the Easy AI team's (B30).
pub const DUOS_HUMAN_TEAM: DuosTeamRules = DuosTeamRules {
    own_health: DUOS_OWN_HEALTH,
    pool_health: DUOS_POOL_HEALTH,
    pass_cost: DUOS_PASS_COST,
    pass_cap: DUOS_PASS_CAP,
};

/// By difficulty (B30): Easy's as a human's, Medium's free passes, Hard's also a bigger pool; seats keep
/// §9.9's `AI_DIFFICULTY`.
pub fn duos_ai_team(difficulty: Difficulty) -> DuosTeamRules {
    match difficulty {
        Difficulty::Easy => DUOS_HUMAN_TEAM,
        Difficulty::Medium => DuosTeamRules {
            pass_cost: DUOS_FREE_PASS_COST,
            ..DUOS_HUMAN_TEAM
        },
        Difficulty::Hard => DuosTeamRules {
            pass_cost: DUOS_FREE_PASS_COST,
            pool_health: DUOS_POOL_HEALTH_HARD,
            ..DUOS_HUMAN_TEAM
        },
    }
}

/// Passes `duos::reduce`'s settle makes after one action; each moves the duels on, so R2's turn cap ends the
/// game first. A backstop, like `end_due_turns`' guard.
pub const DUOS_SETTLE_CAP: usize = 4 * TURN_CAP_PLAYER_TURNS as usize;

// ---- Patch numbers and card statistics by window (#1360, R1365000, R1367000; SPEC §9.11, R654) ----

/// R1365000, raised from 10 by R2455000: families that must play differently for a patch, else a micro, as a
/// patch restarts stats (R1367000); read by `cargo jackioh classify` and tierless versions' stats windows.
pub const PATCH_MIN_CARDS: usize = 50;

/// SPEC §11 R654, amended by R1367000: live games (no tutorial) a card's window needs to be live-only; below
/// it the previous window shows, or if short too, AI games pad the current one.
pub const PUBLIC_STATS_MIN_LIVE_GAMES: i64 = 1000;

/// R5387000: per card's totals (`CardTotal::keep_co`), the most played, so totals scale with cards, not
/// pairs; above the server's `CARD_STATS_CO_PLAYED_TOP`.
pub const CO_PLAYED_KEPT: usize = 64;

// ---- Whole-game figures (#1994, R1994000; SPEC §9.11) ----

/// R1994000: two-sided 95%, for the first seat's Wilson interval (`wire::stats::wilson_interval`) and arena
/// tallies.
pub const STATS_INTERVAL_Z: f64 = 1.96;

/// R1994000: shares round to thousandths.
pub const STATS_SHARE_PRECISION: f64 = 1000.0;

/// R2777000: even: a card moving nothing reads it, and delta variance is taken here, widest.
pub const ADJUSTED_WIN_RATE_CENTER: f64 = 0.5;

/// R2777000: the assumed SD of card lifts (most under five points); a drawn delta keeps `τ² / (τ² + SE²)`:
/// under half at ~100 games seen and 100 not, nearly all at thousands.
pub const ADJUSTED_WIN_RATE_PRIOR_SPREAD: f64 = 0.05;

/// R3022000: fewest cards a field's centre and spread are read from; below it R2777000's centre and prior
/// (`ADJUSTED_WIN_RATE_PRIOR_SPREAD`) hold.
pub const ADJUSTED_FIELD_MIN_CARDS: usize = 30;

/// R3022000: one point: less is noise, and 0 would make every card average with no range.
pub const ADJUSTED_FIELD_SPREAD_FLOOR: f64 = 0.01;

/// R3022000: above it (95% range wholly above even) is tier S, a nerf candidate.
pub const TIER_BAND_HIGH: f64 = 0.55;

/// R3022000: below it (95% range wholly below even) is tier F, a buff candidate.
pub const TIER_BAND_LOW: f64 = 0.45;

/// R3022000: halfway from even to the band's top.
pub const TIER_A_FROM: f64 = (ADJUSTED_WIN_RATE_CENTER + TIER_BAND_HIGH) / 2.0;

/// R3022000: halfway from the band's bottom to even; B runs from even to A's floor, D is below C.
pub const TIER_C_FROM: f64 = (TIER_BAND_LOW + ADJUSTED_WIN_RATE_CENTER) / 2.0;

/// R4673000: tier S above, its own lever from `TIER_BAND_HIGH`, unwidened (its rate sits on its field's
/// spread).
pub const NORMAL_TIER_BAND_HIGH: f64 = TIER_BAND_HIGH;

/// R4673000: tier F below, its own lever from `TIER_BAND_LOW`.
pub const NORMAL_TIER_BAND_LOW: f64 = TIER_BAND_LOW;

/// R4673000: its own lever from `TIER_A_FROM`.
pub const NORMAL_TIER_A_FROM: f64 = (ADJUSTED_WIN_RATE_CENTER + NORMAL_TIER_BAND_HIGH) / 2.0;

/// R4673000: its own lever from `TIER_C_FROM`.
pub const NORMAL_TIER_C_FROM: f64 = (NORMAL_TIER_BAND_LOW + ADJUSTED_WIN_RATE_CENTER) / 2.0;

/// R4673000: tier S above, its own lever, as `NORMAL_TIER_BAND_HIGH`.
pub const RADIANT_TIER_BAND_HIGH: f64 = TIER_BAND_HIGH;

/// R4673000: tier F below, its own lever from `TIER_BAND_LOW`.
pub const RADIANT_TIER_BAND_LOW: f64 = TIER_BAND_LOW;

/// R4673000: its own lever from `TIER_A_FROM`.
pub const RADIANT_TIER_A_FROM: f64 = (ADJUSTED_WIN_RATE_CENTER + RADIANT_TIER_BAND_HIGH) / 2.0;

/// R4673000: its own lever from `TIER_C_FROM`.
pub const RADIANT_TIER_C_FROM: f64 = (RADIANT_TIER_BAND_LOW + ADJUSTED_WIN_RATE_CENTER) / 2.0;

/// R4676000: Extended stats groups it with all higher X ("X ≥ 5"), as few plays reach each alone.
pub const VARIANT_X_GROUP_FROM: i32 = 5;

/// R4707000, R8850002: for a die to be recorded by its raw face when its card checks none (`RollHit`).
pub const ROLL_SPLIT_MAX_SIDES: i32 = 12;

/// R4707001: a roll's expected counts in whole millionths, so totals are exact integers.
pub const ROLL_EXPECTED_SCALE: i64 = 1_000_000;

/// R8850001: the share of a card's coin rolls that makes a number of coins relevant.
pub const ROLL_BATCH_RELEVANT_PERCENT: i64 = 5;

/// R4552000: `β₀` of `P = σ(β₀ + β₁·eval + β₂·turn + β₃·first)`, fit by `cargo jackioh stats calibrate` on
/// `crates/tools/tests/fixtures/win_probability.txt` (1,990 turns of 120 games) against
/// `WIN_PROBABILITY_AI_GENERATION`: Brier 0.216 versus turn-and-first's 0.249.
pub const WIN_PROBABILITY_INTERCEPT: f64 = 0.05715243020315099;

/// R4552000: `β₁`, on the evaluation difference in AI units (records keep thousandths, `SWING_EVAL_SCALE`).
pub const WIN_PROBABILITY_EVAL: f64 = 0.011583154111302998;

/// R4552000: `β₂`, on the turn counter (§2.5) at turn start.
pub const WIN_PROBABILITY_TURN: f64 = 0.013101763295514636;

/// R4552000: `β₃`, on having taken the first turn.
pub const WIN_PROBABILITY_FIRST: f64 = 0.1472779464267806;

/// R4552000: the generation (`crates/ai/generation.json`, R1367000) the weights fit; a refit names its own.
/// R4921000: 14, its rows (`swingTurns`, #4574) from the hand evaluation R4159000 left unchanged, so the
/// weights stand.
pub const WIN_PROBABILITY_AI_GENERATION: i32 = 14;

/// R4552000: thousandths of AI units, rounded.
pub const SWING_EVAL_SCALE: f64 = 1000.0;

/// R4552001: a turn's win probability change, rounded so totals add exactly in any order.
pub const SWING_PERMILLE: f64 = 1000.0;

/// R4552001: own turns an ordinary turn's gain (`α`) is read by, the last shared; seats read apart.
pub const SWING_TURN_BUCKETS: i32 = 10;

/// R4552001: what a card's term needs to count toward its field's spread (as `CARD_STATS_MIN_SAMPLE`).
pub const SWING_FIELD_MIN_ROWS: i64 = 20;

/// R4552001: assumed SD of cards' play terms under `ADJUSTED_FIELD_MIN_CARDS` cards, in win chance.
pub const SWING_PRIOR_PLAY_SPREAD: f64 = 0.02;

/// R4552001: per-turn board terms' (Board swing), likewise.
pub const SWING_PRIOR_BOARD_SPREAD: f64 = 0.01;

/// R4552001: the typical card's, assumed likewise (±12 points): the median raw RMS (12.4) of 90 cards played
/// 10+ times in #4552's 200 development games.
pub const DECISIVENESS_PRIOR_CENTER: f64 = 0.12;

/// R4552001: assumed likewise (±2 points): the cross-card covariance of raw RMS on odd and even games
/// (#4552's 360 games: 3.7 points² over 435 cards); the raw ~5-point spread was mostly noise.
pub const DECISIVENESS_PRIOR_SPREAD: f64 = 0.02;

// ---- The weapon kit (#1841, R1841000–R1841003; SPEC §4.4, §6.2, §6.3) ----

/// R1841000: own turns an "extra turn cooldown" ability sits out after use (`subsystems::activate`).
pub const ACTIVATE_COOLDOWN_TURNS: i32 = 1;

/// R3550003: a normal Activate's as designed (usable next turn).
pub const ACTIVATE_BASE_COOLDOWN: i32 = 1;

/// R1841001: a hero hit's, rounded down, before Armor (§4.4 step 2).
pub const HALF_DAMAGE_TO_HEROES_DIVISOR: i32 = 2;

/// R7772000 (VG #194): a half-Health hold leaves its Unit at max Health over this, rounded down.
pub const HALF_HOLD_DIVISOR: i32 = 2;

/// R7772002 (VG #162): how far from its lane an attacker may stand for near-attack Armor.
pub const NEAR_ATTACK_LANES: i32 = 1;

/// R1841003: per owner's Float, off the card's Tribute X (`float::float_lowers_tribute`).
pub const FLOAT_TRIBUTE_REDUCTION: i32 = 1;

// ---- Stinkyscape's combat and replacement verbs (#1849, R1849000–R1849009; SPEC §4.2, §4.4, §6) ----

/// R1849005 (Stinkyscape #157): 1-based, both sides.
pub const GAUNTLET_LANES: [i32; 3] = [2, 3, 4];

/// R1849009: a percent chance's denominator.
pub const PERCENT: i32 = 100;

// ---- The Starship (Stinkyscape, issue #1852; SPEC §6.1, §6.2, §6.3; R1852000–R1852007) ----

/// R1852000: summoned when a player's Starship Piece dies without a Dormant Starship: a 0/0 hull
/// (`StaticFlags.starshipHull`); no catalog holds it until S02, so the death summons nothing.
pub const DORMANT_STARSHIP_DEF_ID: &str = "stinkyscape-t-dormant-starship";
/// R1852000: where a Dormant Starship stacks when both rows are full, unless the Black Hole stands there
/// (R6300000).
pub const STARSHIP_FULL_ROW_LANE: i32 = 3;
/// R2249000: a Dormant Starship's, middle first: backrow (standing, R1081000), then unit zones.
pub const STARSHIP_LANE_ORDER: [i32; 5] = [3, 2, 4, 1, 5];
/// R1852003, R9652000: the launch Activate's cost.
pub const STARSHIP_LAUNCH_COST: i32 = 3;
/// R9652000: before #9652.
pub const EARLIER_STARSHIP_LAUNCH_COST: i32 = 4;
/// R1852003: per turn (none left once launched).
pub const STARSHIP_LAUNCH_USES: i32 = 1;
/// R1852004: drawn at random, each with the tag it needs (`None`: any).
pub const STARSHIP_NAMES: &[(&str, Option<Tag>)] = &[
    ("The Ninth Life", Some(Tag::Felinor)),
    ("Frontier's Promise", Some(Tag::Human)),
    ("The Celestial Archive", Some(Tag::Ky)),
    ("The Lantern Ferry", Some(Tag::Cn)),
    ("The Jlockeed Skylark", Some(Tag::Jlockeed)),
    ("Ember of Departure", None),
    ("The Silent Choir", None),
];

// ---- Two new endings, voted out and fled (#1843, SPEC §2.5, R1843000–R1843005) ----

/// R1843000: different cards' votes in a turn that remove a player, a loss (Stinkyscape #18).
pub const VOTE_TALLY_SIZE: i32 = 3;

/// R1843004: a win and, for the other, a draw (Stinkyscape #148.1's `fled`); with no winner the one left
/// draws. Others are symmetric. The client reads it (`engineConfig.ts`).
pub const LOSER_DRAWS_REASONS: &[crate::wire::GameOverReason] = &[crate::wire::GameOverReason::Fled];

// ---- Anomalies and the Scanning Probes (Stinkyscape, issue #1855; SPEC §6.3; R1855003) ----

/// R1855003: out of `ANOMALY_ROLL_SIDES`, before any miss (S #166, #167).
pub const ANOMALY_RADIANT_CHANCE: i32 = 5;
/// R1855003: likewise for a plain Anomaly.
pub const ANOMALY_PLAIN_CHANCE: i32 = 20;
/// R1855003: per earlier miss ("+1%").
pub const ANOMALY_RADIANT_STEP: i32 = 1;
/// R1855003: per earlier miss ("+4%").
pub const ANOMALY_PLAIN_STEP: i32 = 4;
/// R1855003: the chances' denominator.
pub const ANOMALY_ROLL_SIDES: i32 = 100;

// ---- Stinkyscape M11 (issue #1845, R1845000–R1845002): hidden Nerfs and trade offers ----

/// R1845002: due at the opponent's next turn start (R1181000), counting down on the offerer's side.
pub const TRADE_OFFER_TURNS: i32 = 1;

// ---- Emotes (SPEC §9.5, §10.10; R643, R1341): hand and rate limit, alike in server and web ----

/// Per seat per game (R1341), the menu's only ones.
pub const EMOTE_HAND_SIZE: usize = 8;
/// Voice lines (R1341), the rest emoji: fixed, keeping the portrait's voice and the menu's shape.
pub const EMOTE_HAND_VOICE: usize = 3;
/// R643: between two emotes from one player.
pub const EMOTE_COOLDOWN_MS: i64 = 1500;
/// R643: the rolling window of the cap.
pub const EMOTE_WINDOW_MS: i64 = 20_000;
/// R643: at most this many emotes in a window.
pub const EMOTE_WINDOW_MAX: usize = 5;

// ---- Stinkyscape+ E5 (issue #3548) ----

/// R3548000: at its owner's turn start.
pub const WOOZY_DECAY: i32 = 1;
/// R3548001: in percent, for a newly stamped card.
pub const WOOZY_BLUR_CHANCE_PER_STACK: i32 = 10;
/// R3548001: in percent.
pub const WOOZY_BLUR_CHANCE_CAP: i32 = 50;
/// R3548002: a Resource with game-wide worth.
pub const WARHERO_TOKEN_DEF_ID: &str = "stinkyscapeplus-t-warhero-token";
/// R3548002: worth gained at end of turn, least.
pub const WARHERO_GROWTH_MIN: i32 = 0;
/// R3548002: worth gained at end of turn, most.
pub const WARHERO_GROWTH_MAX: i32 = 10;
/// R3548002: on a Radiant Token's worth.
pub const WARHERO_RADIANT_MULTIPLIER: i32 = 2;

// ---- Stinkyscape+ E7 (issue #3554) ----

/// R3554000 (S+ #77): on both sides.
pub const BLACK_HOLE_LANE: i32 = 3;
/// R3554000: permanents swallowed before it closes.
pub const BLACK_HOLE_CAPACITY: i32 = 10;
/// R3554002 (S+ #78): the slash's default lane.
pub const SLASH_BASE_LANE: i32 = 3;
/// R3554002: the Radiant face's.
pub const SLASH_LANES: [i32; 3] = [2, 3, 4];

/// R4589001: in player-turns back.
pub const SINCE_LAST_TURN: i32 = 1;

/// R5237013: these keep the recursion log beside Infinite Assault (`recursion_log::kept`): FvH's Plagiarized
/// IA reprints (FV4).
pub const RECURSION_LOG_TAGS: &[Tag] = &[Tag::Plagiarized];

/// R5865312 (VG #80.5): infinite luck's extra draws: a 5% chance missing all 61 is under 5%, and a Crit above
/// 0 crits without a roll (`crit::rolls_crit`).
pub const INFINITE_LUCK_ROLLS: i32 = 60;

/// R5865312 (VG #80.3): a card no ordinary random pool offers, in `anywhere_pool`'s draw, beside 1 for one
/// that does.
pub const ANYWHERE_RARE_WEIGHT: i32 = 4;

/// R5865310: their cards, anywhere, keep the recursion log (`recursion_log::kept`; VG #81.4, #81.5).
pub const RECURSION_LOG_SETS: &[SetName] = &[SetName::InfiniteAssault, SetName::Vainglorious];

/// R7087000: Call to Chaos entries (`ChaosEffectDef.name`) that cast `RECURSION_LOG_TAGS` cards mid-game; a
/// card whose chaos table holds one keeps the log too (`recursion_log::casts_log_readers`), so what it casts
/// reads the whole game. FvH #100's.
pub const RECURSION_LOG_CHAOS_ENTRIES: &[&str] = &["plagiarized"];

/// R5237002, R5237005: its cards, anywhere, keep records only they read (`recursion_log::fvh_kept`, which
/// R7186000 latches once a Float is kept); no recorded game holds one (D14).
pub const FVH_KEPT_SET: SetName = SetName::FelinorsVsHumans;

/// R7768002 (VG E16, #112 Level Juice): "costs (1) more", to a Unit better in every way.
pub const BETTER_COST_STEP: i32 = 1;

/// R7768002: lowest to highest, for "a higher rarity (if possible)"; Token is none of them.
pub const BETTER_RARITY_ORDER: [Rarity; 5] = [
    Rarity::Common,
    Rarity::Rare,
    Rarity::Epic,
    Rarity::Legendary,
    Rarity::Mythic,
];

/// R7768003 (VG E17, #217 KY's Archive): the shipped versions that changed a card's text or numbers it takes.
pub const FREQUENTLY_CHANGED_MIN: usize = 3;

/// R7768004 (VG E18, #95 Craft an Item): per step ("offer 1 of 5").
pub const CRAFT_ITEM_OFFERS: usize = 5;

/// R7768004: one per option, the Costs of the catalog's Items.
pub const CRAFT_ITEM_COSTS: [i32; 6] = [0, 1, 2, 3, 4, CRAFT_MAX_COST];

/// R9663071 (VG+ #14 J-lease V-Vain EX-plorer): the Cost each column of the amounts below is for.
pub const FIELD_CRAFT_COSTS: [i32; 3] = [1, 3, 5];

pub const FIELD_CRAFT_NAMES: [(&str, &str); FIELD_CRAFT_COSTS.len()] =
    [("The", "River"), ("Base", "Walls"), ("The", "Fountain")];

/// R9663071: "Discover twice", one Activate doing both (R10006000).
pub const FIELD_CRAFT_EFFECTS: usize = 2;

/// R9663071: doubled on its own Radiant face.
pub const FIELD_CRAFT_DURABILITY: i32 = 2;
pub const FIELD_CRAFT_RADIANT_DURABILITY: i32 = 4;

// R9663071: each effect's amount at each Cost.
pub const GEYSER_DAMAGE: [i32; FIELD_CRAFT_COSTS.len()] = [2, 4, 6];
pub const LAVA_ARMOR: [i32; FIELD_CRAFT_COSTS.len()] = [2, 4, 6];
/// At the last Cost it fills the board.
pub const NEST_TOKENS: [i32; FIELD_CRAFT_COSTS.len() - 1] = [1, 2];
pub const CRYSTAL_COPY_STATS: i32 = 1;
pub const RUNIC_DISCOUNT: [i32; FIELD_CRAFT_COSTS.len()] = [1, 3, 3];
pub const MOONLIGHT_RARITY: [Rarity; FIELD_CRAFT_COSTS.len()] = [Rarity::Common, Rarity::Rare, Rarity::Epic];
pub const SNAPPING_ATTACK: [i32; FIELD_CRAFT_COSTS.len()] = [2, 4, 6];
pub const EDGE_SET_COST: i32 = 0;
/// At the last Cost.
pub const STAMPEDE_UNITS: i32 = 3;
pub const TROVE_JADE: [i32; FIELD_CRAFT_COSTS.len()] = [2, 3, 4];
pub const TROVE_CREDITS: [i32; FIELD_CRAFT_COSTS.len()] = [50, 100, 150];
pub const PORTAL_CARDS: [i32; FIELD_CRAFT_COSTS.len()] = [1, 2, 3];

/// When an Item's effect may land: on entry, and at either end of its controller's turn.
const ITEM_FIELD_HATS: &[CraftHatKind] = &[
    CraftHatKind::Cry,
    CraftHatKind::StartOfTurn,
    CraftHatKind::EndOfTurn,
];

/// R7768004: in the kind step's order: a Consumable is a Spell used up as cast, every other kind a Field
/// Spell that stays; each takes the verbs of the catalog's Items of its kind.
pub const CRAFT_ITEM_ROWS: &[CraftItemRow] = &[
    CraftItemRow {
        kind: CraftItemKind::Consumable,
        type_: CardType::Spell,
        hats: &[CraftHatKind::WhenCast],
        verbs: &[
            CraftVerb::HealYourHero,
            CraftVerb::HealTarget,
            CraftVerb::Draw,
            CraftVerb::GainMana,
            CraftVerb::BuffTarget,
            CraftVerb::DamageTarget,
        ],
    },
    CraftItemRow {
        kind: CraftItemKind::Utility,
        type_: CardType::FieldSpell,
        hats: ITEM_FIELD_HATS,
        verbs: &[
            CraftVerb::Draw,
            CraftVerb::Bounce,
            CraftVerb::AddRandom,
            CraftVerb::Discover,
            CraftVerb::LockRandomZone,
            CraftVerb::OpponentDiscards,
            CraftVerb::NerfRandomEnemyCard,
        ],
    },
    CraftItemRow {
        kind: CraftItemKind::Crystal,
        type_: CardType::FieldSpell,
        hats: ITEM_FIELD_HATS,
        verbs: &[
            CraftVerb::DamageTarget,
            CraftVerb::DamageEnemyHero,
            CraftVerb::DamageRandomEnemy,
            CraftVerb::DamageEachEnemy,
        ],
    },
    CraftItemRow {
        kind: CraftItemKind::Power,
        type_: CardType::FieldSpell,
        hats: ITEM_FIELD_HATS,
        verbs: &[
            CraftVerb::BuffTarget,
            CraftVerb::BuffYourUnits,
            CraftVerb::BuffRandomCard,
            CraftVerb::SummonRush,
            CraftVerb::SummonFelinor,
        ],
    },
    CraftItemRow {
        kind: CraftItemKind::Defense,
        type_: CardType::FieldSpell,
        hats: ITEM_FIELD_HATS,
        verbs: &[
            CraftVerb::HealYourHero,
            CraftVerb::HealTarget,
            CraftVerb::HealYourSide,
            CraftVerb::SummonSheep,
        ],
    },
];

pub const CRIT_WATCH_ANSWERS_PER_TURN: i32 = 5;

/// R1143 (VG #192, entry 4): as printed, the largest R1143 allows (the designer's notes say 15).
pub const CHAOS_VAIN_HAND_CAP: i32 = 14;
/// R7784002 (VG #192, entry 5): on every card of the caster's hand, field and deck.
pub const CHAOS_VAIN_CRIT: i32 = 25;
/// R7784002: the Lucky it gains beside.
pub const CHAOS_VAIN_LUCKY: i32 = 2;
/// R7784008 (VG #192, entry 1): the memory key of VG #191 Vain Crystal's Infusion level.
pub const CHAOS_VAIN_INFUSION_KEY: &str = "infusion";
/// R7784008, R9994006: "40% infused", VG #191's second level (None, 40%, All; 50% from #9131 to #9994).
pub const CHAOS_VAIN_INFUSION_LEVEL: i32 = 1;
/// R7784007 (VG #192, entry 7): of "their cards", always.
pub const CHAOS_VAIN_TRACE_COST: i32 = 0;
/// R7784005 (VG #192, entry 9): per Disenchant of its holder, casting a Call to Chaos.
pub const CHAOS_VAIN_DISENCHANT_CAST_PERCENT: i32 = 25;
/// R7784005: held per player, as R1882004's and R3570004's.
pub const CHAOS_VAIN_DISENCHANT_WATCH_CAP: i32 = 3;
// ---- Jlore Jlards (§19, issue #10369): `jlards/` plays it, `jlards/pool.rs` holds the shop's tables ----

/// The pools and rules a game was dealt under; a replay of another is refused.
pub const JLARDS_EDITION: u32 = 1;
/// §19.9: the whole mode, and what a game that names no level is.
pub const JLARDS_COMPLEXITY_DEFAULT: u8 = 4;
pub const JLARDS_GOAL: i32 = 100;
/// A hero's starting Health in the mode, in place of `HERO_HEALTH` (R10379000).
pub const JLARDS_HERO_HEALTH: i32 = 50;
/// The Valor each Glory reward is owed at (R10379001).
pub const JLARDS_GLORY_THRESHOLDS: &[i32] = &[25, 50, 75];
pub const JLARDS_GLORY_DISCOVER_COST: i32 = 4;
/// The second reward's prizes, and Radiant the third's: Jade Beauty, and Drone Core X, which summons the
/// Drone Battleship.
pub const JLARDS_GLORY_PRIZES: &[&str] = &["meditative-039-5", "stinkyscape-036"];
pub const JLARDS_GLORY_CHAOS_CASTS: i32 = 5;
pub const JLARDS_HAND: i32 = 5;
pub const JLARDS_BUYS_PER_TURN: i32 = 1;
pub const JLARDS_COPPER_DEF_ID: &str = "jlorejlards-001";
pub const JLARDS_ACOLYTE_DEF_ID: &str = "jlorejlards-008";
/// Cult Recruiter, which starts in the Acolytes' place at a level without Prophet (R10807000).
pub const JLARDS_RECRUITER_DEF_ID: &str = "jlorejlards-030";
/// The starting deck: Coppers, and copies of its level's `LevelRules.starter`.
pub const JLARDS_STARTING_COPPERS: usize = 7;
pub const JLARDS_STARTING_OTHERS: usize = 3;
/// Prophesized Jlore, a draft card at a level without Prophet piles, and its price there in mana (R10807000).
pub const JLARDS_DRAFT_MYTHIC_DEF_ID: &str = "jlorejlards-039";
pub const JLARDS_DRAFT_MYTHIC_PRICE: i32 = 10;
/// A Radiant copy costs this many times the price, and at least `JLARDS_RADIANT_PRICE_STEP` more.
pub const JLARDS_RADIANT_PRICE_MULTIPLIER: i32 = 2;
pub const JLARDS_RADIANT_PRICE_STEP: i32 = 3;
pub const JLARDS_SHOP_STREAM: &str = ":jlards-shop";
/// A shop's `JLARDS_DRAFT_PILES`, so many of each price band.
pub const JLARDS_DRAFT_CHEAP_PILES: usize = 4;
pub const JLARDS_DRAFT_MIDDLING_PILES: usize = 4;
pub const JLARDS_DRAFT_DEAR_PILES: usize = 2;
pub const JLARDS_DRAFT_PILES: usize =
    JLARDS_DRAFT_CHEAP_PILES + JLARDS_DRAFT_MIDDLING_PILES + JLARDS_DRAFT_DEAR_PILES;
pub const JLARDS_CHEAP_COST_MAX: i32 = 2;
pub const JLARDS_MIDDLING_COST_MAX: i32 = 4;
/// How many draft piles are the mode's own cards at least; a card counts for each minimum it meets.
pub const JLARDS_DRAFT_OWN_MIN: usize = 2;
pub const JLARDS_DRAFT_PERMANENT_MIN: usize = 1;
pub const JLARDS_DRAFT_UNIT_MIN: usize = 4;
pub const JLARDS_DRAFT_SPELL_MIN: usize = 2;
pub const JLARDS_PROPHET_PILES: usize = 2;
/// Of the Prophet piles, so many cost up to `JLARDS_PROPHET_LOW_PRICE_MAX`; the rest cost more.
pub const JLARDS_PROPHET_LOW_PILES: usize = 1;
pub const JLARDS_PROPHET_LOW_PRICE_MAX: i32 = 5;

/// R9023000: a longer list shows its count alone, to fit a small card face.
pub const PREVIEW_NAMES_LIMIT: usize = 90;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ai_teams_rules_follow_their_tier() {
        assert_eq!(duos_ai_team(Difficulty::Easy), DUOS_HUMAN_TEAM);
        assert_eq!(duos_ai_team(Difficulty::Medium).pass_cost, DUOS_FREE_PASS_COST);
        assert_eq!(duos_ai_team(Difficulty::Medium).pool_health, DUOS_POOL_HEALTH);
        assert_eq!(duos_ai_team(Difficulty::Hard).pool_health, DUOS_POOL_HEALTH_HARD);
        assert_eq!(duos_ai_team(Difficulty::Hard).pass_cap, DUOS_PASS_CAP);
    }

    #[test]
    fn fib_clamps_and_fatigue_is_n() {
        assert_eq!(fib(-3), 0);
        assert_eq!(fib(6), 8);
        assert_eq!(fib(40), 89);
        assert_eq!(FATIGUE_DAMAGE(4), 4);
        assert_eq!(AI_DIFFICULTY[Difficulty::Easy], HUMAN_HANDICAP);
    }
}
