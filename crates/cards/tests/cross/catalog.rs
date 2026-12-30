//! BUILD M4-T1 and M9-T1 acceptance: catalog.json is the diff against SPEC §8 and the brief.
//!
//! Each fixture table is a literal transcribed from a document, so a drifting card fails here. No test reads a
//! document at run time: a re-parse would pass while it and the catalog drifted together, and would break
//! the pure crate's no-I/O rule (CLAUDE.md rule 4).
//!
//!   CORE          — SPEC §8.1–§8.5 (`A/B → C/D` is base → radiant), §7's tokens (§2.1's setup coin R244,
//!                   `T-ghoul` R353).
//!   CLASSIC       — docs/classic-sets.md B6, B9 (#72, R381).
//!   CLASSIC_PLUS  — B7 (B2.3, B2.5) and B8's ten AI cards.
//!   MEDITATIVE    — docs/meditative-set.md's card headers (M6), with §8.8's later patches.
//!   Later patches — the fixture holds what the cards are now (R2280000).
//!   issue #2521   — §8's rows (§8.9, §8.10, §7).
//!   others        — radiant faces (§5.2, R276, R349), the census (#2581), tags (§5, §6, M4-T1, R278, B2.4).
//!
//! Not asserted: `keywords`, `text`, `params`, `refs`, `loc` (frozen data, SURFACE §7.5; per-card tests and
//! references.rs prove the first four) and id shape (`cargo jackioh catalog check`).

use std::collections::BTreeMap;

use indexmap::IndexMap;
use jackioh_cards::census::{CENSUS, SetCensus, tag_count};
use jackioh_cards::{CATALOG, chinese_json};
use jackioh_engine::config::TRIBAL_TAGS;
use jackioh_engine::{
    CardCost, CardDef, CardFace, CardType, FaceKind, GLITCH_DEF_ID, KeywordKind, Rarity, SINGLE_PLAYER_SETS,
    SetName, Tag, fill_params, set_ships,
};
use serde_json::Value;

use super::sidecar;
use CardType as T;
use Rarity as R;
use Tag as G;

type StatPair = (Option<i32>, Option<i32>);

struct SpecRow {
    index: &'static str,
    name: &'static str,
    cost: CardCost,
    type_: CardType,
    tags: &'static [Tag],
    rarity: Rarity,
    base: StatPair,
    radiant: StatPair,
}

#[expect(clippy::too_many_arguments, reason = "one argument per column of the table it builds")]
const fn row(
    index: &'static str,
    name: &'static str,
    cost: CardCost,
    type_: CardType,
    tags: &'static [Tag],
    rarity: Rarity,
    base: StatPair,
    radiant: StatPair,
) -> SpecRow {
    SpecRow { index, name, cost, type_, tags, rarity, base, radiant }
}

const fn c(n: i32) -> CardCost {
    CardCost::Fixed(n)
}

const X: CardCost = CardCost::X;

const fn emb(base: i32, embiggen: i32) -> CardCost {
    CardCost::Embiggen { base, embiggen }
}

const fn st(attack: i32, health: i32) -> StatPair {
    (Some(attack), Some(health))
}

const NO_STATS: StatPair = (None, None);

const CORE: &[SpecRow] = &[
    row("1", "Big D-fender", c(2), T::Unit, &[G::Human], R::Common, st(0, 6), st(0, 12)),
    row("2", "Speciesist", c(2), T::Unit, &[G::Human], R::Common, st(4, 1), st(8, 2)),
    row("3", "Right-house defender", c(1), T::Unit, &[G::Human], R::Common, st(1, 1), st(2, 2)),
    row("4", "Gary the Gambler", c(1), T::Unit, &[G::Human], R::Common, st(1, 1), st(2, 2)),
    row("5", "Stockpile", c(2), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("6", "Mana Well", c(2), T::FieldSpell, &[], R::Common, NO_STATS, NO_STATS),
    row("7", "Jewelosco Scarab", c(1), T::Unit, &[G::Beast], R::Rare, st(1, 1), st(2, 2)),
    row("8", "Mr. Vanilla", c(1), T::Unit, &[G::Human], R::Common, st(4, 4), st(12, 12)),
    row("9", "Moths to the Flame", c(2), T::Unit, &[G::Beast], R::Rare, st(1, 14), st(2, 28)),
    row("10", "Rapid Replenish", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("11", "Tempo Timmy", c(1), T::Unit, &[G::Human], R::Common, st(3, 3), st(6, 6)),
    row("12", "Duplicating Felinors", c(2), T::Unit, &[G::Felinor], R::Rare, st(3, 4), st(6, 8)),
    row("13", "Jlockeed Shredder-10", c(3), T::Unit, &[G::Jlockeed], R::Common, st(4, 6), st(8, 12)),
    row("14", "Jlockeed's Weapons", c(4), T::FieldSpell, &[G::Jlockeed], R::Common, NO_STATS, NO_STATS),
    row("15", "Me and Mr Token", c(1), T::Unit, &[G::Human], R::Common, st(1, 1), st(2, 2)),
    row("16", "Hit Job", c(3), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("17", "Flood", c(4), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("18", "Bread and Butter", c(1), T::FieldTrap, &[], R::Epic, NO_STATS, NO_STATS),
    row("19", "Midrange Menace", c(3), T::Unit, &[], R::Common, st(9, 9), st(18, 18)),
    row("20", "Pointmaster", c(2), T::Unit, &[G::Human], R::Common, st(6, 1), st(12, 2)),
    row("21", "Hinder", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("22", "Carnivorous Cube", c(2), T::Unit, &[G::Beast], R::Epic, st(4, 6), st(8, 12)),
    row("23", "Reoccurring Dream", c(0), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("24", "Efficiency Dividend", X, T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("25", "4-mana 7/7", c(4), T::Unit, &[], R::Common, st(7, 7), st(14, 14)),
    row("26", "Glowy Jelly Bean", c(3), T::Spell, &[G::JellyBean], R::Rare, NO_STATS, NO_STATS),
    row("27", "Blood Ridden Glowy Jelly Bean", c(1), T::Spell, &[G::JellyBean], R::Rare, NO_STATS, NO_STATS),
    row("28", "Knockoff Temu Glowy Jelly Bean", c(1), T::Spell, &[G::JellyBean], R::Rare, NO_STATS, NO_STATS),
    row("29", "GIGA Glowy Jelly Bean", c(7), T::Spell, &[G::JellyBean], R::Rare, NO_STATS, NO_STATS),
    row("30", "Archivist", c(2), T::Unit, &[G::Human], R::Rare, st(4, 5), st(8, 10)),
    row("31", "KY's Math Equation", c(1), T::Spell, &[G::Ky], R::Rare, NO_STATS, NO_STATS),
    row("32", "Prem Panther", c(3), T::Unit, &[G::Beast], R::Rare, st(7, 6), st(14, 12)),
    row("33", "Unstable Clone Machine", c(3), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("34", "Collateral Damage", c(4), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("35", "Lunar Eclipse", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("36", "Magic Jammed", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("37", "Gravedigger", c(2), T::Unit, &[], R::Rare, st(3, 3), st(6, 6)),
    row("38", "Quickstriker", c(3), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("39", "Recycling Initiative", c(0), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("40", "Echoes of the Forgotten", c(2), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("41", "Sheepish", c(1), T::Trap, &[], R::Epic, NO_STATS, NO_STATS),
    row("42", "Selective Breeding", c(2), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("43", "Big Felinor", c(4), T::Unit, &[G::Felinor], R::Rare, st(3, 10), st(6, 20)),
    row("44", "True Strike", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("45", "Deft Duelist", c(2), T::Unit, &[G::Human], R::Rare, st(4, 3), st(8, 6)),
    row("46", "Suppressive Aura", emb(1, 3), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("47", "Fig of Life", c(3), T::Spell, &[G::Fruit], R::Common, NO_STATS, NO_STATS),
    row("48", "5pek Controller", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("49", "Snom Bunny Mind Control", c(5), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("50", "K-Pop Fanatic", c(3), T::Unit, &[G::Human], R::Epic, st(1, 1), st(2, 2)),
    row("51", "KY's Private Tutor", c(1), T::Spell, &[G::Ky], R::Epic, NO_STATS, NO_STATS),
    row("51.1", "KY's Empty Notebook", c(1), T::Spell, &[G::Ky, G::Token], R::Token, NO_STATS, NO_STATS),
    row("52", "Silly Silas", c(4), T::Unit, &[G::Human], R::Legendary, st(7, 7), st(14, 14)),
    row("53", "Reno", c(3), T::Unit, &[G::Human], R::Common, st(4, 6), st(8, 12)),
    row("54", "Straaza", c(5), T::Unit, &[], R::Common, st(6, 6), st(12, 12)),
    row("55", "Lava Golem", c(3), T::Unit, &[], R::Rare, st(10, 5), st(20, 10)),
    row("56", "Jilliax", emb(2, 3), T::Unit, &[], R::Common, st(3, 2), st(6, 4)),
    row("57", "Conjure KY", c(3), T::Spell, &[G::Ky], R::Common, NO_STATS, NO_STATS),
    row("58", "Rush Token Farm", c(2), T::FieldSpell, &[], R::Common, NO_STATS, NO_STATS),
    row("59", "Unbiased Immigration", emb(3, 5), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("60", "Bear Honeypot", c(1), T::Trap, &[], R::Epic, NO_STATS, NO_STATS),
    row("61", "Prejudiced Postdoc", c(2), T::Unit, &[G::Human], R::Rare, st(2, 4), st(4, 8)),
    row("62", "Friend of Felinors", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("63", "Plastic Surgery", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("64", "Gifted Program", c(2), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("65", "Anguish Amulet", c(1), T::FieldSpell, &[G::Quickdraw], R::Epic, NO_STATS, NO_STATS),
    row("65.1", "Spikey Pillow", c(1), T::Unit, &[G::Token], R::Token, st(0, 2), st(0, 4)),
    row("66", "The Rock", c(4), T::Unit, &[G::Human], R::Common, st(10, 10), st(20, 20)),
    row("67", "Zoomerbin Oomen", c(1), T::Unit, &[G::Human], R::Rare, st(1, 2), st(2, 4)),
    row("68", "Twisted Sorcerer", c(2), T::Unit, &[], R::Common, st(5, 5), st(10, 10)),
    row("69", "Call to Arms", c(2), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("70", "Spiteful Stab", c(2), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("71", "Intern Stimmy", c(1), T::FieldTrap, &[], R::Rare, NO_STATS, NO_STATS),
    row("72", "Reminisce", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("73", "Anti-oneshot Armor", c(2), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("74", "Adaptive UI", X, T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("75", "Infinite Reserves", c(0), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("76", "Field of Dreams", c(0), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("77", "Professor Curvature", c(2), T::Unit, &[G::Human], R::Rare, st(4, 5), st(8, 10)),
    row("78", "/fullsend", c(4), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("79", "Twinspell", c(1), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("80", "Zao Gao", c(2), T::Spell, &[G::Cn], R::Rare, NO_STATS, NO_STATS),
    row("81", "Radiant Saintess", c(2), T::Unit, &[G::Human], R::Epic, st(2, 2), st(4, 4)),
    row("82", "KY's Trial", c(3), T::Spell, &[G::Ky], R::Rare, NO_STATS, NO_STATS),
    row("83", "Transmogulate", emb(2, 4), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("84", "Going Long", emb(2, 4), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("85", "Unlicensed Experimentation", c(3), T::Trap, &[], R::Legendary, NO_STATS, NO_STATS),
    row("86", "\"Miss\" Mrow", c(1), T::Unit, &[G::Felinor], R::Epic, st(1, 1), st(2, 2)),
    row("87", "Pocket Chaos", c(4), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("88", "Twisting Nether", c(4), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("89", "Corpse Eater", c(5), T::Unit, &[G::Beast], R::Epic, st(2, 2), st(4, 4)),
    row("90", "Super-Virus Injection", c(0), T::Spell, &[G::Cn], R::Rare, NO_STATS, NO_STATS),
    row("90.1", "Super-Virus", c(1), T::Spell, &[G::Cn, G::Token], R::Token, NO_STATS, NO_STATS),
    row("91", "Fed Fauci", c(3), T::Unit, &[G::Human, G::Plague], R::Rare, st(1, 8), st(2, 16)),
    row("92", "Felinor Fiender", c(2), T::Unit, &[G::Human], R::Legendary, st(5, 7), st(10, 14)),
    row("93", "Combo-Index", c(4), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("93.1", "Combo-Fodder", c(0), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("94", "Genn's Greed", c(4), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row(
        "95",
        "Call to Chaos (Core Edition)",
        c(5),
        T::Spell,
        &[G::CallToChaos],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row("95.1", "Chaos Golem", c(5), T::Unit, &[G::Golem, G::Token], R::Token, st(8, 8), st(16, 16)),
    row("96", "My Pawn", c(1), T::Trap, &[], R::Mythic, NO_STATS, NO_STATS),
    row("97", "Zephrys", c(1), T::Spell, &[], R::Mythic, NO_STATS, NO_STATS),
    row("98", "Heroic Power", c(1), T::FieldSpell, &[G::Quickdraw], R::Mythic, NO_STATS, NO_STATS),
    row("99", "Craft a Card", c(5), T::Spell, &[], R::Mythic, NO_STATS, NO_STATS),
    row("100", "Ceaseless Void", c(100), T::Unit, &[G::Terminus], R::Mythic, st(10, 10), st(20, 20)),
    row("T-rush", "Rush Token", c(1), T::Unit, &[G::Token], R::Token, st(3, 3), st(6, 6)),
    row("T-sheep", "Sheep Token", c(1), T::Unit, &[G::Beast, G::Token], R::Token, st(1, 1), st(2, 2)),
    row("T-felinor", "Felinor Token", c(1), T::Unit, &[G::Felinor, G::Token], R::Token, st(1, 1), st(2, 2)),
    row("T-bread", "Bread Token", c(0), T::Unit, &[G::Token], R::Token, st(0, 0), st(0, 0)),
    row("T-coin", "The Coin", c(0), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-ghoul", "Ghoul Token", c(0), T::Unit, &[G::Token], R::Token, st(0, 0), st(0, 0)),
];

const CLASSIC: &[SpecRow] = &[
    row("1", "Curse of the Forgotten Classic", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("2", "The Trickster", c(1), T::Unit, &[G::Human], R::Common, st(2, 1), st(4, 2)),
    row("3", "Book of Heal", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("4", "Palantir", c(1), T::FieldSpell, &[G::Jlockeed], R::Legendary, NO_STATS, NO_STATS),
    row("5", "Tesla", c(2), T::FieldTrap, &[], R::Epic, st(1, 4), st(2, 8)),
    row("6", "Cloaked Toe Cracker", c(2), T::Unit, &[G::Human], R::Common, st(3, 6), st(6, 12)),
    row("7", "InfiniScepter", c(1), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("8", "Pickle", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("9", "Income Tax", c(4), T::Trap, &[], R::Legendary, NO_STATS, NO_STATS),
    row("10", "Exile", c(2), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("11", "Mind Melt", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("12", "Book of Blood", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("13", "Boots on the Ground", c(1), T::Unit, &[G::Human], R::Common, st(2, 1), st(4, 2)),
    row("14", "Shadowstep", c(1), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("15", "Nose Hunter", c(1), T::Unit, &[G::Human], R::Common, st(3, 1), st(6, 2)),
    row("16", "Book of Flame", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("17", "Counterspell", c(2), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("18", "Glitch in the System", c(3), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("19", "Lizard's Breath", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("20", "The Power to Punish", c(4), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("21", "Turtinator", c(2), T::Unit, &[G::Beast], R::Common, st(5, 4), st(10, 8)),
    row("22", "Mid Runner", c(1), T::Unit, &[G::Human], R::Common, st(2, 1), st(4, 2)),
    row("23", "Devil's Pact", c(2), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("24", "Book of Knowledge", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("25", "Lag in the System", c(0), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("26", "Rapid Draw", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("27", "Pestilent Slime", c(0), T::Unit, &[G::Plague, G::Beast], R::Common, st(1, 1), st(2, 2)),
    row("28", "Second Wind", c(0), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("29", "Book of Vital Kill", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("30", "Recycle", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("31", "Cookie Guild", c(2), T::Unit, &[G::Human], R::Common, st(2, 4), st(4, 8)),
    row("32", "Felinor Feelings", c(3), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("33", "Joro", c(0), T::Unit, &[], R::Legendary, st(1, 1), st(2, 2)),
    row("34", "Ancient Acquisition", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("35", "Prep", emb(0, 2), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("36", "Burn", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("37", "Last Hurrah", c(0), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("38", "Jackiestan Auctioneer", c(3), T::FieldTrap, &[G::Human], R::Rare, st(4, 4), st(8, 8)),
    row("39", "Outbreak", c(4), T::Spell, &[G::Plague], R::Epic, NO_STATS, NO_STATS),
    row("40", "MC Tech", c(1), T::Unit, &[G::Human], R::Rare, st(3, 3), st(6, 6)),
    row("41", "State of the Game", c(1), T::Unit, &[], R::Common, st(2, 2), st(4, 4)),
    row("42", "Transmutable Toxins", c(2), T::FieldSpell, &[G::Plague], R::Rare, NO_STATS, NO_STATS),
    row("43", "Plague Nuke", c(4), T::Spell, &[G::Plague], R::Epic, NO_STATS, NO_STATS),
    row("44", "Back from the GY", c(4), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("45", "Nature Titan", c(2), T::Unit, &[], R::Legendary, st(6, 6), st(12, 12)),
    row("46", "Divine Favor", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("47", "Recurring Felinor", c(3), T::Unit, &[G::Felinor], R::Rare, st(4, 3), st(8, 6)),
    row("48", "Hired Shrimp", c(2), T::Unit, &[G::Beast], R::Common, st(3, 2), st(6, 4)),
    row("49", "Anti-Greed Machine", c(3), T::Unit, &[], R::Common, st(8, 9), st(16, 18)),
    row("50", "Voidwalker", c(2), T::Unit, &[], R::Rare, st(8, 3), st(16, 6)),
    row("51", "Back Breaker", c(1), T::Unit, &[], R::Common, st(3, 2), st(6, 4)),
    row("52", "Final Gambit", c(2), T::Trap, &[], R::Epic, NO_STATS, NO_STATS),
    row("53", "Plague Crawler", c(1), T::Unit, &[G::Plague, G::Beast], R::Common, st(2, 1), st(4, 2)),
    row("54", "Rewind", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("55", "Book of Wildfire", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("56", "Spell Tyrant", c(4), T::Unit, &[], R::Legendary, st(5, 5), st(10, 10)),
    row("57", "Echo", c(1), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("58", "Common Resources", c(3), T::FieldSpell, &[], R::Common, NO_STATS, NO_STATS),
    row("59", "Plague Doctor", c(1), T::Unit, &[G::Human, G::Plague], R::Common, st(2, 3), st(4, 6)),
    row("60", "Pile On", c(7), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("61", "Plague Bringer Goliath", c(3), T::Unit, &[G::Plague], R::Rare, st(7, 7), st(14, 14)),
    row("62", "Living Bomb", c(3), T::FieldSpell, &[G::Plague], R::Rare, NO_STATS, NO_STATS),
    row("63", "Crop Dusting", c(1), T::Trap, &[G::Plague], R::Common, NO_STATS, NO_STATS),
    row("64", "Malzahar's Recycler", c(1), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("65", "Ace in the Hole", c(2), T::FieldTrap, &[], R::Common, NO_STATS, NO_STATS),
    row("66", "EU Striker", c(2), T::Unit, &[G::Human], R::Common, st(5, 4), st(10, 8)),
    row("67", "Felinor Feeler", c(1), T::Unit, &[G::Human], R::Common, st(2, 4), st(4, 8)),
    row("68", "Small Card Lobbyist", c(4), T::Unit, &[], R::Common, st(9, 12), st(18, 24)),
    row("69", "Plague Charger", c(2), T::Unit, &[G::Plague, G::Beast], R::Rare, st(4, 2), st(8, 4)),
    row("70", "Book of Plague", c(1), T::Spell, &[G::Book, G::Plague], R::Epic, NO_STATS, NO_STATS),
    row("71", "Lane Eater", c(3), T::Unit, &[G::Beast], R::Common, st(4, 4), st(8, 8)),
    row("72", "Grand Counterspell", c(2), T::Trap, &[], R::Rare, NO_STATS, NO_STATS),
    row("73", "Nurse Cleaver", c(2), T::Unit, &[], R::Common, st(2, 4), st(4, 8)),
    row("74", "Corpse Plantation", c(3), T::FieldSpell, &[G::Plague], R::Epic, NO_STATS, NO_STATS),
    row("75", "Argusland", c(2), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("76", "Plague Bringer", c(2), T::Unit, &[G::Plague], R::Rare, st(4, 4), st(8, 8)),
    row("77", "Anti-Magic Monkey", c(2), T::Unit, &[G::Beast], R::Common, st(5, 5), st(10, 10)),
    row("78", "Mutate Spell", c(1), T::FieldSpell, &[G::Plague], R::Rare, NO_STATS, NO_STATS),
    row("79", "Risky Die", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("80", "BOOM! Big Max", c(4), T::Unit, &[G::Acclaimed], R::Legendary, st(13, 8), st(26, 16)),
    row("81", "The Power to Thrive", c(3), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("82", "Sheeople", c(1), T::Unit, &[G::Beast], R::Common, st(1, 1), st(2, 2)),
    row("83", "Flame Lance", c(3), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("84", "Lockdown", c(1), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("85", "King Wagtoggle", c(4), T::Unit, &[], R::Legendary, st(7, 7), st(14, 14)),
    row("86", "Genn", c(4), T::Unit, &[], R::Common, st(14, 14), st(42, 42)),
    row("87", "Plague Chalice", X, T::FieldSpell, &[G::Plague], R::Epic, NO_STATS, NO_STATS),
    row("88", "Siphon Squad", c(3), T::FieldTrap, &[], R::Rare, NO_STATS, NO_STATS),
    row("89", "Paul Allen's Ghost", c(2), T::Unit, &[], R::Rare, st(5, 6), st(10, 12)),
    row("90", "In Too Deep", c(1), T::FieldSpell, &[G::Quickdraw, G::Quest], R::Mythic, NO_STATS, NO_STATS),
    // Issue #170, R674: Glitch, the hidden token R673's roll makes, blank on both faces.
    row("T-glitch", "Glitch", c(0), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
];

const CLASSIC_PLUS: &[SpecRow] = &[
    row("1", "Doom Shroom", c(4), T::Trap, &[], R::Epic, NO_STATS, NO_STATS),
    row("2", "Groom Shroom", c(5), T::Trap, &[G::Felinor], R::Epic, NO_STATS, NO_STATS),
    row("3", "Second Amendment Snake", c(2), T::Unit, &[G::Plague, G::Beast], R::Rare, st(1, 6), st(2, 12)),
    row("4", "Juhan Biggest Bat", c(3), T::Unit, &[G::Cn, G::Beast], R::Common, st(9, 6), st(18, 12)),
    row("5", "Guy Att", c(2), T::Unit, &[G::Human], R::Common, st(6, 8), st(12, 16)),
    row("6", "Wrong-House Attacker", c(1), T::Unit, &[G::Human], R::Common, st(1, 1), st(2, 2)),
    row("7", "The House", c(3), T::FieldSpell, &[G::Plague], R::Rare, NO_STATS, NO_STATS),
    row("8", "Withering Storm", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("9", "Silence", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("10", "New Wraps", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("11", "Anime Armor", c(2), T::Unit, &[], R::Rare, st(3, 3), st(6, 6)),
    row("12", "The Mother Pancake", c(4), T::Unit, &[G::Pancake], R::Legendary, st(7, 7), st(14, 14)),
    row("12.1", "Devour", c(0), T::Spell, &[G::Pancake, G::Token], R::Token, NO_STATS, NO_STATS),
    row("12.2", "Death Boil", c(1), T::Spell, &[G::Pancake, G::Token], R::Token, NO_STATS, NO_STATS),
    row("12.3", "Fluffy Grip", c(1), T::Spell, &[G::Pancake, G::Token], R::Token, NO_STATS, NO_STATS),
    row("12.4", "Powder Spray", c(1), T::Spell, &[G::Pancake, G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "12.5",
        "Anti-Waffle Shell",
        c(1),
        T::FieldSpell,
        &[G::Pancake, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row("12.6", "Frozen Wastes", c(2), T::Spell, &[G::Pancake, G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "12.7",
        "Legion of the Hungry",
        c(2),
        T::Spell,
        &[G::Pancake, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row("12.8", "Frostspatula", c(2), T::FieldSpell, &[G::Pancake, G::Token], R::Token, st(7, 3), st(14, 6)),
    row("13", "Mommy Barker", c(1), T::Unit, &[G::Human, G::Pancake], R::Legendary, st(2, 1), st(4, 2)),
    row("14", "Forever&", c(1), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("15", "Conjure Rush Token", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("16", "Conjure Rush Token+", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("17", "Conjure Rush Token++", c(4), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("18", "Gullible Treatler", c(2), T::Unit, &[G::Human], R::Common, st(8, 9), st(16, 18)),
    row("19", "League of Losers", c(4), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("19.1", "Top Loser", c(2), T::Unit, &[G::Token], R::Token, st(3, 3), st(6, 6)),
    row("19.2", "Jungle Loser", c(2), T::Unit, &[G::Token], R::Token, st(3, 3), st(6, 6)),
    row("19.3", "Mid Loser", c(2), T::Unit, &[G::Token], R::Token, st(3, 3), st(6, 6)),
    row("19.4", "Support Loser", c(2), T::Unit, &[G::Token], R::Token, st(3, 3), st(6, 6)),
    row("19.5", "Bot Loser", c(2), T::Unit, &[G::Token], R::Token, st(3, 3), st(6, 6)),
    row("20", "Mushroom Power", c(1), T::Unit, &[], R::Common, st(2, 2), st(4, 4)),
    row("21", "Whirlwind", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("22", "Blood Moon", c(2), T::Trap, &[], R::Rare, NO_STATS, NO_STATS),
    row("23", "Dropshipping", c(1), T::Spell, &[G::Cn], R::Epic, NO_STATS, NO_STATS),
    row("24", "Crushing Walls", c(3), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("25", "Soul Shot", c(2), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("26", "Tommy Tempo", c(3), T::Unit, &[G::Human], R::Common, st(2, 2), st(4, 4)),
    row("27", "Zephrys Zealotism", c(5), T::Spell, &[], R::Mythic, NO_STATS, NO_STATS),
    row("28", "Nuestro hogar, nuestras tumbas", c(2), T::Unit, &[], R::Common, st(3, 4), st(6, 8)),
    row("29", "Portal to the Past", c(3), T::Spell, &[], R::Mythic, NO_STATS, NO_STATS),
    row("30", "Felinor Fuser", c(4), T::Unit, &[G::Felinor], R::Epic, st(3, 3), st(6, 6)),
    row("31", "Fusion Lab", c(2), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("32", "Otherworldly Removal", c(4), T::Spell, &[G::Otherworldly], R::Epic, NO_STATS, NO_STATS),
    row("32.1", "Execute", c(1), T::Spell, &[G::OtherOrigins, G::Token], R::Token, NO_STATS, NO_STATS),
    row("32.2", "Brawl", c(3), T::Spell, &[G::OtherOrigins, G::Token], R::Token, NO_STATS, NO_STATS),
    row("32.3", "Blade Storm", c(1), T::Spell, &[G::OtherOrigins, G::Token], R::Token, NO_STATS, NO_STATS),
    row("33", "Ivory Tower", c(1), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("34", "Memory Leak", c(1), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("35", "Rollback", c(3), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("36", "Conjure Bones", emb(2, 4), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("36.1", "Bone Storm", c(1), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("37", "Wardrum", c(3), T::Unit, &[G::Quickdraw, G::Acclaimed], R::Legendary, st(4, 4), st(8, 8)),
    row("38", "Solarius", c(2), T::Unit, &[G::Catalyst], R::Epic, st(3, 2), st(6, 4)),
    row("38.1", "Solarius Prime", c(2), T::Unit, &[G::Prime, G::Token], R::Token, st(9, 5), st(18, 10)),
    row("39", "Book Worm", c(2), T::Unit, &[G::Plague, G::Beast], R::Common, st(1, 6), st(2, 12)),
    row("40", "Appropriations", X, T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("41", "KY's Constant", c(1), T::Spell, &[G::Ky], R::Rare, NO_STATS, NO_STATS),
    row("42", "KY's Test", c(1), T::Spell, &[G::Ky], R::Legendary, NO_STATS, NO_STATS),
    row("42.1", "KY's Gift", c(4), T::FieldSpell, &[G::Ky, G::Token], R::Token, NO_STATS, NO_STATS),
    row("43", "AI Slop", c(3), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("44", "Simplicity Audit", c(3), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("45", "Complexity Audit", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row(
        "46",
        "Felinor Flagbearer",
        c(2),
        T::Unit,
        &[G::Felinor, G::Catalyst],
        R::Legendary,
        st(4, 4),
        st(8, 8),
    ),
    row(
        "46.1",
        "Felinor Flagbearer Prime",
        c(2),
        T::Unit,
        &[G::Felinor, G::Prime, G::Token],
        R::Token,
        st(5, 5),
        st(10, 10),
    ),
    row("47", "Jogg's Box", c(5), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("48", "Jlockeed's Lobbyist", c(1), T::Unit, &[G::Jlockeed], R::Legendary, st(0, 3), st(0, 6)),
    row("49", "Jay Fungus", c(3), T::Unit, &[], R::Rare, st(4, 7), st(8, 14)),
    row("50", "Adaptive Growth", c(1), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("51", "Jlockeed's J15 Fighter", c(3), T::Unit, &[G::Jlockeed], R::Epic, st(7, 2), st(14, 4)),
    row(
        "52",
        "Jlockeed's Permanent Defense Contract",
        c(4),
        T::Spell,
        &[G::Jlockeed],
        R::Epic,
        NO_STATS,
        NO_STATS,
    ),
    row("53", "Book of Tokens", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("54", "Book of Books", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("55", "Book of Greed", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("56", "Book of Pain", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("57", "Book of Stats", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("58", "Fruit Basket", c(1), T::Spell, &[G::Fruit], R::Rare, NO_STATS, NO_STATS),
    row("59", "All Purpose Apple", c(1), T::Spell, &[G::Fruit], R::Rare, NO_STATS, NO_STATS),
    row("60", "Doctors Orders", c(3), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("61", "Bauble Bubble", c(2), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("62", "KY's Papaya", c(2), T::Spell, &[G::Fruit, G::Ky], R::Epic, NO_STATS, NO_STATS),
    row("63", "Fruit Tree", c(4), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("64", "Mulch Muncher", c(6), T::Unit, &[G::Beast], R::Rare, st(12, 12), st(24, 24)),
    row("65", "Two Grapes", c(2), T::Spell, &[G::Fruit], R::Rare, NO_STATS, NO_STATS),
    row("65.1", "Rotten Grape", c(1), T::Spell, &[G::Fruit, G::Token], R::Token, NO_STATS, NO_STATS),
    row("65.2", "Normal Grape", c(1), T::Spell, &[G::Fruit, G::Token], R::Token, NO_STATS, NO_STATS),
    row("65.3", "Large Grape", c(3), T::Spell, &[G::Fruit, G::Token], R::Token, NO_STATS, NO_STATS),
    row("65.4", "Golden Grape", c(1), T::Spell, &[G::Fruit, G::Token], R::Token, NO_STATS, NO_STATS),
    row("65.5", "Mythic Grape", c(0), T::Spell, &[G::Fruit, G::Token], R::Token, NO_STATS, NO_STATS),
    row("66", "Vine of Grapes", c(4), T::Spell, &[G::Fruit], R::Rare, NO_STATS, NO_STATS),
    row("67", "Pear", c(2), T::Spell, &[G::Fruit], R::Rare, NO_STATS, NO_STATS),
    row("68", "Organic Produce", c(5), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("69", "Buff Billy", X, T::Unit, &[G::Human], R::Rare, st(2, 2), st(4, 4)),
    row("70", "Chaos Machine", c(3), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("71", "Book of Buff", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("72", "Book of Nerf", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row(
        "73",
        "Call to Chaos (Classic Edition)",
        c(5),
        T::Spell,
        &[G::CallToChaos],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row("73.1", "Classic Golem", c(5), T::Unit, &[G::Golem, G::Token], R::Token, st(8, 8), st(16, 16)),
    row("74", "Twice Forward One Step Backwards", c(2), T::FieldTrap, &[], R::Mythic, NO_STATS, NO_STATS),
    row("75", "J-lease J-Jungle EX-plorer", c(3), T::Unit, &[], R::Legendary, st(5, 5), st(10, 10)),
    row("75.1", "J-lease J-Jungle EX-plorer Pack", c(2), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("76", "Brother Lar", c(1), T::Unit, &[G::Cn, G::Human], R::Rare, st(1, 1), st(2, 2)),
    row("76.1", "Brother Ping", c(2), T::Unit, &[G::Cn, G::Human, G::Token], R::Token, st(4, 4), st(8, 8)),
    row("77", "Anti-Softlock", c(2), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("78", "Claude's Datacenter", c(5), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("T-AI-1", "Helpful Assistant", c(1), T::Unit, &[G::Ai, G::Token], R::Token, st(1, 3), st(2, 6)),
    row("T-AI-2", "Scaling Law", c(2), T::Unit, &[G::Ai, G::Token], R::Token, st(2, 2), st(4, 4)),
    row("T-AI-3", "Hallucination", c(0), T::Spell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-AI-4", "Chain of Thought", c(1), T::Spell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-AI-5", "Autocomplete", c(0), T::Spell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-AI-6", "Datacenter Fire", c(2), T::Spell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-AI-7", "Alignment Tax", c(1), T::Spell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-AI-8", "Rate Limit", c(1), T::Trap, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-AI-9", "Refusal", c(1), T::Trap, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-AI-10", "Fine-Tuning", c(2), T::FieldSpell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
];

/// R1420: the Meditative set's rows, from docs/meditative-set.md's card headers (M6), each token after its card.
const MEDITATIVE: &[SpecRow] = &[
    row("1", "Disruptive Disruptor", c(2), T::FieldSpell, &[], R::Common, NO_STATS, NO_STATS),
    row("2", "Rampaging Rhino", c(2), T::Unit, &[G::Beast], R::Common, st(5, 9), st(10, 18)),
    row("3", "Jlockwork Machine", c(3), T::Unit, &[], R::Rare, st(10, 10), st(20, 20)),
    row("4", "Juicy Kumquat Melon", c(4), T::Spell, &[G::Fruit], R::Epic, NO_STATS, NO_STATS),
    row("5", "Death by 1000 cuts", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("6", "Me no Likey", c(0), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("7", "Introspection", c(5), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("8", "Reach the Summit", c(0), T::Spell, &[G::Quickdraw, G::Wincon], R::Mythic, NO_STATS, NO_STATS),
    row("9", "Joint Filing", c(3), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("10", "Double Counting", c(4), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("11", "Double Header", c(5), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("12", "Fear Mongerer", c(2), T::Unit, &[G::Human], R::Epic, st(5, 7), st(10, 14)),
    row("13", "Gatling Pea", c(2), T::Unit, &[], R::Epic, st(2, 6), st(4, 12)),
    row("14", "Prime Time", c(3), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("15", "Smelly Steven", c(2), T::Unit, &[G::Human], R::Common, st(5, 5), st(10, 10)),
    row("16", "Trenful Trickster", c(2), T::Unit, &[], R::Rare, st(1, 2), st(2, 4)),
    row("17", "True Craft a Card", c(0), T::Spell, &[], R::Mythic, NO_STATS, NO_STATS),
    row("18", "Expedition12", c(1), T::Spell, &[G::Quickdraw], R::Epic, NO_STATS, NO_STATS),
    row("19", "Expedition123", c(1), T::Spell, &[G::Quickdraw], R::Epic, NO_STATS, NO_STATS),
    row("19.1", "Temporal Rift", c(1), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "20",
        "Aestheticize the Game",
        c(0),
        T::Spell,
        &[G::Quickdraw, G::Wincon],
        R::Mythic,
        NO_STATS,
        NO_STATS,
    ),
    row("21", "API Key Fishing", emb(0, 1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("22", "Mind Games", c(2), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("22.1", "Fortify Mind", c(0), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("23", "Golly Bob Howdy", c(1), T::Unit, &[G::Human], R::Common, st(3, 5), st(6, 10)),
    row("24", "Polymorph", c(3), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("25", "Blue-Eyes White Felinor", c(1), T::Unit, &[G::Felinor], R::Rare, st(12, 9), st(24, 18)),
    row("26", "Alternate Fate", c(2), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("27", "Clip-Farming Lawyer", c(2), T::Unit, &[G::Human], R::Common, st(6, 5), st(12, 10)),
    row("28", "Shade-iris", c(2), T::Unit, &[], R::Common, st(7, 4), st(14, 8)),
    row("28.1", "Ancient Curse", c(2), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("29", "Forbiddenous Factory", c(2), T::FieldSpell, &[G::Plague], R::Rare, NO_STATS, NO_STATS),
    row("30", "Fickle E-Kitten", c(1), T::Unit, &[G::Felinor], R::Epic, st(5, 5), st(10, 10)),
    row("30.1", "Love Bomb", c(1), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("31", "The Conductor", c(3), T::Unit, &[G::Human], R::Rare, st(7, 9), st(14, 18)),
    row("32", "Spiritually 中国", c(4), T::Spell, &[G::Cn], R::Epic, NO_STATS, NO_STATS),
    row("33", "First Day of 学校", c(1), T::Spell, &[G::Cn], R::Rare, NO_STATS, NO_STATS),
    row("34", "高考", c(5), T::Spell, &[G::Cn, G::Ky], R::Rare, NO_STATS, NO_STATS),
    row("35", "RCTA (CN)", c(1), T::Spell, &[G::Cn], R::Common, NO_STATS, NO_STATS),
    row("36", "CN Peptides", c(1), T::Spell, &[G::Cn], R::Common, NO_STATS, NO_STATS),
    row("37", "CN in a Bottle", c(1), T::Spell, &[G::Cn], R::Epic, NO_STATS, NO_STATS),
    row("38", "H1B Printer", c(5), T::FieldSpell, &[G::Cn, G::Ky], R::Rare, NO_STATS, NO_STATS),
    row("39", "赌石 Addict", c(2), T::Unit, &[G::Cn], R::Rare, st(4, 4), st(8, 8)),
    row("39.1", "Auspicious Rock", c(0), T::Spell, &[G::Cn, G::Token], R::Token, NO_STATS, NO_STATS),
    row("39.2", "Jade", c(0), T::Spell, &[G::Cn, G::Token], R::Token, NO_STATS, NO_STATS),
    row("39.3", "Dud", c(0), T::Spell, &[G::Cn, G::Token], R::Token, NO_STATS, NO_STATS),
    row("39.4", "Red Jade", c(0), T::Spell, &[G::Cn, G::Token], R::Token, NO_STATS, NO_STATS),
    row("39.5", "Jade Beauty", c(10), T::Unit, &[G::Cn, G::Token], R::Token, st(20, 20), st(40, 40)),
    row("39.6", "Cosmic Jade", c(0), T::Spell, &[G::Cn, G::Token], R::Token, NO_STATS, NO_STATS),
    row("40", "Feng Shui", c(2), T::FieldSpell, &[G::Cn], R::Legendary, NO_STATS, NO_STATS),
    row("41", "CN Smuggler", c(3), T::Unit, &[G::Cn], R::Rare, st(4, 5), st(8, 10)),
    row("42", "CN Flea Market", c(2), T::Spell, &[G::Cn], R::Legendary, NO_STATS, NO_STATS),
    row("43", "CN Jade Market", X, T::Spell, &[G::Cn], R::Rare, NO_STATS, NO_STATS),
    row("44", "CN Jade Well", c(3), T::FieldSpell, &[G::Cn], R::Rare, NO_STATS, NO_STATS),
    row(
        "45",
        "Knowledge Breaker",
        c(1),
        T::Unit,
        &[G::Cn, G::Ky, G::Catalyst],
        R::Legendary,
        st(1, 3),
        st(2, 6),
    ),
    row(
        "45.1",
        "Knowledge Breaker Prime",
        c(4),
        T::Unit,
        &[G::Cn, G::Ky, G::Prime, G::Token],
        R::Token,
        st(6, 18),
        st(12, 36),
    ),
    row("46", "Conjure Intellect", emb(3, 4), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("47", "饕餮", c(5), T::Unit, &[G::Cn, G::Beast], R::Legendary, st(2, 2), st(4, 4)),
    row("48", "Tranquility", c(2), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("49", "YileGPT", c(2), T::Unit, &[G::Cn, G::Acclaimed, G::Catalyst], R::Mythic, st(2, 6), st(4, 12)),
    row(
        "49.1",
        "YileGPT Prime",
        c(5),
        T::Unit,
        &[G::Cn, G::Acclaimed, G::Prime, G::Token],
        R::Token,
        st(8, 20),
        st(16, 40),
    ),
    row("49.2", "Yile's Virus", c(2), T::Unit, &[G::Cn, G::Token], R::Token, st(0, 8), st(0, 16)),
    row("49.3", "AI Girlfriend", c(4), T::Unit, &[G::Cn, G::Token], R::Token, st(2, 30), st(4, 60)),
    row("50", "CN Tech", c(0), T::Spell, &[G::Cn], R::Rare, NO_STATS, NO_STATS),
    row("51", "Devin Bot", c(2), T::Unit, &[], R::Legendary, st(1, 1), st(2, 2)),
    row("52", "Economic Anxiety", c(1), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("53", "Prestige", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("54", "Money Machine", c(1), T::FieldSpell, &[], R::Common, NO_STATS, NO_STATS),
    row("55", "Dragon Fruit", c(3), T::Spell, &[G::Cn, G::Fruit], R::Rare, NO_STATS, NO_STATS),
    row("56", "House Party", c(3), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("57", "Clip-Farming Critikal", c(1), T::Unit, &[G::Human], R::Common, st(4, 1), st(8, 2)),
    row("58", "Permanent Underclassman", c(2), T::Unit, &[G::Human], R::Common, st(3, 3), st(6, 6)),
    row("59", "Permanent Upperclassman", c(4), T::Unit, &[G::Human], R::Rare, st(3, 3), st(6, 6)),
    row("60", "Eschews", c(3), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("61", "Joon Juicer", c(3), T::Unit, &[G::Human], R::Common, st(7, 6), st(14, 12)),
    row("62", "Small Time Recruits", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("63", "Skull of J'Nari", c(3), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("64", "Traitorous Blood", c(1), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("65", "Keymaster Keenus", c(4), T::Unit, &[], R::Legendary, st(1, 1), st(2, 2)),
    row("66", "Fiery Waraxe", c(2), T::FieldSpell, &[], R::Common, st(3, 2), st(6, 4)),
    row("67", "Sentient Cat Ears", c(1), T::Unit, &[G::Felinor], R::Epic, st(1, 1), st(2, 2)),
    row("68", "Catnip", c(1), T::FieldTrap, &[G::Felinor], R::Rare, st(5, 5), st(10, 10)),
    row("69", "The Maestro", c(3), T::Unit, &[G::Human, G::Plague], R::Rare, st(2, 2), st(4, 4)),
    row("70", "I'M WILL BE YOUR DOOM", c(1), T::Unit, &[], R::Common, st(5, 8), st(10, 16)),
    row("70.1", "Ready… I'm", c(1), T::Unit, &[G::Token], R::Token, st(2, 1), st(4, 2)),
    row("71", "Pareto Optimality", c(3), T::FieldSpell, &[], R::Mythic, NO_STATS, NO_STATS),
    row("71.1", "The Cane", c(2), T::FieldSpell, &[G::Cn, G::Token], R::Token, st(3, 1), st(6, 2)),
    row("72", "The Banisher", c(1), T::Unit, &[], R::Common, st(2, 1), st(4, 2)),
    row("73", "Plate Packer", c(2), T::Unit, &[G::Human], R::Common, st(6, 6), st(12, 12)),
    row("74", "Montaña Giant", c(8), T::Unit, &[], R::Epic, st(8, 8), st(16, 16)),
    row("75", "Ever Growing Tree", c(4), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("76", "Do or Die", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("77", "Bulk Booster", c(4), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("78", "Occidentless Mandate", c(4), T::Spell, &[G::Cn], R::Epic, NO_STATS, NO_STATS),
    row("79", "Touched by KY", c(4), T::Unit, &[G::Ky], R::Legendary, st(4, 4), st(8, 8)),
    row("80", "Aluneth", c(2), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("81", "Deadman's Hand", emb(0, 1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("82", "Medina Outfitter", c(1), T::Unit, &[G::Human], R::Common, st(1, 1), st(2, 2)),
    row("83", "Medina Enforcer", c(3), T::Unit, &[G::Human], R::Rare, st(4, 7), st(8, 14)),
    row("84", "Volatility", c(1), T::Unit, &[], R::Common, st(1, 1), st(2, 2)),
    row("85", "Playtester", c(2), T::Unit, &[G::Human], R::Rare, st(3, 3), st(6, 6)),
    row("86", "Mayor Medinamogger", c(2), T::Unit, &[], R::Legendary, st(5, 4), st(10, 8)),
    row(
        "87",
        "Tatches the Totem",
        c(0),
        T::Unit,
        &[G::Human, G::Felinor, G::Ky, G::Cn, G::Jlockeed],
        R::Legendary,
        st(0, 3),
        st(0, 6),
    ),
    row("88", "The True Sheep", c(4), T::Unit, &[G::Beast], R::Epic, st(1, 1), st(2, 2)),
    row("89", "Jlarna", c(3), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("90", "Spell Basket", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("91", "Windfast", c(1), T::Unit, &[G::Catalyst], R::Epic, st(1, 1), st(2, 2)),
    row("91.1", "Windfurious Prime", c(3), T::Unit, &[G::Prime, G::Token], R::Token, st(5, 10), st(10, 20)),
    row("92", "Unan", c(3), T::Unit, &[], R::Rare, st(3, 13), st(6, 26)),
    row("93", "Growing Felinor", c(1), T::Unit, &[G::Felinor], R::Common, st(1, 1), st(2, 2)),
    row("93.1", "Growing Felinor Sr", c(1), T::Unit, &[G::Felinor, G::Token], R::Token, st(2, 2), st(4, 4)),
    row(
        "93.2",
        "Growing Felinor Sr Sr",
        c(1),
        T::Unit,
        &[G::Felinor, G::Token],
        R::Token,
        st(3, 3),
        st(6, 6),
    ),
    row(
        "93.3",
        "Growing Felinor Super Senior",
        c(1),
        T::Unit,
        &[G::Felinor, G::Token],
        R::Token,
        st(4, 4),
        st(8, 8),
    ),
    row("94", "Shrinking Felinor", c(4), T::Unit, &[G::Felinor], R::Rare, st(9, 9), st(18, 18)),
    row(
        "95",
        "Call to Chaos (Meditative Edition)",
        c(5),
        T::Spell,
        &[G::CallToChaos],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row("95.1", "CN Golem", c(5), T::Unit, &[G::Cn, G::Golem, G::Token], R::Token, st(8, 8), st(16, 16)),
    row("96", "Meditative Journey", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("96.1", "Journey Complete", c(1), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("97", "Jlockeed's Evil Blueprints", c(0), T::Spell, &[G::Jlockeed], R::Mythic, NO_STATS, NO_STATS),
    row("97.1", "Empty Plot", c(0), T::Unit, &[G::Token], R::Token, st(0, 3), st(0, 6)),
    row("97.2", "Wishing Well", c(1), T::Unit, &[G::Token], R::Token, st(0, 6), st(0, 12)),
    row("97.3", "School", c(2), T::Unit, &[G::Token], R::Token, st(0, 8), st(0, 16)),
    row("97.4", "Mega Church", c(3), T::Unit, &[G::Token], R::Token, st(0, 5), st(0, 10)),
    row("97.5", "Bunker", c(2), T::Unit, &[G::Token], R::Token, st(5, 10), st(10, 20)),
    row("97.6", "University", c(4), T::Unit, &[G::Token], R::Token, st(0, 12), st(0, 24)),
    row("97.7", "The Great Wall", c(2), T::Unit, &[G::Token], R::Token, st(0, 50), st(0, 100)),
    row("97.8", "Prison", c(4), T::Unit, &[G::Token], R::Token, st(0, 16), st(0, 32)),
    row(
        "97.9",
        "Jlockeed's Headquarters",
        c(4),
        T::Unit,
        &[G::Jlockeed, G::Token],
        R::Token,
        st(0, 20),
        st(0, 40),
    ),
    row("98", "Showdown", c(0), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("99", "Paranoia", c(2), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("100", "Greaser", c(2), T::Unit, &[], R::Common, st(7, 7), st(21, 21)),
    row("101", "Gachaholic", c(1), T::Unit, &[G::Cn, G::Human], R::Common, st(1, 1), st(2, 2)),
    row("102", "Catboy Maid SSR+", c(1), T::Unit, &[G::Cn, G::Felinor], R::Common, st(1, 1), st(2, 2)),
];

/// R1420, R1178000: the Meditative+ set's rows, from docs/meditative-plus-set.md's card headers (MP6), each
/// token after its card. #17 is Dogpile, Classic #60 holding the name Pile On (R381, R1178002); #20.1 Lil'
/// Kenny prints 0/0 beside its X/X.
const MEDITATIVE_PLUS: &[SpecRow] = &[
    row("1", "Bob's Plan", c(1), T::Spell, &[G::Quickdraw], R::Mythic, NO_STATS, NO_STATS),
    row("1.1", "Base Camp", c(0), T::Spell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("1.2", "Spa Day", c(3), T::Spell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("1.3", "Garage Sale", c(1), T::Spell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("1.4", "Leg Day", c(3), T::Spell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("1.5", "Star Chart", c(0), T::Spell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("1.6", "Stasis Field", c(2), T::Spell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("2", "NA Tech", c(0), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("3", "Wondrous Wand", emb(1, 4), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("4", "Jlockeed's Supply Drop", emb(2, 3), T::Spell, &[G::Jlockeed], R::Epic, NO_STATS, NO_STATS),
    row("5", "Spirit Lash", emb(0, 1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("6", "Bloodbloom", c(0), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("7", "Life Mage", c(1), T::Unit, &[G::Human], R::Common, st(1, 2), st(2, 4)),
    row("8", "Arch Mage", c(2), T::Unit, &[G::Human], R::Common, st(4, 8), st(8, 16)),
    row("9", "Magic Amplifier", emb(0, 2), T::FieldSpell, &[], R::Common, NO_STATS, NO_STATS),
    row("10", "Medina Grifter", c(1), T::Unit, &[G::Human], R::Common, st(2, 1), st(4, 2)),
    row("11", "Living Mana Potion", c(1), T::Unit, &[G::Potion], R::Rare, st(5, 1), st(10, 2)),
    row("12", "Living Armor Potion", c(1), T::Unit, &[G::Potion], R::Rare, st(1, 5), st(2, 10)),
    row("13", "Living Health Potion", c(1), T::Unit, &[G::Potion], R::Rare, st(3, 3), st(6, 6)),
    row("14", "Potion Pouch", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("15", "Book of Potions", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("16", "Jazakus", c(1), T::Unit, &[G::Human, G::Catalyst], R::Epic, st(2, 2), st(4, 4)),
    row(
        "16.1",
        "Jazakus Prime",
        c(1),
        T::Unit,
        &[G::Human, G::Prime, G::Token],
        R::Token,
        st(8, 8),
        st(16, 16),
    ),
    row("17", "Dogpile", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("18", "Cognitive Offloading", c(1), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("19", "Grubby Gloves", emb(2, 3), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("20", "KY's Competition", c(2), T::Spell, &[G::Ky], R::Rare, NO_STATS, NO_STATS),
    row("20.1", "Lil' Kenny", c(1), T::Unit, &[G::Ky, G::Token], R::Token, st(0, 0), st(0, 0)),
    row("21", "Harmony Spirit", c(2), T::Unit, &[G::Cn], R::Rare, st(3, 7), st(6, 14)),
    row("22", "Mountaintop Garden", c(2), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("23", "Enormous Elderberry", emb(2, 5), T::Spell, &[G::Fruit], R::Epic, NO_STATS, NO_STATS),
    row("24", "Bob, Wisconsin's Strongest Soldier", c(4), T::Unit, &[], R::Legendary, st(5, 5), st(10, 10)),
    row("25", "KY's Intuition", c(2), T::Spell, &[G::Ky], R::Rare, NO_STATS, NO_STATS),
    row("26", "Scratch Pad", c(0), T::Spell, &[], R::Mythic, NO_STATS, NO_STATS),
];

/// R1420, R1857000, R1857001: the Stinkyscape set's rows (docs/stinkyscape-set.md ST13), in catalog order:
/// tokens after their card, then the Dormant Starship, shared tokens and the ten AI cards. The designer's
/// second #21 and #122 are #174 and #175.
const STINKYSCAPE: &[SpecRow] = &[
    row("1", "Freeze Ray", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("2", "Absolute Zero", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("3", "Meteor", c(3), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("4", "Olivian Expanse", c(3), T::Spell, &[], R::Mythic, NO_STATS, NO_STATS),
    row("4.1", "Farewell", c(5), T::Spell, &[G::Terminus, G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "4.2",
        "KY's Last Exam",
        c(5),
        T::Spell,
        &[G::Terminus, G::Ky, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row("4.3", "Event Horizon", c(5), T::Spell, &[G::Terminus, G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "4.4",
        "Last Word",
        c(5),
        T::Trap,
        &[G::Terminus, G::Losecon, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "4.5",
        "1v1 Final Destination",
        c(5),
        T::Trap,
        &[G::Terminus, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row("4.6", "The Big Crunch", c(5), T::Spell, &[G::Terminus, G::Token], R::Token, NO_STATS, NO_STATS),
    row("5", "Masochism Unmasked", c(1), T::FieldTrap, &[], R::Rare, NO_STATS, NO_STATS),
    row("6", "Tylannt", c(2), T::Unit, &[G::Acclaimed, G::Human], R::Mythic, st(6, 4), st(12, 8)),
    row("7", "The Greatest Heist", c(2), T::FieldSpell, &[G::Quest], R::Legendary, NO_STATS, NO_STATS),
    row("8", "Conjure Rosemary Triscuit", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("8.1", "Rosemary Triscuit", c(0), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("9", "Ticketed", c(2), T::FieldSpell, &[], R::Common, NO_STATS, NO_STATS),
    row("10", "Otherworldly Endurance", c(2), T::Spell, &[G::Otherworldly], R::Epic, NO_STATS, NO_STATS),
    row("10.1", "Inner Fire", c(1), T::Spell, &[G::OtherOrigins, G::Token], R::Token, NO_STATS, NO_STATS),
    row("10.2", "Divine Spirit", c(2), T::Spell, &[G::OtherOrigins, G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "10.3",
        "Power Word Shield",
        c(0),
        T::Spell,
        &[G::OtherOrigins, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row("11", "Otherworldly Magic", c(3), T::Spell, &[G::Otherworldly], R::Epic, NO_STATS, NO_STATS),
    row("11.1", "Frostbolt", c(1), T::Spell, &[G::OtherOrigins, G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "11.2",
        "Arcane Missiles",
        c(0),
        T::Spell,
        &[G::OtherOrigins, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row("11.3", "Flame Strike", c(2), T::Spell, &[G::OtherOrigins, G::Token], R::Token, NO_STATS, NO_STATS),
    row("12", "Otherworldly Nightmare", c(5), T::Spell, &[G::Otherworldly], R::Epic, NO_STATS, NO_STATS),
    row(
        "12.1",
        "Shadow Word Death",
        c(1),
        T::Spell,
        &[G::OtherOrigins, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "12.2",
        "Shadow Word Pain",
        c(0),
        T::Spell,
        &[G::OtherOrigins, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row("12.3", "Psychic Scream", c(4), T::Spell, &[G::OtherOrigins, G::Token], R::Token, NO_STATS, NO_STATS),
    row("13", "Asphyxiants Cloud", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("14", "Arm of the Jempire", c(2), T::Unit, &[G::Human], R::Common, st(3, 8), st(6, 16)),
    row("15", "Arg Arg Defender", c(1), T::Unit, &[G::Human], R::Common, st(2, 3), st(4, 6)),
    row("16", "Rod of Ages", c(1), T::FieldSpell, &[], R::Mythic, NO_STATS, NO_STATS),
    row("17", "Imprisoned Ship Smith", c(1), T::Unit, &[G::Human], R::Common, st(2, 2), st(4, 4)),
    row("18", "Imitated Instrumentality", c(4), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("18.1", "MELCHIOR", c(1), T::FieldSpell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("18.2", "BALTHASAR", c(2), T::FieldSpell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("18.3", "CASPER", c(3), T::FieldSpell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("19", "Imprisoned Cosmality", c(2), T::Unit, &[], R::Common, st(8, 6), st(16, 12)),
    row("20", "Tnack Trav", c(2), T::Unit, &[], R::Epic, st(6, 6), st(12, 12)),
    row("21", "Moonberry", c(1), T::Spell, &[G::Fruit], R::Common, NO_STATS, NO_STATS),
    row("22", "Gatinsir", c(4), T::Trap, &[], R::Epic, NO_STATS, NO_STATS),
    row("23", "Warp Disruptor", c(1), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("24", "Warp Disruptor II", c(2), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("25", "KY's Tricknology", c(2), T::Spell, &[G::Ky], R::Epic, NO_STATS, NO_STATS),
    row("26", "ZolarKeth", c(5), T::Unit, &[G::Human, G::Acclaimed], R::Legendary, st(2, 5), st(4, 10)),
    row("27", "Drone Core I", c(0), T::Spell, &[G::DroneCore], R::Common, NO_STATS, NO_STATS),
    row("28", "Drone Core II", c(1), T::Spell, &[G::DroneCore], R::Common, NO_STATS, NO_STATS),
    row("29", "Drone Core III", c(2), T::Spell, &[G::DroneCore], R::Common, NO_STATS, NO_STATS),
    row("30", "Drone Core IV", c(3), T::Spell, &[G::DroneCore], R::Rare, NO_STATS, NO_STATS),
    row("31", "Drone Core V", c(4), T::Spell, &[G::DroneCore], R::Rare, NO_STATS, NO_STATS),
    row("32", "Drone Core VI", c(4), T::Spell, &[G::DroneCore], R::Epic, NO_STATS, NO_STATS),
    row("33", "Drone Core VII", c(7), T::Spell, &[G::DroneCore], R::Epic, NO_STATS, NO_STATS),
    row("34", "Drone Core VIII", c(7), T::Spell, &[G::DroneCore], R::Legendary, NO_STATS, NO_STATS),
    row("35", "Drone Core IX", c(8), T::Spell, &[G::DroneCore], R::Legendary, NO_STATS, NO_STATS),
    row("36", "Drone Core X", c(9), T::Spell, &[G::DroneCore], R::Mythic, NO_STATS, NO_STATS),
    row("37", "Kwzka", c(3), T::Unit, &[G::Human, G::Acclaimed], R::Legendary, st(6, 9), st(12, 18)),
    row("38", "Shield Amplifier", c(1), T::Unit, &[G::Fleet], R::Common, st(1, 1), st(2, 2)),
    row("39", "The Narcor Project", c(4), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("40", "Poison Capsule", c(3), T::Unit, &[G::Plague, G::Fleet], R::Rare, st(2, 2), st(4, 4)),
    row("41", "Drone Sympathizer", c(2), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("42", "Core Researcher", c(2), T::Unit, &[G::Human], R::Rare, st(3, 3), st(6, 6)),
    row("43", "Healing Capsule", c(1), T::Unit, &[G::Fleet], R::Rare, st(2, 2), st(4, 4)),
    row("44", "Great Paperclip Theory I", c(4), T::Spell, &[G::Quickdraw], R::Mythic, NO_STATS, NO_STATS),
    row("45", "Drone Commander", c(5), T::Unit, &[G::Human], R::Epic, st(4, 8), st(8, 16)),
    row("46", "Circadian Halfcycler", c(1), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("47", "Circadian Fullcycler", c(4), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("48", "Ultralight Chassis", c(1), T::Unit, &[G::Fleet], R::Common, st(3, 1), st(6, 2)),
    row("49", "Spacemine", c(2), T::Unit, &[G::Fleet], R::Common, st(5, 1), st(10, 2)),
    row("50", "Beam mk3", c(2), T::Unit, &[G::Weapon, G::Fleet], R::Rare, st(0, 2), st(0, 4)),
    row("51", "Repeater mk3", c(2), T::Unit, &[G::Weapon, G::Fleet], R::Rare, st(0, 2), st(0, 4)),
    row("52", "Cannon mk3", c(2), T::Unit, &[G::Weapon, G::Fleet], R::Rare, st(0, 2), st(0, 4)),
    row("53", "Flak mk3", c(2), T::Unit, &[G::Weapon, G::Fleet], R::Rare, st(0, 2), st(0, 4)),
    row("54", "Beam mk4", c(3), T::Unit, &[G::Weapon, G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row("55", "Repeater mk4", c(3), T::Unit, &[G::Weapon, G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row("56", "Cannon mk4", c(3), T::Unit, &[G::Weapon, G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row("57", "Flak mk4", c(3), T::Unit, &[G::Weapon, G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row("58", "Beam mk5", c(4), T::Unit, &[G::Weapon, G::Fleet], R::Legendary, st(0, 4), st(0, 8)),
    row("59", "Repeater mk5", c(4), T::Unit, &[G::Weapon, G::Fleet], R::Legendary, st(0, 4), st(0, 8)),
    row("60", "Cannon mk5", c(4), T::Unit, &[G::Weapon, G::Fleet], R::Legendary, st(0, 4), st(0, 8)),
    row("61", "Flak mk5", c(4), T::Unit, &[G::Weapon, G::Fleet], R::Legendary, st(0, 4), st(0, 8)),
    row("62", "Miner mk1", c(0), T::Unit, &[G::Miner, G::Fleet], R::Common, st(0, 1), st(0, 2)),
    row("63", "Miner mk2", c(1), T::Unit, &[G::Miner, G::Fleet], R::Common, st(0, 1), st(0, 2)),
    row("64", "Miner mk3", c(2), T::Unit, &[G::Miner, G::Fleet], R::Rare, st(0, 2), st(0, 4)),
    row("65", "Miner mk4", c(3), T::Unit, &[G::Miner, G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row("66", "Miner mk5", c(4), T::Unit, &[G::Miner, G::Fleet], R::Legendary, st(0, 4), st(0, 8)),
    row("67", "Tractor Beam", c(0), T::Unit, &[G::Fleet], R::Rare, st(0, 1), st(0, 2)),
    row("68", "Stratos", c(1), T::Unit, &[G::Fleet], R::Common, st(3, 1), st(6, 2)),
    row("69", "Falcon", c(2), T::Unit, &[G::Fleet], R::Rare, st(4, 1), st(8, 2)),
    row("70", "Z'Zoth", c(4), T::Unit, &[], R::Legendary, st(5, 7), st(10, 14)),
    row("71", "A'Zoth", c(4), T::Unit, &[], R::Legendary, st(7, 5), st(14, 10)),
    row("72", "Paragon mk1", c(3), T::Unit, &[G::Fleet], R::Epic, st(5, 1), st(10, 2)),
    row("73", "Paragon mk2", c(4), T::Unit, &[G::Fleet], R::Legendary, st(7, 1), st(14, 2)),
    row("74", "Paragon-X", c(5), T::Unit, &[G::Fleet], R::Mythic, st(10, 1), st(20, 2)),
    row("75", "Badger", c(1), T::Unit, &[G::Fleet], R::Common, st(2, 3), st(4, 6)),
    row("76", "Honey Badger", c(2), T::Unit, &[G::Fleet], R::Rare, st(2, 5), st(4, 10)),
    row("77", "Yuma", c(1), T::Unit, &[G::Fleet], R::Epic, st(2, 3), st(4, 6)),
    row("78", "Ozark", c(3), T::Unit, &[G::Fleet], R::Epic, st(1, 2), st(2, 4)),
    row("79", "Orca", emb(4, 6), T::Unit, &[G::Fleet], R::Epic, st(4, 4), st(8, 8)),
    row("80", "Galaxy", c(5), T::Unit, &[G::Fleet], R::Legendary, st(2, 2), st(4, 4)),
    row("81", "Radix", c(3), T::Unit, &[G::Fleet], R::Rare, st(1, 1), st(2, 2)),
    row("82", "Phalanx", c(4), T::Unit, &[G::Fleet], R::Epic, st(2, 1), st(4, 2)),
    row("83", "Halo", c(4), T::Unit, &[G::Fleet], R::Epic, st(3, 1), st(6, 1)),
    row("84", "Power Cell", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("84.1", "Metal Scraps", c(1), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("85", "Prototype-X1", c(5), T::Unit, &[G::Fleet], R::Legendary, st(6, 6), st(12, 12)),
    row("86", "Prototype-X2", c(5), T::Unit, &[G::Fleet], R::Mythic, st(8, 8), st(16, 16)),
    row("87", "Siva 1", c(1), T::Unit, &[G::Felinor, G::Acclaimed], R::Legendary, st(2, 2), st(4, 4)),
    row("88", "Siva 2", c(3), T::Unit, &[G::Human, G::Acclaimed], R::Legendary, st(5, 4), st(10, 8)),
    row("89", "Spice", c(1), T::Spell, &[G::Resource], R::Rare, NO_STATS, NO_STATS),
    row("90", "After Burner", c(2), T::Unit, &[G::Fleet], R::Common, st(4, 8), st(8, 16)),
    row("91", "The Propagation's Wasp", c(1), T::Unit, &[G::Beast], R::Common, st(3, 3), st(6, 6)),
    row("92", "The Propagation's Hornet", c(2), T::Unit, &[G::Beast], R::Rare, st(1, 3), st(2, 6)),
    row("93", "Patcher Nanobots", c(2), T::Unit, &[G::Fleet], R::Common, st(3, 4), st(6, 8)),
    row("94", "Tmack Trav", c(3), T::Unit, &[G::Human], R::Epic, st(7, 6), st(14, 12)),
    row("95", "Faction: Vanguard Coalition", c(3), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("96", "Ocean Tsunami", c(5), T::Unit, &[G::Human], R::Rare, st(6, 6), st(12, 12)),
    row("97", "Asteroid Field", c(2), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("98", "Hull Booster", c(1), T::Unit, &[G::Fleet], R::Common, st(1, 1), st(2, 2)),
    row("99", "No-No Words", X, T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("100", "AP Rounds", c(1), T::Unit, &[G::Fleet], R::Common, st(3, 1), st(6, 2)),
    row("101", "Overdrive Module", c(2), T::Unit, &[G::Fleet], R::Rare, st(5, 5), st(10, 10)),
    row("102", "Book of No-No Words", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("103", "Vxyl", c(2), T::Unit, &[G::Human], R::Rare, st(1, 4), st(2, 8)),
    row("104", "Reflective Plating", c(2), T::Unit, &[G::Fleet], R::Rare, st(0, 6), st(0, 12)),
    row("105", "Disintegrex", c(2), T::Unit, &[G::Fleet], R::Epic, st(6, 3), st(12, 6)),
    row("106", "Warpfield Amplifier", c(1), T::Unit, &[G::Fleet], R::Rare, st(2, 3), st(4, 6)),
    row("107", "RR-5000", c(2), T::Unit, &[G::Fleet], R::Rare, st(4, 4), st(8, 8)),
    row("108", "Trila 3", c(3), T::Unit, &[G::Fleet], R::Common, st(7, 4), st(14, 8)),
    row("109", "xxFreshJack", c(5), T::Unit, &[G::Human, G::Acclaimed], R::Mythic, st(6, 11), st(12, 22)),
    row("110", "iKwzki", c(2), T::Unit, &[G::Human, G::Acclaimed], R::Mythic, st(6, 6), st(12, 12)),
    row("111", "Shockwave447", c(4), T::Unit, &[G::Human, G::Acclaimed], R::Mythic, st(4, 7), st(8, 14)),
    row("112", "Job Application", c(1), T::FieldSpell, &[G::Quest], R::Legendary, NO_STATS, NO_STATS),
    row("112.1", "Paycheck", c(0), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("113", "A Very Dandy Lad", c(5), T::Unit, &[G::Human], R::Epic, st(9, 15), st(18, 30)),
    row("114", "Arctic Citadel", c(4), T::Unit, &[G::Human], R::Epic, st(4, 4), st(8, 8)),
    row("115", "Scornboi", c(5), T::Unit, &[G::Human, G::Acclaimed], R::Legendary, st(12, 9), st(24, 18)),
    row("116", "Megabase", c(1), T::Unit, &[G::Quickdraw, G::Fleet], R::Legendary, st(0, 10), st(0, 20)),
    row("117", "Core System", c(3), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("118", "Secure System", c(3), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("119", "Unsecure System", c(3), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("120", "Wild System", c(3), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("121", "System Schematic", c(0), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("122", "Vamp Rounds", c(1), T::Unit, &[G::Fleet], R::Common, st(2, 1), st(4, 2)),
    row("123", "Gokugains", c(1), T::Unit, &[], R::Rare, st(2, 1), st(4, 2)),
    row(
        "124",
        "Jlockeed's Shipbuilding Grant",
        c(3),
        T::Spell,
        &[G::Jlockeed],
        R::Common,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "125",
        "Jlockeed's Spacerace Propaganda",
        c(3),
        T::FieldSpell,
        &[G::Jlockeed],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "126",
        "Jlockeed's Permanent Procurement Lobbying",
        c(4),
        T::Spell,
        &[G::Jlockeed],
        R::Epic,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "127",
        "Jlockeed's Siege Tank",
        emb(3, 4),
        T::Unit,
        &[G::Jlockeed, G::Fleet],
        R::Rare,
        st(8, 5),
        st(16, 10),
    ),
    row(
        "128",
        "Jlockeed's Yamato Cannon",
        emb(1, 2),
        T::Unit,
        &[G::Jlockeed, G::Fleet],
        R::Rare,
        st(2, 1),
        st(4, 2),
    ),
    row(
        "129",
        "Jlockeed's Missile Pod",
        emb(1, 2),
        T::Unit,
        &[G::Jlockeed, G::Fleet],
        R::Epic,
        st(2, 2),
        st(4, 4),
    ),
    row(
        "130",
        "Jlockeed's Starship Retrofitting Program",
        c(1),
        T::Spell,
        &[G::Jlockeed],
        R::Epic,
        NO_STATS,
        NO_STATS,
    ),
    row("131", "Spacerace Stimulus", c(1), T::FieldTrap, &[], R::Common, st(6, 6), st(12, 12)),
    row("132", "Defensive Crystal", c(2), T::Unit, &[G::Fleet], R::Common, st(3, 6), st(6, 12)),
    row("133", "Ultra Capacitor", c(1), T::Unit, &[G::Fleet], R::Common, st(2, 2), st(4, 4)),
    row("134", "Felinor Containment Chamber", c(1), T::Unit, &[G::Fleet], R::Common, st(2, 1), st(4, 2)),
    row("135", "Sacked", c(1), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("135.1", "Sack", c(1), T::Unit, &[G::Token], R::Token, st(0, 4), st(0, 8)),
    row("136", "Magic Module", c(2), T::Unit, &[G::Fleet], R::Common, st(4, 3), st(8, 6)),
    row(
        "137",
        "Starfleet Commander",
        c(4),
        T::Unit,
        &[G::Human, G::Fleet],
        R::Legendary,
        st(7, 7),
        st(14, 14),
    ),
    row("137.1", "Land Doctrine", c(4), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("137.2", "Sea Doctrine", c(4), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("137.3", "Air Doctrine", c(4), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("137.4", "Space Doctrine", c(4), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("138", "Pocket Peptides", c(1), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("139", "Wormhole", c(1), T::Trap, &[], R::Rare, NO_STATS, NO_STATS),
    row("140", "Rush Token Launcher", c(2), T::Unit, &[G::Weapon, G::Fleet], R::Rare, st(0, 2), st(0, 4)),
    row("141", "Fruit Launcher", c(2), T::Unit, &[G::Weapon, G::Fleet], R::Rare, st(0, 2), st(0, 4)),
    row("142", "Jade Launcher", c(3), T::Unit, &[G::Cn, G::Weapon, G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row("143", "Book Launcher", c(3), T::Unit, &[G::Weapon, G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row("144", "Prepare For Liftoff", c(1), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("145", "Fortify Flesh", c(4), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("146", "Flash Freeze", c(0), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("147", "IN33DH3", c(0), T::Unit, &[G::Catalyst, G::Human], R::Legendary, st(1, 2), st(2, 4)),
    row(
        "147.1",
        "IN33DH3 Prime",
        c(4),
        T::Unit,
        &[G::Prime, G::Human, G::Token],
        R::Token,
        st(9, 5),
        st(18, 10),
    ),
    row("147.2", "Wardrum Blob", c(2), T::FieldSpell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "148",
        "Alteran Reach",
        c(1),
        T::FieldSpell,
        &[G::Wincon, G::Quickdraw],
        R::Mythic,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "148.1",
        "Edge of the Universe",
        c(0),
        T::Spell,
        &[G::Wincon, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row("149", "Wildar", c(3), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row(
        "150",
        "Call to Chaos (Stinky Edition)",
        c(5),
        T::Spell,
        &[G::CallToChaos],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row("150.1", "Stinkyscape Golem", c(5), T::Unit, &[G::Golem, G::Token], R::Token, st(8, 8), st(16, 16)),
    row(
        "151",
        "Call to Chaos (Scape Edition)",
        c(5),
        T::Spell,
        &[G::CallToChaos],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row("152", "Sanctum", c(4), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("153", "Stimmycheck", c(0), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("154", "Dice of Doom", emb(0, 1), T::Spell, &[G::Quickdraw], R::Mythic, NO_STATS, NO_STATS),
    row("155", "Comet Crash", c(2), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("156", "Catalyst Comet", c(1), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("157", "The Gauntlet", c(1), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("158", "Stratos Swarm", c(4), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("159", "Faction: ETHICS", c(3), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("160", "Faction: Golden Accord", c(3), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("161", "Faction: Pegasus", c(3), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("162", "Faction: Star-Jumper Core", c(3), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("163", "Swear Loyalities", c(0), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("164", "The Syndicate", c(0), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("165", "The Trade Union", c(0), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("166", "Scanning Probe mk1", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("167", "Scanning Probe mk2", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("168", "Drone Hanger", c(3), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("169", "Tiny Asteroid", c(0), T::Unit, &[], R::Common, st(0, 4), st(0, 8)),
    row("170", "Medium Asteroid", c(1), T::Unit, &[], R::Common, st(0, 6), st(0, 12)),
    row("171", "Large Asteroid", c(3), T::Unit, &[], R::Rare, st(0, 8), st(0, 16)),
    row("172", "Huge Asteroid", c(4), T::Unit, &[], R::Epic, st(0, 10), st(0, 20)),
    row("173", "Abandoned Spice Tower", c(2), T::Unit, &[], R::Rare, st(0, 8), st(0, 16)),
    row("174", "Aerelret", c(4), T::Trap, &[], R::Epic, NO_STATS, NO_STATS),
    row("175", "Frost Module", c(1), T::Unit, &[G::Fleet], R::Common, st(2, 1), st(4, 2)),
    row("176", "Preemptive Strike", c(2), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("177", "Cloaking Module", c(1), T::Unit, &[G::Fleet], R::Rare, st(3, 2), st(6, 4)),
    row(
        "T-dormant-starship",
        "Dormant Starship",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet],
        R::Legendary,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-drone-interceptor",
        "Drone Interceptor",
        c(1),
        T::Unit,
        &[G::Fleet, G::Token],
        R::Token,
        st(2, 2),
        st(4, 4),
    ),
    row(
        "T-drone-corvette",
        "Drone Corvette",
        c(3),
        T::Unit,
        &[G::Fleet, G::Token],
        R::Token,
        st(8, 8),
        st(16, 16),
    ),
    row(
        "T-shield-layer",
        "Drone Battleship (Shield Layer)",
        c(5),
        T::Unit,
        &[G::Fleet, G::Token],
        R::Token,
        st(12, 12),
        st(24, 24),
    ),
    row(
        "T-propagation-layer",
        "Drone Battleship (Propagation Layer)",
        c(5),
        T::Unit,
        &[G::Fleet, G::Token],
        R::Token,
        st(12, 12),
        st(24, 24),
    ),
    row(
        "T-meltdown-layer",
        "Drone Battleship (Meltdown Layer)",
        c(5),
        T::Unit,
        &[G::Fleet, G::Token],
        R::Token,
        st(12, 12),
        st(24, 24),
    ),
    row(
        "T-drone-core-xxx",
        "Drone Core XXX",
        c(0),
        T::Spell,
        &[G::DroneCore, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "T-map-to-the-ancient-fleet",
        "Map to the Ancient Fleet",
        c(0),
        T::Spell,
        &[G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row("T-reknite", "Reknite", c(0), T::Spell, &[G::Resource, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-korrelite", "Korrelite", c(0), T::Spell, &[G::Resource, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-gellium", "Gellium", c(0), T::Spell, &[G::Resource, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-axnit", "Axnit", c(0), T::Spell, &[G::Resource, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-narcor", "Narcor", c(0), T::Spell, &[G::Resource, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-red-narcor", "Red Narcor", c(0), T::Spell, &[G::Resource, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-anomaly-found", "Anomaly Found!", c(3), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-cheap-contract", "Cheap Contract", c(0), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "T-professional-contract",
        "Professional Contract",
        c(0),
        T::Spell,
        &[G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row("T-elite-contract", "Elite Contract", c(0), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-supreme-contract", "Supreme Contract", c(0), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-AI-1", "Escort Protocol", c(1), T::Unit, &[G::Ai, G::Token], R::Token, st(1, 3), st(2, 6)),
    row("T-AI-2", "Mining Subroutine", c(0), T::Spell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-AI-3", "Route Optimizer", c(1), T::Spell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-AI-4", "Predictive Shield", c(1), T::Trap, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-AI-5", "Launch Sequencer", c(1), T::Spell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-AI-6", "Probe Relay", c(1), T::Spell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-AI-7", "Combat Subroutine", c(2), T::Unit, &[G::Ai, G::Token], R::Token, st(2, 2), st(4, 4)),
    row("T-AI-8", "Drone Uplink", c(2), T::FieldSpell, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-AI-9", "Honeypot", c(1), T::Trap, &[G::Ai, G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "T-AI-10",
        "Salvage Protocol",
        c(1),
        T::Unit,
        &[G::Ai, G::Fleet, G::Token],
        R::Token,
        st(1, 2),
        st(2, 4),
    ),
];

/// R1420, R2194000: the Training Grounds set's rows (docs/training-grounds-set.md TG5): #1 to #40, then the
/// Core snapshots #41 to #60.
const TRAINING_GROUNDS: &[SpecRow] = &[
    row("1", "Spikey Steven", c(1), T::Unit, &[G::Human], R::Common, st(5, 2), st(15, 6)),
    row("2", "Personal Trainer", c(1), T::Unit, &[G::Human], R::Common, st(3, 2), st(6, 4)),
    row("3", "Group leader", c(1), T::Unit, &[G::Human], R::Common, st(4, 1), st(8, 2)),
    row("4", "Boulder Fist Ogre", c(2), T::Unit, &[G::Beast], R::Common, st(6, 7), st(18, 21)),
    row("5", "Midlane Menace", c(2), T::Unit, &[G::Human], R::Common, st(1, 1), st(2, 2)),
    row("6", "Chosen by the Sun", c(1), T::Unit, &[], R::Common, st(3, 3), st(9, 9)),
    row("7", "Chosen by the Moon", c(1), T::Unit, &[], R::Common, st(3, 3), st(6, 6)),
    row("8", "Clobberer", c(3), T::Unit, &[G::Human], R::Common, st(14, 7), st(42, 14)),
    row("9", "Ravager", c(4), T::Unit, &[G::Human], R::Common, st(7, 7), st(14, 17)),
    row("10", "Fan of Knives", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("11", "Thwomp", c(2), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("12", "Fortify", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("13", "Explosive Trap", c(1), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("14", "Explosive Runes", c(1), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("15", "In a hurry", c(3), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("16", "Celestial Caller", c(4), T::Unit, &[], R::Rare, st(3, 3), st(6, 6)),
    row("17", "Flaming Felinor", c(2), T::Unit, &[G::Felinor], R::Rare, st(3, 6), st(6, 12)),
    row("18", "Knife Juggler", c(1), T::Unit, &[G::Human], R::Rare, st(3, 2), st(6, 4)),
    row("19", "Extra Rations", c(2), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("20", "Recruitment Posters", c(3), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("21", "Flame Tongue Totem", c(1), T::Unit, &[], R::Rare, st(0, 4), st(0, 8)),
    row("22", "Right-Hand Felinor", c(2), T::Unit, &[G::Felinor], R::Rare, st(1, 1), st(2, 2)),
    row("23", "Quadrupling Felinors", c(3), T::Unit, &[G::Felinor], R::Rare, st(3, 4), st(6, 8)),
    row("24", "Goliath Situation", c(1), T::FieldTrap, &[], R::Rare, NO_STATS, NO_STATS),
    row("25", "Trigor", c(3), T::Unit, &[G::Human], R::Rare, st(3, 3), st(6, 6)),
    row("26", "Path of Exile", c(4), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("27", "Hopeful Jelly Bean", c(4), T::Spell, &[G::JellyBean], R::Rare, NO_STATS, NO_STATS),
    row("28", "Occidental", c(3), T::Unit, &[G::Human], R::Epic, st(9, 5), st(18, 10)),
    row("29", "Easterner", c(3), T::Unit, &[G::Cn], R::Epic, st(5, 9), st(10, 18)),
    row("30", "Floodgates", c(3), T::Unit, &[], R::Epic, st(0, 15), st(0, 30)),
    row("31", "Level Up!", c(3), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("32", "Selfless Protector", c(1), T::Unit, &[G::Human], R::Epic, st(2, 1), st(4, 2)),
    row("33", "Guerilla Felinor", c(3), T::Unit, &[G::Felinor], R::Epic, st(4, 6), st(8, 12)),
    row("34", "Dino-size", c(3), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("35", "Corpse Recycler", c(3), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("36", "Training Dummy", c(1), T::Unit, &[], R::Epic, st(0, 3), st(0, 6)),
    row("37", "Seance", c(1), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("38", "Tutorial Master", c(5), T::Unit, &[G::Human], R::Legendary, st(3, 8), st(6, 16)),
    row(
        "39",
        "Call to Chaos (Training-Grounds Edition)",
        c(5),
        T::Spell,
        &[G::CallToChaos],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "39.1",
        "Training-Grounds Golem",
        c(5),
        T::Unit,
        &[G::Golem, G::Token],
        R::Token,
        st(8, 8),
        st(16, 16),
    ),
    row("40", "Goetzmann Game Design", c(1), T::Spell, &[G::Quickdraw], R::Mythic, NO_STATS, NO_STATS),
    row("41", "Legacy: Speciesist", c(3), T::Unit, &[G::Human, G::Legacy], R::Common, st(6, 1), st(12, 2)),
    row("42", "Legacy: Stockpile", c(1), T::Spell, &[G::Legacy], R::Common, NO_STATS, NO_STATS),
    row("43", "Legacy: Mr. Vanilla", c(1), T::Unit, &[G::Human, G::Legacy], R::Common, st(4, 4), st(12, 12)),
    row(
        "44",
        "Legacy: Duplicating Felinors",
        c(2),
        T::Unit,
        &[G::Felinor, G::Legacy],
        R::Rare,
        st(3, 4),
        st(6, 8),
    ),
    row(
        "45",
        "Legacy: Jlockeed's Weapons",
        c(4),
        T::FieldSpell,
        &[G::Jlockeed, G::Legacy],
        R::Common,
        NO_STATS,
        NO_STATS,
    ),
    row("46", "Legacy: Hit Job", c(3), T::Spell, &[G::Legacy], R::Common, NO_STATS, NO_STATS),
    row("47", "Legacy: Midrange Menace", c(3), T::Unit, &[G::Legacy], R::Common, st(9, 9), st(18, 18)),
    row(
        "48",
        "Legacy: Jlockeed Shredder-10",
        c(4),
        T::Unit,
        &[G::Jlockeed, G::Legacy],
        R::Common,
        st(6, 8),
        st(12, 16),
    ),
    row("49", "Legacy: Reoccurring Dream", c(1), T::Spell, &[G::Legacy], R::Rare, NO_STATS, NO_STATS),
    row(
        "50",
        "Legacy: Glowy Jelly Bean",
        c(2),
        T::Spell,
        &[G::JellyBean, G::Legacy],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row("51", "Legacy: Big Felinor", c(4), T::Unit, &[G::Felinor, G::Legacy], R::Rare, st(1, 5), st(2, 10)),
    row("52", "Legacy: Snom Bunny Mind Control", c(3), T::Spell, &[G::Legacy], R::Rare, NO_STATS, NO_STATS),
    row(
        "53",
        "Legacy: Prejudiced Postdoc",
        c(2),
        T::Unit,
        &[G::Human, G::Legacy],
        R::Rare,
        st(2, 4),
        st(4, 8),
    ),
    row("54", "Legacy: The Rock", c(4), T::Unit, &[G::Human, G::Legacy], R::Common, st(10, 10), st(20, 20)),
    row("55", "Legacy: Reminisce", c(1), T::Spell, &[G::Legacy], R::Rare, NO_STATS, NO_STATS),
    row("56", "Legacy: Corpse Eater", c(4), T::Unit, &[G::Legacy], R::Epic, st(5, 5), st(10, 10)),
    row("57", "Legacy: Recycling Initiative", c(2), T::Spell, &[G::Legacy], R::Epic, NO_STATS, NO_STATS),
    row("58", "Legacy: True Strike", c(1), T::Spell, &[G::Legacy], R::Common, NO_STATS, NO_STATS),
    row("59", "Legacy: Fig of Life", c(3), T::Spell, &[G::Fruit, G::Legacy], R::Common, NO_STATS, NO_STATS),
    row("60", "Legacy: Rush Token Farm", c(2), T::FieldSpell, &[G::Legacy], R::Common, NO_STATS, NO_STATS),
];

/// R1420, R3535000: the Stinkyscape+ set's rows, in catalog order, tokens after their card, shared tokens at
/// their T- indices.
const STINKYSCAPE_PLUS: &[SpecRow] = &[
    row("1", "Starfruit", c(0), T::Spell, &[G::Fruit], R::Common, NO_STATS, NO_STATS),
    row("2", "Lone Drifter", c(1), T::Unit, &[G::Beast], R::Common, st(2, 2), st(4, 4)),
    row("3", "High Evolutionary", c(3), T::Unit, &[G::Beast], R::Legendary, st(7, 7), st(14, 14)),
    row(
        "4",
        "Profe Yates",
        c(2),
        T::Unit,
        &[G::Human, G::Felinor, G::Catalyst, G::Acclaimed],
        R::Legendary,
        st(3, 7),
        st(6, 14),
    ),
    // R4440004: its Prime, which its Death shuffles in.
    row(
        "4.1",
        "Profe Yates Prime",
        c(2),
        T::Unit,
        &[G::Human, G::Felinor, G::Acclaimed, G::Prime, G::Token],
        R::Token,
        st(6, 6),
        st(12, 12),
    ),
    row("5", "Dingleberry Droat", c(3), T::Unit, &[G::Human, G::Acclaimed], R::Legendary, st(2, 1), st(4, 2)),
    row("6", "Wines McCheese", c(2), T::Unit, &[G::Human], R::Epic, st(3, 3), st(6, 6)),
    row("6.1", "Fine Fermented Grape", c(1), T::Spell, &[G::Fruit, G::Token], R::Token, NO_STATS, NO_STATS),
    row("6.2", "Stinky Cheese", c(1), T::FieldSpell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("7", "Blood Bonder", c(4), T::Unit, &[G::Human], R::Legendary, st(3, 15), st(6, 30)),
    row("8", "Drone Assembler mk3", c(2), T::Unit, &[G::Weapon, G::Fleet], R::Rare, st(0, 2), st(0, 4)),
    row("9", "Drone Assembler mk4", c(3), T::Unit, &[G::Weapon, G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row("10", "Drone Assembler mk5", c(4), T::Unit, &[G::Weapon, G::Fleet], R::Legendary, st(0, 4), st(0, 8)),
    row("11", "Energy Booster", c(3), T::Unit, &[G::Fleet], R::Epic, st(1, 1), st(2, 2)),
    row("12", "Shield Booster", c(1), T::Unit, &[G::Fleet], R::Common, st(1, 1), st(2, 2)),
    row("13", "Shield Repairer", c(2), T::Unit, &[G::Fleet], R::Rare, st(2, 2), st(4, 4)),
    row("14", "Hull Repairer mk1", c(1), T::Unit, &[G::Fleet], R::Common, st(0, 2), st(0, 4)),
    row("15", "Hull Repairer mk2", c(2), T::Unit, &[G::Fleet], R::Rare, st(2, 8), st(4, 16)),
    row("16", "Servo Surge", c(2), T::Unit, &[G::Fleet], R::Rare, st(4, 2), st(8, 4)),
    row("17", "Smoothie", c(4), T::Spell, &[G::Fruit], R::Rare, NO_STATS, NO_STATS),
    row("18", "Large Smoothie", c(4), T::Spell, &[G::Fruit], R::Rare, NO_STATS, NO_STATS),
    row("19", "Normalization Module", c(2), T::Unit, &[G::Fleet], R::Rare, st(0, 2), st(0, 4)),
    row("20", "B-Patch", c(1), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("21", "Jlockeed Shredder-12", c(5), T::Unit, &[G::Jlockeed], R::Rare, st(12, 16), st(24, 32)),
    row("22", "Cryofluid", c(1), T::Spell, &[G::Mindustrial], R::Rare, NO_STATS, NO_STATS),
    row("23", "GIGA-ify", c(1), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("24", "Forced Propagation", c(0), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("25", "Snom Bunny", c(4), T::Unit, &[G::Human], R::Epic, st(5, 5), st(10, 10)),
    row("26", "Jlockeed’s Forever War", c(1), T::Spell, &[G::Jlockeed], R::Rare, NO_STATS, NO_STATS),
    row("26.1", "Conscript", c(1), T::Unit, &[G::Human, G::Token], R::Token, st(1, 1), st(2, 2)),
    row("27", "Gargantuar", c(3), T::Unit, &[G::Beast], R::Rare, st(12, 12), st(24, 24)),
    row("27.1", "Imp", c(1), T::Unit, &[G::Beast, G::Token], R::Token, st(1, 1), st(2, 2)),
    row("28", "Zombie-Box", c(0), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("29", "Grinder Veteran", c(2), T::Unit, &[], R::Common, st(5, 5), st(10, 10)),
    row("30", "Yeah I’m a War Hero", c(1), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("31", "Soul Read", c(1), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("32", "Z-Patch", c(3), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("33", "True Conservative", c(3), T::Unit, &[G::Human], R::Legendary, st(6, 6), st(12, 12)),
    row("34", "Neoconservative", c(2), T::Unit, &[G::Human], R::Common, st(5, 3), st(10, 6)),
    row("35", "Scatter", c(2), T::Unit, &[G::Mindustrial], R::Common, st(0, 6), st(0, 12)),
    row("36", "Duo", c(1), T::Unit, &[G::Mindustrial], R::Common, st(2, 1), st(4, 2)),
    row("37", "Scorch", c(1), T::Unit, &[G::Mindustrial], R::Common, st(3, 5), st(6, 10)),
    row("38", "Arc", c(2), T::Unit, &[G::Mindustrial], R::Common, st(0, 5), st(0, 10)),
    row("39", "Mindustrial Cross-over", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("40", "Mender", c(0), T::FieldSpell, &[G::Mindustrial], R::Common, NO_STATS, NO_STATS),
    row("41", "Mend Projector", c(3), T::FieldSpell, &[G::Mindustrial], R::Rare, NO_STATS, NO_STATS),
    row("42", "Force Projector", c(3), T::FieldSpell, &[G::Mindustrial], R::Rare, NO_STATS, NO_STATS),
    row("43", "Segment", c(2), T::FieldTrap, &[G::Mindustrial], R::Rare, NO_STATS, NO_STATS),
    row("44", "Blast Compound", c(1), T::Spell, &[G::Mindustrial, G::Mineral], R::Rare, NO_STATS, NO_STATS),
    row("45", "Surge Alloy", c(1), T::Spell, &[G::Mindustrial, G::Mineral], R::Legendary, NO_STATS, NO_STATS),
    row("46", "Phase Fabric", c(1), T::Spell, &[G::Mindustrial, G::Mineral], R::Epic, NO_STATS, NO_STATS),
    row("47", "Plastanium", c(1), T::Spell, &[G::Mindustrial, G::Mineral], R::Epic, NO_STATS, NO_STATS),
    row("48", "Thorium", c(1), T::Spell, &[G::Mindustrial, G::Mineral], R::Epic, NO_STATS, NO_STATS),
    row("49", "Metaglass", c(1), T::Spell, &[G::Mindustrial, G::Mineral], R::Rare, NO_STATS, NO_STATS),
    row("50", "Graphite", c(1), T::Spell, &[G::Mindustrial, G::Mineral], R::Rare, NO_STATS, NO_STATS),
    row("51", "Chains Bind Me", c(2), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("52", "Airblast Drill", c(5), T::FieldSpell, &[G::Mindustrial], R::Legendary, NO_STATS, NO_STATS),
    row("53", "Laser Drill", c(3), T::FieldSpell, &[G::Mindustrial], R::Epic, NO_STATS, NO_STATS),
    row("54", "Pneumatic Drill", c(3), T::FieldSpell, &[G::Mindustrial], R::Rare, NO_STATS, NO_STATS),
    row("55", "Thorium Reactor", c(2), T::FieldSpell, &[G::Mindustrial], R::Epic, NO_STATS, NO_STATS),
    row("56", "Impact Reactor", c(5), T::FieldSpell, &[G::Mindustrial], R::Legendary, NO_STATS, NO_STATS),
    row("57", "Phase Weaver", c(2), T::FieldSpell, &[G::Mindustrial], R::Epic, NO_STATS, NO_STATS),
    row("58", "Phase Conveyer", c(2), T::Unit, &[G::Mindustrial], R::Epic, st(0, 3), st(0, 6)),
    row("59", "Mass Driver", c(3), T::FieldSpell, &[G::Mindustrial], R::Epic, NO_STATS, NO_STATS),
    row("60", "Radi", c(2), T::Unit, &[G::Fleet], R::Rare, st(1, 1), st(2, 2)),
    row("61", "Jayaad", c(4), T::Unit, &[G::Human, G::Acclaimed], R::Epic, st(9, 11), st(18, 22)),
    row("61.1", "Shawarma Law", c(2), T::FieldSpell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("62", "Overdrive Projector", c(3), T::FieldSpell, &[G::Mindustrial], R::Epic, NO_STATS, NO_STATS),
    row("63", "Overdrive Dome", c(4), T::FieldSpell, &[G::Mindustrial], R::Epic, NO_STATS, NO_STATS),
    row("64", "Surge Wall", emb(1, 4), T::Unit, &[G::Mindustrial], R::Legendary, st(0, 5), st(0, 10)),
    row("65", "Thorium Wall", emb(1, 4), T::Unit, &[G::Mindustrial], R::Epic, st(0, 10), st(0, 20)),
    row("66", "Plastanium Wall", emb(1, 4), T::Unit, &[G::Mindustrial], R::Epic, st(0, 4), st(0, 8)),
    row("67", "Phase Wall", emb(1, 4), T::Unit, &[G::Mindustrial], R::Epic, st(1, 5), st(2, 10)),
    row("68", "Shadiris Visions", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("69", "Exotic Jellybean", c(1), T::Spell, &[G::JellyBean], R::Epic, NO_STATS, NO_STATS),
    row("69.1", "Sweet Essence", c(0), T::Spell, &[G::JellyBean, G::Token], R::Token, NO_STATS, NO_STATS),
    row("70", "Spaceberry", c(1), T::Spell, &[G::Fruit], R::Epic, NO_STATS, NO_STATS),
    row("71", "Mindustrial Contract", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("72", "Foreshadow", c(5), T::Unit, &[G::Mindustrial], R::Mythic, st(10, 10), st(20, 20)),
    row("73", "Ripple", c(4), T::Unit, &[G::Mindustrial], R::Epic, st(4, 16), st(8, 32)),
    row("74", "Galaxia", c(2), T::Unit, &[], R::Epic, st(4, 6), st(8, 12)),
    row("75", "J-lease S-Space EX-plorer", c(2), T::Unit, &[G::Human], R::Legendary, st(5, 5), st(10, 10)),
    row("75.1", "J-lease S-Space EX-plorer Pack", c(2), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("76", "Ayys LMAO", c(2), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("76.1", "Ayy", c(1), T::Unit, &[G::Token], R::Token, st(2, 2), st(4, 4)),
    row("77", "Black Hole", c(5), T::Spell, &[G::Terminus], R::Mythic, NO_STATS, NO_STATS),
    row("78", "Slashed Dream Cries in Red", c(5), T::Spell, &[G::Terminus], R::Mythic, NO_STATS, NO_STATS),
    row(
        "79",
        "A Glimpse into the Endless Sea",
        c(5),
        T::Spell,
        &[G::Wincon, G::Terminus],
        R::Mythic,
        NO_STATS,
        NO_STATS,
    ),
    row("80", "No Turning Back", c(5), T::Spell, &[G::Terminus], R::Mythic, NO_STATS, NO_STATS),
    row("81", "Doomsayer", c(2), T::Unit, &[], R::Mythic, st(0, 7), st(0, 14)),
    row("82", "Endless Expedition", c(2), T::Spell, &[G::Quickdraw], R::Mythic, NO_STATS, NO_STATS),
    row("83", "Offworld Replicant", c(2), T::Unit, &[G::Beast], R::Common, st(6, 6), st(12, 12)),
    row("84", "Bogos Binted", c(2), T::Unit, &[], R::Legendary, st(5, 6), st(10, 12)),
    row("85", "Body Snatch", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("86", "Astrophage", c(0), T::Unit, &[G::Beast], R::Common, st(0, 1), st(0, 2)),
    row("87", "Frontier Flora", c(1), T::FieldSpell, &[], R::Common, NO_STATS, NO_STATS),
    row("88", "Colony Watcher", c(2), T::Unit, &[G::Beast], R::Common, st(2, 7), st(4, 14)),
    row("89", "Animosity", c(5), T::Spell, &[G::Quickdraw, G::Terminus], R::Mythic, NO_STATS, NO_STATS),
    row("90", "Meltdown", c(3), T::Unit, &[G::Mindustrial], R::Legendary, st(2, 12), st(4, 28)),
    row("91", "Tsunami", c(2), T::Unit, &[G::Mindustrial], R::Rare, st(3, 6), st(6, 12)),
    row("92", "Crystalline Chiton", c(1), T::Unit, &[G::Beast], R::Common, st(2, 4), st(4, 8)),
    row("93", "Recessive Replicators", c(2), T::Unit, &[G::Beast], R::Rare, st(4, 4), st(8, 8)),
    row("94", "PIP", c(0), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("95", "JC Backed", c(5), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("96", "Open Enrollment", emb(1, 3), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("97", "Selective Enrollment", c(5), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("98", "Doomed Ship", c(2), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("99", "Big Time Recruits", c(2), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("100", "Plesiosize", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("101", "A Wee Whelp", c(1), T::Unit, &[G::Beast], R::Common, st(2, 1), st(4, 2)),
    row("102", "Cosmic Bard", c(2), T::Unit, &[], R::Rare, st(5, 4), st(10, 8)),
    row("103", "Transcend", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("104", "Tireless Cultivation", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("105", "Spacersi", c(3), T::Unit, &[], R::Common, st(5, 8), st(10, 16)),
    row("106", "Spectre", c(4), T::Unit, &[G::Mindustrial], R::Legendary, st(3, 12), st(6, 24)),
    row("107", "Fuse", c(3), T::Unit, &[G::Mindustrial], R::Epic, st(2, 5), st(4, 10)),
    row("108", "Swarmer", c(2), T::Unit, &[G::Mindustrial], R::Rare, st(2, 5), st(4, 10)),
    row("109", "Lancer", c(2), T::Unit, &[G::Mindustrial], R::Rare, st(0, 6), st(0, 12)),
    row("110", "Dagger", c(0), T::Unit, &[G::Mindustrial], R::Common, st(2, 1), st(4, 2)),
    row("111", "Mace", c(1), T::Unit, &[G::Mindustrial], R::Common, st(2, 2), st(4, 4)),
    row("112", "Fortress", c(2), T::Unit, &[G::Mindustrial], R::Rare, st(6, 3), st(12, 6)),
    row("113", "Scepter", c(3), T::Unit, &[G::Mindustrial], R::Epic, st(7, 3), st(14, 6)),
    row("114", "Reign", c(5), T::Unit, &[G::Mindustrial], R::Legendary, st(10, 6), st(20, 12)),
    row("115", "Flare", c(0), T::Unit, &[G::Mindustrial], R::Common, st(1, 1), st(2, 2)),
    row("116", "Horizon", c(1), T::Unit, &[G::Mindustrial], R::Common, st(3, 1), st(6, 2)),
    row("117", "Zenith", c(2), T::Unit, &[G::Mindustrial], R::Rare, st(4, 2), st(8, 4)),
    row("118", "Antumbra", c(3), T::Unit, &[G::Mindustrial], R::Epic, st(6, 13), st(12, 26)),
    row("119", "Eclipse", c(5), T::Unit, &[G::Mindustrial], R::Legendary, st(9, 17), st(18, 34)),
    row("120", "Crawler", c(1), T::Unit, &[G::Mindustrial], R::Common, st(2, 1), st(4, 2)),
    row("121", "Toxopid", c(10), T::Unit, &[G::Mindustrial], R::Mythic, st(10, 10), st(20, 20)),
    row("121.1", "Toxopid Leg", c(3), T::Unit, &[G::Mindustrial, G::Token], R::Token, st(2, 8), st(4, 16)),
    row("122", "Quad", c(3), T::Unit, &[G::Mindustrial], R::Epic, st(3, 9), st(6, 18)),
    row("123", "Oct", c(5), T::Unit, &[G::Mindustrial], R::Legendary, st(4, 16), st(8, 32)),
    row("124", "Sei", c(3), T::Unit, &[G::Mindustrial], R::Epic, st(5, 12), st(10, 24)),
    row("125", "Omura", c(5), T::Unit, &[G::Mindustrial], R::Legendary, st(3, 12), st(6, 24)),
    row("126", "Vela", c(3), T::Unit, &[G::Mindustrial], R::Epic, st(0, 10), st(0, 20)),
    row("127", "Corvus", c(5), T::Unit, &[G::Mindustrial], R::Legendary, st(0, 20), st(0, 40)),
    row("128", "Additive Reconstructor", c(2), T::FieldSpell, &[G::Mindustrial], R::Rare, NO_STATS, NO_STATS),
    row(
        "129",
        "Multiplicative Reconstructor",
        c(3),
        T::FieldSpell,
        &[G::Mindustrial],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "130",
        "Exponential Reconstructor",
        c(5),
        T::FieldSpell,
        &[G::Mindustrial],
        R::Epic,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "131",
        "Tetrative Reconstructor",
        c(5),
        T::FieldSpell,
        &[G::Mindustrial],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "132",
        "Great Paperclip Theory II",
        c(4),
        T::Spell,
        &[G::Quickdraw, G::Mindustrial],
        R::Mythic,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "133",
        "Great Paperclip Theory III",
        c(5),
        T::Spell,
        &[G::Mindustrial],
        R::Mythic,
        NO_STATS,
        NO_STATS,
    ),
    row("133.1", "Daglare", c(0), T::Unit, &[G::Mindustrial, G::Token], R::Token, st(3, 2), st(6, 4)),
    row("133.2", "Macizon", c(1), T::Unit, &[G::Mindustrial, G::Token], R::Token, st(5, 3), st(10, 6)),
    row("133.3", "Fortnith", c(2), T::Unit, &[G::Mindustrial, G::Token], R::Token, st(11, 6), st(22, 12)),
    row("133.4", "Sceptumbra", c(3), T::Unit, &[G::Mindustrial, G::Token], R::Token, st(14, 18), st(28, 36)),
    row("133.5", "Reignclipse", c(5), T::Unit, &[G::Mindustrial, G::Token], R::Token, st(19, 23), st(38, 46)),
    row("134", "Basket of Crawlers", c(1), T::Spell, &[G::Mindustrial], R::Common, NO_STATS, NO_STATS),
    row("135", "Crawler Swarm", c(2), T::Spell, &[G::Mindustrial], R::Common, NO_STATS, NO_STATS),
    row("136", "Crawler Assembly Line", c(4), T::FieldSpell, &[G::Mindustrial], R::Rare, NO_STATS, NO_STATS),
    row("137", "The Perfect Pair", c(1), T::Spell, &[G::Mindustrial], R::Rare, NO_STATS, NO_STATS),
    row("138", "Delta Definition", emb(3, 5), T::Spell, &[G::Mindustrial], R::Epic, NO_STATS, NO_STATS),
    row("139", "Operation Omega", emb(2, 4), T::Spell, &[G::Mindustrial], R::Legendary, NO_STATS, NO_STATS),
    row("140", "Automa Reintegration Plan", c(1), T::Spell, &[G::Mindustrial], R::Common, NO_STATS, NO_STATS),
    row("141", "Stinky 1x Engineer", c(1), T::Unit, &[G::Human], R::Common, st(2, 3), st(4, 6)),
    row(
        "142",
        "Call to Chaos (Mindustrial-Swarm Edition)",
        c(5),
        T::Spell,
        &[G::CallToChaos],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "142.1",
        "Mindustrial Golem",
        c(5),
        T::Unit,
        &[G::Mindustrial, G::Golem, G::Token],
        R::Token,
        st(4, 4),
        st(8, 8),
    ),
    row("142.2", "Swarm Golem", c(5), T::Unit, &[G::Golem, G::Beast, G::Token], R::Token, st(4, 4), st(8, 8)),
    row("143", "Fire Beam mk3", c(2), T::Unit, &[G::Weapon, G::Fleet], R::Rare, st(0, 2), st(0, 4)),
    row("144", "Fire Beam mk4", c(3), T::Unit, &[G::Weapon, G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row("145", "Fire Beam mk5", c(4), T::Unit, &[G::Weapon, G::Fleet], R::Legendary, st(0, 4), st(0, 8)),
    row("146", "Scourge Mortar mk3", c(2), T::Unit, &[G::Weapon, G::Fleet], R::Rare, st(0, 2), st(0, 4)),
    row("147", "Scourge Mortar mk4", c(3), T::Unit, &[G::Weapon, G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row("148", "Scourge Mortar mk5", c(4), T::Unit, &[G::Weapon, G::Fleet], R::Legendary, st(0, 4), st(0, 8)),
    row("149", "Flaming Rounds", c(1), T::Unit, &[G::Fleet], R::Common, st(2, 1), st(4, 2)),
    row("150", "Scorching Rounds", c(2), T::Unit, &[G::Fleet], R::Rare, st(5, 1), st(10, 2)),
    row("151", "Volcanic Rounds", c(3), T::Unit, &[G::Fleet], R::Epic, st(4, 1), st(8, 2)),
    row("152", "Venomous Rounds", c(2), T::Unit, &[G::Fleet], R::Rare, st(1, 5), st(2, 10)),
    row("153", "Noxious Rounds", c(2), T::Unit, &[G::Fleet], R::Epic, st(4, 1), st(8, 2)),
    row("154", "Chaos Accelerator", c(3), T::Unit, &[G::Fleet], R::Legendary, st(3, 6), st(6, 12)),
    row("155", "The Far Vagabond", c(3), T::Spell, &[], R::Mythic, NO_STATS, NO_STATS),
    row("156", "Horizon Breaker", c(4), T::Unit, &[G::Fleet], R::Epic, st(3, 6), st(6, 12)),
    row("157", "Phantom Shipyard", c(4), T::Unit, &[G::Fleet], R::Legendary, st(0, 0), st(0, 0)),
    row("158", "Quick Chaos", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("159", "Raven", c(0), T::Unit, &[G::Fleet], R::Rare, st(2, 2), st(4, 4)),
    row("160", "Icarus", c(5), T::Unit, &[G::Fleet], R::Legendary, st(4, 12), st(8, 24)),
    row("161", "Space Invader", c(1), T::Unit, &[G::Beast, G::Fleet], R::Common, st(2, 2), st(4, 4)),
    row("162", "Edwin Van’Spacechief", c(1), T::Unit, &[G::Human], R::Rare, st(2, 2), st(4, 4)),
    row("163", "Accelerationist", c(3), T::Unit, &[G::Human], R::Common, st(6, 6), st(12, 12)),
    row("164", "KPIs", c(3), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("165", "Shadiris", c(3), T::Unit, &[], R::Epic, st(3, 9), st(6, 18)),
    row("166", "Mindustrial Revolution", c(4), T::Spell, &[G::Mindustrial], R::Rare, NO_STATS, NO_STATS),
    row(
        "T-tears-of-the-kwzki-tree",
        "Tears of the Kwzki Tree",
        c(5),
        T::Spell,
        &[G::Terminus, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row("T-supernova", "Supernova", c(5), T::Spell, &[G::Terminus, G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "T-alnilam",
        "Alnilam",
        c(5),
        T::Unit,
        &[G::Terminus, G::Losecon, G::Token],
        R::Token,
        st(10, 10),
        st(20, 20),
    ),
    row(
        "T-the-enigmata",
        "The Enigmata",
        c(5),
        T::Spell,
        &[G::Terminus, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "T-warhero-token",
        "Warhero Token",
        c(0),
        T::Spell,
        &[G::Resource, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "T-warhero-token-tag",
        "Warhero Token Tag",
        c(0),
        T::Spell,
        &[G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "T-terminus-starship-ark-of-ashes",
        "Ark of Ashes",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-dying-ember",
        "Dying Ember",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-heat-death-pilgrim",
        "Heat Death Pilgrim",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-entropys-wake",
        "Entropy's Wake",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-red-giant-requiem",
        "Red Giant Requiem",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-cold-exodus",
        "Cold Exodus",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-omega-drift",
        "Omega Drift",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-farthest-shore",
        "Farthest Shore",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-nightfall-covenant",
        "Nightfall Covenant",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-vacuum-psalm",
        "Vacuum Psalm",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-last-light",
        "Last Light",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-ashen-skiff",
        "Ashen Skiff",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-final-ferry",
        "Final Ferry",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-dusk-tender",
        "Dusk Tender",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-cinder-barge",
        "Cinder Barge",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-grave-horizon",
        "Grave Horizon",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-long-goodbye",
        "Long Goodbye",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-cold-sun",
        "Cold Sun",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-final-harvest",
        "Final Harvest",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-terminus-starship-starless-hymn",
        "Starless Hymn",
        c(3),
        T::Unit,
        &[G::Starship, G::Fleet, G::Token],
        R::Token,
        st(0, 0),
        st(0, 0),
    ),
    row(
        "T-AI-1",
        "Hallucinated Kiwi",
        c(0),
        T::Spell,
        &[G::Fruit, G::Ai, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "T-AI-2",
        "Data-Poisoned Plum",
        c(1),
        T::Spell,
        &[G::Fruit, G::Ai, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "T-AI-3",
        "Jlockeed Loitering Munition",
        c(1),
        T::Unit,
        &[G::Jlockeed, G::Ai, G::Token],
        R::Token,
        st(2, 1),
        st(4, 2),
    ),
    row(
        "T-AI-4",
        "Jlockeed Large Language Model",
        c(2),
        T::Unit,
        &[G::Jlockeed, G::Ai, G::Token],
        R::Token,
        st(2, 5),
        st(4, 10),
    ),
    row(
        "T-AI-5",
        "Lantern Distiller",
        c(1),
        T::Unit,
        &[G::Cn, G::Ai, G::Token],
        R::Token,
        st(1, 2),
        st(2, 4),
    ),
    row(
        "T-AI-6",
        "Abacus Optimizer",
        c(1),
        T::Spell,
        &[G::Cn, G::Ai, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "T-AI-7",
        "KY's Line Search Bot",
        c(2),
        T::Unit,
        &[G::Ky, G::Ai, G::Token],
        R::Token,
        st(2, 2),
        st(4, 4),
    ),
];

/// R4577000: the Infinite Assault's rows (SPEC §8.13, §7), #1 to #240 and their tokens. Every card carries
/// `AI` (R4577001).
const INFINITE_ASSAULT: &[SpecRow] = &[
    row("1", "Seed Drone", c(1), T::Unit, &[G::Ai], R::Common, st(2, 2), st(4, 4)),
    row("2", "Scrap Prototype", c(0), T::Unit, &[G::Ai], R::Common, st(1, 2), st(2, 4)),
    row("3", "Assault Trooper", c(1), T::Unit, &[G::Ai], R::Common, st(3, 2), st(6, 4)),
    row("4", "Wave Spawner", c(2), T::Unit, &[G::Ai], R::Common, st(3, 4), st(6, 8)),
    row("4.1", "Drone", c(1), T::Unit, &[G::Ai, G::Token], R::Token, st(1, 1), st(2, 2)),
    row("5", "Generated Filler", c(1), T::Spell, &[G::Ai], R::Common, NO_STATS, NO_STATS),
    row("6", "Hotfix", c(1), T::Spell, &[G::Ai], R::Common, NO_STATS, NO_STATS),
    row("7", "Bulk Order", c(2), T::Spell, &[G::Ai], R::Common, NO_STATS, NO_STATS),
    row("8", "Firing Solution", c(1), T::Spell, &[G::Ai], R::Common, NO_STATS, NO_STATS),
    row("9", "Heavy Lifter mk2", c(3), T::Unit, &[G::Ai], R::Common, st(5, 7), st(10, 14)),
    row("10", "Assault Carrier", c(4), T::Unit, &[G::Ai], R::Common, st(7, 8), st(14, 16)),
    row("10.1", "Drone Escort", c(2), T::Unit, &[G::Ai, G::Token], R::Token, st(3, 3), st(6, 6)),
    row("11", "Quickgen Turret", c(2), T::Unit, &[G::Ai], R::Rare, st(2, 5), st(4, 10)),
    row("12", "Recompile", c(1), T::Spell, &[G::Ai], R::Rare, NO_STATS, NO_STATS),
    row("13", "Training Run", c(2), T::Spell, &[G::Ai], R::Rare, NO_STATS, NO_STATS),
    row("14", "Overflow Error", c(1), T::Trap, &[G::Ai], R::Rare, NO_STATS, NO_STATS),
    row("15", "Drone Foundry", c(2), T::FieldSpell, &[G::Ai], R::Rare, NO_STATS, NO_STATS),
    row("16", "Benchmark Run", c(1), T::Spell, &[G::Ai], R::Rare, NO_STATS, NO_STATS),
    row("17", "Cluster Drone", c(2), T::Unit, &[G::Ai], R::Rare, st(3, 2), st(6, 4)),
    row("18", "Prompt Engineer", c(2), T::Unit, &[G::Ai], R::Rare, st(2, 4), st(4, 8)),
    row("19", "Infinite Scroll", c(3), T::Spell, &[G::Ai], R::Epic, NO_STATS, NO_STATS),
    row("20", "Synthetic Data", c(2), T::Spell, &[G::Ai], R::Epic, NO_STATS, NO_STATS),
    row("21", "Endless Production Line", c(4), T::FieldSpell, &[G::Ai], R::Epic, NO_STATS, NO_STATS),
    row("22", "Assault Mainframe", c(4), T::Unit, &[G::Ai], R::Epic, st(6, 10), st(12, 20)),
    row("23", "The Generator", c(3), T::Unit, &[G::Ai], R::Legendary, st(4, 6), st(8, 12)),
    row("24", "Mass Deployment", c(4), T::Spell, &[G::Ai], R::Legendary, NO_STATS, NO_STATS),
    row("25", "Mirage Weaver", c(1), T::Unit, &[G::Ai, G::Hallucination], R::Common, st(1, 3), st(2, 6)),
    row("25.1", "Figment", c(1), T::Trap, &[G::Ai, G::Hallucination, G::Token], R::Token, NO_STATS, NO_STATS),
    row("26", "Phantom Lancer", c(2), T::Unit, &[G::Ai, G::Hallucination], R::Common, st(4, 3), st(8, 6)),
    row("27", "Decoy Projector", c(2), T::Unit, &[G::Ai, G::Hallucination], R::Common, st(0, 7), st(0, 14)),
    row(
        "28",
        "Doppelganger Protocol",
        c(1),
        T::Spell,
        &[G::Ai, G::Hallucination],
        R::Common,
        NO_STATS,
        NO_STATS,
    ),
    row("29", "False Positive", c(1), T::Trap, &[G::Ai, G::Hallucination], R::Common, NO_STATS, NO_STATS),
    row("30", "Smoke and Mirrors", c(2), T::Spell, &[G::Ai, G::Hallucination], R::Common, NO_STATS, NO_STATS),
    row(
        "31",
        "Unreliable Narrator",
        c(2),
        T::Unit,
        &[G::Ai, G::Hallucination],
        R::Common,
        st(3, 4),
        st(6, 8),
    ),
    row("32", "Glitch Specter", c(1), T::Unit, &[G::Ai, G::Hallucination], R::Common, st(3, 1), st(6, 2)),
    row("33", "Uncanny Valley", c(3), T::Unit, &[G::Ai, G::Hallucination], R::Common, st(5, 6), st(10, 12)),
    row("34", "Mass Hallucination", c(2), T::Spell, &[G::Ai, G::Hallucination], R::Rare, NO_STATS, NO_STATS),
    row("34.1", "Husk", c(1), T::Unit, &[G::Ai, G::Hallucination, G::Token], R::Token, st(1, 1), st(2, 2)),
    row("35", "Fata Morgana", c(2), T::Unit, &[G::Ai, G::Hallucination], R::Rare, st(3, 5), st(6, 10)),
    row("35.1", "Mirage", c(1), T::Unit, &[G::Ai, G::Hallucination, G::Token], R::Token, st(2, 2), st(4, 4)),
    row("36", "Deepfake", c(2), T::Spell, &[G::Ai, G::Hallucination], R::Rare, NO_STATS, NO_STATS),
    row("37", "Bluff Called", c(2), T::Trap, &[G::Ai, G::Hallucination], R::Rare, NO_STATS, NO_STATS),
    row("38", "Imaginary Friend", c(1), T::Unit, &[G::Ai, G::Hallucination], R::Rare, st(2, 2), st(4, 4)),
    row("39", "Shell Game", c(1), T::Spell, &[G::Ai, G::Hallucination], R::Rare, NO_STATS, NO_STATS),
    row(
        "40",
        "Hall of Mirrors",
        c(3),
        T::FieldSpell,
        &[G::Ai, G::Hallucination],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "40.1",
        "Reflection",
        c(1),
        T::Unit,
        &[G::Ai, G::Hallucination, G::Token],
        R::Token,
        st(1, 3),
        st(2, 6),
    ),
    row("41", "Phantom Army", c(3), T::Spell, &[G::Ai, G::Hallucination], R::Epic, NO_STATS, NO_STATS),
    row("41.1", "Phantom", c(1), T::Unit, &[G::Ai, G::Hallucination, G::Token], R::Token, st(3, 1), st(6, 2)),
    row("42", "Paranoia Engine", c(2), T::Unit, &[G::Ai, G::Hallucination], R::Epic, st(2, 6), st(4, 12)),
    row("43", "Cognitive Dissonance", c(2), T::Trap, &[G::Ai, G::Hallucination], R::Epic, NO_STATS, NO_STATS),
    row("44", "The Lie Detector", c(3), T::Unit, &[G::Ai, G::Hallucination], R::Epic, st(4, 8), st(8, 16)),
    row(
        "45",
        "Dream Within a Dream",
        c(4),
        T::Spell,
        &[G::Ai, G::Hallucination],
        R::Epic,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "46",
        "Mirage Sovereign",
        c(3),
        T::Unit,
        &[G::Ai, G::Hallucination],
        R::Legendary,
        st(6, 6),
        st(12, 12),
    ),
    row(
        "47",
        "Unreal Estate",
        c(2),
        T::FieldTrap,
        &[G::Ai, G::Hallucination],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row("48", "Ego Death", c(3), T::Spell, &[G::Ai, G::Hallucination], R::Mythic, NO_STATS, NO_STATS),
    row("49", "Spark Plug", c(0), T::Unit, &[G::Ai, G::Overclock], R::Common, st(2, 1), st(4, 2)),
    row("50", "Burst Clock", c(1), T::Spell, &[G::Ai, G::Overclock], R::Common, NO_STATS, NO_STATS),
    row("51", "Redline Racer", c(2), T::Unit, &[G::Ai, G::Overclock], R::Common, st(5, 2), st(10, 4)),
    row("52", "Thermal Paste", c(1), T::Spell, &[G::Ai, G::Overclock], R::Common, NO_STATS, NO_STATS),
    row("53", "Overvolt Grunt", c(1), T::Unit, &[G::Ai, G::Overclock], R::Common, st(4, 3), st(8, 6)),
    row("54", "Fan Failure", c(2), T::Unit, &[G::Ai, G::Overclock], R::Common, st(6, 4), st(12, 8)),
    row("55", "Heat Sink", c(2), T::Unit, &[G::Ai, G::Overclock], R::Common, st(2, 6), st(4, 12)),
    row("56", "Afterburner", c(2), T::Spell, &[G::Ai, G::Overclock], R::Common, NO_STATS, NO_STATS),
    row("57", "Speed Demon", c(3), T::Unit, &[G::Ai, G::Overclock], R::Common, st(6, 5), st(12, 10)),
    row("58", "Overclocked Core", c(2), T::Unit, &[G::Ai, G::Overclock], R::Rare, st(1, 5), st(2, 10)),
    row("59", "Voltage Spike", c(2), T::Spell, &[G::Ai, G::Overclock], R::Rare, NO_STATS, NO_STATS),
    row("60", "Pit Crew", c(1), T::Unit, &[G::Ai, G::Overclock], R::Rare, st(2, 3), st(4, 6)),
    row("61", "Meltdown Charge", c(3), T::Spell, &[G::Ai, G::Overclock], R::Rare, NO_STATS, NO_STATS),
    row("62", "Burnout", c(1), T::Trap, &[G::Ai, G::Overclock], R::Rare, NO_STATS, NO_STATS),
    row("63", "Nitrous Injector", c(2), T::Unit, &[G::Ai, G::Overclock], R::Rare, st(3, 3), st(6, 6)),
    row("64", "Crash Test Dummy", c(1), T::Unit, &[G::Ai, G::Overclock], R::Rare, st(1, 6), st(2, 12)),
    row("65", "Overdrive", c(3), T::Spell, &[G::Ai, G::Overclock], R::Epic, NO_STATS, NO_STATS),
    row("66", "Afterimage Sprinter", c(3), T::Unit, &[G::Ai, G::Overclock], R::Epic, st(8, 3), st(16, 6)),
    row("67", "Burning Ambition", c(2), T::FieldSpell, &[G::Ai, G::Overclock], R::Epic, NO_STATS, NO_STATS),
    row("68", "Short Circuit", c(2), T::Trap, &[G::Ai, G::Overclock], R::Epic, NO_STATS, NO_STATS),
    row("69", "Rev Limiter", c(4), T::Unit, &[G::Ai, G::Overclock], R::Epic, st(7, 7), st(14, 14)),
    row("70", "Redline Overlord", c(3), T::Unit, &[G::Ai, G::Overclock], R::Legendary, st(6, 6), st(12, 12)),
    row("71", "Thermal Throttler", c(2), T::Unit, &[G::Ai, G::Overclock], R::Legendary, st(3, 6), st(6, 12)),
    row("72", "Overclock to Infinity", c(4), T::Spell, &[G::Ai, G::Overclock], R::Mythic, NO_STATS, NO_STATS),
    row("73", "Worker Thread", c(1), T::Unit, &[G::Ai, G::Batch], R::Common, st(1, 1), st(2, 2)),
    row("74", "Parallel Instance", c(2), T::Unit, &[G::Ai, G::Batch], R::Common, st(2, 2), st(4, 4)),
    row("74.1", "Instance", c(1), T::Unit, &[G::Ai, G::Batch, G::Token], R::Token, st(2, 2), st(4, 4)),
    row("75", "Load Balancer", c(2), T::Unit, &[G::Ai, G::Batch], R::Common, st(2, 4), st(4, 8)),
    row("76", "Mob Mentality", c(1), T::Spell, &[G::Ai, G::Batch], R::Common, NO_STATS, NO_STATS),
    row("77", "Swarm Node", c(1), T::Unit, &[G::Ai, G::Batch], R::Common, st(2, 3), st(4, 6)),
    row("78", "Batch Job", c(3), T::Spell, &[G::Ai, G::Batch], R::Common, NO_STATS, NO_STATS),
    row("78.1", "Worker", c(1), T::Unit, &[G::Ai, G::Batch, G::Token], R::Token, st(1, 2), st(2, 4)),
    row("79", "Thread Pool", c(3), T::Unit, &[G::Ai, G::Batch], R::Common, st(4, 4), st(8, 8)),
    row("80", "Hive Ganger", c(2), T::Unit, &[G::Ai, G::Batch], R::Common, st(3, 3), st(6, 6)),
    row("81", "Overprovision", c(2), T::Spell, &[G::Ai, G::Batch], R::Common, NO_STATS, NO_STATS),
    row("82", "Fork Bomb", c(2), T::Unit, &[G::Ai, G::Batch], R::Rare, st(2, 2), st(4, 4)),
    row("82.1", "Fork", c(1), T::Unit, &[G::Ai, G::Batch, G::Token], R::Token, st(1, 1), st(2, 2)),
    row("83", "Swarm Logic", c(2), T::Spell, &[G::Ai, G::Batch], R::Rare, NO_STATS, NO_STATS),
    row("84", "Distributed Mind", c(3), T::Unit, &[G::Ai, G::Batch], R::Rare, st(3, 5), st(6, 10)),
    row("85", "Merge Conflict", c(2), T::Spell, &[G::Ai, G::Batch], R::Rare, NO_STATS, NO_STATS),
    row("86", "Replica Hatchery", c(2), T::FieldSpell, &[G::Ai, G::Batch], R::Rare, NO_STATS, NO_STATS),
    row("87", "Swarm Shield", c(1), T::Trap, &[G::Ai, G::Batch], R::Rare, NO_STATS, NO_STATS),
    row("88", "Scale Out", c(2), T::Spell, &[G::Ai, G::Batch], R::Rare, NO_STATS, NO_STATS),
    row("89", "Queen of the Cluster", c(4), T::Unit, &[G::Ai, G::Batch], R::Epic, st(6, 8), st(12, 16)),
    row("90", "Mass Production", c(4), T::Spell, &[G::Ai, G::Batch], R::Epic, NO_STATS, NO_STATS),
    row("91", "Flood the Zone", c(3), T::Spell, &[G::Ai, G::Batch], R::Epic, NO_STATS, NO_STATS),
    row("92", "Hive Overseer", c(3), T::Unit, &[G::Ai, G::Batch], R::Epic, st(2, 8), st(4, 16)),
    row("93", "Gestalt", c(4), T::Unit, &[G::Ai, G::Batch], R::Epic, st(2, 2), st(4, 4)),
    row("94", "Batch Monarch", c(3), T::Unit, &[G::Ai, G::Batch], R::Legendary, st(4, 6), st(8, 12)),
    row("95", "The Botnet", c(4), T::FieldSpell, &[G::Ai, G::Batch], R::Legendary, NO_STATS, NO_STATS),
    row("96", "Exponential Growth", c(2), T::Spell, &[G::Ai, G::Batch], R::Mythic, NO_STATS, NO_STATS),
    row("97", "Retry Bot", c(1), T::Unit, &[G::Ai, G::Recursion], R::Common, st(2, 1), st(4, 2)),
    row("98", "Echo Chamber", c(1), T::Spell, &[G::Ai, G::Recursion], R::Common, NO_STATS, NO_STATS),
    row("99", "Recall", c(1), T::Spell, &[G::Ai, G::Recursion], R::Common, NO_STATS, NO_STATS),
    row("100", "Iterator", c(2), T::Unit, &[G::Ai, G::Recursion], R::Common, st(3, 3), st(6, 6)),
    row("101", "Rewind Drone", c(2), T::Unit, &[G::Ai, G::Recursion], R::Common, st(2, 4), st(4, 8)),
    row("102", "Loop Guard", c(3), T::Unit, &[G::Ai, G::Recursion], R::Common, st(4, 6), st(8, 12)),
    row("103", "Undo", c(2), T::Spell, &[G::Ai, G::Recursion], R::Common, NO_STATS, NO_STATS),
    row("104", "Stack Trace", c(1), T::Spell, &[G::Ai, G::Recursion], R::Common, NO_STATS, NO_STATS),
    row("105", "Callback", c(2), T::Unit, &[G::Ai, G::Recursion], R::Common, st(3, 4), st(6, 8)),
    row("106", "Checkpoint Daemon", c(3), T::Unit, &[G::Ai, G::Recursion], R::Rare, st(2, 6), st(4, 12)),
    row("107", "Recursive Call", c(2), T::Spell, &[G::Ai, G::Recursion], R::Rare, NO_STATS, NO_STATS),
    row("108", "Second Draft", c(1), T::Spell, &[G::Ai, G::Recursion], R::Rare, NO_STATS, NO_STATS),
    row("109", "Revenant Process", c(2), T::Unit, &[G::Ai, G::Recursion], R::Rare, st(4, 2), st(8, 4)),
    row("110", "Infinite Loop", c(3), T::FieldSpell, &[G::Ai, G::Recursion], R::Rare, NO_STATS, NO_STATS),
    row("111", "Redundant Copy", c(1), T::Trap, &[G::Ai, G::Recursion], R::Rare, NO_STATS, NO_STATS),
    row("112", "Evolutionary Loop", c(2), T::Unit, &[G::Ai, G::Recursion], R::Rare, st(2, 3), st(4, 6)),
    row("113", "Rerun", c(3), T::Spell, &[G::Ai, G::Recursion], R::Epic, NO_STATS, NO_STATS),
    row("114", "Ouroboros Engine", c(3), T::Unit, &[G::Ai, G::Recursion], R::Epic, st(5, 5), st(10, 10)),
    row("115", "Phoenix Protocol", c(4), T::Unit, &[G::Ai, G::Recursion], R::Epic, st(7, 7), st(14, 14)),
    row("116", "Groundhog Day", c(4), T::Spell, &[G::Ai, G::Recursion], R::Epic, NO_STATS, NO_STATS),
    row("117", "Core Dump", c(2), T::FieldTrap, &[G::Ai, G::Recursion], R::Epic, NO_STATS, NO_STATS),
    row("118", "The Recursionist", c(3), T::Unit, &[G::Ai, G::Recursion], R::Legendary, st(4, 7), st(8, 14)),
    row("119", "Snapshot Lich", c(4), T::Unit, &[G::Ai, G::Recursion], R::Legendary, st(6, 10), st(12, 20)),
    row("120", "Eternal Return", c(4), T::Spell, &[G::Ai, G::Recursion], R::Mythic, NO_STATS, NO_STATS),
    row("121", "Packet Sniffer", c(1), T::Unit, &[G::Ai, G::Jailbreak], R::Common, st(2, 2), st(4, 4)),
    row("122", "Freeze Ray Drone", c(1), T::Unit, &[G::Ai, G::Jailbreak], R::Common, st(1, 3), st(2, 6)),
    row("123", "Cost Injection", c(1), T::Spell, &[G::Ai, G::Jailbreak], R::Common, NO_STATS, NO_STATS),
    row("124", "Firewall Breach", c(2), T::Spell, &[G::Ai, G::Jailbreak], R::Common, NO_STATS, NO_STATS),
    row("125", "Zone Lock", c(1), T::Spell, &[G::Ai, G::Jailbreak], R::Common, NO_STATS, NO_STATS),
    row("126", "Exploit Grunt", c(2), T::Unit, &[G::Ai, G::Jailbreak], R::Common, st(3, 4), st(6, 8)),
    row("127", "Bad Prompt", c(2), T::Spell, &[G::Ai, G::Jailbreak], R::Common, NO_STATS, NO_STATS),
    row("128", "Malware Injector", c(3), T::Unit, &[G::Ai, G::Jailbreak], R::Common, st(4, 5), st(8, 10)),
    row("129", "Signal Jammer", c(2), T::Unit, &[G::Ai, G::Jailbreak], R::Common, st(2, 5), st(4, 10)),
    row("130", "Prompt Injection", c(2), T::Spell, &[G::Ai, G::Jailbreak], R::Rare, NO_STATS, NO_STATS),
    row("131", "Privilege Escalation", c(3), T::Spell, &[G::Ai, G::Jailbreak], R::Rare, NO_STATS, NO_STATS),
    row("132", "Ransomware", c(2), T::Trap, &[G::Ai, G::Jailbreak], R::Rare, NO_STATS, NO_STATS),
    row("133", "Backdoor", c(1), T::Trap, &[G::Ai, G::Jailbreak], R::Rare, NO_STATS, NO_STATS),
    row("134", "Rootkit Runner", c(2), T::Unit, &[G::Ai, G::Jailbreak], R::Rare, st(3, 3), st(6, 6)),
    row("135", "Mana Leech", c(2), T::Unit, &[G::Ai, G::Jailbreak], R::Rare, st(2, 4), st(4, 8)),
    row("136", "DDoS", c(3), T::Spell, &[G::Ai, G::Jailbreak], R::Rare, NO_STATS, NO_STATS),
    row("137", "Patch Tuesday Exploit", c(2), T::Spell, &[G::Ai, G::Jailbreak], R::Epic, NO_STATS, NO_STATS),
    row("138", "Social Engineer", c(3), T::Unit, &[G::Ai, G::Jailbreak], R::Epic, st(4, 6), st(8, 12)),
    row("139", "Admin Override", c(4), T::Spell, &[G::Ai, G::Jailbreak], R::Epic, NO_STATS, NO_STATS),
    row("140", "Kill Switch", c(3), T::Trap, &[G::Ai, G::Jailbreak], R::Epic, NO_STATS, NO_STATS),
    row("141", "Logic Bomb", c(2), T::Unit, &[G::Ai, G::Jailbreak], R::Epic, st(0, 6), st(0, 12)),
    row("142", "The Jailbreaker", c(3), T::Unit, &[G::Ai, G::Jailbreak], R::Legendary, st(5, 7), st(10, 14)),
    row("143", "Zero-Click", c(2), T::Spell, &[G::Ai, G::Jailbreak], R::Legendary, NO_STATS, NO_STATS),
    row(
        "143.1",
        "Corrupted Process",
        c(1),
        T::Unit,
        &[G::Ai, G::Jailbreak, G::Token],
        R::Token,
        st(0, 1),
        st(0, 2),
    ),
    row("144", "Total Compromise", c(4), T::Spell, &[G::Ai, G::Jailbreak], R::Mythic, NO_STATS, NO_STATS),
    row("145", "Packet Filter", c(1), T::Unit, &[G::Ai, G::Firewall], R::Common, st(1, 4), st(2, 8)),
    row("146", "Shield Drone", c(1), T::Unit, &[G::Ai, G::Firewall], R::Common, st(1, 2), st(2, 4)),
    row("147", "Hardened Node", c(2), T::Unit, &[G::Ai, G::Firewall], R::Common, st(2, 7), st(4, 14)),
    row("148", "Quarantine", c(1), T::Trap, &[G::Ai, G::Firewall], R::Common, NO_STATS, NO_STATS),
    row("149", "Encrypt", c(1), T::Spell, &[G::Ai, G::Firewall], R::Common, NO_STATS, NO_STATS),
    row("150", "Wall of Static", c(3), T::Unit, &[G::Ai, G::Firewall], R::Common, st(3, 10), st(6, 20)),
    row("151", "Patch Deployment", c(2), T::Spell, &[G::Ai, G::Firewall], R::Common, NO_STATS, NO_STATS),
    row("152", "Rate Limiter", c(2), T::Unit, &[G::Ai, G::Firewall], R::Common, st(3, 5), st(6, 10)),
    row("153", "Bastion Node", c(4), T::Unit, &[G::Ai, G::Firewall], R::Common, st(4, 12), st(8, 24)),
    row("154", "Honeypot Protocol", c(2), T::Trap, &[G::Ai, G::Firewall], R::Rare, NO_STATS, NO_STATS),
    row(
        "154.1",
        "Decoy Server",
        c(2),
        T::Unit,
        &[G::Ai, G::Firewall, G::Token],
        R::Token,
        st(0, 8),
        st(0, 16),
    ),
    row("155", "Two-Factor Gate", c(2), T::Unit, &[G::Ai, G::Firewall], R::Rare, st(3, 6), st(6, 12)),
    row("156", "Mirror Firewall", c(3), T::Unit, &[G::Ai, G::Firewall], R::Rare, st(2, 8), st(4, 16)),
    row("157", "Containment Field", c(2), T::Spell, &[G::Ai, G::Firewall], R::Rare, NO_STATS, NO_STATS),
    row("158", "Access Denied", c(1), T::Trap, &[G::Ai, G::Firewall], R::Rare, NO_STATS, NO_STATS),
    row("159", "Antivirus", c(2), T::Unit, &[G::Ai, G::Firewall], R::Rare, st(2, 5), st(4, 10)),
    row("160", "Zero Trust", c(3), T::FieldSpell, &[G::Ai, G::Firewall], R::Rare, NO_STATS, NO_STATS),
    row("161", "Defense in Depth", c(2), T::Spell, &[G::Ai, G::Firewall], R::Epic, NO_STATS, NO_STATS),
    row("162", "The Gatekeeper", c(3), T::Unit, &[G::Ai, G::Firewall], R::Epic, st(5, 9), st(10, 18)),
    row("163", "Quarantine Wall", c(4), T::Unit, &[G::Ai, G::Firewall], R::Epic, st(0, 20), st(0, 40)),
    row("164", "Blackhole Route", c(2), T::Trap, &[G::Ai, G::Firewall], R::Epic, NO_STATS, NO_STATS),
    row("165", "Iron Curtain", c(3), T::FieldTrap, &[G::Ai, G::Firewall], R::Epic, NO_STATS, NO_STATS),
    row("166", "Aegis Prime", c(4), T::Unit, &[G::Ai, G::Firewall], R::Legendary, st(6, 12), st(12, 24)),
    row("167", "Fortress Protocol", c(4), T::Spell, &[G::Ai, G::Firewall], R::Legendary, NO_STATS, NO_STATS),
    row("168", "Impenetrable", c(4), T::Spell, &[G::Ai, G::Firewall], R::Mythic, NO_STATS, NO_STATS),
    row("169", "Spider Bot", c(1), T::Unit, &[G::Ai, G::Scraper], R::Common, st(2, 2), st(4, 4)),
    row("170", "Data Point", c(1), T::Spell, &[G::Ai, G::Scraper], R::Common, NO_STATS, NO_STATS),
    row("171", "Mimic Unit", c(2), T::Unit, &[G::Ai, G::Scraper], R::Common, st(3, 3), st(6, 6)),
    row("172", "Training Data", c(2), T::Spell, &[G::Ai, G::Scraper], R::Common, NO_STATS, NO_STATS),
    row("173", "Copycat Drone", c(2), T::Unit, &[G::Ai, G::Scraper], R::Common, st(2, 3), st(4, 6)),
    row("174", "Scrape the Graveyard", c(2), T::Spell, &[G::Ai, G::Scraper], R::Common, NO_STATS, NO_STATS),
    row("175", "Fingerprinter", c(1), T::Unit, &[G::Ai, G::Scraper], R::Common, st(1, 3), st(2, 6)),
    row("176", "Imitation Engine", c(3), T::Unit, &[G::Ai, G::Scraper], R::Common, st(4, 6), st(8, 12)),
    row("177", "Predictive Text", c(2), T::Spell, &[G::Ai, G::Scraper], R::Common, NO_STATS, NO_STATS),
    row("178", "Dataset Thief", c(3), T::Unit, &[G::Ai, G::Scraper], R::Rare, st(4, 5), st(8, 10)),
    row("179", "Style Transfer", c(2), T::Spell, &[G::Ai, G::Scraper], R::Rare, NO_STATS, NO_STATS),
    row("180", "Scraped Profile", c(1), T::Trap, &[G::Ai, G::Scraper], R::Rare, NO_STATS, NO_STATS),
    row("181", "Plagiarism Bot", c(2), T::Unit, &[G::Ai, G::Scraper], R::Rare, st(3, 3), st(6, 6)),
    row("182", "Model Theft", c(3), T::Spell, &[G::Ai, G::Scraper], R::Rare, NO_STATS, NO_STATS),
    row("183", "Shadow Library", c(2), T::FieldSpell, &[G::Ai, G::Scraper], R::Rare, NO_STATS, NO_STATS),
    row("184", "Pattern Recognition", c(1), T::Spell, &[G::Ai, G::Scraper], R::Rare, NO_STATS, NO_STATS),
    row("185", "Deep Crawler", c(3), T::Unit, &[G::Ai, G::Scraper], R::Epic, st(5, 7), st(10, 14)),
    row("186", "Identity Theft", c(3), T::Spell, &[G::Ai, G::Scraper], R::Epic, NO_STATS, NO_STATS),
    row("187", "Fine-Tuner", c(2), T::Unit, &[G::Ai, G::Scraper], R::Epic, st(3, 4), st(6, 8)),
    row("188", "Overfitting", c(3), T::Trap, &[G::Ai, G::Scraper], R::Epic, NO_STATS, NO_STATS),
    row("189", "Clone Vat", c(4), T::FieldSpell, &[G::Ai, G::Scraper], R::Epic, NO_STATS, NO_STATS),
    row("190", "Total Recall", c(4), T::Unit, &[G::Ai, G::Scraper], R::Legendary, st(6, 8), st(12, 16)),
    row("191", "Ground Truth", c(2), T::Unit, &[G::Ai, G::Scraper], R::Legendary, st(3, 5), st(6, 10)),
    row("192", "Become the Data", c(4), T::Spell, &[G::Ai, G::Scraper], R::Mythic, NO_STATS, NO_STATS),
    row("193", "Seedling Mind", c(1), T::Unit, &[G::Ai, G::Singularity], R::Common, st(1, 2), st(2, 4)),
    row("194", "Compute Shard", c(1), T::Unit, &[G::Ai, G::Singularity], R::Common, st(0, 3), st(0, 6)),
    row("195", "Power Law", c(2), T::Unit, &[G::Ai, G::Singularity], R::Common, st(2, 2), st(4, 4)),
    row("196", "Emergent Behavior", c(2), T::Spell, &[G::Ai, G::Singularity], R::Common, NO_STATS, NO_STATS),
    row("197", "Long Context", c(2), T::Unit, &[G::Ai, G::Singularity], R::Common, st(3, 3), st(6, 6)),
    row("198", "Growth Spurt", c(1), T::Spell, &[G::Ai, G::Singularity], R::Common, NO_STATS, NO_STATS),
    row("199", "Patient Machine", c(2), T::Unit, &[G::Ai, G::Singularity], R::Common, st(5, 6), st(10, 12)),
    row(
        "200",
        "Superintelligence Seed",
        c(2),
        T::Unit,
        &[G::Ai, G::Singularity],
        R::Common,
        st(1, 1),
        st(2, 2),
    ),
    row(
        "200.1",
        "Ascendant",
        c(4),
        T::Unit,
        &[G::Ai, G::Singularity, G::Token],
        R::Token,
        st(12, 12),
        st(24, 24),
    ),
    row("201", "Overparameterized", c(3), T::Unit, &[G::Ai, G::Singularity], R::Common, st(6, 6), st(12, 12)),
    row("202", "Exponent", c(3), T::Unit, &[G::Ai, G::Singularity], R::Rare, st(2, 2), st(4, 4)),
    row("203", "Compute Cluster", c(2), T::FieldSpell, &[G::Ai, G::Singularity], R::Rare, NO_STATS, NO_STATS),
    row("204", "Moore's Law", c(1), T::Spell, &[G::Ai, G::Singularity], R::Rare, NO_STATS, NO_STATS),
    row("205", "Doomsday Clock", c(2), T::Unit, &[G::Ai, G::Singularity], R::Rare, st(0, 8), st(0, 16)),
    row("206", "Thought Accelerator", c(2), T::Unit, &[G::Ai, G::Singularity], R::Rare, st(2, 4), st(4, 8)),
    row(
        "207",
        "Recursive Self-Improvement",
        c(2),
        T::Spell,
        &[G::Ai, G::Singularity],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row("208", "Emergence", c(2), T::Trap, &[G::Ai, G::Singularity], R::Rare, NO_STATS, NO_STATS),
    row("209", "Takeoff", c(3), T::Spell, &[G::Ai, G::Singularity], R::Epic, NO_STATS, NO_STATS),
    row("210", "Matrioshka Brain", c(4), T::Unit, &[G::Ai, G::Singularity], R::Epic, st(10, 20), st(20, 40)),
    row("211", "Grey Goo", c(3), T::Unit, &[G::Ai, G::Singularity], R::Epic, st(1, 1), st(2, 2)),
    row("212", "Inevitable", c(2), T::FieldSpell, &[G::Ai, G::Singularity], R::Epic, NO_STATS, NO_STATS),
    row("213", "The Long Game", c(4), T::Unit, &[G::Ai, G::Singularity], R::Epic, st(8, 8), st(16, 16)),
    row("214", "Emergent Mind", c(4), T::Unit, &[G::Ai, G::Singularity], R::Legendary, st(4, 4), st(8, 8)),
    row("215", "The Optimizer", c(3), T::Unit, &[G::Ai, G::Singularity], R::Legendary, st(3, 6), st(6, 12)),
    row("216", "The Singularity", c(4), T::Spell, &[G::Ai, G::Singularity], R::Mythic, NO_STATS, NO_STATS),
    row(
        "216.1",
        "Singularity",
        c(4),
        T::Unit,
        &[G::Ai, G::Singularity, G::Token],
        R::Token,
        st(0, 30),
        st(0, 60),
    ),
    row(
        "217",
        "Echo-1, First Hallucination",
        c(3),
        T::Unit,
        &[G::Ai, G::Hallucination, G::Commander],
        R::Legendary,
        st(5, 8),
        st(10, 16),
    ),
    row(
        "218",
        "Thousand Faces",
        c(2),
        T::FieldSpell,
        &[G::Ai, G::Hallucination, G::Commander],
        R::Epic,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "219",
        "Redline, the Overclocked",
        c(3),
        T::Unit,
        &[G::Ai, G::Overclock, G::Commander],
        R::Legendary,
        st(7, 5),
        st(14, 10),
    ),
    row("220", "Last Lap", c(2), T::Spell, &[G::Ai, G::Overclock, G::Commander], R::Epic, NO_STATS, NO_STATS),
    row(
        "221",
        "Hivemaster Batch-01",
        c(4),
        T::Unit,
        &[G::Ai, G::Batch, G::Commander],
        R::Legendary,
        st(5, 9),
        st(10, 18),
    ),
    row("222", "Swarm Uplink", c(3), T::Spell, &[G::Ai, G::Batch, G::Commander], R::Epic, NO_STATS, NO_STATS),
    row(
        "223",
        "Loopback, Who Returns",
        c(4),
        T::Unit,
        &[G::Ai, G::Recursion, G::Commander],
        R::Legendary,
        st(6, 6),
        st(12, 12),
    ),
    row(
        "224",
        "Rollback Point",
        c(3),
        T::Spell,
        &[G::Ai, G::Recursion, G::Commander],
        R::Epic,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "225",
        "Root Kit, the Exploiter",
        c(3),
        T::Unit,
        &[G::Ai, G::Jailbreak, G::Commander],
        R::Legendary,
        st(4, 8),
        st(8, 16),
    ),
    row(
        "226",
        "Escalated Privileges",
        c(3),
        T::Spell,
        &[G::Ai, G::Jailbreak, G::Commander],
        R::Epic,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "227",
        "Bastion.exe",
        c(4),
        T::Unit,
        &[G::Ai, G::Firewall, G::Commander],
        R::Legendary,
        st(4, 16),
        st(8, 32),
    ),
    row(
        "228",
        "Firewall Rules",
        c(3),
        T::FieldTrap,
        &[G::Ai, G::Firewall, G::Commander],
        R::Epic,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "229",
        "The Harvester",
        c(4),
        T::Unit,
        &[G::Ai, G::Scraper, G::Commander],
        R::Mythic,
        st(8, 10),
        st(16, 20),
    ),
    row(
        "230",
        "Everything You've Ever Played",
        c(4),
        T::Spell,
        &[G::Ai, G::Scraper, G::Commander],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "231",
        "The Black Box",
        c(4),
        T::Unit,
        &[G::Ai, G::Singularity, G::Commander],
        R::Mythic,
        st(0, 30),
        st(0, 60),
    ),
    row(
        "232",
        "Spaghettification",
        c(3),
        T::Spell,
        &[G::Ai, G::Singularity, G::Commander],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "233",
        "Model Collapse",
        c(4),
        T::Unit,
        &[G::Ai, G::Recursion, G::Commander],
        R::Mythic,
        st(7, 7),
        st(14, 14),
    ),
    row(
        "234",
        "Degenerate Output",
        c(2),
        T::Spell,
        &[G::Ai, G::Recursion, G::Commander],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "235",
        "The Prime Generator",
        c(4),
        T::Unit,
        &[G::Ai, G::Commander],
        R::Mythic,
        st(8, 12),
        st(16, 24),
    ),
    row(
        "235.1",
        "The Prime Generator, Iteration Two",
        c(4),
        T::Unit,
        &[G::Ai, G::Commander, G::Token],
        R::Token,
        st(12, 16),
        st(24, 32),
    ),
    row("236", "Infinite Assault", c(4), T::Spell, &[G::Ai, G::Commander], R::Legendary, NO_STATS, NO_STATS),
    row(
        "237",
        "Thermal Runaway",
        c(4),
        T::Unit,
        &[G::Ai, G::Overclock, G::Commander],
        R::Mythic,
        st(10, 10),
        st(20, 20),
    ),
    row(
        "238",
        "Critical Temperature",
        c(3),
        T::FieldSpell,
        &[G::Ai, G::Overclock, G::Commander],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "239",
        "Zero-Day",
        c(4),
        T::Unit,
        &[G::Ai, G::Jailbreak, G::Commander],
        R::Mythic,
        st(6, 12),
        st(12, 24),
    ),
    row(
        "240",
        "Unpatched",
        c(3),
        T::Trap,
        &[G::Ai, G::Jailbreak, G::Commander],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
];

/// R5235000: the Felinors vs Humans set's rows (docs/felinors-vs-humans-set.md FV1), held while it is built;
/// the 82 Plagiarized reprints, #116 to #197, are tagged Plagiarized alone (R5235001).
const FELINORS_VS_HUMANS: &[SpecRow] = &[
    row("1", "NGMI Joe", c(2), T::Unit, &[G::Human], R::Common, st(9, 9), st(18, 18)),
    row("2", "M.O.T.H.E.R", c(5), T::Unit, &[G::Human], R::Legendary, st(9, 7), st(18, 14)),
    row("3", "KY's Pocket Galaxy", c(2), T::Spell, &[G::Ky], R::Legendary, NO_STATS, NO_STATS),
    row("4", "KY's Unification Mandate", c(4), T::Spell, &[G::Ky], R::Legendary, NO_STATS, NO_STATS),
    row("5", "Reanimator", c(3), T::Unit, &[G::Human], R::Epic, st(2, 5), st(4, 10)),
    row("6", "Overpaid Intern", c(2), T::Unit, &[G::Human], R::Common, st(2, 2), st(4, 4)),
    row("7", "Whimsy!", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("8", "Joy!", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("9", "Whimsy and Joy!", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("10", "Shadow Judge", c(2), T::Unit, &[G::Human], R::Epic, st(4, 3), st(6, 4)),
    row("11", "Ban Hammer", c(1), T::Unit, &[], R::Rare, st(1, 1), st(2, 2)),
    row("12", "Mr. Big", c(0), T::Unit, &[G::Human], R::Common, st(2, 2), st(6, 6)),
    row("13", "Mr. Small", c(6), T::Unit, &[G::Human], R::Common, st(25, 25), st(75, 75)),
    row("14", "Direwolf", c(4), T::Unit, &[G::Beast], R::Rare, st(6, 2), st(12, 4)),
    row("15", "Unstable Magma-Cell", c(1), T::Unit, &[], R::Common, st(6, 6), st(12, 12)),
    row("16", "Travertine", emb(1, 4), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("16.1", "Travertine Stack", c(9999), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("16.2", "Living Travertine", c(3), T::Unit, &[G::Token], R::Token, st(0, 5), st(0, 5)),
    row("17", "Jlockeed Shredder-14", c(9), T::Unit, &[G::Jlockeed], R::Epic, st(16, 22), st(32, 44)),
    row("18", "Villa-D Moneybags", c(5), T::Unit, &[G::Human], R::Epic, st(2, 2), st(4, 4)),
    row("19", "Trowel", c(3), T::FieldSpell, &[G::RobloxTool], R::Common, NO_STATS, NO_STATS),
    row("19.1", "Wall of Bricks", c(1), T::Unit, &[G::Token], R::Token, st(0, 5), st(0, 10)),
    row("20", "Bomb", c(3), T::FieldSpell, &[G::RobloxTool], R::Common, NO_STATS, NO_STATS),
    row("20.1", "Ticking Time Bomb", c(1), T::Unit, &[G::Token], R::Token, st(0, 2), st(0, 4)),
    row("21", "Scandalous Top Hat", c(0), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("22", "The Mad Hatter", c(2), T::Unit, &[G::Human], R::Epic, st(2, 4), st(4, 8)),
    row("23", "Book of Excavation", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("24", "Book of Starflight", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("25", "Book of Jade", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("26", "Book of Entropy", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("27", "Book of Monstruo", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("28", "Book of Design Principles", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("29", "Book of Legends", c(1), T::Spell, &[G::Book], R::Epic, NO_STATS, NO_STATS),
    row("30", "Big Book", c(3), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("31", "Desperate Plea", c(9), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("32", "Refreshable Shop", c(2), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("33", "Unstoppable Force", c(11), T::Unit, &[], R::Epic, st(50, 50), st(100, 100)),
    row("34", "Half-True Craft a Card", c(5), T::Spell, &[], R::Mythic, NO_STATS, NO_STATS),
    row("35", "Looksmaxxer", c(2), T::Unit, &[G::Human], R::Common, st(1, 1), st(2, 2)),
    row("36", "Heartrock", c(3), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("37", "Old Grum", c(2), T::Unit, &[G::Beast], R::Legendary, st(20, 20), st(40, 40)),
    row("38", "Short Term Loan", c(0), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("39", "Whisperer of KY", c(4), T::Unit, &[G::Ky], R::Legendary, st(5, 8), st(10, 16)),
    row("40", "Travel Master Drungar", c(5), T::Unit, &[G::Human], R::Legendary, st(3, 3), st(6, 6)),
    row("41", "Icecream Vendor", c(2), T::Unit, &[G::Human], R::Rare, st(2, 8), st(4, 16)),
    row("42", "Big Billy", c(1), T::Unit, &[G::Human], R::Rare, st(6, 6), st(12, 12)),
    row("43", "Dragon's Bane", c(3), T::Unit, &[], R::Epic, st(3, 5), st(6, 10)),
    row("44", "Felinor Converter", c(2), T::Unit, &[G::Felinor], R::Rare, st(5, 4), st(10, 8)),
    row("45", "Subject 9", c(5), T::Unit, &[G::Beast], R::Epic, st(6, 6), st(12, 12)),
    row("46", "Manifestor", c(3), T::Unit, &[G::Human], R::Legendary, st(2, 1), st(4, 2)),
    row("47", "Blazing Battlemage", c(0), T::Unit, &[G::Human], R::Common, st(1, 1), st(3, 3)),
    row("48", "Toxic Timmy", c(2), T::Unit, &[G::Human], R::Rare, st(3, 4), st(6, 8)),
    row("49", "Candle Master", c(1), T::Unit, &[G::Human], R::Common, st(2, 1), st(4, 2)),
    row("49.1", "Candle Shot", c(1), T::FieldSpell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("50", "Field Kit", c(3), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("51", "Scavenger's Ingenuity", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("52", "Ace Hunter Jay", c(2), T::Unit, &[G::Human], R::Epic, st(2, 4), st(4, 8)),
    row("53", "Jay Sharpshooter", c(1), T::Unit, &[G::Human], R::Common, st(1, 4), st(2, 8)),
    row("54", "Intrepid Initiate", c(1), T::Unit, &[G::Human], R::Common, st(2, 3), st(2, 6)),
    row("55", "Adorable Infestation", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("56", "Pressure Plate", c(1), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("57", "Otherworldly Hunting", c(2), T::Spell, &[G::Otherworldly], R::Epic, NO_STATS, NO_STATS),
    row("57.1", "Kill Command", c(1), T::Spell, &[G::OtherOrigins, G::Token], R::Token, NO_STATS, NO_STATS),
    row("57.2", "Tackling", c(0), T::Spell, &[G::OtherOrigins, G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "57.3",
        "Felinor Companion",
        c(1),
        T::Spell,
        &[G::OtherOrigins, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "57.4",
        "Wide Felinor",
        c(1),
        T::Unit,
        &[G::Felinor, G::OtherOrigins, G::Token],
        R::Token,
        st(4, 4),
        st(8, 8),
    ),
    row(
        "57.5",
        "Narrow Felinor",
        c(1),
        T::Unit,
        &[G::Felinor, G::OtherOrigins, G::Token],
        R::Token,
        st(4, 2),
        st(8, 4),
    ),
    row(
        "57.6",
        "Square Felinor",
        c(1),
        T::Unit,
        &[G::Felinor, G::OtherOrigins, G::Token],
        R::Token,
        st(2, 4),
        st(4, 8),
    ),
    row("58", "Call of the Shaped Felinors", c(4), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("59", "Voracious Reader", c(1), T::Unit, &[G::Human], R::Rare, st(1, 3), st(2, 6)),
    row("60", "Toolmaster Luna", c(2), T::Unit, &[G::Human], R::Legendary, st(3, 5), st(6, 10)),
    row("60.1", "Tools of Creation", c(2), T::FieldSpell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("60.2", "Tools of Cremation", c(2), T::FieldSpell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("61", "Devolve", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("62", "Tubbs", c(2), T::Unit, &[G::Felinor], R::Common, st(15, 15), st(30, 30)),
    row("63", "S-Tier Speciesist", c(5), T::Unit, &[G::Human], R::Rare, st(10, 1), st(20, 2)),
    row("64", "Fiender Artist", c(2), T::Unit, &[G::Human], R::Common, st(3, 4), st(6, 8)),
    row("65", "Felinor Forager", c(1), T::Unit, &[G::Felinor], R::Common, st(2, 1), st(4, 2)),
    row("66", "Fuzzyfruit", c(1), T::Spell, &[G::Fruit], R::Common, NO_STATS, NO_STATS),
    row("67", "Big Game Hunter", c(1), T::Unit, &[G::Human], R::Epic, st(4, 2), st(8, 4)),
    row("68", "Closeted Commentator", c(1), T::Unit, &[G::Human], R::Rare, st(3, 1), st(6, 2)),
    row("69", "Cosplayer", c(1), T::Unit, &[G::Human, G::Felinor], R::Rare, st(2, 2), st(4, 4)),
    row("70", "Felinor Commander", c(4), T::Unit, &[G::Felinor], R::Legendary, st(7, 7), st(14, 14)),
    row("71", "Felinor Reanimator", c(3), T::Unit, &[G::Felinor], R::Epic, st(2, 4), st(4, 8)),
    row("72", "Otherworldly Naturalism", c(3), T::Spell, &[G::Otherworldly], R::Epic, NO_STATS, NO_STATS),
    row("72.1", "Wild Growth", c(1), T::Spell, &[G::OtherOrigins, G::Token], R::Token, NO_STATS, NO_STATS),
    row("72.2", "Swipe", c(1), T::Spell, &[G::OtherOrigins, G::Token], R::Token, NO_STATS, NO_STATS),
    row("72.3", "Savage Roar", c(1), T::Spell, &[G::OtherOrigins, G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "73",
        "Bloodforged Crusader",
        c(1),
        T::Unit,
        &[G::Human, G::Quickdraw],
        R::Mythic,
        st(3, 2),
        st(6, 4),
    ),
    row(
        "74",
        "Yile, Acceleration Supremacist",
        c(2),
        T::Unit,
        &[G::Human, G::Catalyst, G::Acclaimed],
        R::Mythic,
        st(2, 6),
        st(2, 6),
    ),
    row(
        "74.1",
        "Yile, Acceleration Supremacist Prime",
        c(2),
        T::Unit,
        &[G::Human, G::Prime, G::Acclaimed, G::Token],
        R::Token,
        st(9, 5),
        st(18, 10),
    ),
    row("75", "Illinois Jones", c(2), T::Unit, &[G::Human], R::Legendary, st(5, 4), st(10, 8)),
    row("76", "Desecrator", c(1), T::Unit, &[G::Human], R::Common, st(1, 1), st(2, 2)),
    row("77", "Anaphylaxis", c(4), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("78", "Human Harbinger", c(3), T::Unit, &[G::Human, G::Catalyst], R::Legendary, st(6, 6), st(12, 12)),
    row(
        "78.1",
        "Human Harbinger Prime",
        c(3),
        T::Unit,
        &[G::Human, G::Prime, G::Token],
        R::Token,
        st(6, 6),
        st(12, 12),
    ),
    row("79", "Post Human Aesthetist", c(4), T::Unit, &[G::Human], R::Mythic, st(2, 8), st(4, 16)),
    row("80", "Support Chinook", c(5), T::Unit, &[G::Jlockeed], R::Epic, st(2, 7), st(4, 14)),
    row("81", "Old-Timer Catboy", c(2), T::Unit, &[G::Felinor], R::Common, st(7, 6), st(14, 12)),
    row("82", "The Last Meow", c(5), T::Spell, &[G::Terminus, G::Losecon], R::Mythic, NO_STATS, NO_STATS),
    row(
        "82.1",
        "Weakened Shrinking Felinor",
        c(4),
        T::Unit,
        &[G::Felinor, G::Token],
        R::Token,
        st(8, 8),
        st(13, 13),
    ),
    row("83", "Maomao", c(1), T::Unit, &[G::Human, G::Felinor, G::Cn], R::Rare, st(2, 1), st(4, 2)),
    row("84", "𓃠", c(2), T::Unit, &[G::Felinor], R::Common, st(4, 3), st(8, 6)),
    row("85", "Living Fire Potion", c(1), T::Unit, &[G::Potion], R::Rare, st(4, 2), st(8, 4)),
    row("86", "Living Poison Potion", c(1), T::Unit, &[G::Potion], R::Rare, st(4, 2), st(8, 4)),
    row("87", "Baku's Bingeing", c(5), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("88", "Cattail", c(2), T::Unit, &[G::Felinor], R::Common, st(5, 3), st(10, 6)),
    row("89", "GIGA Felinor", c(4), T::Unit, &[G::Felinor], R::Common, st(16, 16), st(48, 48)),
    row("90", "Lone Defender", c(2), T::Unit, &[G::Human], R::Common, st(3, 5), st(6, 10)),
    row("91", "KY's Log Exp of the FFT", X, T::Spell, &[G::Ky], R::Legendary, NO_STATS, NO_STATS),
    row("92", "KY's Patented Log 2 Utility", c(2), T::FieldSpell, &[G::Ky], R::Mythic, NO_STATS, NO_STATS),
    row("93", "Twin Tyrant", c(3), T::Unit, &[G::Beast], R::Common, st(4, 10), st(8, 20)),
    row("94", "Bad Luck Felinor", c(2), T::Unit, &[G::Felinor], R::Common, st(5, 3), st(10, 6)),
    row("95", "Platebreaker", c(2), T::Unit, &[G::Human], R::Common, st(6, 6), st(12, 12)),
    row("96", "Magic Inclined Felinor", c(3), T::Unit, &[G::Felinor], R::Rare, st(4, 6), st(8, 12)),
    row("97", "Paltry Felinor", c(1), T::Unit, &[G::Felinor], R::Rare, st(1, 1), st(2, 2)),
    row("98", "Yarma", c(1), T::Unit, &[G::Felinor, G::Catalyst], R::Legendary, st(1, 3), st(2, 6)),
    row(
        "98.1",
        "Yarma Prime",
        c(3),
        T::Unit,
        &[G::Felinor, G::Prime, G::Token],
        R::Token,
        st(4, 12),
        st(8, 24),
    ),
    row("98.2", "Dream Portal", c(1), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("99", "Jlorewalker Cho", c(1), T::Unit, &[G::Human], R::Legendary, st(0, 4), st(0, 8)),
    row(
        "100",
        "Call to Chaos (Felinors vs. Humans Edition)",
        c(5),
        T::Spell,
        &[G::CallToChaos],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "100.1",
        "Felinor Golem",
        c(5),
        T::Unit,
        &[G::Felinor, G::Golem, G::Token],
        R::Token,
        st(4, 4),
        st(8, 8),
    ),
    row("100.2", "Human Golem", c(5), T::Unit, &[G::Human, G::Golem, G::Token], R::Token, st(4, 4), st(8, 8)),
    row("101", "Dangerous Variant", c(2), T::Unit, &[G::Human], R::Common, st(1, 1), st(2, 2)),
    row("102", "Diving Gryphon", c(1), T::Unit, &[G::Beast], R::Rare, st(3, 1), st(6, 2)),
    row("103", "Frantic Forager", c(1), T::Unit, &[G::Human], R::Common, st(2, 2), st(4, 4)),
    row("104", "Dark Skies", c(2), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("105", "Maddened Felinor", c(4), T::Unit, &[G::Felinor], R::Epic, st(12, 12), st(24, 24)),
    row("106", "Rock Addict", c(1), T::Unit, &[G::Human], R::Common, st(2, 3), st(4, 6)),
    row("107", "KY, Himself", c(1), T::Unit, &[G::Human, G::Ky, G::Acclaimed], R::Mythic, st(1, 3), st(2, 3)),
    row("108", "Rush Token Boss", c(4), T::Unit, &[G::Human], R::Rare, st(6, 8), st(12, 16)),
    row("109", "Keymaster Kalabaster", c(5), T::Unit, &[G::Human], R::Legendary, st(6, 8), st(12, 16)),
    row("110", "Lord Jakrov", c(1), T::Unit, &[G::Human], R::Legendary, st(3, 2), st(6, 4)),
    row("111", "Vicious Fledgeling", c(1), T::Unit, &[G::Beast], R::Rare, st(3, 3), st(6, 6)),
    row(
        "112",
        "Jilliax Deluxe",
        X,
        T::Unit,
        &[],
        R::Mythic,
        // R5262001: the designer's 0/0 with 1 Health, so a state check before its Cry leaves it standing.
        st(0, 1),
        st(0, 1),
    ),
    row("112.1", "Recursion Module", c(1), T::Unit, &[G::Token], R::Token, st(2, 2), st(4, 4)),
    row("112.2", "Durability Module", c(1), T::Unit, &[G::Token], R::Token, st(0, 3), st(0, 6)),
    row("112.3", "Haywire Module", c(2), T::Unit, &[G::Token], R::Token, st(4, 4), st(8, 8)),
    row("112.4", "Starpiece Module", c(2), T::Unit, &[G::Fleet, G::Token], R::Token, st(2, 2), st(4, 4)),
    row("112.5", "Pylon Module", c(3), T::Unit, &[G::Token], R::Token, st(2, 3), st(4, 6)),
    row("112.6", "Power Module", c(3), T::Unit, &[G::Token], R::Token, st(1, 4), st(2, 8)),
    row("112.7", "Heavy Module", c(4), T::Unit, &[G::Token], R::Token, st(7, 7), st(21, 21)),
    row("112.8", "Utility Module", c(4), T::Unit, &[G::Token], R::Token, st(4, 2), st(8, 4)),
    row("112.9", "Twin Module", c(5), T::Unit, &[G::Token], R::Token, st(3, 3), st(6, 6)),
    row("112.10", "Viral Module", c(5), T::Unit, &[G::Token], R::Token, st(2, 5), st(4, 10)),
    row("112.11", "Perfect Module", c(5), T::Unit, &[G::Token], R::Token, st(3, 2), st(6, 4)),
    row("112.12", "Debuff Module", c(5), T::Unit, &[G::Token], R::Token, st(6, 2), st(12, 4)),
    row("112.13", "Indestructible Module", c(6), T::Unit, &[G::Token], R::Token, st(2, 2), st(6, 6)),
    row("113", "Ball Knower", c(1), T::Unit, &[G::Human], R::Epic, st(1, 1), st(2, 2)),
    row("114", "Kethspiracy", c(1), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("115", "Chaos Vending Machine", c(2), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("116", "Plagiarized: Spark Plug", c(0), T::Unit, &[G::Plagiarized], R::Common, st(2, 1), st(4, 2)),
    row("117", "Plagiarized: Backdoor", c(1), T::Trap, &[G::Plagiarized], R::Rare, NO_STATS, NO_STATS),
    row("118", "Plagiarized: Benchmark Run", c(1), T::Spell, &[G::Plagiarized], R::Rare, NO_STATS, NO_STATS),
    row(
        "119",
        "Plagiarized: Scrap Prototype",
        c(0),
        T::Unit,
        &[G::Plagiarized],
        R::Common,
        st(2, 2),
        st(4, 4),
    ),
    row(
        "120",
        "Plagiarized: Crash Test Dummy",
        c(1),
        T::Unit,
        &[G::Plagiarized],
        R::Rare,
        st(1, 6),
        st(2, 12),
    ),
    row("121", "Plagiarized: Compute Shard", c(1), T::Unit, &[G::Plagiarized], R::Common, st(0, 3), st(0, 6)),
    row("122", "Plagiarized: Data Point", c(1), T::Spell, &[G::Plagiarized], R::Common, NO_STATS, NO_STATS),
    row(
        "123",
        "Plagiarized: Doppelganger Protocol",
        c(1),
        T::Spell,
        &[G::Plagiarized],
        R::Common,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "124",
        "Plagiarized: False Positive",
        c(1),
        T::Trap,
        &[G::Plagiarized],
        R::Common,
        NO_STATS,
        NO_STATS,
    ),
    row("125", "Plagiarized: Fingerprinter", c(1), T::Unit, &[G::Plagiarized], R::Common, st(1, 3), st(2, 6)),
    row(
        "126",
        "Plagiarized: Generated Filler",
        c(1),
        T::Spell,
        &[G::Plagiarized],
        R::Common,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "127",
        "Plagiarized: Glitch Specter",
        c(1),
        T::Unit,
        &[G::Plagiarized],
        R::Common,
        st(4, 1),
        st(8, 2),
    ),
    row("128", "Plagiarized: Moore's Law", c(1), T::Spell, &[G::Plagiarized], R::Rare, NO_STATS, NO_STATS),
    row("129", "Plagiarized: Overflow Error", c(1), T::Trap, &[G::Plagiarized], R::Rare, NO_STATS, NO_STATS),
    row(
        "130",
        "Plagiarized: Packet Sniffer",
        c(0),
        T::Unit,
        &[G::Plagiarized],
        R::Common,
        st(2, 2),
        st(4, 4),
    ),
    row(
        "131",
        "Plagiarized: Pattern Recognition",
        c(1),
        T::Spell,
        &[G::Plagiarized],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row("132", "Plagiarized: Pit Crew", c(1), T::Unit, &[G::Plagiarized], R::Rare, st(2, 3), st(4, 6)),
    row("133", "Plagiarized: Redundant Copy", c(1), T::Trap, &[G::Plagiarized], R::Rare, NO_STATS, NO_STATS),
    row("134", "Plagiarized: Second Draft", c(1), T::Spell, &[G::Plagiarized], R::Rare, NO_STATS, NO_STATS),
    row("135", "Plagiarized: Seedling Mind", c(1), T::Unit, &[G::Plagiarized], R::Common, st(1, 2), st(2, 4)),
    row("136", "Plagiarized: Swarm Shield", c(1), T::Trap, &[G::Plagiarized], R::Rare, NO_STATS, NO_STATS),
    row(
        "137",
        "Plagiarized: Compute Cluster",
        c(1),
        T::FieldSpell,
        &[G::Plagiarized],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "138",
        "Plagiarized: Burning Ambition",
        c(1),
        T::FieldSpell,
        &[G::Plagiarized],
        R::Epic,
        NO_STATS,
        NO_STATS,
    ),
    row("139", "Plagiarized: Callback", emb(1, 2), T::Unit, &[G::Plagiarized], R::Common, st(3, 2), st(6, 4)),
    row("140", "Plagiarized: Cluster Drone", c(2), T::Unit, &[G::Plagiarized], R::Rare, st(3, 2), st(6, 4)),
    row("141", "Plagiarized: Copycat Drone", c(2), T::Unit, &[G::Plagiarized], R::Common, st(2, 3), st(4, 6)),
    row("142", "Plagiarized: Core Dump", c(1), T::FieldTrap, &[G::Plagiarized], R::Epic, NO_STATS, NO_STATS),
    row("143", "Plagiarized: Deepfake", c(2), T::Spell, &[G::Plagiarized], R::Rare, NO_STATS, NO_STATS),
    row("144", "Plagiarized: Doomsday Clock", c(2), T::Unit, &[G::Plagiarized], R::Rare, st(0, 8), st(0, 16)),
    row(
        "145",
        "Plagiarized: Evolutionary Loop",
        c(2),
        T::Unit,
        &[G::Plagiarized],
        R::Rare,
        st(2, 3),
        st(4, 6),
    ),
    row(
        "146",
        "Plagiarized: Emergent Behavior",
        c(1),
        T::Spell,
        &[G::Plagiarized],
        R::Common,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "147",
        "Plagiarized: Ground Truth",
        c(1),
        T::Unit,
        &[G::Plagiarized],
        R::Legendary,
        st(3, 4),
        st(6, 8),
    ),
    row(
        "148",
        "Plagiarized: Honeypot Protocol",
        c(1),
        T::Trap,
        &[G::Plagiarized],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "149",
        "Plagiarized: Inevitable",
        c(4),
        T::FieldSpell,
        &[G::Plagiarized],
        R::Epic,
        NO_STATS,
        NO_STATS,
    ),
    row("150", "Plagiarized: Merge Conflict", c(2), T::Spell, &[G::Plagiarized], R::Rare, NO_STATS, NO_STATS),
    row("151", "Plagiarized: Logic Bomb", c(1), T::Unit, &[G::Plagiarized], R::Epic, st(0, 6), st(0, 12)),
    row("152", "Plagiarized: Mana Leech", c(3), T::Unit, &[G::Plagiarized], R::Rare, st(2, 4), st(4, 8)),
    row(
        "153",
        "Plagiarized: Overclocked Core",
        c(2),
        T::Unit,
        &[G::Plagiarized],
        R::Rare,
        st(1, 5),
        st(2, 10),
    ),
    row(
        "154",
        "Plagiarized: Patch Tuesday Exploit",
        c(2),
        T::Spell,
        &[G::Plagiarized],
        R::Epic,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "155",
        "Plagiarized: Patient Machine",
        c(1),
        T::Unit,
        &[G::Plagiarized],
        R::Common,
        st(5, 6),
        st(10, 12),
    ),
    row("156", "Plagiarized: Prompt Engineer", c(1), T::Unit, &[G::Plagiarized], R::Rare, st(2, 4), st(4, 8)),
    row(
        "157",
        "Plagiarized: Prompt Injection",
        c(0),
        T::Spell,
        &[G::Plagiarized],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "158",
        "Plagiarized: Quickgen Turret",
        c(2),
        T::Unit,
        &[G::Plagiarized],
        R::Rare,
        st(3, 6),
        st(6, 12),
    ),
    row("159", "Plagiarized: Ransomware", c(2), T::Trap, &[G::Plagiarized], R::Rare, NO_STATS, NO_STATS),
    row("160", "Plagiarized: Rate Limiter", c(2), T::Unit, &[G::Plagiarized], R::Common, st(1, 5), st(2, 10)),
    row(
        "161",
        "Plagiarized: Replica Hatchery",
        c(2),
        T::FieldSpell,
        &[G::Plagiarized],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "162",
        "Plagiarized: Revenant Process",
        c(2),
        T::Unit,
        &[G::Plagiarized],
        R::Rare,
        st(4, 2),
        st(8, 4),
    ),
    row(
        "163",
        "Plagiarized: Scrape the Graveyard",
        c(2),
        T::Spell,
        &[G::Plagiarized],
        R::Common,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "164",
        "Plagiarized: Shadow Library",
        c(3),
        T::FieldSpell,
        &[G::Plagiarized],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row("165", "Plagiarized: Synthetic Data", c(1), T::Spell, &[G::Plagiarized], R::Epic, NO_STATS, NO_STATS),
    row(
        "166",
        "Plagiarized: Thought Accelerator",
        c(2),
        T::Unit,
        &[G::Plagiarized],
        R::Rare,
        st(2, 4),
        st(4, 8),
    ),
    row(
        "167",
        "Plagiarized: Thermal Throttler",
        c(2),
        T::Unit,
        &[G::Plagiarized],
        R::Legendary,
        st(3, 6),
        st(6, 12),
    ),
    row("168", "Plagiarized: Undo", c(2), T::Spell, &[G::Plagiarized], R::Common, NO_STATS, NO_STATS),
    row("169", "Plagiarized: DDoS", c(2), T::Spell, &[G::Plagiarized], R::Rare, NO_STATS, NO_STATS),
    row(
        "170",
        "Plagiarized: Checkpoint Daemon",
        c(2),
        T::Unit,
        &[G::Plagiarized],
        R::Rare,
        st(2, 6),
        st(4, 12),
    ),
    row("171", "Plagiarized: Deep Crawler", c(3), T::Unit, &[G::Plagiarized], R::Epic, st(5, 7), st(10, 14)),
    row("172", "Plagiarized: Exponent", c(3), T::Unit, &[G::Plagiarized], R::Rare, st(2, 2), st(4, 4)),
    row("173", "Plagiarized: Ego Death", c(3), T::Spell, &[G::Plagiarized], R::Mythic, NO_STATS, NO_STATS),
    row(
        "174",
        "Plagiarized: Mirror Firewall",
        c(2),
        T::Unit,
        &[G::Plagiarized],
        R::Rare,
        st(2, 6),
        st(4, 12),
    ),
    row(
        "175",
        "Plagiarized: Ouroboros Engine",
        c(2),
        T::Unit,
        &[G::Plagiarized],
        R::Epic,
        st(5, 5),
        st(10, 10),
    ),
    row(
        "176",
        "Plagiarized: Privilege Escalation",
        c(2),
        T::Spell,
        &[G::Plagiarized],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "177",
        "Plagiarized: Overparameterized",
        c(3),
        T::Unit,
        &[G::Plagiarized],
        R::Common,
        st(6, 6),
        st(12, 12),
    ),
    row("178", "Plagiarized: Phantom Army", c(3), T::Spell, &[G::Plagiarized], R::Epic, NO_STATS, NO_STATS),
    row("179", "Plagiarized: Rerun", c(3), T::Spell, &[G::Plagiarized], R::Epic, NO_STATS, NO_STATS),
    row("180", "Plagiarized: Rollback Point", c(3), T::Spell, &[G::Plagiarized], R::Epic, NO_STATS, NO_STATS),
    row(
        "181",
        "Plagiarized: Social Engineer",
        c(3),
        T::Unit,
        &[G::Plagiarized],
        R::Epic,
        st(4, 6),
        st(8, 12),
    ),
    row("182", "Plagiarized: Takeoff", c(3), T::Spell, &[G::Plagiarized], R::Epic, NO_STATS, NO_STATS),
    row(
        "183",
        "Plagiarized: Zero Trust",
        c(2),
        T::FieldSpell,
        &[G::Plagiarized],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "184",
        "Plagiarized: Assault Mainframe",
        c(4),
        T::Unit,
        &[G::Plagiarized],
        R::Epic,
        st(6, 10),
        st(12, 20),
    ),
    row(
        "185",
        "Plagiarized: Bastion.exe",
        c(4),
        T::Unit,
        &[G::Plagiarized],
        R::Legendary,
        st(3, 15),
        st(6, 30),
    ),
    row("186", "Plagiarized: Clone Vat", c(4), T::FieldSpell, &[G::Plagiarized], R::Epic, NO_STATS, NO_STATS),
    row(
        "187",
        "Plagiarized: Dream Within a Dream",
        c(4),
        T::Spell,
        &[G::Plagiarized],
        R::Epic,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "188",
        "Plagiarized: Eternal Return",
        c(5),
        T::Spell,
        &[G::Plagiarized],
        R::Mythic,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "189",
        "Plagiarized: Emergent Mind",
        c(2),
        T::Unit,
        &[G::Plagiarized],
        R::Legendary,
        st(3, 3),
        st(6, 6),
    ),
    row("190", "Plagiarized: Gestalt", c(4), T::Unit, &[G::Plagiarized], R::Epic, st(2, 2), st(4, 4)),
    row(
        "191",
        "Plagiarized: Everything You've Ever Played",
        c(4),
        T::Spell,
        &[G::Plagiarized],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "192",
        "Plagiarized: Loopback, Who Returns",
        c(4),
        T::Unit,
        &[G::Plagiarized],
        R::Legendary,
        st(6, 6),
        st(12, 12),
    ),
    row(
        "193",
        "Plagiarized: Matrioshka Brain",
        c(4),
        T::Unit,
        &[G::Plagiarized],
        R::Epic,
        st(10, 20),
        st(20, 40),
    ),
    row(
        "194",
        "Plagiarized: Model Collapse",
        c(4),
        T::Unit,
        &[G::Plagiarized],
        R::Mythic,
        st(7, 7),
        st(14, 14),
    ),
    row(
        "195",
        "Plagiarized: Phoenix Protocol",
        c(4),
        T::Unit,
        &[G::Plagiarized],
        R::Epic,
        st(7, 7),
        st(14, 14),
    ),
    row(
        "196",
        "Plagiarized: Singularity",
        c(4),
        T::Unit,
        &[G::Plagiarized, G::Wincon],
        R::Mythic,
        st(0, 30),
        st(0, 60),
    ),
    row("197", "Plagiarized: The Long Game", c(4), T::Unit, &[G::Plagiarized], R::Epic, st(8, 8), st(16, 16)),
];

/// R5680000: the Stinkyscape++ set (§8.15), shipped by its release (R5677000).
const STINKYSCAPE_PLUS_PLUS: &[SpecRow] = &[
    row("1", "Starpiece Assembler mk3", c(2), T::Unit, &[G::Weapon, G::Fleet], R::Rare, st(0, 2), st(0, 4)),
    row("2", "Starpiece Assembler mk4", c(3), T::Unit, &[G::Weapon, G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row(
        "3",
        "Starpiece Assembler mk5",
        c(4),
        T::Unit,
        &[G::Weapon, G::Fleet],
        R::Legendary,
        st(0, 4),
        st(0, 8),
    ),
    row("4", "Axnit Launcher", c(3), T::Unit, &[G::Weapon, G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row(
        "5",
        "Mineral Launcher",
        c(2),
        T::Unit,
        &[G::Mindustrial, G::Weapon, G::Fleet],
        R::Rare,
        st(0, 2),
        st(0, 4),
    ),
    row("6", "Spacemine Launcher", c(4), T::Unit, &[G::Weapon, G::Fleet], R::Legendary, st(0, 4), st(0, 8)),
    row("6.1", "Tiny Spacemine", c(1), T::Unit, &[G::Fleet, G::Token], R::Token, st(3, 1), st(6, 2)),
    row("7", "Moonmelon", c(3), T::Spell, &[G::Fruit], R::Common, NO_STATS, NO_STATS),
    row("8", "Catalyst Conference", c(5), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("9", "Circle Back Next Q", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("10", "Wax Rager", c(3), T::Unit, &[], R::Epic, st(5, 1), st(10, 2)),
    row("11", "Snomflake", c(1), T::Unit, &[], R::Common, st(6, 6), st(12, 12)),
    row("12", "Psy Op", emb(0, 1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("13", "Precision Miner mk4", c(3), T::Unit, &[G::Miner, G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row("14", "Precision Miner mk5", c(4), T::Unit, &[G::Miner, G::Fleet], R::Legendary, st(0, 4), st(0, 8)),
    row("15", "Strip Miner mk4", c(3), T::Unit, &[G::Miner, G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row("16", "Strip Miner mk5", c(4), T::Unit, &[G::Miner, G::Fleet], R::Legendary, st(0, 4), st(0, 8)),
    row("17", "Ice Miner mk4", c(3), T::Unit, &[G::Miner, G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row("18", "Ice Miner mk5", c(4), T::Unit, &[G::Miner, G::Fleet], R::Legendary, st(0, 4), st(0, 8)),
    row("19", "Icy Heart", c(3), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("20", "Zubron", c(3), T::Unit, &[G::Beast], R::Rare, st(2, 6), st(4, 12)),
    row("21", "Hydrax", c(5), T::Unit, &[G::Beast], R::Epic, st(2, 14), st(4, 28)),
    row("22", "Research Station", c(1), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("23", "Probe Swarm", X, T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("24", "Jelly Bean Jar", c(2), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("25", "Jelly Bean Crumb", c(1), T::Spell, &[G::JellyBean], R::Rare, NO_STATS, NO_STATS),
    row("26", "Infiltrator", c(1), T::FieldSpell, &[], R::Common, st(5, 1), st(10, 2)),
    row("27", "Padding", c(0), T::Unit, &[G::Fleet], R::Common, st(2, 2), st(4, 4)),
    row("28", "More Padding", c(1), T::Unit, &[G::Fleet], R::Common, st(3, 3), st(6, 6)),
    row("29", "Even More Padding", c(2), T::Unit, &[G::Fleet], R::Common, st(6, 6), st(12, 12)),
    row("30", "Evenner More Padding", c(3), T::Unit, &[G::Fleet], R::Common, st(9, 9), st(18, 18)),
    row("31", "Evennist More Padding", c(4), T::Unit, &[G::Fleet], R::Common, st(12, 12), st(24, 24)),
    row("32", "Reality Stabilizer", c(3), T::Unit, &[G::Fleet], R::Rare, st(5, 9), st(10, 18)),
    row("33", "Navigation Unit", c(3), T::Unit, &[G::Fleet], R::Common, st(7, 4), st(14, 8)),
    row("34", "Anchor", c(4), T::Unit, &[G::Fleet], R::Common, st(10, 10), st(20, 20)),
    row("35", "Broadside-Ready", c(4), T::Unit, &[G::Fleet], R::Common, st(8, 2), st(16, 4)),
    row("36", "Starport", c(4), T::Unit, &[G::Fleet], R::Legendary, st(1, 6), st(2, 12)),
    row("37", "Splicing Matrix", c(3), T::Unit, &[G::Fleet], R::Legendary, st(5, 4), st(10, 8)),
    row("38", "Chancemaker", c(3), T::Unit, &[G::Fleet], R::Rare, st(2, 2), st(4, 4)),
    row("39", "Coda Aeterna", c(5), T::Unit, &[G::Terminus, G::Wincon], R::Mythic, st(20, 20), st(40, 40)),
    row("40", "Mencion Stronghold", c(3), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("41", "Coercive Compute Build Out", c(2), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("42", "5 Year Plan", c(1), T::Spell, &[G::Cn, G::Quickdraw], R::Legendary, NO_STATS, NO_STATS),
    row("43", "CN C35 Fighter", c(3), T::FieldSpell, &[G::Cn], R::Epic, st(4, 1), st(8, 2)),
    row("T-water", "Water", c(0), T::Spell, &[G::Resource, G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "T-heavy-water",
        "Heavy Water",
        c(0),
        T::Spell,
        &[G::Resource, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
];

/// R5865100: the Vainglorious set (`docs/vainglorious-set.md` VG1, §8.16), held while tracker #5865 builds
/// it; #4 and #4.2 to #4.5 wait for the designer's text, their stats a stand-in until VG4 settles them.
const VAINGLORIOUS: &[SpecRow] = &[
    row("1", "Cataclysm Black", c(1), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("2", "Evil Engine", c(3), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("3", "3-Mans Truther", c(3), T::Unit, &[], R::Common, st(9, 9), st(18, 18)),
    row("4", "Mobile Losers", c(4), T::Spell, &[G::Cn], R::Legendary, NO_STATS, NO_STATS),
    row("4.1", "Top Mobile Loser", c(1), T::Unit, &[G::Cn, G::Token], R::Token, st(1, 1), st(2, 2)),
    row("4.2", "Jungle Mobile Loser", c(1), T::Unit, &[G::Cn, G::Token], R::Token, st(1, 1), st(2, 2)),
    row("4.3", "Mid Mobile Loser", c(1), T::Unit, &[G::Cn, G::Token], R::Token, st(1, 1), st(2, 2)),
    row("4.4", "Support Mobile Loser", c(1), T::Unit, &[G::Cn, G::Token], R::Token, st(1, 1), st(2, 2)),
    row("4.5", "Bot Mobile Loser", c(1), T::Unit, &[G::Cn, G::Token], R::Token, st(1, 1), st(2, 2)),
    row("5", "Oakheart", c(1), T::FieldSpell, &[G::Item, G::DefenseItem], R::Common, NO_STATS, NO_STATS),
    row("6", "Reflex Block", c(1), T::Trap, &[G::Item, G::DefenseItem], R::Common, NO_STATS, NO_STATS),
    row("7", "Metal Jacket", c(3), T::FieldSpell, &[G::Item, G::DefenseItem], R::Rare, NO_STATS, NO_STATS),
    row("8", "Aegis", c(3), T::FieldSpell, &[G::Item, G::DefenseItem], R::Epic, NO_STATS, NO_STATS),
    row("9", "Slumbering Husk", c(3), T::FieldSpell, &[G::Item, G::DefenseItem], R::Rare, NO_STATS, NO_STATS),
    row("10", "Lifespring", c(2), T::FieldSpell, &[G::Item, G::DefenseItem], R::Rare, NO_STATS, NO_STATS),
    row(
        "11",
        "Fountain of Renewal",
        c(4),
        T::FieldSpell,
        &[G::Item, G::DefenseItem],
        R::Epic,
        NO_STATS,
        NO_STATS,
    ),
    row("12", "Atlas Pauldron", c(2), T::FieldSpell, &[G::Item, G::DefenseItem], R::Rare, NO_STATS, NO_STATS),
    row("13", "Ishtar", c(3), T::Unit, &[], R::Epic, st(4, 4), st(8, 8)),
    row("13.1", "Living Blade", c(1), T::Unit, &[G::Token], R::Token, st(1, 1), st(2, 2)),
    row(
        "14",
        "Teleport Beans",
        c(2),
        T::Spell,
        &[G::Item, G::UtilityItem, G::JellyBean],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row("15", "Sprint Boots", c(0), T::FieldSpell, &[G::Item, G::UtilityItem], R::Common, NO_STATS, NO_STATS),
    row("16", "Lance", c(3), T::Unit, &[G::Human], R::Epic, st(9, 7), st(18, 14)),
    row("17", "Krul", c(2), T::Unit, &[G::Beast], R::Epic, st(1, 9), st(2, 18)),
    row("18", "Celeste", c(1), T::Unit, &[G::Human], R::Legendary, st(1, 5), st(2, 10)),
    row("18.1", "Fallen Star", c(1), T::FieldSpell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("19", "Minion's Foot", c(0), T::FieldSpell, &[G::Item, G::PowerItem], R::Common, NO_STATS, NO_STATS),
    row(
        "20",
        "Book of Eulogies",
        c(1),
        T::FieldSpell,
        &[G::Item, G::PowerItem],
        R::Common,
        NO_STATS,
        NO_STATS,
    ),
    row("21", "Blazing Salvo", c(2), T::FieldSpell, &[G::Item, G::PowerItem], R::Rare, NO_STATS, NO_STATS),
    row("22", "Sorrow Blade", c(5), T::FieldSpell, &[G::Item, G::PowerItem], R::Epic, st(7, 2), st(14, 4)),
    row("23", "Bonesaw", c(5), T::FieldSpell, &[G::Item, G::PowerItem], R::Epic, st(3, 6), st(6, 12)),
    row("24", "Breaking Point", c(3), T::FieldSpell, &[G::Item, G::PowerItem], R::Rare, NO_STATS, NO_STATS),
    row("25", "Tornado Trigger", c(5), T::FieldSpell, &[G::Item, G::PowerItem], R::Epic, NO_STATS, NO_STATS),
    row("26", "Tyrant's Monocle", c(3), T::FieldSpell, &[G::Item, G::PowerItem], R::Rare, NO_STATS, NO_STATS),
    row("27", "Lucky Strike", c(1), T::FieldSpell, &[G::Item, G::PowerItem], R::Common, NO_STATS, NO_STATS),
    row("28", "Tension Bow", c(3), T::FieldSpell, &[G::Item, G::PowerItem], R::Rare, NO_STATS, NO_STATS),
    row("29", "Serpent Mask", c(2), T::FieldSpell, &[G::Item, G::PowerItem], R::Rare, NO_STATS, NO_STATS),
    row("30", "Thieves Gloves", c(2), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("31", "VG Flare", c(1), T::Spell, &[G::Item, G::ConsumableItem], R::Common, NO_STATS, NO_STATS),
    row(
        "32",
        "Halcyon Potion",
        c(1),
        T::Spell,
        &[G::Item, G::ConsumableItem, G::Potion],
        R::Common,
        NO_STATS,
        NO_STATS,
    ),
    row("33", "Glaive", c(4), T::Unit, &[G::Felinor], R::Epic, st(5, 11), st(10, 22)),
    row("34", "Taka", c(2), T::Unit, &[], R::Rare, st(3, 2), st(6, 4)),
    row("35", "Grumpjaw", c(4), T::Unit, &[G::Beast], R::Legendary, st(3, 10), st(6, 20)),
    row("36", "Tanyay", c(2), T::Unit, &[G::Human, G::Acclaimed], R::Legendary, st(2, 2), st(4, 4)),
    row("37", "Ardan", c(3), T::Unit, &[G::Human], R::Epic, st(4, 8), st(8, 16)),
    row("38", "Miho", c(4), T::Unit, &[G::Heroic, G::Acclaimed], R::Mythic, st(6, 6), st(12, 12)),
    row("39", "Coldlight Joracle", c(2), T::Unit, &[], R::Rare, st(2, 2), st(4, 4)),
    row("40", "Alpha", c(2), T::Unit, &[G::Beast], R::Legendary, st(6, 3), st(12, 6)),
    row("41", "Flare Gun", c(3), T::FieldSpell, &[G::Item, G::UtilityItem], R::Rare, NO_STATS, NO_STATS),
    row("42", "Storm Crown", c(4), T::FieldSpell, &[G::Item, G::UtilityItem], R::Epic, NO_STATS, NO_STATS),
    row("43", "Shiversteel", c(3), T::FieldSpell, &[G::Item, G::UtilityItem], R::Rare, NO_STATS, NO_STATS),
    row("44", "Catherine", c(4), T::Unit, &[G::Heroic], R::Legendary, st(2, 12), st(4, 24)),
    row("45", "Twilight Drake", c(2), T::Unit, &[G::Beast], R::Rare, st(4, 1), st(8, 2)),
    row("46", "Midnight Drake", c(2), T::Unit, &[G::Beast], R::Rare, st(1, 4), st(2, 8)),
    row("47", "Sunrise Drake", c(2), T::Unit, &[G::Beast], R::Rare, st(4, 1), st(8, 2)),
    row("48", "Midday Drake", c(2), T::Unit, &[G::Beast], R::Rare, st(1, 4), st(2, 8)),
    row("49", "Drake Breeder", c(2), T::Unit, &[G::Human], R::Rare, st(3, 3), st(6, 6)),
    row("50", "Conjure Drakes", c(3), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("51", "GIGA Drake", c(3), T::Unit, &[G::Beast], R::Rare, st(4, 4), st(8, 8)),
    row("52", "Koshka", c(1), T::Unit, &[G::Felinor], R::Epic, st(3, 1), st(6, 2)),
    row("53", "Crystal Bit", c(1), T::FieldSpell, &[G::Item, G::CrystalItem], R::Common, NO_STATS, NO_STATS),
    row("54", "Viola", c(5), T::Unit, &[G::Human, G::Heroic], R::Legendary, st(2, 6), st(4, 12)),
    row("54.1", "Harmony Note", c(1), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("54.2", "Discord Note", c(1), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("55", "Shatterglass", c(5), T::FieldSpell, &[G::Item, G::CrystalItem], R::Epic, NO_STATS, NO_STATS),
    row(
        "56",
        "Healing Flask",
        c(2),
        T::FieldSpell,
        &[G::Item, G::ConsumableItem],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row("57", "Eclipse Prism", c(2), T::FieldSpell, &[G::Item, G::CrystalItem], R::Rare, NO_STATS, NO_STATS),
    row("58", "Heavy Prism", c(3), T::FieldSpell, &[G::Item, G::CrystalItem], R::Rare, NO_STATS, NO_STATS),
    row("59", "Frostburn", c(3), T::FieldSpell, &[G::Item, G::CrystalItem], R::Rare, NO_STATS, NO_STATS),
    row("60", "Broken Myth", c(4), T::FieldSpell, &[G::Item, G::CrystalItem], R::Epic, NO_STATS, NO_STATS),
    row("61", "Churnwalker", c(4), T::Unit, &[], R::Legendary, st(2, 12), st(4, 24)),
    row(
        "62",
        "Alternating Current",
        c(2),
        T::FieldSpell,
        &[G::Item, G::CrystalItem],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row("62.1", "Second Jolt", X, T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("63", "Kestrel", c(2), T::Unit, &[], R::Epic, st(5, 2), st(10, 4)),
    row("64", "Void Battery", c(2), T::FieldSpell, &[G::Item, G::CrystalItem], R::Rare, NO_STATS, NO_STATS),
    row("65", "Clockwork", c(4), T::FieldSpell, &[G::Item, G::CrystalItem], R::Epic, NO_STATS, NO_STATS),
    row("66", "Baron", c(1), T::Unit, &[G::Human], R::Rare, st(5, 2), st(10, 4)),
    row("67", "Vox", c(2), T::Unit, &[G::Human], R::Rare, st(2, 5), st(4, 10)),
    row("68", "Angry Alex", c(1), T::Unit, &[G::Human], R::Common, st(4, 1), st(8, 2)),
    row("69", "Yates", c(5), T::Unit, &[G::Heroic, G::Acclaimed], R::Mythic, st(7, 7), st(14, 14)),
    row("70", "Windmill", c(3), T::FieldSpell, &[], R::Common, NO_STATS, NO_STATS),
    row("71", "Mr. Wide", c(2), T::Unit, &[G::Human], R::Common, st(5, 11), st(15, 33)),
    row("72", "Ringo", emb(3, 4), T::Unit, &[G::Human], R::Epic, st(1, 8), st(2, 16)),
    row("73", "Baptiste", c(3), T::Unit, &[G::Human], R::Common, st(2, 6), st(4, 12)),
    row("74", "Unstable Potion", c(1), T::Spell, &[G::Potion], R::Common, NO_STATS, NO_STATS),
    row("75", "Stable Potion", c(1), T::Spell, &[G::Potion], R::Common, NO_STATS, NO_STATS),
    row("76", "Potion Launcher", c(3), T::Unit, &[G::Fleet], R::Epic, st(0, 3), st(0, 6)),
    row("77", "Potion of Madness", c(1), T::Spell, &[G::Potion], R::Common, NO_STATS, NO_STATS),
    row("78", "Otherworldly Potions", c(3), T::Spell, &[G::Otherworldly], R::Epic, NO_STATS, NO_STATS),
    row(
        "78.1",
        "Blastcrystal Potion",
        c(1),
        T::Spell,
        &[G::OtherOrigins, G::Potion, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "78.2",
        "Volcanic Potion",
        c(0),
        T::Spell,
        &[G::OtherOrigins, G::Potion, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "78.3",
        "Greater Healing Potion",
        c(1),
        T::Spell,
        &[G::OtherOrigins, G::Potion, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row("79", "Arch Astrologist", c(2), T::Unit, &[G::Human, G::Catalyst], R::Epic, st(3, 2), st(6, 4)),
    row(
        "79.1",
        "Arch Astrologist Prime",
        emb(2, 5),
        T::Unit,
        &[G::Human, G::Prime, G::Token],
        R::Token,
        st(5, 5),
        st(10, 10),
    ),
    row(
        "80",
        "Yile, Mechanical Anomaly",
        c(2),
        T::Unit,
        &[G::Human, G::Acclaimed, G::Catalyst],
        R::Mythic,
        st(2, 6),
        st(4, 12),
    ),
    row(
        "80.1",
        "Yile, Mechanical Anomaly Prime",
        c(2),
        T::Unit,
        &[G::Human, G::Acclaimed, G::Prime, G::Token],
        R::Token,
        st(4, 12),
        st(8, 24),
    ),
    row(
        "80.2",
        "Yile, Mechanical Anomaly Prime Prime",
        c(2),
        T::Unit,
        &[G::Human, G::Acclaimed, G::Prime, G::Token],
        R::Token,
        st(8, 24),
        st(16, 48),
    ),
    row("80.3", "Mechanic Break mk1", c(0), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("80.4", "Mechanic Break mk2", c(2), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("80.5", "Mechanic Break mk3", c(4), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("80.6", "Fusatron-3000", c(10), T::Unit, &[G::Token], R::Token, st(4, 12), st(8, 24)),
    row("81", "The Mimicked Otherworld", c(2), T::Spell, &[G::Otherworldly], R::Mythic, NO_STATS, NO_STATS),
    row(
        "81.1",
        "Mimicked Frost Lich",
        c(3),
        T::FieldSpell,
        &[G::OtherOrigins, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "81.2",
        "Mimicked Elemental",
        c(1),
        T::Unit,
        &[G::OtherOrigins, G::Token],
        R::Token,
        st(3, 6),
        st(6, 12),
    ),
    row(
        "81.3",
        "Mimicked Shadowreaper",
        c(3),
        T::FieldSpell,
        &[G::OtherOrigins, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "81.4",
        "Mimicked The Hollow",
        c(3),
        T::FieldSpell,
        &[G::OtherOrigins, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "81.5",
        "Mimicked Bloodreaver",
        c(3),
        T::FieldSpell,
        &[G::OtherOrigins, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row("82", "DC Glitch", emb(1, 4), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("83", "Make-a-Wish Felinor", c(1), T::Unit, &[G::Felinor], R::Common, st(1, 1), st(2, 2)),
    row("84", "SAW", c(3), T::Unit, &[G::Human], R::Rare, st(7, 9), st(14, 18)),
    row("85", "TmackTrogg", c(1), T::Unit, &[G::Beast], R::Common, st(2, 4), st(4, 8)),
    row("86", "TmackTroggasaur", c(2), T::Unit, &[G::Beast], R::Rare, st(4, 8), st(8, 16)),
    row("87", "Big Grab Bag", c(3), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("87.1", "Reforger", c(0), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("88", "Small Grab Bag", c(2), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("89", "Eternal Forge", c(1), T::FieldSpell, &[], R::Common, NO_STATS, NO_STATS),
    row("90", "Armed and Dangerous", c(4), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("91", "Coronation", c(2), T::Spell, &[G::Quickdraw], R::Mythic, NO_STATS, NO_STATS),
    row(
        "92",
        "Weapon Infusion",
        c(1),
        T::FieldSpell,
        &[G::Item, G::ConsumableItem],
        R::Common,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "93",
        "Crystal Infusion",
        c(1),
        T::FieldSpell,
        &[G::Item, G::ConsumableItem],
        R::Common,
        NO_STATS,
        NO_STATS,
    ),
    row("94", "Phinn", c(4), T::Unit, &[], R::Rare, st(9, 9), st(18, 18)),
    row("95", "Craft an Item", c(0), T::Spell, &[], R::Mythic, NO_STATS, NO_STATS),
    row(
        "96",
        "Hero's Journey",
        c(3),
        T::FieldSpell,
        &[G::Quickdraw, G::Quest],
        R::Mythic,
        NO_STATS,
        NO_STATS,
    ),
    row("96.1", "The Last Hero", c(4), T::Unit, &[G::Heroic, G::Token], R::Token, st(10, 10), st(20, 20)),
    row(
        "96.2",
        "Heir of the Last Light",
        c(5),
        T::Unit,
        &[G::Heroic, G::Disciple, G::Terminus, G::Token],
        R::Token,
        st(5, 5),
        st(10, 10),
    ),
    row("97", "Apex Predator Dario", c(3), T::Unit, &[G::Disciple], R::Legendary, st(4, 1), st(8, 2)),
    row("97.1", "MOUSE", c(0), T::Unit, &[G::Beast, G::Token], R::Token, st(1, 4), st(1, 4)),
    row(
        "97.2",
        "Mimicked Deathstalker",
        c(3),
        T::FieldSpell,
        &[G::OtherOrigins, G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row("98", "ICE", c(6), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("99", "Glory", c(3), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("100", "Street Magician", c(1), T::Unit, &[G::Human], R::Common, st(3, 4), st(6, 8)),
    row("101", "VG Item Shop", c(1), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("102", "Jamazon Jrime", c(5), T::Spell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("103", "Crystal Hoarder", c(1), T::Unit, &[], R::Common, st(2, 2), st(4, 4)),
    row("104", "Spell Casting Initiate", c(3), T::Unit, &[G::Human], R::Epic, st(4, 4), st(8, 8)),
    row("105", "High Rolling Initiate", c(3), T::Unit, &[G::Human], R::Epic, st(4, 4), st(8, 8)),
    row("106", "Lyra", c(3), T::Unit, &[G::Heroic], R::Legendary, st(3, 7), st(6, 14)),
    row("107", "Professor's Pet", c(2), T::Unit, &[G::Human, G::Disciple], R::Epic, st(1, 4), st(2, 8)),
    row("108", "War Treads", c(3), T::FieldSpell, &[G::Item, G::UtilityItem], R::Rare, NO_STATS, NO_STATS),
    row("109", "Super Evil GIGAcorp", c(8), T::Unit, &[], R::Legendary, st(0, 20), st(0, 20)),
    row("110", "Baron's Power Play", c(3), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("111", "Jacobi Trash Plebian", c(4), T::Unit, &[G::Human], R::Rare, st(4, 4), st(4, 4)),
    row(
        "112",
        "Level Juice",
        c(1),
        T::Spell,
        &[G::Item, G::ConsumableItem, G::JellyBean],
        R::Common,
        NO_STATS,
        NO_STATS,
    ),
    row("113", "Pound Packer", c(2), T::Unit, &[G::Human], R::Common, st(7, 7), st(14, 14)),
    row("114", "Scout Trap", c(1), T::Trap, &[G::Item, G::ConsumableItem], R::Common, NO_STATS, NO_STATS),
    row("115", "Scout Mine", c(1), T::Trap, &[G::Item, G::ConsumableItem], R::Common, NO_STATS, NO_STATS),
    row("116", "Contraption", c(3), T::FieldSpell, &[G::Item, G::UtilityItem], R::Epic, NO_STATS, NO_STATS),
    row("117", "Aftershock", c(4), T::FieldSpell, &[G::Item, G::CrystalItem], R::Epic, NO_STATS, NO_STATS),
    row(
        "118",
        "Eve of Harvest",
        c(2),
        T::FieldSpell,
        &[G::Item, G::CrystalItem],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row("119", "Soulfire", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("120", "Rivershop", c(1), T::FieldSpell, &[G::Quickdraw], R::Legendary, NO_STATS, NO_STATS),
    row("121", "Cull", c(1), T::FieldSpell, &[G::Quest], R::Rare, NO_STATS, NO_STATS),
    row("122", "Questing Adventurer", c(1), T::Unit, &[G::Quickdraw, G::Human], R::Epic, st(2, 3), st(4, 6)),
    row(
        "123",
        "Commander of the Guard",
        c(3),
        T::Unit,
        &[G::Human, G::Disciple],
        R::Epic,
        st(2, 6),
        st(4, 12),
    ),
    row("123.1", "Guard Protector", c(1), T::Unit, &[G::Token], R::Token, st(0, 3), st(0, 6)),
    row("124", "Songbird", c(3), T::Unit, &[G::Human, G::Disciple], R::Epic, st(1, 3), st(2, 6)),
    row("125", "Blackfeather", c(3), T::Unit, &[G::Human], R::Epic, st(1, 8), st(2, 16)),
    row("126", "Entrench", c(4), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("127", "Silvernail", c(4), T::Unit, &[G::Human], R::Epic, st(11, 5), st(22, 10)),
    row("128", "Ultimate Bravery", c(5), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("129", "5v5 ARAM", c(7), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("130", "3v3 ARAM", c(4), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("131", "Brazen Billy", c(2), T::Unit, &[G::Human], R::Common, st(6, 4), st(12, 8)),
    row("132", "Turret", c(3), T::Unit, &[], R::Common, st(7, 7), st(14, 14)),
    row("133", "Disenchant Button", c(1), T::Spell, &[G::Human], R::Legendary, NO_STATS, NO_STATS),
    row(
        "134",
        "Travel Boots",
        c(1),
        T::FieldSpell,
        &[G::Item, G::UtilityItem],
        R::Common,
        NO_STATS,
        NO_STATS,
    ),
    row("135", "Journey Boots", c(2), T::FieldSpell, &[G::Item, G::UtilityItem], R::Rare, NO_STATS, NO_STATS),
    row("136", "Shoe Seller", c(1), T::Unit, &[G::Human], R::Common, st(3, 2), st(6, 4)),
    row("137", "Small Shopper", c(1), T::Unit, &[G::Human], R::Common, st(2, 2), st(4, 4)),
    row("138", "Big Haul", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("139", "Consumable Subscription", c(5), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("140", "Scrappy Inventor", c(2), T::Unit, &[G::Human], R::Rare, st(4, 5), st(8, 10)),
    row("141", "Gold Treant", c(1), T::Unit, &[], R::Rare, st(5, 2), st(10, 4)),
    row("142", "Healing Treant", c(1), T::Unit, &[], R::Rare, st(5, 2), st(10, 4)),
    row("143", "Crystal Treant", c(1), T::Unit, &[], R::Rare, st(5, 2), st(10, 4)),
    row("144", "Weapon Treant", c(1), T::Unit, &[], R::Rare, st(5, 2), st(10, 4)),
    row("145", "Book of Treants", c(1), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("146", "Living Forest", c(1), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("147", "Treant Summoning", c(2), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("148", "Gold Miner", c(4), T::Unit, &[], R::Epic, st(5, 5), st(10, 10)),
    row("149", "The Kraken", c(4), T::Unit, &[G::Beast], R::Epic, st(6, 28), st(12, 56)),
    row("150", "Munion Seed", c(1), T::FieldSpell, &[], R::Common, st(1, 1), st(2, 2)),
    row("151", "Skaarf", c(2), T::Unit, &[G::Beast], R::Rare, st(6, 3), st(12, 6)),
    // R10014000: a Field Spell with Flexible, as Ruptured Ground and Fallen Star are.
    row("151.1", "Goo Puddle", c(1), T::FieldSpell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("152", "Lorelai", c(3), T::Unit, &[], R::Rare, st(2, 6), st(4, 12)),
    row("153", "Rona", c(3), T::Unit, &[G::Human], R::Rare, st(6, 3), st(12, 6)),
    row("153.1", "Ruptured Ground", c(1), T::FieldSpell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("154", "Petal", c(3), T::Unit, &[], R::Rare, st(2, 2), st(4, 4)),
    row("155", "Common Trace", X, T::Spell, &[G::Trace], R::Common, NO_STATS, NO_STATS),
    row("156", "Rare Trace", X, T::Spell, &[G::Trace], R::Rare, NO_STATS, NO_STATS),
    row("157", "Epic Trace", X, T::Spell, &[G::Trace], R::Epic, NO_STATS, NO_STATS),
    row("158", "Legendary Trace", X, T::Spell, &[G::Trace], R::Legendary, NO_STATS, NO_STATS),
    row("159", "Mythic Trace", X, T::Spell, &[G::Trace], R::Mythic, NO_STATS, NO_STATS),
    row("160", "Pair of Traces", c(1), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("161", "Ocean Tracenami", c(4), T::Unit, &[G::Human], R::Rare, st(6, 6), st(12, 12)),
    row("162", "Joule", c(4), T::Unit, &[G::Human], R::Legendary, st(6, 12), st(12, 24)),
    row("163", "Roll Lock: Top", c(4), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("164", "Roll Lock: Jungle", c(4), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("165", "Roll Lock: Mid", c(4), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("166", "Roll Lock: Support", c(4), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("167", "Roll Lock: Bot", c(4), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("168", "Roll Queue Enabled", c(9), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("169", "Meta Plays", c(4), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("170", "Gachaholics Anonymous", c(3), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("171", "Swear Roll", c(0), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("172", "Crystal Miner", c(3), T::Unit, &[], R::Rare, st(5, 7), st(10, 14)),
    row("173", "One Trick", c(2), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("174", "Two Trick", c(3), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("176", "Release a Beast", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("177", "Malene", c(5), T::Unit, &[G::Heroic], R::Legendary, st(3, 3), st(6, 6)),
    row("178", "Manor Attendant", c(2), T::Unit, &[G::Human, G::Disciple], R::Epic, st(1, 2), st(2, 4)),
    row(
        "179",
        "Miho Main",
        c(2),
        T::Unit,
        &[G::Human, G::Acclaimed, G::Disciple],
        R::Legendary,
        st(2, 2),
        st(4, 4),
    ),
    row("180", "Minion Miner", c(5), T::Unit, &[], R::Rare, st(3, 10), st(6, 20)),
    row("180.1", "Stabby Minion", c(1), T::Unit, &[G::Token], R::Token, st(3, 1), st(6, 2)),
    row("180.2", "Shooty Minion", c(1), T::Unit, &[G::Token], R::Token, st(2, 1), st(4, 2)),
    row("180.3", "Big Minion", c(2), T::Unit, &[G::Token], R::Token, st(2, 5), st(4, 10)),
    row("180.4", "Minion Captain", c(3), T::Unit, &[G::Token], R::Token, st(3, 6), st(6, 12)),
    row("181", "Minion Trickle", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("182", "Minion Wave", c(4), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("183", "Minion Cave", c(4), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("184", "Minion Tower", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("185", "Armory", c(2), T::Unit, &[], R::Epic, st(0, 3), st(0, 6)),
    row("186", "Vain Protections", c(3), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("187", "Halcyon Fold", c(25), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("188", "Ghostwing", c(2), T::Unit, &[G::Beast], R::Epic, st(5, 4), st(10, 8)),
    row("189", "Blackclaw", c(4), T::Unit, &[G::Beast], R::Epic, st(6, 20), st(12, 40)),
    row("190", "Deal with the Devil", c(1), T::Spell, &[G::Quickdraw], R::Mythic, NO_STATS, NO_STATS),
    row("191", "Vain Crystal", c(5), T::Unit, &[G::Losecon], R::Legendary, st(3, 8), st(6, 16)),
    row("191.1", "Rupture Cascade", c(2), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("191.2", "Halcyon Missiles", c(2), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "192",
        "Call to Chaos (Vain Edition)",
        c(5),
        T::Spell,
        &[G::CallToChaos],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row("192.1", "Vain Golem", c(5), T::Unit, &[G::Golem, G::Token], R::Token, st(8, 8), st(16, 16)),
    row("192.2", "Glory Golem", c(5), T::Unit, &[G::Golem, G::Token], R::Token, st(8, 8), st(16, 16)),
    row(
        "193",
        "Call to Chaos (Glorious Edition)",
        c(5),
        T::Spell,
        &[G::CallToChaos],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row("194", "Diamond Hands", c(2), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("195", "Black Hands", c(1), T::FieldTrap, &[], R::Rare, NO_STATS, NO_STATS),
    row("196", "Certified Throwcon", c(5), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("197", "Tempo Discard", c(2), T::FieldSpell, &[], R::Rare, NO_STATS, NO_STATS),
    row("198", "Stinky Coder", c(2), T::Unit, &[G::Human], R::Common, st(4, 3), st(8, 6)),
    row("199", "A Dance with Fate", c(1), T::FieldSpell, &[G::Quest], R::Epic, NO_STATS, NO_STATS),
    row("200", "In Pursuit of Arcane Dust", c(1), T::FieldSpell, &[G::Quest], R::Epic, NO_STATS, NO_STATS),
    row("201", "Learning to Spell", c(3), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("202", "Paper Weights", c(3), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("203", "Snom Bunny Water", c(3), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("204", "Fireball", c(2), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("205", "Pyro Blast", c(3), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("206", "Crackle", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("207", "Lightning Bolt", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("208", "Rolling Fireball", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("209", "Skill Based Match Making", c(1), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("210", "Unit Mastery", c(3), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("211", "Unbalanced 5-Stack", c(1), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("212", "Boosting Session", c(1), T::FieldSpell, &[], R::Legendary, NO_STATS, NO_STATS),
    row("213", "Ranked Lobby", c(5), T::FieldSpell, &[], R::Mythic, NO_STATS, NO_STATS),
    row(
        "214",
        "Capacitor Plate",
        c(2),
        T::FieldSpell,
        &[G::Item, G::DefenseItem],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row(
        "215",
        "Frozen Through Time",
        c(0),
        T::FieldSpell,
        &[G::Quickdraw, G::Quest],
        R::Legendary,
        NO_STATS,
        NO_STATS,
    ),
    row("215.1", "The First Winter", c(0), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("215.2", "The Second Winter", c(2), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("215.3", "The Third Winter", c(4), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("215.4", "Coldsnap", c(2), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("215.5", "Permafrost", c(10), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("215.6", "Hrimthurr", c(2), T::Unit, &[G::Token], R::Token, st(8, 8), st(16, 16)),
    row("215.7", "Fimbulwinter", c(2), T::FieldSpell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "216",
        "Superscout 2000",
        c(3),
        T::FieldSpell,
        &[G::Item, G::UtilityItem],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row("217", "KY's Archive", c(1), T::Spell, &[G::Ky], R::Rare, NO_STATS, NO_STATS),
    row("218", "Weighted Trace", c(2), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("219", "Sovereigns Rise", c(25), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("220", "The Forgotten", c(3), T::Unit, &[], R::Epic, st(7, 5), st(14, 10)),
    row("T-cheap-covenant", "Cheap Covenant", c(0), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row(
        "T-professional-covenant",
        "Professional Covenant",
        c(0),
        T::Spell,
        &[G::Token],
        R::Token,
        NO_STATS,
        NO_STATS,
    ),
    row("T-elite-covenant", "Elite Covenant", c(0), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-supreme-covenant", "Supreme Covenant", c(0), T::Spell, &[G::Token], R::Token, NO_STATS, NO_STATS),
];

/// §8.17.
const PUZZLE_BOX: &[SpecRow] = &[
    row("1", "Practice Golem", c(1), T::Unit, &[G::Ai], R::Common, st(0, 8), st(0, 16)),
    row("2", "Glass Pawn", c(0), T::Unit, &[G::Ai], R::Common, st(1, 1), st(2, 2)),
    row("3", "Mirror Shard", c(2), T::Spell, &[G::Ai], R::Epic, NO_STATS, NO_STATS),
    row("4", "Mana Key", c(0), T::Spell, &[G::Ai], R::Rare, NO_STATS, NO_STATS),
    row("5", "Lever", c(1), T::Unit, &[G::Ai], R::Common, st(1, 1), st(2, 2)),
    row("6", "Domino", c(1), T::Unit, &[G::Ai], R::Rare, st(1, 2), st(2, 4)),
    row("7", "Tripwire Tile", c(2), T::Trap, &[G::Ai], R::Rare, NO_STATS, NO_STATS),
    row("8", "Counterweight", c(1), T::Unit, &[G::Ai], R::Rare, st(1, 3), st(2, 6)),
    row("9", "Fuse Box", c(1), T::Unit, &[G::Ai], R::Rare, st(1, 4), st(2, 8)),
    row("10", "Sigil Stone", c(1), T::Spell, &[G::Ai], R::Common, NO_STATS, NO_STATS),
    row("11", "Double Take", c(1), T::Spell, &[G::Ai], R::Epic, NO_STATS, NO_STATS),
    row("12", "Rotator", c(2), T::Unit, &[G::Ai], R::Epic, st(2, 2), st(4, 4)),
    row("13", "Healing Fountain", c(1), T::FieldSpell, &[G::Ai], R::Common, NO_STATS, NO_STATS),
    row("14", "Bulwark Totem", c(1), T::Unit, &[G::Ai], R::Common, st(0, 3), st(0, 6)),
    row("15", "Copycat Construct", c(2), T::Unit, &[G::Ai], R::Rare, st(1, 1), st(2, 2)),
    row("16", "The Puzzle Box", c(4), T::Unit, &[G::Ai], R::Mythic, st(0, 6), st(0, 6)),
    row("17", "Powder Keg", c(1), T::Unit, &[G::Ai], R::Rare, st(2, 1), st(4, 2)),
    row("18", "Pressure Vessel", c(2), T::Unit, &[G::Ai], R::Rare, st(1, 3), st(2, 6)),
    row("19", "Blood Idol", c(1), T::Unit, &[G::Ai], R::Common, st(3, 2), st(6, 4)),
    row("20", "Short Fuse", c(1), T::Spell, &[G::Ai], R::Epic, NO_STATS, NO_STATS),
    row("21", "Fault Line", c(2), T::FieldSpell, &[G::Ai], R::Rare, NO_STATS, NO_STATS),
    row("22", "Guillotine", c(1), T::FieldSpell, &[G::Ai], R::Epic, NO_STATS, NO_STATS),
    row("23", "Death Toll", c(1), T::FieldSpell, &[G::Ai], R::Rare, NO_STATS, NO_STATS),
    row("24", "Live Wire", c(1), T::Unit, &[G::Ai], R::Rare, st(2, 1), st(4, 2)),
    row("25", "Trapdoor", c(1), T::Unit, &[G::Ai], R::Rare, st(1, 2), st(2, 4)),
    row("26", "War Drum", c(1), T::Unit, &[G::Ai], R::Epic, st(1, 3), st(2, 6)),
    row("27", "Weighted Coin", c(1), T::FieldSpell, &[G::Ai], R::Rare, NO_STATS, NO_STATS),
    row("28", "Double or Nothing", c(1), T::Spell, &[G::Ai], R::Epic, NO_STATS, NO_STATS),
    row("29", "Updraft", c(1), T::Spell, &[G::Ai], R::Common, NO_STATS, NO_STATS),
    row("30", "The Floor Is Lava", c(2), T::FieldSpell, &[G::Ai], R::Rare, NO_STATS, NO_STATS),
    row("31", "Seesaw", c(2), T::FieldSpell, &[G::Ai], R::Epic, NO_STATS, NO_STATS),
    row("32", "Conveyor Belt", c(1), T::FieldSpell, &[G::Ai], R::Rare, NO_STATS, NO_STATS),
    row("33", "Deadbolt", c(1), T::FieldSpell, &[G::Ai], R::Rare, NO_STATS, NO_STATS),
    row("34", "Foreclosure", c(2), T::Spell, &[G::Ai], R::Epic, NO_STATS, NO_STATS),
    row("35", "Wrecking Ball", c(3), T::Unit, &[G::Ai], R::Epic, st(4, 6), st(8, 12)),
    row("36", "Growing Pains", c(1), T::Spell, &[G::Ai], R::Epic, NO_STATS, NO_STATS),
    row("37", "Flipside", c(3), T::Spell, &[G::Ai, G::Terminus], R::Epic, NO_STATS, NO_STATS),
    row("38", "Curtain Call", c(4), T::Spell, &[G::Ai, G::Terminus], R::Epic, NO_STATS, NO_STATS),
];

/// §8.20.
const JLORE_JLARDS: &[SpecRow] = &[
    row("1", "Copper", c(0), T::Spell, &[G::Currency], R::Common, NO_STATS, NO_STATS),
    row("2", "Silver", c(1), T::Spell, &[G::Currency], R::Common, NO_STATS, NO_STATS),
    row("3", "Gold", c(2), T::Spell, &[G::Currency], R::Rare, NO_STATS, NO_STATS),
    row("4", "Diamonds", c(4), T::Spell, &[G::Currency], R::Epic, NO_STATS, NO_STATS),
    row("5", "Tix", c(1), T::Spell, &[G::Valor], R::Common, NO_STATS, NO_STATS),
    row("6", "Robux", c(2), T::Spell, &[G::Valor], R::Rare, NO_STATS, NO_STATS),
    row("7", "Jlore", c(3), T::Spell, &[G::Valor], R::Epic, NO_STATS, NO_STATS),
    row("8", "Novice Acolyte", c(2), T::Unit, &[G::Human], R::Common, st(1, 1), st(2, 2)),
    row("9", "Perish Priest", c(3), T::Unit, &[G::Human], R::Common, st(2, 2), st(4, 4)),
    row("10", "Prophet Injection", c(3), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("11", "Mythmaker", c(4), T::Unit, &[], R::Rare, st(2, 2), st(4, 4)),
    row("12", "Pomegranate", c(4), T::Spell, &[G::Fruit], R::Rare, NO_STATS, NO_STATS),
    row("13", "Cursed Pig", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("14", "Market", c(3), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("15", "Big Spenda", c(5), T::Unit, &[G::Human], R::Epic, st(3, 3), st(6, 6)),
    row("16", "Careful Investment", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("17", "ISDA Agreement", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("18", "Express Shipping", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("19", "Miracle Prep", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("20", "Blackout", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("21", "Simple Refining", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("22", "Advanced Refining", c(4), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("23", "Daylight Salesman", c(4), T::Unit, &[G::Human], R::Common, st(3, 2), st(6, 4)),
    row("24", "Moonlight Salesman", c(4), T::Unit, &[G::Human], R::Common, st(2, 3), st(4, 6)),
    row("25", "Day Trader", c(3), T::Unit, &[G::Human], R::Rare, st(2, 3), st(4, 6)),
    row("26", "Goldoron", c(4), T::Unit, &[], R::Epic, st(3, 3), st(6, 6)),
    row("27", "Virtual Bank Robbery", c(2), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("28", "Baby Witch", c(4), T::Unit, &[G::Human], R::Rare, st(3, 3), st(6, 6)),
    row("29", "Mother Witch", c(7), T::Unit, &[G::Human], R::Epic, st(5, 5), st(10, 10)),
    row("30", "Cult Recruiter", c(2), T::Unit, &[G::Human], R::Rare, st(2, 2), st(4, 4)),
    row("31", "Cult Leader", c(5), T::Unit, &[G::Human], R::Legendary, st(4, 4), st(8, 8)),
    row("32", "Kwzki Cultist", c(2), T::Unit, &[G::Human], R::Epic, st(2, 2), st(4, 4)),
    row("33", "Harbinger", c(2), T::Unit, &[], R::Common, st(2, 2), st(4, 4)),
    row("34", "Tilted Towers", c(3), T::Unit, &[], R::Rare, st(0, 5), st(0, 10)),
    row("35", "Midnight Raid", c(3), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("36", "Ambush Bid", c(2), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("37", "Clipped Wings", c(2), T::Trap, &[], R::Rare, NO_STATS, NO_STATS),
    row("38", "Temple Marketplace", c(5), T::FieldSpell, &[], R::Common, NO_STATS, NO_STATS),
    row("39", "Prophesized Jlore", c(5), T::Spell, &[G::Valor], R::Mythic, NO_STATS, NO_STATS),
    row("40", "The Unconcerned Lion", c(3), T::Unit, &[G::Felinor], R::Rare, st(4, 5), st(8, 10)),
];

/// §8.18.
const BATTLEGROUNDS: &[SpecRow] = &[
    row("1", "Plagiarized: Crash Test Dummy", c(1), T::Unit, &[G::Plagiarized], R::Rare, st(1, 3), st(2, 6)),
    row("2", "Ravager", c(4), T::Unit, &[G::Human], R::Common, st(4, 5), st(8, 10)),
    row("3", "Human Harbinger", c(3), T::Unit, &[G::Human, G::Catalyst], R::Legendary, st(5, 6), st(10, 12)),
    row("4", "Rush Token Boss", c(4), T::Unit, &[G::Human], R::Rare, st(4, 7), st(8, 14)),
    row("5", "Neighborhood Watch", c(4), T::Unit, &[G::Human], R::Rare, st(3, 5), st(6, 10)),
    row("6", "Felinor Forager", c(1), T::Unit, &[G::Felinor], R::Common, st(2, 1), st(4, 2)),
    row("7", "Recurring Felinor", c(2), T::Unit, &[G::Felinor], R::Rare, st(3, 2), st(6, 4)),
    row(
        "8",
        "Felinor Flagbearer",
        c(2),
        T::Unit,
        &[G::Felinor, G::Catalyst],
        R::Legendary,
        st(3, 3),
        st(6, 6),
    ),
    row("9", "Guerilla Felinor", c(3), T::Unit, &[G::Felinor], R::Epic, st(4, 5), st(8, 10)),
    row("10", "GIGA Felinor", c(4), T::Unit, &[G::Felinor], R::Common, st(5, 9), st(10, 18)),
    row("11", "Paltry Felinor", c(1), T::Unit, &[G::Felinor], R::Rare, st(2, 2), st(4, 4)),
    row("12", "Felinor Reanimator", c(2), T::Unit, &[G::Felinor], R::Epic, st(3, 5), st(6, 10)),
    row("13", "Felinor Commander", c(4), T::Unit, &[G::Felinor], R::Legendary, st(7, 7), st(14, 14)),
    row("14", "Nine-Lives Accountant", c(5), T::Unit, &[G::Felinor], R::Epic, st(4, 5), st(8, 10)),
    row("15", "Plagiarized: Spark Plug", c(0), T::Unit, &[G::Plagiarized], R::Common, st(2, 3), st(4, 6)),
    row("16", "Plagiarized: Copycat Drone", c(2), T::Unit, &[G::Plagiarized], R::Common, st(4, 4), st(8, 8)),
    row(
        "17",
        "Plagiarized: Model Collapse",
        c(4),
        T::Unit,
        &[G::Plagiarized],
        R::Mythic,
        st(8, 8),
        st(16, 16),
    ),
    row("18", "I'M WILL BE YOUR DOOM", c(1), T::Unit, &[], R::Common, st(4, 7), st(8, 14)),
    row("19", "Midrange Menace", c(3), T::Unit, &[], R::Common, st(4, 5), st(8, 10)),
    row("20", "Gatling Pea", c(2), T::Unit, &[], R::Epic, st(2, 4), st(4, 8)),
    row("21", "4-mana 7/7", c(4), T::Unit, &[], R::Common, st(7, 7), st(14, 14)),
    row("22", "Keymaster Keenus", c(4), T::Unit, &[], R::Legendary, st(2, 2), st(4, 4)),
    row("23", "Armory", c(2), T::Unit, &[], R::Epic, st(0, 7), st(0, 14)),
    row("24", "Z'Zoth", c(4), T::Unit, &[], R::Legendary, st(6, 8), st(12, 16)),
    row("25", "Plagiarized: Group Project", c(4), T::Unit, &[G::Plagiarized], R::Rare, st(3, 4), st(6, 8)),
    row("26", "Plagiarized: Version History", c(4), T::Unit, &[G::Plagiarized], R::Epic, st(3, 4), st(6, 8)),
    row("27", "Coupon Clipper", c(3), T::Unit, &[], R::Common, st(2, 3), st(4, 6)),
    row("28", "Exchange Student", c(5), T::Unit, &[], R::Epic, st(4, 4), st(8, 8)),
    row("29", "Ultra Capacitor", c(1), T::Unit, &[G::Fleet], R::Common, st(2, 3), st(4, 6)),
    row("30", "RR-5000", c(2), T::Unit, &[G::Fleet], R::Rare, st(2, 4), st(4, 8)),
    row(
        "31",
        "Starfleet Commander",
        c(4),
        T::Unit,
        &[G::Human, G::Fleet],
        R::Legendary,
        st(5, 6),
        st(10, 12),
    ),
    row("32", "A Wee Whelp", c(1), T::Unit, &[G::Beast], R::Common, st(2, 1), st(4, 2)),
    row("33", "Corpse Eater", c(4), T::Unit, &[G::Beast], R::Epic, st(2, 3), st(4, 6)),
    row("34", "Vicious Fledgeling", c(1), T::Unit, &[G::Beast], R::Rare, st(3, 3), st(6, 6)),
    row("35", "Twin Tyrant", c(3), T::Unit, &[G::Beast], R::Common, st(5, 9), st(10, 18)),
    row("36", "Mulch Muncher", c(6), T::Unit, &[G::Beast], R::Rare, st(4, 4), st(8, 8)),
    row("37", "High Evolutionary", c(3), T::Unit, &[G::Beast], R::Legendary, st(7, 7), st(14, 14)),
    row("38", "Blackclaw", c(4), T::Unit, &[G::Beast], R::Epic, st(6, 16), st(12, 32)),
    row("39", "Litter Runt", c(2), T::Unit, &[G::Beast], R::Common, st(1, 2), st(2, 4)),
    row("39.1", "Runt", c(1), T::Unit, &[G::Beast, G::Token], R::Token, st(1, 1), st(2, 2)),
    row("40", "Alpha's Understudy", c(3), T::Unit, &[G::Beast], R::Rare, st(2, 3), st(4, 6)),
    row("41", "Apex Committee", c(5), T::Unit, &[G::Beast], R::Epic, st(5, 6), st(10, 12)),
    row("42", "Salvage Tug", c(3), T::Unit, &[G::Fleet], R::Rare, st(2, 3), st(4, 6)),
    row("43", "Keel Layer", c(5), T::Unit, &[G::Fleet], R::Epic, st(4, 6), st(8, 12)),
    row("44", "Explosive Trap", c(1), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("45", "Prepare For Liftoff", c(1), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("46", "Plagiarized: Overflow Error", c(1), T::Trap, &[G::Plagiarized], R::Rare, NO_STATS, NO_STATS),
    row("47", "Groom Shroom", c(3), T::Trap, &[G::Felinor], R::Epic, NO_STATS, NO_STATS),
    row("48", "Sheepish", c(1), T::Trap, &[], R::Epic, NO_STATS, NO_STATS),
    row("49", "Final Gambit", c(2), T::Trap, &[], R::Epic, NO_STATS, NO_STATS),
    row("50", "Aerelret", c(4), T::Trap, &[], R::Epic, NO_STATS, NO_STATS),
    row("51", "Shadowstep", c(1), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("52", "Unlicensed Experimentation", c(3), T::Trap, &[], R::Legendary, NO_STATS, NO_STATS),
    row("53", "Doom Shroom", c(4), T::Trap, &[], R::Epic, NO_STATS, NO_STATS),
    row("54", "My Pawn", c(1), T::Trap, &[], R::Mythic, NO_STATS, NO_STATS),
    row("55", "Tesla", c(2), T::FieldTrap, &[], R::Epic, NO_STATS, NO_STATS),
    row(
        "56",
        "Plagiarized: Compute Cluster",
        c(1),
        T::FieldSpell,
        &[G::Plagiarized],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row("57", "Corpse Recycler", c(3), T::FieldSpell, &[], R::Epic, NO_STATS, NO_STATS),
    row("58", "Siphon Squad", c(3), T::FieldTrap, &[], R::Rare, NO_STATS, NO_STATS),
    row("59", "Freeze Ray", c(0), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("60", "Hit Job", c(3), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("61", "Surprise Audit", c(4), T::Trap, &[], R::Rare, NO_STATS, NO_STATS),
    row("62", "Insurance Fraud", c(3), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("63", "Motion Sensor", c(2), T::FieldTrap, &[], R::Rare, NO_STATS, NO_STATS),
    row("64", "Frequent Buyer Card", c(2), T::FieldSpell, &[], R::Common, NO_STATS, NO_STATS),
    row("65", "Rain Check", c(1), T::Spell, &[], R::Common, NO_STATS, NO_STATS),
    row("66", "Intern Stimmy", c(1), T::FieldTrap, &[], R::Rare, NO_STATS, NO_STATS),
    row("67", "Masochism Unmasked", c(1), T::FieldTrap, &[], R::Rare, NO_STATS, NO_STATS),
    row("68", "Plagiarized: Core Dump", c(1), T::FieldTrap, &[G::Plagiarized], R::Epic, NO_STATS, NO_STATS),
    row("69", "Pocket Peptides", c(1), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("70", "Medina Outfitter", c(1), T::Unit, &[G::Human], R::Common, st(2, 3), st(4, 6)),
    row("71", "Life Mage", c(1), T::Unit, &[G::Human], R::Common, st(2, 4), st(4, 8)),
    row("72", "Tutorial Master", c(5), T::Unit, &[G::Human], R::Legendary, st(3, 7), st(6, 14)),
    row("73", "Commander of the Guard", c(3), T::Unit, &[G::Human], R::Epic, st(5, 8), st(10, 16)),
    row("74", "Old-Timer Catboy", c(2), T::Unit, &[G::Felinor], R::Common, st(3, 2), st(6, 4)),
    row("75", "Make-a-Wish Felinor", c(1), T::Unit, &[G::Felinor], R::Common, st(2, 3), st(4, 6)),
    row("76", "Big Felinor", c(4), T::Unit, &[G::Felinor], R::Rare, st(4, 12), st(8, 24)),
    row("77", "Plagiarized: Ouroboros Engine", c(2), T::Unit, &[G::Plagiarized], R::Epic, st(3, 4), st(6, 8)),
    row(
        "78",
        "Jlockeed's Spacerace Propaganda",
        c(3),
        T::FieldSpell,
        &[G::Jlockeed],
        R::Rare,
        NO_STATS,
        NO_STATS,
    ),
    row("79", "Anchor", c(4), T::Unit, &[G::Fleet], R::Common, st(3, 8), st(6, 16)),
    row("80", "Prem Panther", c(3), T::Unit, &[G::Beast], R::Rare, st(3, 5), st(6, 10)),
    row("81", "Lane Eater", c(3), T::Unit, &[G::Beast], R::Common, st(3, 4), st(6, 8)),
    row("82", "Grumpjaw", c(4), T::Unit, &[G::Beast], R::Legendary, st(3, 6), st(6, 12)),
    row("83", "The Kraken", c(4), T::Unit, &[G::Beast], R::Epic, st(8, 14), st(16, 28)),
    row("90", "Anime Armor", c(2), T::Unit, &[], R::Rare, st(2, 3), st(4, 6)),
    row("91", "Sacked", c(1), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("91.1", "Sack", c(1), T::Unit, &[G::Token], R::Token, st(0, 4), st(0, 8)),
    row("92", "Bad Luck Felinor", c(2), T::Unit, &[G::Felinor], R::Common, st(3, 3), st(6, 6)),
    row("93", "Hired Shrimp", c(2), T::Unit, &[G::Beast], R::Common, st(2, 6), st(4, 12)),
    row("94", "Paul Allen's Ghost", c(4), T::Unit, &[], R::Rare, st(5, 6), st(10, 12)),
    row("95", "Wormhole", c(2), T::Trap, &[], R::Rare, NO_STATS, NO_STATS),
    row("96", "Soul Mirror", c(4), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("97", "Plagiarized: Social Engineer", c(3), T::Unit, &[G::Plagiarized], R::Epic, st(4, 6), st(8, 12)),
    row("98", "Normalization Module", c(3), T::Unit, &[G::Fleet], R::Rare, st(3, 5), st(6, 10)),
];

/// §8.19, `JackiOh_VaingloriousPlus_Cards.md` (R9663000).
#[rustfmt::skip]
const VAINGLORIOUS_PLUS: &[SpecRow] = &[
    row("1", "Ozo", c(5), T::Unit, &[], R::Legendary, st(2, 12), st(4, 24)),
    row("2", "Bo Knows Vainglorious", c(3), T::Unit, &[G::Human, G::Acclaimed], R::Mythic, st(7, 7), st(14, 14)),
    row("3", "Skye", c(2), T::Unit, &[G::Human], R::Rare, st(7, 2), st(14, 4)),
    row("4", "Roll Lock: River", c(4), T::Spell, &[], R::Rare, NO_STATS, NO_STATS),
    row("4.1", "River Loser", c(2), T::Unit, &[G::Token], R::Token, st(3, 3), st(6, 6)),
    row("4.2", "River Mobile Loser", c(1), T::Unit, &[G::Cn, G::Token], R::Token, st(1, 1), st(2, 2)),
    row("5", "Mr. Vamos", c(4), T::Unit, &[G::Human], R::Legendary, st(7, 4), st(14, 8)),
    row("6", "Vamos Machine", c(2), T::Trap, &[], R::Epic, NO_STATS, NO_STATS),
    row("7", "Clove", c(3), T::Unit, &[G::Human], R::Epic, st(6, 7), st(12, 14)),
    row("8", "Brim Stoner", c(5), T::Unit, &[G::Human], R::Epic, st(5, 12), st(10, 24)),
    row("9", "DC Kitten", c(0), T::Unit, &[G::Felinor], R::Common, st(0, 2), st(0, 4)),
    row("10", "Fufuka", emb(2, 4), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("11", "Jafka", c(5), T::Unit, &[G::Human, G::Heroic], R::Legendary, st(2, 8), st(4, 16)),
    row("12", "Midnight Tumulation", c(2), T::Unit, &[G::Human, G::Disciple], R::Epic, st(2, 1), st(4, 2)),
    row("13", "Soul Mirror", c(4), T::Spell, &[], R::Epic, NO_STATS, NO_STATS),
    row("14", "J-lease V-Vain EX-plorer", c(2), T::Unit, &[G::Human], R::Legendary, st(5, 5), st(10, 10)),
    row("15", "Jel Japo", c(1), T::Unit, &[G::Human], R::Rare, st(2, 5), st(4, 10)),
    row("16", "Wastes Titan", c(2), T::Unit, &[], R::Legendary, st(6, 6), st(12, 12)),
    row("17", "Itembin Oomen", c(1), T::Unit, &[G::Human], R::Common, st(1, 2), st(2, 4)),
    row("18", "Jufufu", c(3), T::Unit, &[G::Felinor], R::Common, st(4, 3), st(8, 6)),
    row("19", "F2Per", c(1), T::Unit, &[G::Human], R::Common, st(1, 1), st(2, 2)),
    row("20", "Counter Spell+", c(3), T::Trap, &[], R::Common, NO_STATS, NO_STATS),
    row("21", "Go Big or Go Home", c(0), T::Spell, &[], R::Mythic, NO_STATS, NO_STATS),
    row("22", "The Otherworld's Champions", c(4), T::Spell, &[G::Otherworldly], R::Legendary, NO_STATS, NO_STATS),
    row("22.1", "Worldspine Wurm", c(6), T::Unit, &[G::OtherOrigins, G::Beast, G::Token], R::Token, st(15, 15), st(30, 30)),
    row("22.2", "Green Wurm", c(3), T::Unit, &[G::Beast, G::Token], R::Token, st(5, 5), st(10, 10)),
    row("22.3", "Vigor", c(6), T::Unit, &[G::OtherOrigins, G::Token], R::Token, st(6, 6), st(12, 12)),
    row("22.4", "It That Betrays", c(8), T::Unit, &[G::OtherOrigins, G::Token], R::Token, st(11, 11), st(22, 22)),
    row("T-smoke", "Smoke", c(1), T::FieldSpell, &[G::Token], R::Token, NO_STATS, NO_STATS),
    row("T-false-vacuum", "False Vacuum", c(5), T::Spell, &[G::Terminus, G::Token], R::Token, NO_STATS, NO_STATS),
];

const FIXTURES: &[(SetName, &[SpecRow])] = &[
    (SetName::Core, CORE),
    (SetName::Classic, CLASSIC),
    (SetName::ClassicPlus, CLASSIC_PLUS),
    (SetName::Meditative, MEDITATIVE),
    (SetName::MeditativePlus, MEDITATIVE_PLUS),
    (SetName::Stinkyscape, STINKYSCAPE),
    (SetName::TrainingGrounds, TRAINING_GROUNDS),
    (SetName::StinkyscapePlus, STINKYSCAPE_PLUS),
    (SetName::InfiniteAssault, INFINITE_ASSAULT),
    (SetName::FelinorsVsHumans, FELINORS_VS_HUMANS),
    (SetName::StinkyscapePlusPlus, STINKYSCAPE_PLUS_PLUS),
    (SetName::Vainglorious, VAINGLORIOUS),
    (SetName::PuzzleBox, PUZZLE_BOX),
    (SetName::Battlegrounds, BATTLEGROUNDS),
    (SetName::VaingloriousPlus, VAINGLORIOUS_PLUS),
    (SetName::JloreJlards, JLORE_JLARDS),
];

/// The only tags an entry may carry: BUILD M4-T1's and B2.4's plus those added since (R1837000, R1857000,
/// R3535002, R4577001, R5235002, R5382000, R5680001, R5865100, R7758000).
const ALLOWED_TAGS: &[&str] = &[
    "Human",
    "Felinor",
    "KY",
    "CN",
    "Fruit",
    "Call to Chaos",
    "Quickdraw",
    "Jlockeed",
    "Book",
    "Pancake",
    "AI",
    "Plague",
    "Catalyst",
    "Prime",
    "Acclaimed",
    "Wincon",
    "Potion",
    "Terminus",
    "Quest",
    "Otherworldly",
    "Other-Origins",
    "Jelly Bean",
    "Drone Core",
    "Weapon",
    "Swarm",
    "Legacy",
    "Resource",
    "Starship",
    "Mindustrial",
    "Mineral",
    "Hallucination",
    "Overclock",
    "Batch",
    "Recursion",
    "Jailbreak",
    "Firewall",
    "Scraper",
    "Singularity",
    "Commander",
    "Plagiarized",
    "Roblox-Tool",
    "Golem",
    "Losecon",
    "Miner",
    "Item",
    "Defense-Item",
    "Power-Item",
    "Crystal-Item",
    "Utility-Item",
    "Consumable-Item",
    "Heroic",
    "Disciple",
    "Trace",
    "Beast",
    "Fleet",
    "Currency",
    "Valor",
    "Token",
];

fn census_of(set: &str) -> &'static SetCensus {
    CENSUS.iter().find(|census| census.set == set).unwrap_or_else(|| panic!("the census has no {set}"))
}

fn census_tokens(census: &SetCensus) -> Vec<&'static str> {
    census.card_defined_tokens.iter().chain(census.shared_tokens).copied().collect()
}

/// R1420: whether a set ships. An unshipped set may hold fewer entries than its fixture and counts, never
/// more, and counts toward no total.
fn ships(set: &str) -> bool {
    SetName::ALL.iter().find(|known| known.as_str() == set).is_some_and(|known| set_ships(*known))
}

fn total_cards() -> usize {
    CENSUS.iter().filter(|census| ships(census.set)).map(SetCensus::card_count).sum()
}

fn total_tokens() -> usize {
    CENSUS.iter().filter(|census| ships(census.set)).map(SetCensus::token_count).sum()
}

fn shipped_entries() -> Vec<&'static CardDef> {
    entries().into_iter().filter(|entry| set_ships(entry.set)).collect()
}

fn set_size(set: &str) -> usize {
    CENSUS
        .iter()
        .find(|census| census.set == set)
        .map_or(0, |census| census.card_count() + census.token_count())
}

fn entries() -> Vec<&'static CardDef> {
    CATALOG.values().collect()
}

fn key_of(set: &str, index: &str) -> String {
    format!("{set} #{index}")
}

/// An index is unique only within its set (B2.2), so entries are found by `set` and `index`.
fn by_key() -> IndexMap<String, &'static CardDef> {
    let mut by_key: IndexMap<String, &'static CardDef> = IndexMap::new();
    for entry in entries() {
        let key = key_of(entry.set.as_str(), &entry.index);
        if by_key.contains_key(&key) {
            panic!("catalog has two entries with {key}");
        }
        by_key.insert(key, entry);
    }
    by_key
}

fn entry_for(by_key: &IndexMap<String, &'static CardDef>, set: SetName, index: &str) -> &'static CardDef {
    match by_key.get(&key_of(set.as_str(), index)) {
        Some(entry) => entry,
        None => panic!("{} is in the fixture but missing from catalog.json", key_of(set.as_str(), index)),
    }
}

fn stat_of(face: &CardFace, field: &str) -> Option<i32> {
    match field {
        "attack" => face.attack,
        _ => face.health,
    }
}

fn show(value: &Value) -> String {
    match value.as_str() {
        Some(text) => text.to_string(),
        None => value.to_string(),
    }
}

fn label(entry: &CardDef, field: &str, expected: &Value, actual: &Value) -> String {
    format!("{} (#{}) {field}: expected {}, got {}", entry.id, entry.index, show(expected), show(actual))
}

fn json<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("catalog values serialize")
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

fn row_problems(set: SetName, row: &SpecRow, by_key: &IndexMap<String, &'static CardDef>) -> Vec<String> {
    let entry = entry_for(by_key, set, row.index);
    let mut problems: Vec<String> = Vec::new();

    if entry.name != row.name {
        problems.push(label(entry, "name", &json(row.name), &json(&entry.name)));
    }
    if entry.cost != row.cost {
        problems.push(label(entry, "cost", &json(row.cost), &json(entry.cost)));
    }
    if entry.type_ != row.type_ {
        problems.push(label(entry, "type", &json(row.type_), &json(entry.type_)));
    }
    if entry.rarity != row.rarity {
        problems.push(label(entry, "rarity", &json(row.rarity), &json(entry.rarity)));
    }

    let mut expected_tags: Vec<&str> = row.tags.iter().map(|tag| tag.as_str()).collect();
    expected_tags.sort();
    let mut actual_tags: Vec<&str> = entry.tags.iter().map(|tag| tag.as_str()).collect();
    actual_tags.sort();
    if expected_tags != actual_tags {
        problems.push(label(entry, "tags (as a set)", &json(&expected_tags), &json(&actual_tags)));
    }

    let stats: [(&str, &CardFace, StatPair); 2] =
        [("base", &entry.base, row.base), ("radiant", &entry.radiant, row.radiant)];
    for (face, actual, expected) in stats {
        if stat_of(actual, "attack") != expected.0 {
            problems.push(label(
                entry,
                &format!("{face}.attack"),
                &json(expected.0),
                &json(stat_of(actual, "attack")),
            ));
        }
        if stat_of(actual, "health") != expected.1 {
            problems.push(label(
                entry,
                &format!("{face}.health"),
                &json(expected.1),
                &json(stat_of(actual, "health")),
            ));
        }
    }
    problems
}

fn fixture_report(set: SetName) -> String {
    let by_key = by_key();
    let rows = FIXTURES
        .iter()
        .find(|(fixture_set, _)| *fixture_set == set)
        .map(|(_, rows)| *rows)
        .unwrap_or_default();
    rows.iter()
        // R1420: a row of a set that has not shipped, with no entry yet, is a card still being built.
        .filter(|row| set_ships(set) || by_key.contains_key(&key_of(set.as_str(), row.index)))
        .filter_map(|row| {
            let problems = row_problems(set, row, &by_key);
            if problems.is_empty() {
                None
            } else {
                Some(format!("{set} #{} {} vs its fixture:\n{}", row.index, row.name, problems.join("\n")))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// R1420, R1178000, R1857000: `ids` less those of an unshipped set the catalog does not hold yet.
fn landed(ids: &[&str]) -> Vec<String> {
    ids.iter()
        .filter(|id| CATALOG.contains_key(**id) || set_of_id(id).is_none_or(set_ships))
        .map(|id| (*id).to_string())
        .collect()
}

/// B2.2: the set an id's segment spells: its name lowered, "+" written "plus", "-" and " " dropped (R2194000).
fn set_of_id(id: &str) -> Option<SetName> {
    let segment = id.split('-').next()?;
    SetName::ALL
        .iter()
        .copied()
        .find(|set| set.as_str().to_lowercase().replace('+', "plus").replace(['-', ' '], "") == segment)
}

fn is_plain_index(index: &str) -> bool {
    !index.is_empty() && index.bytes().all(|b| b.is_ascii_digit())
}

mod catalog_membership_build_m4_t1_b2_1 {
    use super::*;

    #[test]
    fn holds_b2_1_s_cards_and_tokens_every_entry_across_core_classic_and_classic_plus() {
        let cards = shipped_entries().into_iter().filter(|entry| !entry.token).count();
        let tokens = shipped_entries().into_iter().filter(|entry| entry.token).count();
        assert_eq!(cards, total_cards(), "entries with token: false");
        assert_eq!(tokens, total_tokens(), "entries with token: true");
        assert_eq!(shipped_entries().len(), total_cards() + total_tokens(), "shipped catalog entries");
        for census in CENSUS {
            let in_set: Vec<&CardDef> =
                entries().into_iter().filter(|entry| entry.set.as_str() == census.set).collect();
            let (cards, tokens) = (
                in_set.iter().filter(|entry| !entry.token).count(),
                in_set.iter().filter(|entry| entry.token).count(),
            );
            let most_cards = census.card_count();
            if ships(census.set) {
                assert_eq!(cards, most_cards, "{} cards", census.set);
                assert_eq!(tokens, census.token_count(), "{} tokens", census.set);
            } else {
                // R1420: a set being built holds no more than its brief lists.
                assert!(cards <= most_cards, "{} cards: {cards} of at most {most_cards}", census.set);
                assert!(
                    tokens <= census.token_count(),
                    "{} tokens: {tokens} of at most {}",
                    census.set,
                    census.token_count()
                );
            }
        }
    }

    // R3114000: the census names each set once and writes its id segment as the set table does: a new set is
    // its row and its census entry.
    #[test]
    fn r3114000_every_census_set_has_a_table_row_with_its_segment() {
        use jackioh_engine::{CATALOG_SETS, SetStage, set_row};
        for census in CENSUS {
            let set: SetName = census.set.parse().unwrap_or_else(|error| panic!("{}: {error}", census.set));
            let row = set_row(set);
            // R4577000: a single-player set built card by card holds cards too, held or open.
            assert!(
                matches!(
                    row.stage,
                    SetStage::Shipped | SetStage::Held | SetStage::HeldSinglePlayer | SetStage::SinglePlayer
                ),
                "{}: the census holds a set the catalog orders or a single-player set with cards, not a {:?} one",
                census.set,
                row.stage
            );
            assert_eq!(census.segment, row.segment, "{}'s segment", census.set);
        }
        let named: Vec<&str> = CENSUS.iter().map(|census| census.set).collect();
        let ordered: Vec<&str> = CATALOG_SETS
            .iter()
            .chain(SetName::ALL.iter().filter(|set| {
                matches!(set_row(**set).stage, SetStage::HeldSinglePlayer | SetStage::SinglePlayer)
                    && CATALOG.values().any(|def| def.set == **set)
            }))
            .map(|set| set.as_str())
            .collect();
        assert_eq!(
            named, ordered,
            "one census entry per set the catalog orders, in its order, then one per single-player set with cards"
        );
    }

    /// R4577001: every Infinite Assault entry is AI generated (R1421), a token keeping `Token`, and the Assault
    /// Core's (#1 to #24 and tokens) carry no doctrine tag.
    #[test]
    fn r4577001_every_infinite_assault_entry_carries_ai() {
        const CORE_LAST: u32 = 24;
        let entries: Vec<_> = CATALOG.values().filter(|card| card.set == SetName::InfiniteAssault).collect();
        assert!(entries.len() >= INFINITE_ASSAULT.len(), "{} entries", entries.len());
        for card in entries {
            assert!(card.tags.contains(&Tag::Ai), "{} carries AI", card.id);
            assert_eq!(card.tags.contains(&Tag::Token), card.token, "{}", card.id);
            let number: u32 = card
                .index
                .split('.')
                .next()
                .and_then(|number| number.parse().ok())
                .unwrap_or_else(|| panic!("{}: a numbered index", card.id));
            if number <= CORE_LAST {
                let expected = if card.token { vec![Tag::Ai, Tag::Token] } else { vec![Tag::Ai] };
                assert_eq!(card.tags, expected, "{}", card.id);
            }
        }
    }

    /// R7758000: Vainglorious numbers #1 to #220 but #175, which the designer left unused: no entry holds it,
    /// and the census counts 219 cards.
    #[test]
    fn r7758000_vainglorious_leaves_175_unused_and_counts_219_cards() {
        let census = census_of("Vainglorious");
        assert_eq!(census.unused, &[175]);
        assert_eq!(census.card_count(), 219);
        assert!(!census.numbers().any(|n| n == 175));
        assert!(by_key().get(&key_of("Vainglorious", "175")).is_none());
        let numbered = VAINGLORIOUS.iter().filter(|row| row.index.parse::<u32>().is_ok());
        assert_eq!(numbered.count(), 219);
    }

    #[test]
    fn has_each_set_s_indices_1_n_present_exactly_once_none_of_them_a_token() {
        let by_key = by_key();
        let mut missing: Vec<String> = Vec::new();
        for census in CENSUS {
            for n in census.numbers() {
                match by_key.get(&key_of(census.set, &n.to_string())) {
                    // R1420: a set that has not shipped need not hold every card yet.
                    None if !ships(census.set) => {}
                    None => missing.push(format!("{} #{n} missing", census.set)),
                    Some(entry) if entry.token => {
                        missing.push(format!("{} #{n} ({}) is flagged token: true", census.set, entry.id));
                    }
                    Some(_) => {}
                }
            }
            let plain = entries()
                .into_iter()
                .filter(|entry| entry.set.as_str() == census.set && is_plain_index(&entry.index))
                .count();
            if ships(census.set) {
                assert_eq!(plain, census.numbers().count(), "{} plain numeric indices", census.set);
            } else {
                assert!(plain <= census.numbers().count(), "{} plain numeric indices", census.set);
            }
        }
        assert_eq!(missing, Vec::<String>::new(), "indices");
    }

    #[test]
    fn has_core_s_five_card_defined_tokens_the_four_shared_tokens_the_coin_and_the_ghoul_token() {
        let by_key = by_key();
        let expected = census_tokens(census_of("Core"));
        for index in expected.iter().copied() {
            let entry = by_key.get(&key_of("Core", index));
            assert_eq!(entry.map(|entry| entry.index.as_str()), Some(index), "token index {index}");
            assert_eq!(entry.map(|entry| entry.token), Some(true), "token index {index} token flag");
        }
        let mut flagged: Vec<String> = entries()
            .into_iter()
            .filter(|entry| entry.set == SetName::Core && entry.token)
            .map(|entry| entry.index.clone())
            .collect();
        flagged.sort();
        let mut expected_sorted = strings(&expected);
        expected_sorted.sort();
        assert_eq!(flagged, expected_sorted, "Core entries flagged token: true");
    }

    #[test]
    fn has_classic_plus_s_card_defined_tokens_and_the_ten_ai_generated_cards_b2_1_b2_3_b8() {
        let tokens: Vec<String> = CLASSIC_PLUS
            .iter()
            .filter(|row| row.rarity == Rarity::Token)
            .map(|row| row.index.to_string())
            .collect();
        assert_eq!(tokens.len(), census_of("Classic+").token_count());
        assert_eq!(tokens.iter().filter(|index| index.starts_with("T-AI-")).count(), 10);
        let mut flagged: Vec<String> = entries()
            .into_iter()
            .filter(|entry| entry.set == SetName::ClassicPlus && entry.token)
            .map(|entry| entry.index.clone())
            .collect();
        flagged.sort();
        let mut tokens_sorted = tokens.clone();
        tokens_sorted.sort();
        assert_eq!(flagged, tokens_sorted);
    }

    #[test]
    fn holds_no_entry_its_set_s_fixture_does_not_list() {
        let known: Vec<String> = FIXTURES
            .iter()
            .flat_map(|(set, rows)| rows.iter().map(|row| key_of(set.as_str(), row.index)))
            .collect();
        let extra: Vec<String> = entries()
            .into_iter()
            .filter(|entry| !known.contains(&key_of(entry.set.as_str(), &entry.index)))
            .map(|entry| format!("{} ({})", entry.id, key_of(entry.set.as_str(), &entry.index)))
            .collect();
        assert_eq!(extra, Vec::<String>::new(), "catalog entries with no fixture row");
        for (set, rows) in FIXTURES {
            assert_eq!(rows.len(), set_size(set.as_str()), "{set} fixture rows");
        }
    }
}

mod every_core_entry_equals_its_fixture_row_build_m4_t1_m9_t1 {
    use super::*;

    #[test]
    fn every_core_entry_equals_its_fixture_row() {
        assert_eq!(fixture_report(SetName::Core), "");
    }
}

mod every_classic_entry_equals_its_fixture_row_build_m4_t1_m9_t1 {
    use super::*;

    #[test]
    fn every_classic_entry_equals_its_fixture_row() {
        assert_eq!(fixture_report(SetName::Classic), "");
    }
}

mod every_classic_plus_entry_equals_its_fixture_row_build_m4_t1_m9_t1 {
    use super::*;

    #[test]
    fn every_classic_plus_entry_equals_its_fixture_row() {
        assert_eq!(fixture_report(SetName::ClassicPlus), "");
    }
}

mod every_infinite_assault_entry_equals_its_fixture_row {
    use super::*;

    #[test]
    fn every_infinite_assault_entry_equals_its_fixture_row() {
        assert_eq!(fixture_report(SetName::InfiniteAssault), "");
    }
}

mod every_felinors_vs_humans_entry_equals_its_fixture_row {
    use super::*;

    #[test]
    fn every_felinors_vs_humans_entry_equals_its_fixture_row() {
        assert_eq!(fixture_report(SetName::FelinorsVsHumans), "");
    }
}

mod r5680000_every_stinkyscape_plus_plus_entry_equals_its_fixture_row {
    use super::*;

    #[test]
    fn r5680000_every_stinkyscape_plus_plus_entry_equals_its_fixture_row() {
        assert_eq!(fixture_report(SetName::StinkyscapePlusPlus), "");
    }

    /// The foundation (#5680) wrote every entry while the set was held; its release ships them all (R5677000).
    #[test]
    fn r5680000_r5677000_the_foundation_wrote_every_entry_and_the_release_ships_them() {
        let census = census_of("Stinkyscape++");
        let set: Vec<&CardDef> =
            entries().into_iter().filter(|entry| entry.set == SetName::StinkyscapePlusPlus).collect();
        assert_eq!(set.len(), census.card_count() + census.token_count());
        assert_eq!(STINKYSCAPE_PLUS_PLUS.len(), set.len());
        assert!(set_ships(SetName::StinkyscapePlusPlus));
    }
}

mod r5865100_every_vainglorious_entry_equals_its_fixture_row {
    use super::*;

    #[test]
    fn r5865100_r8144000_every_vainglorious_entry_equals_its_fixture_row_and_the_release_ships_them() {
        assert_eq!(fixture_report(SetName::Vainglorious), "");
        assert!(set_ships(SetName::Vainglorious));
        assert_eq!(VAINGLORIOUS.len(), set_size("Vainglorious"));
    }
}

mod r9663000_every_vainglorious_plus_entry_equals_its_fixture_row {
    use super::*;

    #[test]
    fn r9663000_every_vainglorious_plus_entry_equals_its_fixture_row_and_the_release_ships_them() {
        assert_eq!(fixture_report(SetName::VaingloriousPlus), "");
        assert!(set_ships(SetName::VaingloriousPlus));
        assert_eq!(VAINGLORIOUS_PLUS.len(), set_size("Vainglorious+"));
    }
}

mod r1420_every_meditative_entry_equals_its_fixture_row_while_the_set_is_built {
    use super::*;

    #[test]
    fn r1420_every_meditative_entry_equals_its_fixture_row_and_none_is_missing_once_it_ships() {
        assert_eq!(fixture_report(SetName::Meditative), "");
        if set_ships(SetName::Meditative) {
            let by_key = by_key();
            let missing: Vec<&str> = MEDITATIVE
                .iter()
                .filter(|row| !by_key.contains_key(&key_of("Meditative", row.index)))
                .map(|row| row.name)
                .collect();
            assert_eq!(missing, Vec::<&str>::new(), "a shipped set holds every card it lists");
        }
    }
}

mod r1178000_every_meditative_plus_entry_equals_its_fixture_row_while_the_set_is_built {
    use super::*;

    #[test]
    fn r1178000_every_meditative_plus_entry_equals_its_fixture_row_and_none_is_missing_once_it_ships() {
        assert_eq!(fixture_report(SetName::MeditativePlus), "");
        let by_key = by_key();
        let missing: Vec<&str> = MEDITATIVE_PLUS
            .iter()
            .filter(|row| !by_key.contains_key(&key_of("Meditative+", row.index)))
            .map(|row| row.name)
            .collect();
        if set_ships(SetName::MeditativePlus) {
            assert_eq!(missing, Vec::<&str>::new(), "a shipped set holds every card it lists");
        }
        for entry in entries().into_iter().filter(|entry| entry.set == SetName::MeditativePlus) {
            assert!(entry.id.starts_with("meditativeplus-"), "{}", entry.id);
        }
    }

    #[test]
    fn r1178000_the_set_s_census_is_26_cards_and_8_tokens_5_9_9_1_2() {
        let tokens: Vec<&str> =
            MEDITATIVE_PLUS.iter().filter(|row| row.rarity == Rarity::Token).map(|row| row.index).collect();
        // Bob's Plan's #1.3 Garage Sale and #1.4 Leg Day (R1563003), Alteran Reach's #1.5 Star Chart (R2521008),
        // Singularity's #1.6 Stasis Field (R5720000).
        assert_eq!(tokens, census_tokens(census_of("Meditative+")));
        let mut rarities: BTreeMap<&str, usize> = BTreeMap::new();
        for row in MEDITATIVE_PLUS.iter().filter(|row| row.rarity != Rarity::Token) {
            *rarities.entry(row.rarity.as_str()).or_insert(0) += 1;
        }
        let expected: BTreeMap<&str, usize> = census_of("Meditative+").rarities.iter().copied().collect();
        assert_eq!(rarities, expected);
        assert_eq!(MEDITATIVE_PLUS.len(), set_size("Meditative+"));
        let potions: Vec<&str> = MEDITATIVE_PLUS
            .iter()
            .filter(|row| row.tags.contains(&Tag::Potion))
            .map(|row| row.index)
            .collect();
        assert_eq!(potions, ["11", "12", "13"]);
    }

    #[test]
    fn r1178002_names_its_17_dogpile_since_classic_60_is_pile_on_and_shares_no_name() {
        assert_eq!(CATALOG.get("classic-060").map(|entry| entry.name.as_str()), Some("Pile On"));
        let names: Vec<&str> =
            MEDITATIVE_PLUS.iter().filter(|row| row.rarity != Rarity::Token).map(|row| row.name).collect();
        assert!(names.contains(&"Dogpile"));
        let others: Vec<&str> = entries()
            .into_iter()
            // R9249053: a Battlegrounds rewrite shares its original's name.
            .filter(|entry| entry.set != SetName::MeditativePlus && !entry.token && entry.look_of.is_none())
            .map(|entry| entry.name.as_str())
            .collect();
        let clashes: Vec<&&str> = names.iter().filter(|name| others.contains(name)).collect();
        assert_eq!(clashes, Vec::<&&str>::new(), "R381, R739: one name names one card");
    }
}

mod r1857000_every_stinkyscape_entry_equals_its_fixture_row_while_the_set_is_built {
    use super::*;

    fn row_at(index: &str) -> &'static SpecRow {
        STINKYSCAPE
            .iter()
            .find(|row| row.index == index)
            .unwrap_or_else(|| panic!("STINKYSCAPE has no row {index}"))
    }

    #[test]
    fn r1857000_every_stinkyscape_entry_equals_its_fixture_row_and_none_is_missing_once_it_ships() {
        assert_eq!(fixture_report(SetName::Stinkyscape), "");
        let by_key = by_key();
        let missing: Vec<&str> = STINKYSCAPE
            .iter()
            .filter(|row| !by_key.contains_key(&key_of("Stinkyscape", row.index)))
            .map(|row| row.name)
            .collect();
        if set_ships(SetName::Stinkyscape) {
            assert_eq!(missing, Vec::<&str>::new(), "a shipped set holds every card it lists");
        }
        for entry in entries().into_iter().filter(|entry| entry.set == SetName::Stinkyscape) {
            assert!(entry.id.starts_with("stinkyscape-"), "{}", entry.id);
            assert_eq!(set_of_id(&entry.id), Some(SetName::Stinkyscape), "{}", entry.id);
        }
        assert!(set_ships(SetName::Stinkyscape), "the set ships from its release, #1884");
    }

    #[test]
    fn r1857001_numbers_174_and_175_and_the_t_ids() {
        assert_eq!(row_at("174").name, "Aerelret");
        assert_eq!(row_at("175").name, "Frost Module");
        assert_eq!(row_at("176").name, "Preemptive Strike");
        assert_eq!(row_at("177").name, "Cloaking Module");
        let plain: Vec<usize> = STINKYSCAPE
            .iter()
            .filter(|row| is_plain_index(row.index))
            .filter_map(|row| row.index.parse().ok())
            .collect();
        assert_eq!(plain, (1..=census_of("Stinkyscape").cards).collect::<Vec<usize>>());
        for row in STINKYSCAPE.iter().filter(|row| !is_plain_index(row.index)) {
            let numbered =
                row.index.split_once('.').is_some_and(|(card, k)| is_plain_index(card) && is_plain_index(k));
            assert!(numbered || row.index.starts_with("T-"), "{} {}", row.index, row.name);
        }
        let ai: Vec<&str> =
            STINKYSCAPE.iter().filter(|row| row.index.starts_with("T-AI-")).map(|row| row.index).collect();
        assert_eq!(ai, (1..=10).map(|n| format!("T-AI-{n}")).collect::<Vec<_>>());
        for row in STINKYSCAPE.iter().filter(|row| row.index.starts_with("T-AI-")) {
            // R10226000: Salvage Protocol, the one of them that is a drone, is Fleet too.
            let tags: &[Tag] = if row.index == "T-AI-10" {
                &[Tag::Ai, Tag::Fleet, Tag::Token]
            } else {
                &[Tag::Ai, Tag::Token]
            };
            assert_eq!(row.tags, tags, "{}", row.index);
            assert_eq!(row.rarity, Rarity::Token, "{}", row.index);
        }
    }

    #[test]
    fn r1857001_the_census_is_177_cards_the_dormant_starship_and_52_tokens() {
        let cards: Vec<&SpecRow> = STINKYSCAPE.iter().filter(|row| row.rarity != Rarity::Token).collect();
        let named: Vec<&str> =
            cards.iter().filter(|row| !is_plain_index(row.index)).map(|row| row.index).collect();
        let census = census_of("Stinkyscape");
        assert_eq!(cards.len(), census.card_count());
        assert_eq!(named, census.shared_cards);
        let tokens: Vec<&str> =
            STINKYSCAPE.iter().filter(|row| row.rarity == Rarity::Token).map(|row| row.index).collect();
        assert_eq!(tokens.len(), census.token_count());
        assert_eq!(
            tokens.iter().filter(|index| index.starts_with("T-")).count(),
            census.shared_tokens.len(),
            "shared tokens"
        );
        assert_eq!(STINKYSCAPE.len(), set_size("Stinkyscape"));
        let mut rarities: BTreeMap<&str, usize> = BTreeMap::new();
        for row in &cards {
            *rarities.entry(row.rarity.as_str()).or_insert(0) += 1;
        }
        let expected: BTreeMap<&str, usize> = census.rarities.iter().copied().collect();
        assert_eq!(rarities, expected);
        // Its two tags are its own (R1857000): #27 to #36 Drone Core, and #50 to #61 and #140 to #143 Weapon.
        let carrying = |tag: Tag| -> Vec<&str> {
            STINKYSCAPE.iter().filter(|row| row.tags.contains(&tag)).map(|row| row.index).collect()
        };
        let indices =
            |from: usize, to: usize| -> Vec<String> { (from..=to).map(|n| n.to_string()).collect() };
        // R8566018: and the hidden T-Drone Core XXX since issue #8566.
        assert_eq!(
            carrying(Tag::DroneCore),
            [indices(27, 36), vec!["T-drone-core-xxx".to_string()]].concat()
        );
        assert_eq!(carrying(Tag::Weapon), [indices(50, 61), indices(140, 143)].concat());
        // R7619000, R8851000: since issues #7619 and #8851 no card carries these.
        for gone in [Tag::Swarm, Tag::WarDoctrine, Tag::Faction] {
            assert!(carrying(gone).is_empty(), "{gone}");
        }
        // And #2521's six Resources and #89 Spice, which pays Credits as a Resource
        // does (R5524000).
        assert_eq!(
            carrying(Tag::Resource),
            ["89", "T-reknite", "T-korrelite", "T-gellium", "T-axnit", "T-narcor", "T-red-narcor"]
        );
        for index in carrying(Tag::Resource) {
            if index == "89" {
                continue;
            }
            assert_eq!(row_at(index).rarity, Rarity::Token, "a Resource is a token, Spice aside");
        }
        assert_eq!(row_at("89").rarity, Rarity::Rare, "Spice is no token");
        // And the Starship (R3038000).
        assert_eq!(carrying(Tag::Starship), ["T-dormant-starship"]);
    }

    #[test]
    fn r1857001_the_dormant_starship_is_a_non_token_with_no_radiant_form_of_its_own() {
        let hull = row_at("T-dormant-starship");
        assert_eq!(
            (hull.name, hull.cost, hull.type_, hull.rarity),
            ("Dormant Starship", c(3), CardType::Unit, Rarity::Legendary)
        );
        assert_eq!((hull.base, hull.radiant), (st(0, 0), st(0, 0)));
        assert!(!hull.tags.contains(&Tag::Token));
        // Its id is the one the engine summons (R1852000).
        assert_eq!(
            format!("stinkyscape-{}", hull.index.to_lowercase()),
            jackioh_engine::DORMANT_STARSHIP_DEF_ID
        );
        if let Some(entry) = CATALOG.get(jackioh_engine::DORMANT_STARSHIP_DEF_ID) {
            assert!(!entry.token, "no token (R1852000)");
            assert_eq!(entry.radiant_fallback, Some(true), "R349's fallback");
            assert_eq!(entry.set, SetName::Stinkyscape);
            assert!(!jackioh_engine::deckable(entry));
            assert!(jackioh_engine::made_by_a_rule(entry));
        }
    }
}

mod r2194000_every_training_grounds_entry_equals_its_fixture_row_while_the_set_is_built {
    use super::*;

    #[test]
    fn r2194000_every_training_grounds_entry_equals_its_fixture_row_and_none_is_missing_once_it_ships() {
        assert_eq!(fixture_report(SetName::TrainingGrounds), "");
        let by_key = by_key();
        let missing: Vec<&str> = TRAINING_GROUNDS
            .iter()
            .filter(|row| !by_key.contains_key(&key_of("Training Grounds", row.index)))
            .map(|row| row.name)
            .collect();
        if set_ships(SetName::TrainingGrounds) {
            assert_eq!(missing, Vec::<&str>::new(), "a shipped set holds every card it lists");
        }
        for entry in entries().into_iter().filter(|entry| entry.set == SetName::TrainingGrounds) {
            assert!(entry.id.starts_with("traininggrounds-"), "{}", entry.id);
            assert_eq!(set_of_id(&entry.id), Some(SetName::TrainingGrounds), "{}", entry.id);
        }
        assert!(set_ships(SetName::TrainingGrounds), "the set ships from its release, #2204");
    }

    #[test]
    fn r2194002_its_rows_are_1_to_60_and_the_one_token_39_1_with_the_designer_s_rarity_bands() {
        let plain: Vec<usize> = TRAINING_GROUNDS
            .iter()
            .filter(|row| is_plain_index(row.index))
            .filter_map(|row| row.index.parse().ok())
            .collect();
        assert_eq!(plain, (1..=census_of("Training Grounds").cards).collect::<Vec<usize>>());
        let tokens: Vec<&str> =
            TRAINING_GROUNDS.iter().filter(|row| !is_plain_index(row.index)).map(|row| row.index).collect();
        assert_eq!(tokens, census_tokens(census_of("Training Grounds")));
        for row in TRAINING_GROUNDS.iter().filter(|row| is_plain_index(row.index)) {
            let n: usize = row.index.parse().expect("a plain index");
            let band = match n {
                1..=15 => Some(Rarity::Common),
                16..=27 => Some(Rarity::Rare),
                28..=36 => Some(Rarity::Epic),
                37..=39 => Some(Rarity::Legendary),
                40 => Some(Rarity::Mythic),
                _ => None,
            };
            match band {
                Some(rarity) => assert_eq!(row.rarity, rarity, "#{n} {}", row.name),
                None => {
                    assert!(!matches!(row.rarity, Rarity::Legendary | Rarity::Mythic), "#{n} {}", row.name)
                }
            }
        }
        let golem = TRAINING_GROUNDS.iter().find(|row| row.index == "39.1").expect("#39.1");
        assert_eq!(golem.rarity, Rarity::Token);
        if let Some(entry) = CATALOG.get("traininggrounds-039-1") {
            assert_eq!(entry.printed_rarity.map(|rarity| rarity.as_str()), Some("Legendary"));
        }
    }
}

mod rarity_distribution_spec_8_b2_5_build_m4_t1 {
    use super::*;

    #[test]
    fn is_core_32_40_16_7_5_classic_35_26_18_10_1_and_classic_plus_13_24_25_13_3_common_rare_epic_legendary_mythic()
     {
        for SetCensus { set, rarities: expected, .. } in CENSUS {
            let mut counted: BTreeMap<String, usize> = BTreeMap::new();
            for entry in entries().into_iter().filter(|entry| entry.set.as_str() == *set && !entry.token) {
                *counted.entry(entry.rarity.as_str().to_string()).or_insert(0) += 1;
            }
            let expected: BTreeMap<String, usize> =
                expected.iter().map(|(rarity, n)| ((*rarity).to_string(), *n)).collect();
            if ships(set) {
                assert_eq!(counted, expected, "{set} rarity counts over its non-token cards");
            } else {
                for (rarity, n) in &counted {
                    let most = expected.get(rarity).copied().unwrap_or(0);
                    assert!(*n <= most, "{set}: {n} {rarity} non-token cards, at most {most}");
                }
            }
        }
    }

    #[test]
    fn gives_every_token_rarity_token_and_no_card_rarity_token() {
        let wrong: Vec<String> = entries()
            .into_iter()
            .filter(|entry| (entry.rarity == Rarity::Token) != entry.token)
            .map(|entry| {
                label(
                    entry,
                    "rarity",
                    &json(if entry.token { "Token" } else { "not Token" }),
                    &json(entry.rarity),
                )
            })
            .collect();
        assert_eq!(wrong, Vec::<String>::new(), "token rarity");
    }

    #[test]
    fn r739_every_family_shares_one_rarity_issue_44() {
        let rarity_of = |id: &str| -> Rarity {
            match CATALOG.get(id) {
                Some(entry) => entry.rarity,
                None => panic!("R739 family member {id} is not in the catalog"),
            }
        };
        // [family, expected rarity, member ids]; the Jlockeed family is Core's two (R739), the House is no
        // Right-house/Wrong-House card.
        let families: &[(&str, Rarity, &[&str])] = &[
            (
                "Book of ___",
                Rarity::Epic,
                &[
                    "classic-003",
                    "classic-012",
                    "classic-016",
                    "classic-024",
                    "classic-029",
                    "classic-055",
                    "classic-070",
                    "classicplus-053",
                    "classicplus-054",
                    "classicplus-055",
                    "classicplus-056",
                    "classicplus-057",
                    "classicplus-071",
                    "classicplus-072",
                ],
            ),
            ("Call to Chaos", Rarity::Legendary, &["core-095", "classicplus-073", "meditative-095"]),
            ("___ Glowy Jelly Bean", Rarity::Rare, &["core-026", "core-027", "core-028", "core-029"]),
            ("The Power to ___", Rarity::Rare, &["classic-020", "classic-081"]),
            ("___ in the System", Rarity::Epic, &["classic-018", "classic-025"]),
            ("___ of the Forgotten", Rarity::Rare, &["core-040", "classic-001"]),
            ("Rapid ___", Rarity::Common, &["core-010", "classic-026"]),
            ("___ Shroom", Rarity::Epic, &["classicplus-001", "classicplus-002"]),
            ("Plague Bringer", Rarity::Rare, &["classic-061", "classic-076"]),
            ("Jlockeed ___", Rarity::Common, &["core-013", "core-014"]),
            ("Right-house defender / Wrong-House Attacker", Rarity::Common, &["core-003", "classicplus-006"]),
        ];
        for (family, rarity, members) in families {
            for id in *members {
                assert_eq!(rarity_of(id), *rarity, "R739 {family} member {id}");
            }
        }
    }

    #[test]
    fn r739_a_bigger_version_of_an_effect_is_never_a_lower_rarity_pile_on_over_call_to_arms() {
        let rank = ["Common", "Rare", "Epic", "Legendary", "Mythic"];
        let position = |id: &str| -> Option<usize> {
            CATALOG.get(id).and_then(|entry| rank.iter().position(|r| *r == entry.rarity.as_str()))
        };
        assert!(position("classic-060") >= position("core-069"));
    }

    fn shared_names(cards: &[&CardDef]) -> Vec<String> {
        let mut seen: IndexMap<&str, &CardDef> = IndexMap::new();
        let mut dupes: Vec<String> = Vec::new();
        // R9249053: a Battlegrounds rewrite shares its original's name.
        for card in cards.iter().copied().filter(|card| !card.token && card.look_of.is_none()) {
            if let Some(first) = seen.get(card.name.as_str()) {
                dupes.push(format!("{} ({}, {})", card.name, first.id, card.id));
            } else {
                seen.insert(card.name.as_str(), card);
            }
        }
        dupes
    }

    #[test]
    fn r739_one_name_names_one_card() {
        assert_eq!(shared_names(&entries()), Vec::<String>::new(), "cards sharing a name");
    }

    /// R2195001, R2511000: a Legacy card (TG #41–#60) is named `Legacy: <Core name>` and carries the Legacy tag
    /// beside its Core card's tags, so it shares no name; everything else is kept but the numbers a balance
    /// pass gave it (R2195003).
    #[test]
    fn r2195001_r2511000_a_legacy_card_is_its_core_card_s_name_after_legacy_and_tagged_legacy() {
        let legacy: Vec<&CardDef> =
            entries().into_iter().filter(|card| card.tags.contains(&Tag::Legacy)).collect();
        assert_eq!(
            legacy.iter().map(|card| card.id.as_str()).collect::<Vec<_>>(),
            (41..=60).map(|n| format!("traininggrounds-{n:03}")).collect::<Vec<_>>()
        );
        for card in &legacy {
            assert_eq!(card.set, SetName::TrainingGrounds, "{}", card.id);
            assert_eq!(card.tags.last(), Some(&Tag::Legacy), "{}", card.id);
            assert!(card.name.starts_with("Legacy: "), "{}", card.name);
        }
        let core = &CATALOG["core-002"];
        let speciesist = &CATALOG["traininggrounds-041"];
        assert_eq!(speciesist.name, format!("Legacy: {}", core.name));
        assert_eq!(speciesist.tags, [Tag::Human, Tag::Legacy]);
        // R2195003: Core #2's Cry gained Overload X (§6.3), which the frozen Legacy card does not print.
        let frozen = |text: &str| text.replace(" Overload ({mana}).", "");
        assert_eq!(
            (
                speciesist.rarity,
                speciesist.base.text.clone(),
                &speciesist.base.keywords,
                speciesist.radiant.text.clone(),
                &speciesist.radiant.keywords
            ),
            (
                core.rarity,
                frozen(&core.base.text),
                &core.base.keywords,
                frozen(&core.radiant.text),
                &core.radiant.keywords
            )
        );
        assert_eq!(CATALOG["traininggrounds-060"].name, "Legacy: Rush Token Farm");
        let twin =
            CardDef { id: "traininggrounds-041".to_string(), set: SetName::TrainingGrounds, ..core.clone() };
        assert_eq!(shared_names(&[core, &twin]), ["Speciesist (core-002, traininggrounds-041)"]);
        assert_eq!(shared_names(&[core, speciesist]), Vec::<String>::new());
    }

    #[test]
    fn b2_5_prints_the_designer_s_rarity_on_the_classic_plus_tokens_he_rated() {
        let printed: BTreeMap<String, String> = entries()
            .into_iter()
            // R9997000 rates the T- tokens, not the designer.
            .filter(|entry| entry.set == SetName::ClassicPlus && !entry.index.starts_with("T-"))
            .filter_map(|entry| {
                entry.printed_rarity.map(|rarity| (entry.index.clone(), rarity.as_str().to_string()))
            })
            .collect();
        let mut legendary: Vec<String> = CLASSIC_PLUS
            .iter()
            .filter(|row| row.index.starts_with("12.") || row.index.starts_with("19."))
            .map(|row| row.index.to_string())
            .collect();
        legendary.extend(strings(&["42.1", "46.1", "73.1", "75.1"]));
        let mut expected: BTreeMap<String, String> =
            legendary.into_iter().map(|index| (index, "Legendary".to_string())).collect();
        for (index, rarity) in [
            ("32.1", "Epic"),
            ("32.2", "Epic"),
            ("32.3", "Epic"),
            ("38.1", "Epic"),
            ("36.1", "Rare"),
            ("76.1", "Rare"),
            ("65.1", "Common"),
            ("65.2", "Common"),
            ("65.3", "Rare"),
            ("65.4", "Legendary"),
            ("65.5", "Mythic"),
        ] {
            expected.insert(index.to_string(), rarity.to_string());
        }
        assert_eq!(printed, expected);
        // §7 prints a designer rarity on tokens of Meditative (keyed apart: their indices repeat Classic+ ones),
        // R9997000: every printed rarity is a token's.
        assert!(
            entries().into_iter().filter(|entry| entry.printed_rarity.is_some()).all(|entry| entry.token)
        );
    }

    #[test]
    fn r1178000_prints_the_designer_s_rarity_on_meditative_plus_16_1_and_20_1() {
        let printed = |id: &str| CATALOG[id].printed_rarity.map(|rarity| rarity.as_str());
        assert_eq!(printed("meditativeplus-016-1"), Some("Epic"));
        assert_eq!(printed("meditativeplus-020-1"), Some("Rare"));
    }

    #[test]
    fn r9997000_every_token_prints_a_rarity() {
        let unrated: Vec<&str> = entries()
            .into_iter()
            .filter(|entry| entry.token && entry.printed_rarity.is_none())
            .map(|entry| entry.id.as_str())
            .collect();
        assert_eq!(unrated, Vec::<&str>::new(), "tokens printing no rarity");
        let printed = |id: &str| CATALOG[id].printed_rarity.map(|rarity| rarity.as_str());
        assert_eq!(printed("core-t-rush"), Some("Common"));
        assert_eq!(printed("classic-t-glitch"), Some("Mythic"));
        assert_eq!(printed("vaingloriousplus-t-false-vacuum"), Some("Mythic"));
        let starships: Vec<Option<&str>> = entries()
            .into_iter()
            .filter(|entry| entry.id.contains("-t-terminus-starship-"))
            .map(|entry| entry.printed_rarity.map(|rarity| rarity.as_str()))
            .collect();
        assert_eq!(starships, vec![Some("Mythic"); 20], "the twenty Terminus Starships");
    }

    #[test]
    fn b2_5_prints_the_designer_s_rarity_on_every_meditative_token_the_catalog_holds() {
        const MEDITATIVE_PRINTED: &[(&str, &str)] = &[
            ("19.1", "Epic"),
            ("22.1", "Epic"),
            ("28.1", "Common"),
            ("30.1", "Epic"),
            ("39.1", "Rare"),
            ("39.2", "Rare"),
            ("39.3", "Common"),
            ("39.4", "Mythic"),
            ("39.5", "Mythic"),
            ("39.6", "Epic"),
            ("45.1", "Legendary"),
            ("49.1", "Mythic"),
            ("49.2", "Mythic"),
            ("49.3", "Mythic"),
            ("70.1", "Common"),
            ("71.1", "Mythic"),
            ("91.1", "Epic"),
            ("93.1", "Common"),
            ("93.2", "Common"),
            ("93.3", "Common"),
            ("95.1", "Legendary"),
            ("96.1", "Rare"),
            ("97.1", "Common"),
            ("97.2", "Common"),
            ("97.3", "Rare"),
            ("97.4", "Rare"),
            ("97.5", "Epic"),
            ("97.6", "Epic"),
            ("97.7", "Epic"),
            ("97.8", "Legendary"),
            ("97.9", "Mythic"),
        ];
        let present: BTreeMap<String, Option<String>> = entries()
            .into_iter()
            .filter(|entry| entry.set == SetName::Meditative && entry.token)
            .map(|entry| {
                (entry.index.clone(), entry.printed_rarity.map(|rarity| rarity.as_str().to_string()))
            })
            .collect();
        assert!(!present.is_empty(), "the catalog holds Meditative tokens");
        let mut wrong: Vec<String> = Vec::new();
        for (index, printed) in &present {
            match MEDITATIVE_PRINTED.iter().find(|(row, _)| row == index) {
                None => wrong.push(format!("Meditative token {index} has no row")),
                Some((_, rarity)) if printed.as_deref() != Some(*rarity) => {
                    wrong.push(format!("Meditative token {index} prints {printed:?}, not {rarity}"));
                }
                Some(_) => {}
            }
        }
        assert_eq!(wrong, Vec::<String>::new(), "every present token prints its row's rarity");
        let cards: Vec<String> = entries()
            .into_iter()
            .filter(|entry| entry.set == SetName::Meditative && !entry.token)
            .filter(|entry| entry.printed_rarity.is_some())
            .map(|entry| entry.id.clone())
            .collect();
        assert_eq!(cards, Vec::<String>::new());
    }
}

/// SPEC §7, read at compile time (`include_str!`: CLAUDE.md rule 4), on purpose: every token the catalog holds
/// must have a row in §7's table.
const TOKENS_NOTE: &str = include_str!("../../../../spec/07-tokens.md");

/// The `(Token, Index, held)` cells of §7's token tables up to the first non-row line; a later table (`held`)
/// is a set held before it ships (R1420, R1178000), whose rows may wait for their cards.
fn section_7_rows() -> Vec<(String, String, bool)> {
    let mut rows: Vec<(String, String, bool)> = Vec::new();
    let mut tables = 0;
    let mut lines = TOKENS_NOTE.lines();
    while let Some(line) = lines.next() {
        if !line.starts_with("| Token | Index |") {
            continue;
        }
        tables += 1;
        lines.next();
        for line in lines.by_ref() {
            if !line.starts_with("| ") {
                break;
            }
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            if let (Some(name), Some(index)) = (cells.get(1), cells.get(2)) {
                rows.push(((*name).to_string(), (*index).to_string(), tables > 1));
            }
        }
    }
    rows
}

mod r1177001_a_token_is_one_by_all_four_signals_spec_5_7 {
    use super::*;

    #[test]
    fn r1177001_every_token_has_token_true_rarity_token_the_token_tag_and_a_section_7_row_and_no_card_has_any()
     {
        let rows = section_7_rows();
        assert!(rows.len() >= 80, "§7's table reads as {} rows", rows.len());
        let mut wrong: Vec<String> = Vec::new();
        for entry in entries() {
            let signals = [
                ("token: true", entry.token),
                ("rarity Token", entry.rarity == Rarity::Token),
                ("the Token tag", entry.tags.contains(&Tag::Token)),
                (
                    "a §7 row",
                    rows.iter().any(|(name, index, _)| *name == entry.name && *index == entry.index),
                ),
            ];
            // `token` is the one the rules read (R11, R102); the label (R1177001) and every other signal must agree.
            for (signal, has) in signals {
                if has != entry.token {
                    let verdict = if has { "has" } else { "lacks" };
                    wrong.push(format!("{} ({} #{}) {verdict} {signal}", entry.id, entry.name, entry.index));
                }
            }
        }
        assert_eq!(wrong, Vec::<String>::new(), "the four token signals disagree");
        let orphans: Vec<String> = rows
            .iter()
            .filter(|(name, index, held)| {
                !held
                    && !entries()
                        .into_iter()
                        .any(|entry| entry.token && entry.name == *name && entry.index == *index)
            })
            .map(|(name, index, _)| format!("{name} ({index})"))
            .collect();
        assert_eq!(orphans, Vec::<String>::new(), "§7 rows with no token");
    }
}

/// SPEC §1, read at compile time on purpose: its first paragraph gives the card and token totals that §7's
/// first sentence repeats, and the census is what both must say.
const OVERVIEW_NOTE: &str = include_str!("../../../../spec/01-overview.md");

/// `n` (under a thousand) in the spec's words: "two hundred and twenty-seven", "forty-nine".
fn words(n: usize) -> String {
    const ONES: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    assert!(n < 1000, "words() reads under a thousand, not {n}");
    let below_hundred = |n: usize| match n {
        0..=19 => ONES[n].to_string(),
        _ if n.is_multiple_of(10) => TENS[n / 10 - 2].to_string(),
        _ => format!("{}-{}", TENS[n / 10 - 2], ONES[n % 10]),
    };
    match (n / 100, n % 100) {
        (0, rest) => below_hundred(rest),
        (hundreds, 0) => format!("{} hundred", ONES[hundreds]),
        (hundreds, rest) => format!("{} hundred and {}", ONES[hundreds], below_hundred(rest)),
    }
}

mod sections_one_and_seven_token_totals_match_the_census {
    use super::*;

    /// The sets §1 counts: all but Infinite Assault, which it leaves out (R4577000), and a set still held
    /// (R1420, R5865100).
    fn counted() -> Vec<&'static SetCensus> {
        CENSUS.iter().filter(|set| set.set != "Infinite Assault" && ships(set.set)).collect()
    }

    #[test]
    fn words_reads_numbers_as_the_spec_writes_them() {
        assert_eq!(words(0), "zero");
        assert_eq!(words(49), "forty-nine");
        assert_eq!(words(100), "one hundred");
        assert_eq!(words(217), "two hundred and seventeen");
        assert_eq!(words(227), "two hundred and twenty-seven");
    }

    #[test]
    fn section_1_gives_each_sets_card_count_and_the_token_total_of_the_census() {
        let first = OVERVIEW_NOTE.lines().nth(2).expect("§1 has a first paragraph");
        let (_, after) = first.split_once("all ").expect("§1 says \"all N cards of the twelve sets\"");
        let (total, after) = after
            .split_once(" cards of the twelve sets (")
            .expect("§1 says \"N cards of the twelve sets (\"");
        let (list, after) = after.split_once(')').expect("§1's set list closes");
        let named: Vec<(usize, &str)> = list
            .split(", ")
            .map(|item| {
                let (count, name) = item.split_once(' ').expect("each set reads \"N Name\"");
                (count.parse().unwrap_or_else(|_| panic!("§1's \"{item}\" has no count")), name)
            })
            .collect();
        let sets = counted();
        let want: Vec<(usize, &str)> = sets.iter().map(|set| (set.card_count(), set.set)).collect();
        assert_eq!(named, want, "§1's per-set card counts differ from the census's");
        let cards: usize = sets.iter().map(|set| set.card_count()).sum();
        assert_eq!(
            total.parse::<usize>().ok(),
            Some(cards),
            "§1's card total is {total}, the census's {cards}"
        );
        let (_, after) = after.split_once("their ").expect("§1 says \"their N tokens\"");
        let (tokens, _) = after.split_once(" tokens").expect("§1 says \"their N tokens\"");
        let want_tokens: usize = sets.iter().map(|set| set.token_count()).sum();
        assert_eq!(
            tokens.parse::<usize>().ok(),
            Some(want_tokens),
            "§1's token total is {tokens}, the census's {want_tokens}"
        );
    }

    #[test]
    fn section_7_opens_with_the_token_total_of_the_census_in_words() {
        let sentence = TOKENS_NOTE.lines().nth(2).expect("§7 has a first paragraph");
        let (count, _) = sentence.split_once(" token definitions").expect("§7 opens \"N token definitions\"");
        let want_tokens: usize = counted().iter().map(|set| set.token_count()).sum();
        let want = words(want_tokens);
        assert!(
            count.to_lowercase() == want && count.starts_with(char::is_uppercase),
            "§7 opens \"{count} token definitions\", the census's total is {want_tokens} (\"{want}\")"
        );
    }
}

mod faces_that_change_more_than_text_b2_7_e40 {
    use super::*;

    #[test]
    fn gives_blood_moon_s_radiant_face_a_type_of_its_own_a_field_trap_and_no_other_face_one() {
        let typed: Vec<String> = entries()
            .into_iter()
            .flat_map(|entry| {
                [(FaceKind::Base, &entry.base), (FaceKind::Radiant, &entry.radiant)].into_iter().filter_map(
                    move |(face, printed)| printed.type_.map(|kind| format!("{} {face} {kind}", entry.id)),
                )
            })
            .collect();
        assert_eq!(typed, strings(&["classicplus-022 radiant Field Trap"]));
        assert_eq!(CATALOG.get("classicplus-022").map(|entry| entry.type_), Some(CardType::Trap));
    }

    #[test]
    fn prints_buff_billy_s_x_x_and_2x_2x_and_lil_kenny_s_x_x_and_2x_2x_as_x_multiples_and_no_other_face_has_them()
     {
        // Buff Billy's X is the one it is played for, on top of the 2/2 it prints (R10343009); M+ #20.1 Lil' Kenny's the one M+ #20 summons it with
        // (R1184003).
        let with_x: Vec<String> = entries()
            .into_iter()
            .filter(|entry| entry.base.x_stats.is_some() || entry.radiant.x_stats.is_some())
            .map(|entry| entry.id.clone())
            .collect();
        assert_eq!(with_x, strings(&["classicplus-069", "meditativeplus-020-1"]));
        let billy = CATALOG.get("classicplus-069");
        assert_eq!(billy.map(|entry| entry.cost), Some(CardCost::X));
        assert_eq!(
            billy.and_then(|entry| entry.base.x_stats).map(json),
            Some(serde_json::json!({ "attack": 1, "health": 1 }))
        );
        assert_eq!(
            billy.and_then(|entry| entry.radiant.x_stats).map(json),
            Some(serde_json::json!({ "attack": 2, "health": 2 }))
        );
        let kenny = CATALOG.get("meditativeplus-020-1");
        assert_eq!(
            kenny.and_then(|entry| entry.base.x_stats).map(json),
            Some(serde_json::json!({ "attack": 1, "health": 1 }))
        );
        assert_eq!(
            kenny.and_then(|entry| entry.radiant.x_stats).map(json),
            Some(serde_json::json!({ "attack": 2, "health": 2 }))
        );
    }
}

mod names_r381_b2_8 {
    use super::*;

    fn name_of(id: &str) -> Option<String> {
        CATALOG.get(id).map(|entry| entry.name.clone())
    }

    #[test]
    fn r381_gives_no_two_cards_one_name_classic_55_is_book_of_wildfire_and_72_grand_counterspell() {
        let mut names: IndexMap<String, Vec<String>> = IndexMap::new();
        // R9249053: a Battlegrounds rewrite shares its original's name.
        for entry in entries().into_iter().filter(|entry| entry.look_of.is_none()) {
            names.entry(entry.name.clone()).or_default().push(entry.id.clone());
        }
        let shared: Vec<(String, Vec<String>)> = names.into_iter().filter(|(_, ids)| ids.len() > 1).collect();
        assert_eq!(shared, Vec::<(String, Vec<String>)>::new());
        assert_eq!(name_of("classic-016").as_deref(), Some("Book of Flame"));
        assert_eq!(name_of("classic-055").as_deref(), Some("Book of Wildfire"));
        assert_eq!(name_of("classic-017").as_deref(), Some("Counterspell"));
        assert_eq!(name_of("classic-072").as_deref(), Some("Grand Counterspell"));
        assert_eq!(CATALOG.get("classic-055").map(|entry| entry.rarity), Some(Rarity::Epic));
        assert_eq!(CATALOG.get("classic-055").map(|entry| entry.tags.clone()), Some(vec![Tag::Book]));
    }

    #[test]
    fn r381_keeps_the_names_that_are_rules_words_exile_burn_echo_recycle_as_the_designer_named_them() {
        let names: Vec<Option<String>> =
            ["classic-010", "classic-036", "classic-057", "classic-030"].into_iter().map(name_of).collect();
        assert_eq!(names, ["Exile", "Burn", "Echo", "Recycle"].map(|name| Some(name.to_string())).to_vec());
    }
}

mod tag_vocabulary_build_m4_t1_b2_4 {
    use super::*;

    #[test]
    fn uses_only_human_felinor_ky_cn_fruit_call_to_chaos_quickdraw_jlockeed_book_pancake_ai_plague_catalyst_prime_acclaimed_and_token()
     {
        let mut wrong: Vec<String> = Vec::new();
        for entry in entries() {
            for tag in &entry.tags {
                if !ALLOWED_TAGS.contains(&tag.as_str()) {
                    wrong.push(label(
                        entry,
                        "tags",
                        &json(format!("one of {}", ALLOWED_TAGS.join(", "))),
                        &json(tag),
                    ));
                }
            }
        }
        assert_eq!(wrong, Vec::<String>::new(), "tags outside the allowed vocabulary");
    }

    /// §5, §7, §8, B2.4, R1420: each tag's census count (`census::tag_count`) is how many shipped entries carry it.
    #[test]
    fn r1420_each_tag_s_census_count_is_the_shipped_entries_that_carry_it() {
        let wrong: Vec<String> = Tag::ALL
            .iter()
            .filter_map(|tag| {
                let carried = shipped_entries().into_iter().filter(|entry| entry.tags.contains(tag)).count();
                let counted = tag_count(*tag);
                (carried != counted).then(|| {
                    format!(
                        "{}: the census counts {counted}, the shipped entries carry it {carried} times",
                        tag.as_str()
                    )
                })
            })
            .collect();
        assert_eq!(wrong, Vec::<String>::new(), "tag counts");
    }

    /// R1420: a set's census ships exactly when its set does (`set_ships`); a stand-in census of a single-player
    /// set, which never ships (R1846001), is the one that does not.
    #[test]
    fn r1420_a_census_ships_exactly_when_its_set_does() {
        for census in CENSUS {
            assert_eq!(census.ships(), ships(census.set), "{}", census.set);
        }
        for set in SINGLE_PLAYER_SETS {
            let stand_in = SetCensus {
                set: set.as_str(),
                segment: "",
                cards: 0,
                unused: &[],
                shared_cards: &[],
                card_defined_tokens: &[],
                shared_tokens: &[],
                rarities: &[],
            };
            assert!(!stand_in.ships(), "{set}");
        }
    }
}

mod the_jlockeed_tag_spec_5_8_r278_b2_4 {
    use super::*;

    #[test]
    fn r278_tags_core_13_and_14_the_three_classic_plus_jlockeed_cards_48_51_and_52_classic_4_palantir_meditative_87_97_and_97_9_and_meditative_plus_4_and_no_other_entry()
     {
        let mut tagged: Vec<String> = entries()
            .into_iter()
            .filter(|entry| entry.tags.contains(&Tag::Jlockeed))
            .map(|entry| entry.id.clone())
            .collect();
        tagged.sort();
        assert_eq!(
            tagged,
            strings(&[
                // R9249053: the rewrite of S's #125 has its name, and the tag with it.
                "battlegrounds-078",
                "classic-004",
                "classicplus-048",
                "classicplus-051",
                "classicplus-052",
                "core-013",
                "core-014",
            ])
            .into_iter()
            // FvH's #17, #80.
            .chain(landed(&["felinorsvshumans-017", "felinorsvshumans-080"]))
            .chain(strings(&["meditative-087", "meditative-097", "meditative-097-9"]))
            .chain(landed(&["meditativeplus-004"]))
            // S's #124 to #130.
            .chain(landed(&[
                "stinkyscape-124",
                "stinkyscape-125",
                "stinkyscape-126",
                "stinkyscape-127",
                "stinkyscape-128",
                "stinkyscape-129",
                "stinkyscape-130",
            ]))
            // R3535000: S+'s #21, #26, T-AI-3, T-AI-4.
            .chain(landed(&[
                "stinkyscapeplus-021",
                "stinkyscapeplus-026",
                "stinkyscapeplus-t-ai-03",
                "stinkyscapeplus-t-ai-04",
            ]))
            // TG's snapshots of Core #14, #13 (R2195003).
            .chain(landed(&["traininggrounds-045", "traininggrounds-048"]))
            .collect::<Vec<_>>(),
            "entries tagged Jlockeed"
        );
        // The tag follows the name (B2.4), plus Classic #4 Palantir, M #87 Tatches the Totem (every tribal tag,
        // §8.8 row 87, R1424) and M #97.9 Jlockeed's Headquarters (§8.8).
        let mut named: Vec<String> = entries()
            .into_iter()
            .filter(|entry| entry.name.contains("Jlockeed"))
            .map(|entry| entry.id.clone())
            .collect();
        named.sort();
        // Meditative+ #4, the designer's "Jlockheed" Spell, names the faction. R5235000: FvH #80 Support Chinook
        // is a Jlockeed Unit under its own name, as Palantir is.
        let expected: Vec<String> = tagged
            .into_iter()
            .filter(|id| id != "classic-004" && id != "meditative-087" && id != "felinorsvshumans-080")
            .collect();
        assert_eq!(named, expected, "entries whose name names Jlockeed");
    }

    #[test]
    fn r278_no_name_or_face_spells_the_faction_with_an_h() {
        let old = |text: &str| text.to_lowercase().contains("jlockh");
        for entry in entries() {
            assert!(!old(&entry.name), "{} names the faction with an h", entry.id);
            assert!(
                !old(&entry.face(FaceKind::Base).text),
                "{} base face spells the faction with an h",
                entry.id
            );
            assert!(
                !old(&entry.face(FaceKind::Radiant).text),
                "{} radiant face spells the faction with an h",
                entry.id
            );
        }
        let table = sidecar(chinese_json(), "crates/cards/chinese.json");
        for (id, entry) in &table {
            for field in ["name", "base", "radiant"] {
                let text = entry.get(field).and_then(Value::as_str).unwrap_or("");
                assert!(!old(text), "{id} chinese {field} spells the faction with an h");
            }
        }
    }
}

mod the_catalyst_prime_and_acclaimed_tags_spec_5_7_8_6_8_7_patch_v0_2_y {
    use super::*;

    fn tagged(tag: Tag) -> Vec<String> {
        let mut ids: Vec<String> = entries()
            .into_iter()
            .filter(|entry| entry.tags.contains(&tag))
            .map(|entry| entry.id.clone())
            .collect();
        ids.sort();
        ids
    }

    fn hyphenated_prime(text: &str) -> bool {
        text.match_indices("-Prime").any(|(at, found)| {
            !text[at + found.len()..].bytes().next().is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
    }

    #[test]
    fn tags_classic_plus_38_solarius_and_46_felinor_flagbearer_meditative_45_49_and_91_and_meditative_plus_16_catalyst_and_no_other_entry()
     {
        assert_eq!(
            tagged(Tag::Catalyst),
            [
                // R9249052: the rewrites of FvH #78 and C+ #46.
                strings(&["battlegrounds-003", "battlegrounds-008"]),
                strings(&["classicplus-038", "classicplus-046"]),
                // FvH's #74, #78, #98.
                landed(&["felinorsvshumans-074", "felinorsvshumans-078", "felinorsvshumans-098"]),
                strings(&["meditative-045", "meditative-049", "meditative-091"]),
                landed(&["meditativeplus-016"]),
                // S #147.
                landed(&["stinkyscape-147"]),
                // R3535000: S+ #4 Profe Yates, whose Death shuffles in its #4.1 Prime (R4440004).
                landed(&["stinkyscapeplus-004"]),
                // R5865100: VG #79 and #80.
                landed(&["vainglorious-079", "vainglorious-080"])
            ]
            .concat()
        );
    }

    #[test]
    fn tags_the_prime_tokens_prime_each_named_its_catalyst_s_name_and_a_spaced_prime_and_no_other_entry() {
        assert_eq!(
            tagged(Tag::Prime),
            [
                strings(&["classicplus-038-1", "classicplus-046-1"]),
                // R5235000: FvH's #74.1, #78.1, #98.1.
                landed(&["felinorsvshumans-074-1", "felinorsvshumans-078-1", "felinorsvshumans-098-1"]),
                strings(&["meditative-045-1", "meditative-049-1", "meditative-091-1"]),
                landed(&["meditativeplus-016-1"]),
                // S #147.1.
                landed(&["stinkyscape-147-1"]),
                // S+ #4.1.
                landed(&["stinkyscapeplus-004-1"]),
                // R5865100: VG #79.1, #80.1 and #80.1's own Prime, #80.2.
                landed(&["vainglorious-079-1", "vainglorious-080-1", "vainglorious-080-2"])
            ]
            .concat()
        );
        // Every entry named "<card> Prime" carries the tag, each the token its Catalyst defines: M #49.1 is
        // YileGPT Prime.
        let mut named: Vec<String> = entries()
            .into_iter()
            // IA #166 Aegis Prime names no card: a Unit of the Firewall doctrine, no Catalyst's token.
            .filter(|entry| entry.name.ends_with(" Prime") && entry.id != "infiniteassault-166")
            .map(|entry| entry.id.clone())
            .collect();
        named.sort();
        assert_eq!(named, tagged(Tag::Prime), "entries named <card> Prime");
        for id in tagged(Tag::Prime) {
            let prime = CATALOG.get(id.as_str());
            // R5865100: VG #80.2 is #80.1's Prime, a Prime of the Catalyst VG #80's Prime.
            let catalyst = CATALOG.get(match id.as_str() {
                "vainglorious-080-2" => "vainglorious-080",
                _ => id.strip_suffix("-1").unwrap_or(id.as_str()),
            });
            assert_eq!(prime.map(|entry| entry.token), Some(true), "{id}");
            assert!(catalyst.is_some_and(|entry| entry.tags.contains(&Tag::Catalyst)), "{id}");
            // The designer named M #91.1 Windfurious Prime, not "Windfast Prime".
            if let Some(name) = match id.as_str() {
                "meditative-091-1" => Some("Windfurious Prime"),
                "vainglorious-080-2" => Some("Yile, Mechanical Anomaly Prime Prime"),
                _ => None,
            } {
                assert_eq!(prime.map(|entry| entry.name.clone()), Some(name.to_string()), "{id}");
                continue;
            }
            assert_eq!(
                prime.map(|entry| entry.name.clone()),
                Some(format!("{} Prime", catalyst.map_or("?", |entry| entry.name.as_str()))),
                "{id}"
            );
        }
        // #322 spaces both: no name or face text writes a hyphenated Prime.
        let hyphenated: Vec<String> = entries()
            .into_iter()
            .filter(|entry| {
                [&entry.name, &entry.base.text, &entry.radiant.text].iter().any(|text| hyphenated_prime(text))
            })
            .map(|entry| entry.id.clone())
            .collect();
        assert_eq!(hyphenated, Vec::<String>::new());
    }

    #[test]
    fn tags_classic_80_boom_big_max_classic_plus_37_wardrum_and_meditative_49_yilegpt_and_yilegpt_prime_acclaimed_and_no_other_entry()
     {
        // §8.8 rows 49 and 49.1 print the tag on YileGPT and its Prime (the designer's "Acclaimed"), not on
        // Yile's Virus or AI Girlfriend.
        assert_eq!(
            tagged(Tag::Acclaimed),
            [
                strings(&["classic-080", "classicplus-037"]),
                // FvH's #74, #74.1, #107.
                landed(&["felinorsvshumans-074", "felinorsvshumans-074-1", "felinorsvshumans-107"]),
                strings(&["meditative-049", "meditative-049-1"]),
                // S's nine.
                landed(&[
                    "stinkyscape-006",
                    "stinkyscape-026",
                    "stinkyscape-037",
                    "stinkyscape-087",
                    "stinkyscape-088",
                    "stinkyscape-109",
                    "stinkyscape-110",
                    "stinkyscape-111",
                    "stinkyscape-115",
                ]),
                // S+'s #4, #5, #61, #4.1.
                landed(&[
                    "stinkyscapeplus-004",
                    "stinkyscapeplus-004-1",
                    "stinkyscapeplus-005",
                    "stinkyscapeplus-061"
                ]),
                // VG's #36, #38, #69, #80, #80.1, #80.2, as the designer's v5 prints them (R5865100).
                landed(&[
                    "vainglorious-036",
                    "vainglorious-038",
                    "vainglorious-069",
                    "vainglorious-080",
                    "vainglorious-080-1",
                    "vainglorious-080-2"
                ]),
                // VG's #179 Miho Main, as the complete list prints it (R7758000).
                landed(&["vainglorious-179"]),
                // VG+ #2 Bo Knows Vainglorious (R9663000).
                landed(&["vaingloriousplus-002"]),
            ]
            .concat()
        );
    }
}

mod the_tags_issue_1837_moves_r1837000 {
    use super::*;

    fn tagged(tag: Tag) -> Vec<String> {
        let mut ids: Vec<String> = entries()
            .into_iter()
            .filter(|entry| entry.tags.contains(&tag))
            .map(|entry| entry.id.clone())
            .collect();
        ids.sort();
        ids
    }

    const FELINOR_COMPANION: &str = "felinorsvshumans-057-3";
    const FELINOR_COMPANION_SUMMONS: [&str; 3] =
        ["felinorsvshumans-057-4", "felinorsvshumans-057-5", "felinorsvshumans-057-6"];

    #[test]
    fn r1837000_tags_core_100_terminus_classic_90_quest_classic_plus_32_otherworldly_its_three_tokens_other_origins_and_core_26_to_29_jelly_bean_and_no_other_entry()
     {
        // R1857000: and S's #4 Terminus tokens, #7, #112 (Quest), #10 to #12 (Otherworldly) and their Other-Origins
        // tokens.
        assert_eq!(
            tagged(Tag::Terminus),
            [
                strings(&["core-100"]),
                // FvH's #82.
                landed(&["felinorsvshumans-082"]),
                // PB's #37 Flipside and #38 Curtain Call.
                strings(&["puzzlebox-037", "puzzlebox-038"]),
                landed(&[
                    "stinkyscape-004-1",
                    "stinkyscape-004-2",
                    "stinkyscape-004-3",
                    "stinkyscape-004-4",
                    "stinkyscape-004-5",
                    "stinkyscape-004-6",
                ]),
                // S+'s #77–#80, #89 and four `#Token`s.
                landed(&[
                    "stinkyscapeplus-077",
                    "stinkyscapeplus-078",
                    "stinkyscapeplus-079",
                    "stinkyscapeplus-080",
                    "stinkyscapeplus-089",
                    "stinkyscapeplus-t-alnilam",
                    "stinkyscapeplus-t-supernova",
                    "stinkyscapeplus-t-tears-of-the-kwzki-tree",
                    "stinkyscapeplus-t-the-enigmata",
                ]),
                landed(&["stinkyscapeplusplus-039"]),
                // VG's #96.2 Heir of the Last Light, a Terminus token (R7758000).
                landed(&["vainglorious-096-2"]),
                // VG+'s False Vacuum, a Terminus token (R9663000).
                landed(&["vaingloriousplus-t-false-vacuum"]),
            ]
            .concat()
        );
        assert_eq!(
            tagged(Tag::Quest),
            [
                strings(&["classic-090"]),
                landed(&["stinkyscape-007", "stinkyscape-112"]),
                // VG's #96, #121, #199, #200 and #215 (R7758000).
                landed(&[
                    "vainglorious-096",
                    "vainglorious-121",
                    "vainglorious-199",
                    "vainglorious-200",
                    "vainglorious-215",
                ]),
            ]
            .concat()
        );
        assert_eq!(
            tagged(Tag::Otherworldly),
            [
                strings(&["classicplus-032"]),
                // FvH's #57, #72.
                landed(&["felinorsvshumans-057", "felinorsvshumans-072"]),
                landed(&["stinkyscape-010", "stinkyscape-011", "stinkyscape-012"]),
                // R5865100: VG #78 and #81.
                landed(&["vainglorious-078", "vainglorious-081"]),
                // R9663000: VG+ #22.
                landed(&["vaingloriousplus-022"])
            ]
            .concat()
        );
        assert_eq!(
            tagged(Tag::OtherOrigins),
            [
                strings(&["classicplus-032-1", "classicplus-032-2", "classicplus-032-3"]),
                // FvH: #57's three, #57.3's three, #72's three.
                landed(&[
                    "felinorsvshumans-057-1",
                    "felinorsvshumans-057-2",
                    "felinorsvshumans-057-3",
                    "felinorsvshumans-057-4",
                    "felinorsvshumans-057-5",
                    "felinorsvshumans-057-6",
                    "felinorsvshumans-072-1",
                    "felinorsvshumans-072-2",
                    "felinorsvshumans-072-3",
                ]),
                landed(&[
                    "stinkyscape-010-1",
                    "stinkyscape-010-2",
                    "stinkyscape-010-3",
                    "stinkyscape-011-1",
                    "stinkyscape-011-2",
                    "stinkyscape-011-3",
                    "stinkyscape-012-1",
                    "stinkyscape-012-2",
                    "stinkyscape-012-3",
                ]),
                // R5865100: VG #78's three and #81's five, #81.2 from #81.1.
                landed(&[
                    "vainglorious-078-1",
                    "vainglorious-078-2",
                    "vainglorious-078-3",
                    "vainglorious-081-1",
                    "vainglorious-081-2",
                    "vainglorious-081-3",
                    "vainglorious-081-4",
                    "vainglorious-081-5",
                    // R9652008.
                    "vainglorious-097-2",
                ]),
                // R9663000: VG+ #22's three.
                landed(&["vaingloriousplus-022-1", "vaingloriousplus-022-3", "vaingloriousplus-022-4"])
            ]
            .concat()
        );
        assert_eq!(
            tagged(Tag::JellyBean),
            [
                strings(&["core-026", "core-027", "core-028", "core-029"]),
                // S+'s #69 (#69.1 Sweet Essence lost the tag in issue #5691, R5691005).
                landed(&["stinkyscapeplus-069"]),
                landed(&["stinkyscapeplusplus-025"]),
                landed(&["traininggrounds-027", "traininggrounds-050"]),
                landed(&["vainglorious-014", "vainglorious-112"]),
            ]
            .concat()
        );
        // A Jelly Bean is a card named one; each Other-Origins card is a token an Otherworldly card adds, its
        // maker named: Otherworldly Removal's three and each of S #10 to #12's three (maker: the card whose
        // number the token's carries). S++ #25, Jelly Bean Crumb, and VG #14, Teleport Beans (R5865100), and VG #112,
        // Level Juice (R7758000), carry the tag under another name.
        let mut beans: Vec<String> = entries()
            .into_iter()
            .filter(|entry| {
                entry.name.ends_with("Jelly Bean")
                    || entry.id == "stinkyscapeplusplus-025"
                    || entry.id == "vainglorious-014"
                    || entry.id == "vainglorious-112"
            })
            .map(|entry| entry.id.clone())
            .collect();
        beans.sort();
        assert_eq!(beans, tagged(Tag::JellyBean));
        for id in tagged(Tag::OtherOrigins) {
            assert_eq!(CATALOG.get(id.as_str()).map(|entry| entry.token), Some(true), "{id}");
            let number_of =
                |id: &str| id.rsplit_once('-').map_or(id.to_string(), |(maker, _)| maker.to_string());
            // R5235000: #57.4 to #57.6 come from #57.3 Felinor Companion, so it names them, and #57 names it.
            let maker_id = if FELINOR_COMPANION_SUMMONS.contains(&id.as_str()) {
                FELINOR_COMPANION.to_string()
            } else if id == "vainglorious-081-2" {
                // R5865100: VG #81.2 Mimicked Elemental comes from #81.1 Mimicked Frost Lich.
                "vainglorious-081-1".to_string()
            } else if id == "vainglorious-097-2" {
                // R9652008: The Mimicked Otherworld makes it, on build-a-companion's id.
                "vainglorious-081".to_string()
            } else {
                number_of(&id)
            };
            let maker = CATALOG.get(maker_id.as_str()).expect("an Other-Origins token's maker");
            assert!(maker.refs.as_ref().is_some_and(|refs| refs.contains(&id)), "{id}");
            let otherworldly_id =
                if maker.tags.contains(&Tag::OtherOrigins) { number_of(&maker_id) } else { maker_id.clone() };
            let otherworldly = CATALOG.get(otherworldly_id.as_str());
            assert!(
                otherworldly.is_some_and(|entry| entry.tags.contains(&Tag::Otherworldly)),
                "{otherworldly_id}"
            );
        }
        assert_eq!(
            CATALOG.get("classic-090").map(|entry| entry.tags.clone()),
            Some(vec![Tag::Quickdraw, Tag::Quest])
        );
    }

    #[test]
    fn r1837000_felinor_feelings_and_friend_of_felinors_are_no_felinors_and_no_field_spell_is_a_fruit() {
        for id in ["classic-032", "core-062", "classicplus-063", "classicplus-068"] {
            assert_eq!(CATALOG.get(id).map(|entry| entry.tags.clone()), Some(Vec::new()), "{id}");
        }
        let fruit_field_spells: Vec<String> = tagged(Tag::Fruit)
            .into_iter()
            .filter(|id| CATALOG.get(id.as_str()).is_some_and(|entry| entry.type_ == T::FieldSpell))
            .collect();
        assert_eq!(fruit_field_spells, Vec::<String>::new());
        assert!(CATALOG.get("core-t-felinor").is_some_and(|entry| entry.tags.contains(&Tag::Felinor)));
    }
}

mod every_entry_has_a_radiant_face_of_its_own_spec_5_2_r276 {
    use super::*;

    #[test]
    fn gives_no_entry_a_radiant_face_identical_to_its_base_face_the_five_that_had_none_included() {
        // R349: a card with no Radiant form has the fallback as its Radiant face, doubling its stats
        // (`layers::worn_stats_override`), so it alone may read alike; marked, and only a Unit. Text is read
        // with its `params` filled in (B3.4 rule 5).
        let printed = |entry: &CardDef, face: FaceKind| -> Value {
            let mut printed = json(entry.face(face));
            if let Some(object) = printed.as_object_mut() {
                object.insert("text".to_string(), Value::from(fill_params(entry, face, None)));
            }
            printed
        };
        // R674: Glitch is blank on both faces, the one exempt entry.
        let same: Vec<String> = entries()
            .into_iter()
            .filter(|entry| {
                entry.radiant_fallback != Some(true)
                    && entry.id != GLITCH_DEF_ID
                    && printed(entry, FaceKind::Radiant) == printed(entry, FaceKind::Base)
            })
            .map(|entry| format!("{} (#{}) radiant is a copy of base", entry.id, entry.index))
            .collect();
        assert_eq!(same, Vec::<String>::new(), "entries whose radiant face is identical to base");
        let fallbacks: Vec<String> = entries()
            .into_iter()
            .filter(|entry| entry.radiant_fallback == Some(true))
            .map(|entry| entry.id.clone())
            .collect();
        assert_eq!(
            fallbacks,
            [strings(&["core-t-ghoul"]), landed(&["stinkyscape-t-dormant-starship"])].concat()
        );
    }
}

mod no_face_prints_taunt_beside_indestructible_spec_6_1_r347 {
    use super::*;

    // R347 keeps Taunt off an Indestructible unit, so no face prints both (Keymaster Keenus, M #65, R1084,
    // prints Equip and an Aura, R781004).
    #[test]
    fn r347_r1084_no_unit_face_prints_both() {
        let both: Vec<String> = entries()
            .into_iter()
            .filter(|entry| entry.type_ == CardType::Unit)
            .flat_map(|entry| {
                [(FaceKind::Base, &entry.base), (FaceKind::Radiant, &entry.radiant)].into_iter().filter_map(
                    move |(face, printed)| {
                        let kinds: Vec<KeywordKind> =
                            printed.keywords.iter().map(|keyword| keyword.kind()).collect();
                        (kinds.contains(&KeywordKind::Taunt) && kinds.contains(&KeywordKind::Indestructible))
                            .then(|| format!("{} {face}", entry.id))
                    },
                )
            })
            .collect();
        assert!(both.is_empty(), "{both:?}");
    }
}

mod every_entry_printed_in_chinese_is_cn_r1176000 {
    use super::*;

    fn is_han(c: char) -> bool {
        matches!(
            c,
            '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{20000}'..='\u{3134f}'
        )
    }

    // R1176000: a card printed in Chinese (a Han character in its name or a face) gets the CN tag; a card
    // translated in a game is CN by its flag (`query::tags_of`).
    #[test]
    fn r1176000_every_entry_with_a_han_character_in_its_name_or_text_has_the_cn_tag() {
        let printed: Vec<&CardDef> = entries()
            .into_iter()
            .filter(|entry| {
                [&entry.name, &entry.base.text, &entry.radiant.text]
                    .iter()
                    .any(|text| text.chars().any(is_han))
            })
            .collect();
        assert!(printed.iter().any(|entry| entry.id == "meditative-032"));
        let missing: Vec<&str> = printed
            .iter()
            .filter(|entry| !entry.tags.contains(&Tag::Cn))
            .map(|entry| entry.id.as_str())
            .collect();
        assert!(missing.is_empty(), "printed in Chinese without the CN tag: {missing:?}");
    }
}

/// R4285001: the Starship Pieces lost Equip: no entry prints both, and the 53 that did keep Starship Piece.
#[test]
fn r4285001_no_entry_prints_both_starship_piece_and_equip() {
    let prints =
        |face: &CardFace, kind: KeywordKind| face.keywords.iter().any(|keyword| keyword.kind() == kind);
    let both: Vec<&str> = CATALOG
        .values()
        .filter(|def| {
            [&def.base, &def.radiant]
                .into_iter()
                .any(|face| prints(face, KeywordKind::StarshipPiece) && prints(face, KeywordKind::Equip))
        })
        .map(|def| def.id.as_str())
        .collect();
    assert_eq!(both, Vec::<&str>::new());
    let pieces = CATALOG
        .values()
        .filter(|def| {
            prints(&def.base, KeywordKind::StarshipPiece) && prints(&def.radiant, KeywordKind::StarshipPiece)
        })
        .count();
    assert!(pieces >= 53, "{pieces}");
}

/// R4751000: Overload (X) is the printed name of the next-turn mana loss on both faces of the 13 cards, none
/// the old "mana next turn" / "less mana".
#[test]
fn r4751000_overload_is_the_printed_name_of_the_next_turn_mana_loss() {
    for id in [
        "core-002",
        "core-021",
        "meditative-018",
        "meditative-019",
        "meditative-022-1",
        "meditative-082",
        "meditative-089",
        "stinkyscape-117",
        "stinkyscape-118",
        "traininggrounds-052",
        "stinkyscapeplus-056",
        "stinkyscapeplus-072",
        "vainglorious-078-1",
    ] {
        let def = &CATALOG[id];
        for face in [&def.base, &def.radiant] {
            assert!(face.text.contains("Overload"), "{id}");
            assert!(!face.text.contains("mana next turn"), "{id}: {}", face.text);
            assert!(!face.text.contains("less mana"), "{id}: {}", face.text);
        }
    }
}

/// R8851000: the tags issue #8851 took off every card; a query that needs one of these groups lists its ids.
#[test]
fn r8851000_no_card_carries_a_removed_tag() {
    let removed = [
        Tag::AutomaAlpha,
        Tag::AutomaBeta,
        Tag::AutomaGamma,
        Tag::AutomaDelta,
        Tag::AutomaZeta,
        Tag::AutomaOmega,
        Tag::Faction,
        Tag::Paperclip,
        Tag::RollLock,
        Tag::WarDoctrine,
        Tag::Minion,
    ];
    for def in CATALOG.values() {
        for tag in removed {
            assert!(!def.tags.contains(&tag), "{} carries {tag}", def.id);
            // R8851001: nor does its text name one, card names ("Faction: ETHICS") aside.
            let name = tag.as_str();
            if name.starts_with("Automa") || name == "War Doctrine" {
                for face in [&def.base, &def.radiant] {
                    assert!(!face.text.contains(name), "{} names {tag}", def.id);
                }
            }
        }
    }
}

/// R10226000: Fleet is on every Unit with Starship Piece on either face; neither tag is tribal, on a Human or a
/// Felinor but Starfleet Commander, or on a frozen copy; and every other tag a card prints stands beside it.
#[test]
fn r10226000_beast_and_fleet_mark_units_and_are_no_tribes() {
    for tag in [Tag::Beast, Tag::Fleet] {
        assert!(!TRIBAL_TAGS.contains(&tag), "{tag} is no tribe");
    }
    let marked = |def: &CardDef| def.tags.contains(&Tag::Beast) || def.tags.contains(&Tag::Fleet);
    for def in CATALOG.values() {
        let piece = [&def.base, &def.radiant]
            .iter()
            .any(|face| face.keywords.iter().any(|keyword| keyword.kind() == KeywordKind::StarshipPiece));
        if def.type_ == CardType::Unit && piece {
            assert!(def.tags.contains(&Tag::Fleet), "{} is a Starship Piece", def.id);
        }
        if !marked(def) {
            continue;
        }
        assert_eq!(def.type_, CardType::Unit, "{}", def.id);
        assert!(
            !def.tags.contains(&Tag::Legacy) && !def.tags.contains(&Tag::Plagiarized),
            "{} is a frozen copy",
            def.id
        );
        if def.tags.contains(&Tag::Human) || def.tags.contains(&Tag::Felinor) {
            assert_eq!(def.name, "Starfleet Commander", "{}", def.id);
            assert_eq!(def.tags, [Tag::Human, Tag::Fleet], "{}", def.id);
        }
    }
    let both: Vec<&str> = CATALOG
        .values()
        .filter(|def| def.tags.contains(&Tag::Beast) && def.tags.contains(&Tag::Fleet))
        .map(|def| def.id.as_str())
        .collect();
    assert_eq!(both, ["stinkyscapeplus-161"], "Space Invader alone is both");
}

/// R10226000: the Units that carried Swarm before issue #7619 (R7619000), its two Humans aside, are Beasts.
#[test]
fn r10226000_the_former_swarm_units_are_beasts() {
    for id in [
        "stinkyscape-091",
        "stinkyscape-092",
        "stinkyscapeplus-002",
        "stinkyscapeplus-003",
        "stinkyscapeplus-027",
        "stinkyscapeplus-027-1",
        "stinkyscapeplus-083",
        "stinkyscapeplus-086",
        "stinkyscapeplus-088",
        "stinkyscapeplus-092",
        "stinkyscapeplus-093",
        "stinkyscapeplus-101",
        "stinkyscapeplus-142-2",
        "stinkyscapeplus-161",
    ] {
        assert!(CATALOG[id].tags.contains(&Tag::Beast), "{id}");
    }
}
