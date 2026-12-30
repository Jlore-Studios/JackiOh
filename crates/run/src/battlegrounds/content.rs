//! Battlegrounds' content as data: the entries of `content/*.json` over cards the catalog already has, and the
//! shop rules they are written in (BG4). `rules` interprets them.

use std::collections::BTreeMap;

use jackioh_engine::catalog::registered_catalog;
use jackioh_engine::config::SKIRMISH_LACKS;
use jackioh_engine::skirmish::FaceNumbers;
use jackioh_engine::wire::{
    AttackHealth, CardDef, CardFace, FaceKind, Keyword, KeywordKind, Tag, fill_params,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::combat::WarbandPerk;
use crate::config::{BG_AUGMENT_WEIGHT, BG_FUSE_COPIES, BG_RADIANT_FACTOR, BG_UNIT_PRICE};

/// BG4: the five tribes, all in every game, and All: a Unit of every one (R9946000).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
pub enum BgTribe {
    Human,
    Felinor,
    Plagiarized,
    Fleet,
    Beast,
    All,
}

pub const BG_TRIBES: [BgTribe; 5] = [
    BgTribe::Human,
    BgTribe::Felinor,
    BgTribe::Plagiarized,
    BgTribe::Fleet,
    BgTribe::Beast,
];

impl BgTribe {
    /// The tag a combat grants for it, which scripts read; none for Fleet and Beast, whose tags no script asks for
    /// (R9251001), and none for All.
    pub fn tag(self) -> Option<Tag> {
        match self {
            BgTribe::Human => Some(Tag::Human),
            BgTribe::Felinor => Some(Tag::Felinor),
            BgTribe::Plagiarized => Some(Tag::Plagiarized),
            BgTribe::Fleet | BgTribe::Beast | BgTribe::All => None,
        }
    }

    /// What an entry's tribes mean for a rule: an All entry is every tribe (R9946000).
    pub fn expand(tribes: &[BgTribe]) -> Vec<BgTribe> {
        if tribes.contains(&BgTribe::All) {
            BG_TRIBES.to_vec()
        } else {
            tribes.to_vec()
        }
    }
}

/// BG8.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BgAugmentTier {
    #[default]
    Silver,
    Gold,
    Prismatic,
}

/// What an augment is about: no offer is all `Economy` or all `Tribe` (BG8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BgAugmentCategory {
    Economy,
    Combat,
    Tribe,
    Backrow,
    Shop,
    Board,
    TradeOff,
    Quest,
    OnDeath,
    Streak,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BgBackrowKind {
    /// Armed for one combat, then gone.
    Trap,
    FieldTrap,
    FieldSpell,
}

/// When a rule runs. `Cry`, `Cast`, `Sold`, `Picked` and `Power` are the source's own moment; the rest are the
/// lobby's or its owner's, heard by every Unit and backrow card on the board, the hero and the augments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BgTrigger {
    /// This Unit is played from hand.
    Cry,
    /// This tavern spell is cast.
    Cast,
    /// This Unit is sold.
    Sold,
    /// This augment is picked.
    Picked,
    /// The hero power is used.
    Power,
    RoundStart,
    /// The shop closes: what a Battlegrounds text calls "End of shop".
    ShopEnd,
    /// You bought a card, which is the event's card.
    Bought,
    /// You played another Unit from hand, which is the event's card.
    FriendPlayed,
    /// You cast a tavern spell from hand.
    SpellCast,
    /// You played a Trap from hand, which is the event's card.
    TrapSet,
    /// You are selling another Unit, which is the event's card.
    FriendSold,
    /// A Unit of yours ate one: the event's card is the eater, which hears it too (R9965003).
    Ate,
    Refreshed,
    TieredUp,
    /// You won, or lost, the combat just fought.
    Won,
    Lost,
    /// A Unit of yours, or of your opponent's, died in the combat just fought: once for each.
    FriendDied,
    EnemyDied,
    /// The warband is built: what these change lasts one combat.
    Combat,
    /// This Unit died in the combat just fought: what `BgEffect::Will` gave it is paid.
    Death,
}

/// Which cards a rule may touch: every field named must hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tribe: Option<BgTribe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub keyword: Option<KeywordKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tier_max: Option<i32>,
    /// Not Radiant yet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub plain: bool,
    /// Has a Cry.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub cry: bool,
    /// Has a tribe.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub tribal: bool,
    /// Is no Token.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub no_token: bool,
    /// Says something `BgEffect::Vanilla` would take from it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub text: bool,
    /// Stands on that lane, from 1, in front.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub lane: Option<i32>,
    /// The Unit on the lane to its right is of this tribe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub right: Option<BgTribe>,
    /// Your shop shows a Unit of its tier or lower.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub in_shop: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BgWho {
    /// The Unit whose rule this is.
    This,
    /// The Unit the player chose.
    Target,
    /// The card the trigger is about.
    Event,
    /// On the lane to its left, to its right, or both, in its own row (R9948002).
    Left,
    Right,
    Adjacent,
    /// Every Unit fielded, in both rows, the source's own included.
    Board,
    /// `Board` without the source.
    Others,
    /// Those that stand in the backrow (R9948000).
    Behind,
    /// Every Unit in hand.
    Hand,
    /// The first Unit the filter takes that fell in the combat just fought, while its player has it.
    FirstFallen,
    /// The first Unit from the left that is not Dormant, on one lane the one in front (R9948002).
    Leftmost,
    /// On the lane to the right of the Unit the player chose.
    TargetRight,
    /// On the lanes beside `FirstFallen`.
    BesideFallen,
}

/// The cards an effect touches: `who` of them, less what `filter` refuses, all or `random` of what is left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgSelect {
    pub who: BgWho,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(as = "Option<BgFilter>", optional))]
    pub filter: BgFilter,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub random: Option<usize>,
}

/// The tiers cards are drawn from, against the tavern's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BgTiers {
    /// Tier 1 to the tavern's tier.
    Tavern,
    /// So many above the tavern's, the top tier at most.
    Above(i32),
    Exactly(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BgKind {
    Unit,
    Spell,
    Backrow,
}

/// The cards a find or a random add draws from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgPick {
    pub kind: BgKind,
    pub tiers: BgTiers,
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(as = "Option<BgFilter>", optional))]
    pub filter: BgFilter,
    /// Only Units you own a copy of or that share a tribe with your board, while any do.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub perfect: bool,
}

/// One thing a rule does. Adding one is a variant here and an arm in `rules::Table::apply`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum BgEffect {
    /// Attack, Health and keywords, for good, or for the one combat of a `Combat` rule.
    Buff {
        to: BgSelect,
        #[serde(default)]
        attack: i32,
        #[serde(default)]
        health: i32,
        #[serde(default)]
        keywords: Vec<Keyword>,
        /// Times the cards played this shop.
        #[serde(default)]
        per_card_played: bool,
    },
    /// One combat keyword it lacks, by the seed (R9968000).
    RandomKeyword {
        to: BgSelect,
    },
    /// Adds to a number each keeps for its script to read in combat (R9252001).
    Remember {
        to: BgSelect,
        key: String,
        n: i32,
    },
    /// So many coins flipped: +1 Attack a heads, +1 Health a tails.
    Flips {
        to: BgSelect,
        n: i32,
    },
    /// Every Unit of the tribe you have or will have has this too, for the rest of the game.
    Standing {
        tribe: BgTribe,
        attack: i32,
        health: i32,
    },
    /// R9965005: `Standing`, for the tribes of each, once for a Unit of several.
    StandingAs {
        to: BgSelect,
        attack: i32,
        health: i32,
    },
    /// R9965002: your Starship has this too, for the rest of the game.
    GrowStarship {
        attack: i32,
        health: i32,
    },
    /// These effects run as your next warband is built, and last that combat.
    NextCombat {
        effects: Vec<BgEffect>,
    },
    Gold {
        n: i32,
    },
    /// Gold at the start of your next round; less, if negative.
    GoldNext {
        n: i32,
    },
    /// Your next refreshes this shop are free.
    FreeRefreshes {
        n: i32,
    },
    /// Your next backrow card costs this much less.
    BackrowLess {
        n: i32,
    },
    Armor {
        min: i32,
        max: i32,
    },
    /// Never below `BG_HEALTH_FLOOR`; Armor does not stop it.
    LoseHealth {
        n: i32,
    },
    /// Halves your Health, rounded up.
    HalveHealth,
    /// Raises the tavern by so many tiers now, free.
    TierUp {
        n: i32,
    },
    /// Pick 1 of `BG_FIND_OPTIONS`, `times` over.
    Find {
        pick: BgPick,
        #[serde(default = "one")]
        times: i32,
        /// Only Units that share a tribe with the target.
        #[serde(default)]
        like_target: bool,
    },
    /// So many of one named card to your hand.
    Add {
        card: String,
        #[serde(default = "one")]
        n: i32,
    },
    AddRandom {
        pick: BgPick,
        #[serde(default = "one")]
        n: i32,
        #[serde(default)]
        radiant: bool,
    },
    /// A plain copy of each to your hand.
    AddCopy {
        to: BgSelect,
    },
    /// A plain copy of a random Unit your last opponent fielded, to your hand.
    AddFoeUnit {
        /// Only Units of your tavern tier or lower.
        #[serde(default)]
        up_to_tavern: bool,
    },
    /// A copy of each as it stands, on your first empty lane. It is Created.
    SummonCopy {
        to: BgSelect,
    },
    MakeRadiant {
        to: BgSelect,
    },
    /// Into a random Unit so many tiers higher, keeping its stat gains.
    Transform {
        to: BgSelect,
        up: i32,
    },
    /// Into the Unit whose rule this is, or else the one the player chose: its stats and keywords, and its place
    /// is empty.
    Fuse {
        to: BgSelect,
    },
    /// R9253004: they leave the game, and the Unit whose rule this is remembers the last of them.
    Eat {
        to: BgSelect,
    },
    /// R9965003: the Unit whose rule this is, or else the one the player chose, eats so many random Units of your
    /// shop and gains their Attack and Health.
    EatInShop {
        #[serde(default = "one")]
        n: i32,
    },
    /// Random targets.
    TriggerCry {
        to: BgSelect,
        #[serde(default = "one")]
        times: i32,
    },
    /// Random tavern spells of your tier or lower, on random targets.
    CastRandom {
        n: i32,
    },
    /// A random Trap of your tier or lower on your first empty slot, hidden from you too.
    ArmTrap,
    /// The event's card gives one letter still missing from `word`, if its name has one. All of them: the
    /// effects run and the word starts again.
    Letter {
        word: String,
        effects: Vec<BgEffect>,
    },
    /// At the start of the round so many from now.
    Later {
        rounds: i32,
        effects: Vec<BgEffect>,
    },
    /// No shop for so many rounds from the next.
    CloseShop {
        rounds: i32,
    },
    /// R9254006: a tavern spell each brings to your hand after every combat it dies in. A Unit has one: a second
    /// takes the first's place.
    Will {
        to: BgSelect,
        card: String,
    },
    /// R9254004: the shop's Unit it is aimed at (`BgRule.in_shop`) is in your next shop too, for so much less.
    Keep {
        less: i32,
    },
    /// R9254000: your warband casts the catalog's Spell `card` as its combat starts. Only where a warband is built:
    /// inside `NextCombat`, or in a `Combat` rule.
    Opening {
        card: String,
        #[serde(default)]
        radiant: bool,
    },
    /// R9255002: its text goes, with the keywords and rules it prints; what it gained stays.
    Vanilla {
        to: BgSelect,
    },
    /// R9255004: into your shop, for the pick of 1 of up to `BG_FIND_OPTIONS` Units of its tier or lower that were
    /// there.
    Trade {
        to: BgSelect,
    },
    /// Pick 1 of these spells, which is cast at once (R9255004).
    CastOne {
        cards: Vec<String>,
    },
}

fn one() -> i32 {
    1
}

/// What must hold for a rule to run; every one listed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum BgCondition {
    /// This Unit died in the combat just fought.
    DiedLast,
    /// This Unit attacked in the combat just fought.
    AttackedLast,
    /// A Unit stands on the lane to its left.
    UnitLeft,
    /// The trigger's card is one of these.
    Event {
        filter: BgFilter,
    },
    Rounds {
        rounds: Vec<i32>,
    },
    /// Every so many combats lost in a row.
    LossesInRow {
        n: i32,
    },
}

/// A rule that runs once, for the source's whole time in the game or each shop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BgOnce {
    Game,
    Shop,
}

/// BG4: one shop rule.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgRule {
    pub on: BgTrigger,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgCondition>>", optional))]
    pub when: Vec<BgCondition>,
    /// The Unit on your board the player chooses for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub target: Option<BgFilter>,
    /// Only every so many times.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub every: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub once: Option<BgOnce>,
    pub effects: Vec<BgEffect>,
    /// `target` is a Unit of the shop, not of your board.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub in_shop: bool,
    /// Only the first so many times.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub most: Option<i32>,
}

/// What a hero power, an augment or a card in the backrow changes for as long as you have it, read where the rule it
/// bends is played.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum BgPassive {
    /// Units each shop shows, more or fewer.
    ShopUnits {
        n: i32,
    },
    /// What every Unit in your shops has more.
    ShopBuff {
        attack: i32,
        health: i32,
    },
    /// The first Trap bought each shop is free.
    FreeTrap,
    /// The nth Unit bought each shop is free.
    FreeUnit {
        nth: i32,
    },
    /// Unspent gold kept for the next round.
    KeepGold {
        max: i32,
    },
    TierUpLess {
        n: i32,
    },
    /// The first Unit of each shop shares a tribe with your leftmost Unit, and costs so much less when it does.
    SharedTribe {
        less: i32,
    },
    /// One Unit of each shop is one tier above your tavern.
    TierAbove,
    /// Units up to a tier fuse from fewer copies.
    FuseFrom {
        copies: usize,
        tier_max: i32,
    },
    /// The first Unit sold each shop pays its tier and this.
    SaleByTier {
        extra: i32,
    },
    /// Your Field Spells and Field Traps are Radiant.
    RadiantFields,
    /// From so many wins in a row: the first `refreshes` of each shop cost less. The number is there because a
    /// refresh for nothing without end is gold without end.
    WinningStreak {
        from: i32,
        refresh_less: i32,
        refreshes: i32,
    },
    /// R9254005: what your Units and backrow cards do on `Cry`, `ShopEnd`, `Combat` or `Death` happens so many
    /// more times.
    Again {
        on: BgTrigger,
        times: i32,
    },
    /// R9255000: your warband has it.
    Perk {
        perk: WarbandPerk,
    },
    /// The perk `WarbandPerk::StartDamage` of `n`, and of `later` from that round.
    StartDamage {
        n: i32,
        from: i32,
        later: i32,
    },
    /// Your Starship starts a combat holding this Unit, X/X for your tavern's tier.
    Starship {
        card: String,
    },
    /// The leftmost Unit in your hand fights beneath the one on your lane 1.
    Bunk,
    /// R9255003: every Unit on your board and in your hand is of every tribe.
    EveryTribe,
}

/// How many copies of a Unit of `tier` fuse into a Radiant one under `passives` (R9249002): the fewest
/// `FuseFrom` count covering the tier, else `BG_FUSE_COPIES`.
pub(super) fn copies_to_fuse(passives: &[BgPassive], tier: i32) -> usize {
    passives
        .iter()
        .filter_map(|passive| match passive {
            BgPassive::FuseFrom { copies, tier_max } if tier <= *tier_max => Some(*copies),
            _ => None,
        })
        .min()
        .unwrap_or(BG_FUSE_COPIES)
}

/// A Unit's price falls by `less` for each other Unit of `tribe` you field, to 0 at least.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgDiscount {
    pub less: i32,
    pub tribe: BgTribe,
}

/// BG4: a Unit of the mode, over an existing card's art, name and engine script.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgUnit {
    pub id: String,
    pub name: String,
    /// The catalog id whose art, name and combat script it wears.
    pub def: String,
    pub tier: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgTribe>>", optional))]
    pub tribes: Vec<BgTribe>,
    pub attack: i32,
    pub health: i32,
    /// Its keywords on its base face, for the shop's rules; combat reads the card's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Keyword>>", optional))]
    pub keywords: Vec<Keyword>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Keyword>>", optional))]
    pub radiant_keywords: Vec<Keyword>,
    /// The ones its card does not print, handed to the combat.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Keyword>>", optional))]
    pub extra_keywords: Vec<Keyword>,
    pub text: String,
    pub radiant_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub price: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub discount: Option<BgDiscount>,
    /// Rounds it sits out after it is played.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub dormant: i32,
    /// What it has for each tavern spell its player cast this game, as many times as its stats on a Radiant face
    /// (R9253005).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub per_spell: Option<AttackHealth>,
    /// Never in the pool, a shop or a find: only what adds it by name gives it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub token: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgRule>>", optional))]
    pub rules: Vec<BgRule>,
    /// Its Radiant face's rules, `rules` when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiant_rules: Option<Vec<BgRule>>,
    /// R9965006: what its script is expected to leave you for good after a combat, twice as much when Radiant. Only
    /// the bots read it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgEffect>>", optional))]
    pub leaves: Vec<BgEffect>,
    /// R9966001: how much of the enemy's best Unit it takes out of a fight, in percent, however big that is. The bots
    /// price it by that.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub trick: i32,
}

fn is_zero(n: &i32) -> bool {
    *n == 0
}

/// BG6.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgSpell {
    pub id: String,
    pub name: String,
    pub def: String,
    pub tier: i32,
    pub price: i32,
    pub text: String,
    /// As `BgUnit::token`; nor is it cast at random (R9251005).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(as = "Option<bool>", optional))]
    pub token: bool,
    pub rules: Vec<BgRule>,
    /// As `BgUnit::trick`.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub trick: i32,
}

/// BG5.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgBackrow {
    pub id: String,
    pub name: String,
    pub def: String,
    pub kind: BgBackrowKind,
    pub tier: i32,
    pub price: i32,
    pub text: String,
    pub radiant_text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgRule>>", optional))]
    pub rules: Vec<BgRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiant_rules: Option<Vec<BgRule>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgPassive>>", optional))]
    pub passives: Vec<BgPassive>,
    /// Its Radiant face's passives, `passives` when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub radiant_passives: Option<Vec<BgPassive>>,
    /// As `BgUnit::trick`.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub trick: i32,
}

/// BG7. `price` is absent for a passive power, whose rules and passives always hold.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgPower {
    pub name: String,
    pub text: String,
    /// The pictogram `bgIcons.tsx` draws for it, distinct across powers.
    pub icon: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub price: Option<i32>,
    /// Usable once every so many rounds.
    #[serde(default = "one")]
    pub every: i32,
    /// Uses a game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub uses: Option<i32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgRule>>", optional))]
    pub rules: Vec<BgRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgPassive>>", optional))]
    pub passives: Vec<BgPassive>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgHero {
    pub id: String,
    pub name: String,
    /// The card whose art it wears.
    pub def: String,
    pub armor: i32,
    pub power: BgPower,
}

/// What an augment's number follows (R9949000).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub enum BgGrowth {
    /// The tavern's tier.
    Tier,
    /// The combats won this game.
    Wins,
    /// Those won, or lost, in a row now.
    WinsInRow,
    LossesInRow,
}

/// An augment's number, which its rules and passives are multiplied by (`grow`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgScale {
    pub with: BgGrowth,
    /// The number at tier 1, or with no such combat yet, and at one more each; the last from there on.
    pub n: Vec<i32>,
}

/// BG8.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BgAugment {
    pub id: String,
    pub name: String,
    /// The pictogram `bgIcons.tsx` draws for it, distinct across augments.
    pub icon: String,
    pub tier: BgAugmentTier,
    pub category: BgAugmentCategory,
    pub text: String,
    /// The rounds it may be offered on.
    pub rounds: Vec<i32>,
    /// The one tribe a `Tribe` augment is for, if one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub tribe: Option<BgTribe>,
    /// How often it is drawn against another of its tier, which has `BG_AUGMENT_WEIGHT`.
    #[serde(default = "usual_weight", skip_serializing_if = "is_usual_weight")]
    #[cfg_attr(feature = "ts", ts(as = "Option<i32>", optional))]
    pub weight: i32,
    /// What `{n}` in its text and the numbers of its rules and passives grow by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub scale: Option<BgScale>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgRule>>", optional))]
    pub rules: Vec<BgRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<BgPassive>>", optional))]
    pub passives: Vec<BgPassive>,
}

fn usual_weight() -> i32 {
    BG_AUGMENT_WEIGHT
}

fn is_usual_weight(weight: &i32) -> bool {
    *weight == BG_AUGMENT_WEIGHT
}

/// Everything a lobby deals from, by id. An id is one card's across Units, tavern spells and backrow cards.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(export, export_to = "../../../apps/web/src/wire/generated/")
)]
#[serde(rename_all = "camelCase")]
pub struct BgContent {
    pub units: BTreeMap<String, BgUnit>,
    pub spells: BTreeMap<String, BgSpell>,
    pub backrow: BTreeMap<String, BgBackrow>,
    pub heroes: BTreeMap<String, BgHero>,
    pub augments: BTreeMap<String, BgAugment>,
}

impl BgRule {
    /// Whether how often it has come up is kept.
    pub fn counts(&self) -> bool {
        self.every.is_some() || self.once.is_some() || self.most.is_some()
    }
}

impl BgContent {
    /// The Unit whose combat body is the catalog card `def`.
    pub fn unit_of_def(&self, def: &str) -> Option<&BgUnit> {
        self.units.values().find(|unit| unit.def == def)
    }
}

impl BgUnit {
    pub fn stats(&self, radiant: bool) -> (i32, i32) {
        let factor = if radiant { BG_RADIANT_FACTOR } else { 1 };
        (factor * self.attack, factor * self.health)
    }

    pub fn numbers(&self) -> FaceNumbers {
        let [base, radiant] = [false, true].map(|radiant| {
            let (attack, health) = self.stats(radiant);
            AttackHealth { attack, health }
        });
        FaceNumbers { base, radiant }
    }

    pub fn rules_of(&self, radiant: bool) -> &[BgRule] {
        face_rules(&self.rules, self.radiant_rules.as_deref(), radiant)
    }

    pub fn text_of(&self, radiant: bool) -> &str {
        if radiant { &self.radiant_text } else { &self.text }
    }

    pub fn price(&self) -> i32 {
        self.price.unwrap_or(BG_UNIT_PRICE)
    }

    pub fn has_cry(&self) -> bool {
        self.rules.iter().any(|rule| rule.on == BgTrigger::Cry)
    }
}

impl BgBackrow {
    pub fn rules_of(&self, radiant: bool) -> &[BgRule] {
        face_rules(&self.rules, self.radiant_rules.as_deref(), radiant)
    }

    pub fn passives_of(&self, radiant: bool) -> &[BgPassive] {
        face_rules(&self.passives, self.radiant_passives.as_deref(), radiant)
    }
}

fn face_rules<'a, T>(base: &'a [T], radiant_rules: Option<&'a [T]>, radiant: bool) -> &'a [T] {
    match radiant_rules {
        Some(rules) if radiant => rules,
        _ => base,
    }
}

/// The Units' files, one a tribe (a Unit of two tribes is in its first's) and one for the tribeless.
pub(super) const UNIT_FILES: [&str; 6] = [
    include_str!("content/units/human.json"),
    include_str!("content/units/felinor.json"),
    include_str!("content/units/plagiarized.json"),
    include_str!("content/units/fleet.json"),
    include_str!("content/units/beast.json"),
    include_str!("content/units/tribeless.json"),
];
pub(super) const BACKROW_FILE: &str = include_str!("content/backrow.json");

/// Keywords that mean nothing in this mode, so no entry has them.
pub(super) const IDLE_KEYWORDS: [&str; 6] = [
    "Can't Defend",
    "Stack",
    "Tradable",
    "Flashback",
    "Brittle",
    "Crater",
];

/// Whether no entry has it: idle, or a keyword no card has in this mode (R9944000).
pub(super) fn is_unused(kind: KeywordKind) -> bool {
    IDLE_KEYWORDS.contains(&kind.as_str()) || SKIRMISH_LACKS.contains(&kind)
}

/// The entries as their files write them.
pub(super) fn written(files: &[&str]) -> Vec<Map<String, Value>> {
    files
        .iter()
        .flat_map(|file| {
            serde_json::from_str::<Vec<Map<String, Value>>>(file).expect("Battlegrounds content is valid")
        })
        .collect()
}

fn card_of(entry: &Map<String, Value>) -> &'static CardDef {
    let def = entry["def"].as_str().expect("a def is a string");
    registered_catalog()
        .get(def)
        .unwrap_or_else(|| panic!("no card is {def}"))
}

/// The keyword a part of a keyword line names, its number aside.
pub(super) fn keyword_named(part: &str) -> Option<KeywordKind> {
    let name = part.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
    serde_json::from_value(name.into()).ok()
}

/// A card's words on a face, its keyword lines without the keywords no card has in this mode (R9944000). A line that
/// is no list of keywords is left as it is.
pub(super) fn words_of(card: &CardDef, face: FaceKind) -> String {
    let words = fill_params(card, face, None);
    let mut lines: Vec<String> = Vec::new();
    for line in words.lines() {
        let named: Option<Vec<KeywordKind>> = line.split(", ").map(keyword_named).collect();
        let Some(named) = named else {
            lines.push(line.to_string());
            continue;
        };
        let parts = line.split(", ").zip(named);
        let kept: Vec<&str> = parts
            .filter(|(_, kind)| !SKIRMISH_LACKS.contains(kind))
            .map(|(part, _)| part)
            .collect();
        if !kept.is_empty() {
            lines.push(kept.join(", "));
        }
    }
    lines.join("\n")
}

/// A face whose words an entry leaves out says its card's own, so a card reworded in the card game is reworded here. Its
/// `extraKeywords` go on the line of keywords of either, where it does not say them.
fn with_its_cards_words(mut entry: Map<String, Value>) -> Map<String, Value> {
    let card = card_of(&entry);
    let extra = entry.get("extraKeywords").and_then(Value::as_array);
    let extra: Vec<String> = extra
        .into_iter()
        .flatten()
        .filter_map(|keyword| keyword["kind"].as_str().map(str::to_string))
        .collect();
    for (key, face) in [("text", FaceKind::Base), ("radiantText", FaceKind::Radiant)] {
        let own = entry.get(key).and_then(Value::as_str).map(str::to_string);
        let words = own.unwrap_or_else(|| words_of(card, face));
        entry.insert(key.to_string(), with_keywords(words, &extra).into());
    }
    entry
}

/// `words` with the keywords named `extra` that its line of keywords, the first, lacks.
pub(super) fn with_keywords(words: String, extra: &[String]) -> String {
    let (first, rest) = words.split_once('\n').unwrap_or((&words, ""));
    let listed = !first.is_empty() && first.split(", ").all(|part| keyword_named(part).is_some());
    let (line, rest) = if listed { (first, rest) } else { ("", &words[..]) };
    let mut parts: Vec<&str> = line.split(", ").filter(|part| !part.is_empty()).collect();
    for keyword in extra {
        if !parts.contains(&keyword.as_str()) {
            parts.push(keyword);
        }
    }
    let lines = [parts.join(", "), rest.to_string()];
    lines
        .into_iter()
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Its card's keywords on each face, less the unused ones, and the `extraKeywords` that face does not print.
fn with_its_cards_keywords(mut unit: BgUnit) -> BgUnit {
    let card = &registered_catalog()[&unit.def];
    let of = |face: &CardFace| {
        let printed = face.keywords.iter().filter(|keyword| !is_unused(keyword.kind()));
        let extra = unit
            .extra_keywords
            .iter()
            .filter(|extra| !face.keywords.contains(extra));
        printed.chain(extra).cloned().collect()
    };
    (unit.keywords, unit.radiant_keywords) = (of(&card.base), of(&card.radiant));
    unit
}

fn by_id<T: serde::de::DeserializeOwned>(
    entries: impl IntoIterator<Item = Map<String, Value>>,
    id_of: fn(&T) -> &str,
) -> BTreeMap<String, T> {
    let mut out = BTreeMap::new();
    for entry in entries {
        let entry: T = serde_json::from_value(Value::Object(entry)).expect("Battlegrounds content is valid");
        let id = id_of(&entry).to_string();
        assert!(out.insert(id.clone(), entry).is_none(), "two entries are {id}");
    }
    out
}

/// The mode's content, parsed per call as the Assault's is (`assault::content`): a host keeps it. The cards are
/// registered first: an entry reads its card's words and keywords.
pub fn bg_content() -> BgContent {
    let units = written(&UNIT_FILES).into_iter().map(with_its_cards_words);
    let backrow = written(&[BACKROW_FILE]).into_iter().map(with_its_cards_words);
    BgContent {
        units: by_id(units, |unit: &BgUnit| &unit.id)
            .into_iter()
            .map(|(id, unit)| (id, with_its_cards_keywords(unit)))
            .collect(),
        spells: by_id(
            written(&[include_str!("content/spells.json")]),
            |spell: &BgSpell| &spell.id,
        ),
        backrow: by_id(backrow, |card: &BgBackrow| &card.id),
        heroes: by_id(
            written(&[include_str!("content/heroes.json")]),
            |hero: &BgHero| &hero.id,
        ),
        augments: by_id(
            written(&[include_str!("content/augments.json")]),
            |augment: &BgAugment| &augment.id,
        ),
    }
}
