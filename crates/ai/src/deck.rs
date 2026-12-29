//! AI decks (SPEC §9.9, R184, R186, R380; SURFACE §9): a curve-aware, tag-aware random draw of distinct
//! non-token cards of every set, minus the shadow ban.
//!
//! Weighted sampling without replacement, each weight the product of AI_DECK's boosts. The floors are hard:
//! once the cards they still owe need every slot left, only cards that meet them are eligible (the leaned
//! set's floor goes before the theme's before the units', R1370). A pick that would leave the theme and
//! units floors out of reach together is drawn again from the same roll (R4784000). Everything comes from
//! the rng passed in. The soft gate (R1390) never deals a card of a set in `gated_sets`; the Quickdraw cap
//! (R817000) and a ladder bot's `strength` (#750, R1454) add no rng draw. A `format` (R6368000) deals only
//! its sets' cards, as gating every set outside it would, so it adds no rng draw either. An `even` deal
//! (R9133000) drops the curve, the units and the castable weights, so it samples the pool instead. A
//! `primed` deal (R9288000), every player's random deck, weighs the sets alike and leans on the set
//! families of its first cards; it adds no rng draw.

use std::cmp::Ordering;
use std::ops::{Index, IndexMut};

use indexmap::{IndexMap, IndexSet};
use jackioh_engine::config::MAX_MANA;
use jackioh_engine::{
    CardDef, CardType, CatalogQueryArgs, Format, Rng, SHIPPED_SETS, SetName, Tag, WinRateTable, query,
    query_cost,
};
use serde::{Deserialize, Deserializer, Serialize};

use crate::config::{AI_DECK_GATED_SETS, AI_WIN_RATE};
use crate::shadow_ban::SHADOW_BAN_IDS;

/// `"0-1" | "2" | "3" | "4+"`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CostBucket {
    #[serde(rename = "0-1")]
    ZeroOne,
    #[serde(rename = "2")]
    Two,
    #[serde(rename = "3")]
    Three,
    #[serde(rename = "4+")]
    FourPlus,
}

/// One value per cost bucket, serialized `{ "0-1": …, "2": …, "3": …, "4+": … }`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
pub struct ByBucket<T> {
    #[serde(rename = "0-1")]
    pub zero_one: T,
    #[serde(rename = "2")]
    pub two: T,
    #[serde(rename = "3")]
    pub three: T,
    #[serde(rename = "4+")]
    pub four_plus: T,
}

impl<T> Index<CostBucket> for ByBucket<T> {
    type Output = T;

    fn index(&self, bucket: CostBucket) -> &T {
        match bucket {
            CostBucket::ZeroOne => &self.zero_one,
            CostBucket::Two => &self.two,
            CostBucket::Three => &self.three,
            CostBucket::FourPlus => &self.four_plus,
        }
    }
}

impl<T> IndexMut<CostBucket> for ByBucket<T> {
    fn index_mut(&mut self, bucket: CostBucket) -> &mut T {
        match bucket {
            CostBucket::ZeroOne => &mut self.zero_one,
            CostBucket::Two => &mut self.two,
            CostBucket::Three => &mut self.three,
            CostBucket::FourPlus => &mut self.four_plus,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct AiDeckBoost {
    pub ids: Vec<String>,
    pub by: f64,
}

/// `theme` has three states: absent (roll one) is `None`; `null` (none) or a tag is `Some`.
fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(deserializer).map(Some)
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct AiDeckOptions {
    /// Default SHADOW_BAN_IDS; pass `Some(vec![])` for a human's random deck.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banned: Option<Vec<String>>,
    /// Ids forced in (the sweep); must be non-token and not banned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include: Option<Vec<String>>,
    /// A tag to lean on; `None` = roll one (AI_DECK.themeChance), `Some(None)` = none.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub theme: Option<Option<String>>,
    /// The seat's handicap manaCap; default MAX_MANA. Shifts the curve and the uncastable test.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mana_cap: Option<i32>,
    /// R390: these ids' weights are multiplied by `by` (the sweep's pass 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boost: Option<AiDeckBoost>,
    /// R1370: a set the deck leans on: at least `ceil(size × AI_DECK.leanMinShare)` of its cards come from it
    /// (a hard floor), weighing `leanBoost` more while the deck is short. `None` deals the deck it always did
    /// (R4784000). It names the set (#549's `newest_share`): a caller may lean on one not shipped (R1420);
    /// "More cards from the newest set" (R1372, R1373) passes `newest_shipped_set()` (R1371).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lean_set: Option<SetName>,
    /// R1390: the sets the random draw never deals from. Default `AI_DECK_GATED_SETS`; `Some(vec![])` for a
    /// player's random deck. An `include` still reaches one; a gated `lean_set` leans on `ungated_lean`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gated_sets: Option<Vec<SetName>>,
    /// #750 (R1454): how far the draw leans on the cards that win (`AI_WIN_RATE`), from 0.0 to 1.0,
    /// clamped. `None` and `Some(0.0)` deal the seed's usual deck; no rng draw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strength: Option<f64>,
    /// R3049002: the win-rate table `strength` leans on (the server's snapshot of its cached card stats);
    /// `None` leans on nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub win_rates: Option<WinRateTable>,
    /// R6368000: the format whose sets the deck is dealt from, on top of the gate; `None` deals from every
    /// shipped set, the deck it always did. An `include` or a `lean_set` outside it is refused (a panic);
    /// a gated `lean_set` leans on `ungated_lean_in`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<Format>,
    /// R9133000: deals every card of the pool about as often: the curve, the units (their floor included)
    /// and an uncastable cost weigh nothing, a theme keeps its floor and no boost, and a tag is rolled as
    /// a theme by how many cards carry it. The gather lane's; `false` deals the deck it always did.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub even: bool,
    /// R9288000: a player's random deck, primed by its first cards: `AI_DECK.primers` of them
    /// (`primersLeaning` beside a `lean_set`), each of another set family, make their family likely until the
    /// deck holds `primedCards` of it; every other card's set is as likely as the next one's, and a leaned
    /// set stops at its floor. `false` deals the deck it always did, as the AI's own decks are.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub primed: bool,
}

impl AiDeckOptions {
    /// R258, R9288000: a player's random deck: nothing banned, no gated set (R1390), primed.
    pub fn player() -> Self {
        AiDeckOptions {
            banned: Some(Vec::new()),
            gated_sets: Some(Vec::new()),
            primed: true,
            ..AiDeckOptions::default()
        }
    }
}

/// R1390: the set a deck leans on under the gate `gated`: `lean` when the gate leaves it, else the newest
/// set that ships and is not gated, else none.
pub fn ungated_lean(lean: Option<SetName>, gated: &[SetName]) -> Option<SetName> {
    ungated_lean_in(lean, gated, None)
}

/// R6368000, R1390 within a format: `ungated_lean`, falling back only to the newest set that ships, is in
/// `format` and is not gated, else none; never to a set outside the format. No format is `ungated_lean`.
pub fn ungated_lean_in(lean: Option<SetName>, gated: &[SetName], format: Option<Format>) -> Option<SetName> {
    let set = lean?;
    if !gated.contains(&set) {
        return Some(set);
    }
    SHIPPED_SETS
        .iter()
        .rev()
        .copied()
        .find(|shipped| !gated.contains(shipped) && format.is_none_or(|format| format.holds(*shipped)))
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AiDeck {
    /// Share of each bucket at a manaCap of MAX_MANA; each crystal above it moves `curveShiftPerMana` to "4+"
    /// from "0-1".
    pub curve: ByBucket<f64>,
    pub curve_shift_per_mana: f64,
    /// Allowed gap between a bucket's mean share over many seeds and its target.
    pub curve_tolerance: f64,
    pub min_unit_share: f64,
    /// Chance of rolling a theme when `theme` is undefined.
    pub theme_chance: f64,
    /// A tag needs this many cards in the pool to be a theme.
    pub min_theme_size: i32,
    pub theme_boost: f64,
    pub theme_min_share: f64,
    /// Weight for a card whose bucket is under target / already full.
    pub curve_boost: f64,
    pub curve_overflow: f64,
    /// Weight for a Unit while units < ceil(size × minUnitShare).
    pub unit_boost: f64,
    /// Weight for a card with queryCost > manaCap + costSlack.
    pub uncastable: f64,
    pub cost_slack: i32,
    /// The unbanned pool must hold at least this many cards.
    pub min_pool: i32,
    /// R1370: a leaning deck holds at least ceil(size × leanMinShare) cards of its set.
    pub lean_min_share: f64,
    /// R1370: weight for a leaned-set card while the deck is short of `leanMinShare`.
    pub lean_boost: f64,
    /// R817000: a random deck holds at most this many Quickdraw cards; Quickdraw is never a theme.
    pub max_quickdraw: i32,
    /// R9288000: how many of a primed deck's first cards are primers, each of a set family of its own.
    pub primers: i32,
    /// R9288000: the same for a primed deck that leans on a set.
    pub primers_leaning: i32,
    /// R9288000: a primed family is likelier until the deck holds this many of its cards, the primer counted.
    pub primed_cards: i32,
    /// R9288000: how many sets' worth of weight a primed family has while it is.
    pub primed_boost: f64,
}

pub const AI_DECK: AiDeck = AiDeck {
    curve: ByBucket {
        zero_one: 0.3,
        two: 0.33,
        three: 0.22,
        four_plus: 0.15,
    },
    curve_shift_per_mana: 0.025,
    curve_tolerance: 0.08,
    min_unit_share: 0.45,
    theme_chance: 0.35,
    min_theme_size: 6,
    theme_boost: 4.0,
    theme_min_share: 0.3,
    curve_boost: 3.0,
    curve_overflow: 0.15,
    unit_boost: 2.5,
    uncastable: 0.05,
    cost_slack: 1,
    min_pool: 45,
    // R1370 (#549): "at least half the deck", 13 of a human's 25 and 18 of a Hard deck's 35 (R1705000).
    lean_min_share: 0.5,
    // R1370: the smallest multiple of 8 at which every set that ships is forced into fewer than one deck in
    // ten, Vainglorious one in eight (`r1370_the_lean_boost_seldom_leaves_the_floor_to_force_a_card`).
    lean_boost: 72.0,
    // R817000 (#817): "less Quickdraw bloat".
    max_quickdraw: 2,
    // R9288000 (#9288): the owner's "first 3 cards", "1 if you pick a set bias" and "up to 5".
    primers: 3,
    primers_leaning: 1,
    primed_cards: 5,
    primed_boost: 24.0,
};

/// The buckets in curve order; the last, "4+", takes every higher cost.
const BUCKET_ORDER: [CostBucket; 4] = [
    CostBucket::ZeroOne,
    CostBucket::Two,
    CostBucket::Three,
    CostBucket::FourPlus,
];

/// The highest queryCost each bucket below "4+" holds, in curve order.
const BUCKET_CEILINGS: [(CostBucket, i32); 3] = [
    (CostBucket::ZeroOne, 1),
    (CostBucket::Two, 2),
    (CostBucket::Three, 3),
];

/// The tag every token carries; never a theme (§2.6 L3).
const TOKEN_TAG: Tag = Tag::Token;

/// R817000: the tag a random deck holds at most `AI_DECK.maxQuickdraw` cards of; never a theme.
const QUICKDRAW_TAG: Tag = Tag::Quickdraw;

/// R2511001: Legacy marks copies of Core cards, not a family: never a theme.
const LEGACY_TAG: Tag = Tag::Legacy;

/// R5235002: Plagiarized marks frozen copies of Infinite Assault cards (R5235001): never a theme.
const PLAGIARIZED_TAG: Tag = Tag::Plagiarized;

/// R10226001: no card asks for a Beast or a Fleet Unit yet, so neither tag makes a theme.
const FLAVOR_TAGS: [Tag; 2] = [Tag::Beast, Tag::Fleet];

/// By queryCost (X → 0, embiggen → base).
pub fn cost_bucket(def: &CardDef) -> CostBucket {
    let cost = query_cost(def);
    for (bucket, ceiling) in BUCKET_CEILINGS {
        if cost <= ceiling {
            return bucket;
        }
    }
    CostBucket::FourPlus
}

fn curve_shares(mana_cap: i32) -> ByBucket<f64> {
    let mut shares = AI_DECK.curve;
    let wanted = f64::from((mana_cap - MAX_MANA).max(0)) * AI_DECK.curve_shift_per_mana;
    let moved = wanted.min(shares.zero_one);
    shares.zero_one -= moved;
    shares.four_plus += moved;
    shares
}

/// Integers summing to size (largest remainder).
pub fn curve_targets(size: i32, mana_cap: i32) -> ByBucket<i32> {
    let shares = curve_shares(mana_cap);
    let mut targets: ByBucket<i32> = ByBucket::default();
    let mut remainders: Vec<(CostBucket, f64)> = Vec::new();
    let mut assigned = 0;
    for bucket in BUCKET_ORDER {
        let raw = shares[bucket] * f64::from(size);
        let whole = raw.floor();
        targets[bucket] = whole as i32;
        assigned += whole as i32;
        remainders.push((bucket, raw - whole));
    }
    // Largest fractional part first; a tie keeps curve order (the sort is stable).
    remainders.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal));
    let mut i = 0usize;
    while assigned < size && !remainders.is_empty() {
        let Some((bucket, _)) = remainders.get(i) else {
            break;
        };
        targets[*bucket] += 1;
        assigned += 1;
        i = (i + 1) % remainders.len();
    }
    targets
}

/// The tags with at least AI_DECK.minThemeSize cards among `defs`, sorted by name; never Token,
/// Quickdraw (R817000), Legacy (R2511001), Plagiarized (R5235002), Beast or Fleet (R10226001).
fn theme_candidates(defs: &[&CardDef]) -> Vec<String> {
    let mut counts: IndexMap<String, i32> = IndexMap::new();
    for def in defs {
        for tag in &def.tags {
            if *tag == TOKEN_TAG
                || *tag == QUICKDRAW_TAG
                || *tag == LEGACY_TAG
                || *tag == PLAGIARIZED_TAG
                || FLAVOR_TAGS.contains(tag)
            {
                continue;
            }
            *counts.entry(tag.as_str().to_string()).or_insert(0) += 1;
        }
    }
    let mut themes: Vec<String> = counts
        .into_iter()
        .filter(|(_, count)| *count >= AI_DECK.min_theme_size)
        .map(|(tag, _)| tag)
        .collect();
    themes.sort();
    themes
}

/// One index into `weights` for `roll` (an rng draw in [0, 1)), by weight; the last when the roll runs past
/// the end, `None` for an empty list.
fn weighted_index(weights: &[f64], roll: f64) -> Option<usize> {
    let total = weights.iter().fold(0.0, |sum, weight| sum + weight);
    let at = roll * total;
    let mut cumulative = 0.0;
    for (i, weight) in weights.iter().enumerate() {
        cumulative += weight;
        if at < cumulative {
            return Some(i);
        }
    }
    weights.len().checked_sub(1)
}

fn has_tag(def: &CardDef, tag: &str) -> bool {
    def.tags.iter().any(|t| t.as_str() == tag)
}

fn is_unit(def: &CardDef) -> bool {
    def.type_ == CardType::Unit
}

fn is_quickdraw(def: &CardDef) -> bool {
    def.tags.contains(&QUICKDRAW_TAG)
}

fn is_leaned(def: &CardDef, lean: Option<SetName>) -> bool {
    lean.is_some_and(|set| def.set == set)
}

/// R9288000: a set and its + sets are one family, named by the set they follow (Classic+ is Classic's).
fn family_of(set: SetName) -> &'static str {
    set.as_str().trim_end_matches('+')
}

/// R9288000: a primed deck's primers so far and what its weights read off the pool.
struct Priming {
    /// How many primers the deck opens with.
    wanted: usize,
    /// The primed families, in the order they were dealt, and the deck's cards of each.
    families: IndexMap<&'static str, i32>,
}

impl Priming {
    fn of(pool: &[&CardDef], lean: Option<SetName>) -> Priming {
        let primers = if lean.is_some() {
            AI_DECK.primers_leaning
        } else {
            AI_DECK.primers
        };
        // A pool of fewer families (a format's, R6368000) primes each it has.
        let free: IndexSet<&str> = pool
            .iter()
            .map(|def| family_of(def.set))
            .filter(|family| lean.is_none_or(|set| family_of(set) != *family))
            .collect();
        Priming {
            wanted: free.len().min(primers as usize),
            families: IndexMap::new(),
        }
    }

    fn is_priming(&self) -> bool {
        self.families.len() < self.wanted
    }

    fn may_prime(&self, def: &CardDef, lean: Option<SetName>) -> bool {
        let family = family_of(def.set);
        !self.families.contains_key(family) && lean.is_none_or(|set| family_of(set) != family)
    }

    /// The cards `def` is drawn among, by name, and their weight together: a primer's whole family (each as
    /// likely as the next), a primed family short of `primedCards` (`primedBoost` sets), a leaned set short of
    /// its floor (`leanBoost` sets), else its set.
    fn group(&self, def: &CardDef, leaning: bool) -> (&'static str, f64) {
        let family = family_of(def.set);
        if self.is_priming() {
            return (family, 1.0);
        }
        if leaning {
            return (def.set.as_str(), AI_DECK.lean_boost);
        }
        match self.families.get(family) {
            Some(held) if *held < AI_DECK.primed_cards => (family, AI_DECK.primed_boost),
            _ => (def.set.as_str(), 1.0),
        }
    }

    /// The cards' own `weights`, shared out so that each group of `eligible` weighs what `group` says, whatever
    /// its size, its curve or its Units.
    fn share_out(&self, eligible: &[&CardDef], weights: &mut [f64], leaning: impl Fn(&CardDef) -> bool) {
        let mut totals: IndexMap<&'static str, f64> = IndexMap::new();
        for (def, weight) in eligible.iter().zip(weights.iter()) {
            *totals.entry(self.group(def, leaning(def)).0).or_insert(0.0) += weight;
        }
        for (def, weight) in eligible.iter().zip(weights.iter_mut()) {
            let (group, by) = self.group(def, leaning(def));
            if let Some(total) = totals.get(group).filter(|total| **total > 0.0) {
                *weight *= by / total;
            }
        }
    }

    fn count(&mut self, def: &CardDef) {
        let family = family_of(def.set);
        if self.is_priming() {
            self.families.insert(family, 1);
        } else if let Some(held) = self.families.get_mut(family) {
            *held += 1;
        }
    }
}

/// The cards of `eligible` that `wanted` takes, or all of them when it takes none.
fn preferring(eligible: Vec<&CardDef>, wanted: impl Fn(&CardDef) -> bool) -> Vec<&CardDef> {
    let preferred: Vec<&CardDef> = eligible.iter().copied().filter(|def| wanted(def)).collect();
    if preferred.is_empty() { eligible } else { preferred }
}

struct Tally<'a> {
    counts: ByBucket<i32>,
    units: i32,
    themed: i32,
    leaned: i32,
    quickdraw: i32,
    theme: Option<&'a str>,
    lean: Option<SetName>,
}

impl Tally<'_> {
    fn count(&mut self, def: &CardDef) {
        self.counts[cost_bucket(def)] += 1;
        if is_unit(def) {
            self.units += 1;
        }
        if let Some(theme) = self.theme
            && has_tag(def, theme)
        {
            self.themed += 1;
        }
        if is_leaned(def, self.lean) {
            self.leaned += 1;
        }
        if is_quickdraw(def) {
            self.quickdraw += 1;
        }
    }
}

/// The narrowing a deck that leans on no set has always had: once the theme cards still owed reach the slots
/// left only they are eligible, and likewise the units; `unleaned_redraw` keeps the two together.
fn narrow_unleaned<'a>(
    remaining: &[&'a CardDef],
    slots_left: i32,
    tally: &Tally<'_>,
    theme_needed: i32,
    units_needed: i32,
) -> Vec<&'a CardDef> {
    let mut eligible: Vec<&CardDef> = remaining.to_vec();
    if let Some(theme) = tally.theme
        && theme_needed - tally.themed >= slots_left
    {
        let themed_cards: Vec<&CardDef> = eligible
            .iter()
            .copied()
            .filter(|def| has_tag(def, theme))
            .collect();
        if !themed_cards.is_empty() {
            eligible = themed_cards;
        }
    }
    if units_needed - tally.units >= slots_left {
        let unit_cards: Vec<&CardDef> = eligible.iter().copied().filter(|def| is_unit(def)).collect();
        if !unit_cards.is_empty() {
            eligible = unit_cards;
        }
    }
    eligible
}

/// R1370: a leaning deck's three floors as bits of a card's class (0 to 7): leaned set, theme, units.
const LEAN_BIT: usize = 1;
const THEME_BIT: usize = 2;
const UNIT_BIT: usize = 4;
const FLOOR_BITS: [usize; 3] = [LEAN_BIT, THEME_BIT, UNIT_BIT];
const CLASSES: usize = 8;

/// R1370: fallback priority for active floors when not all can be kept: lean set, then theme, then units.
const FLOORS_KEPT: [usize; 8] = [
    LEAN_BIT | THEME_BIT | UNIT_BIT,
    LEAN_BIT | THEME_BIT,
    LEAN_BIT | UNIT_BIT,
    LEAN_BIT,
    THEME_BIT | UNIT_BIT,
    THEME_BIT,
    UNIT_BIT,
    0,
];

fn class_of(def: &CardDef, theme: Option<&str>, lean: Option<SetName>) -> usize {
    let mut class = 0;
    if is_leaned(def, lean) {
        class |= LEAN_BIT;
    }
    if theme.is_some_and(|theme| has_tag(def, theme)) {
        class |= THEME_BIT;
    }
    if is_unit(def) {
        class |= UNIT_BIT;
    }
    class
}

/// R1370: the fewest cards that still meet every count in `owed` (in `FLOOR_BITS` order), drawing at most
/// `avail[class]` of each class; `None` when none can. Exact: a card of all three classes is never worse, so
/// as many as can help are taken first; every count of the two pairs serving the leaned set is then tried.
fn min_slots(owed: [i32; 3], avail: &[i32; CLASSES]) -> Option<i32> {
    let [lean, theme, unit] = owed.map(|n| n.max(0));
    let all = avail[LEAN_BIT | THEME_BIT | UNIT_BIT].min(lean.max(theme).max(unit));
    let (lean, theme, unit) = ((lean - all).max(0), (theme - all).max(0), (unit - all).max(0));
    let mut best: Option<i32> = None;
    for with_theme in 0..=avail[LEAN_BIT | THEME_BIT].min(lean.max(theme)) {
        for with_unit in 0..=avail[LEAN_BIT | UNIT_BIT].min(lean.max(unit)) {
            let lean_only = (lean - with_theme - with_unit).max(0);
            if lean_only > avail[LEAN_BIT] {
                continue;
            }
            let theme_left = (theme - with_theme).max(0);
            let unit_left = (unit - with_unit).max(0);
            // Theme units first, as many as save a card but enough for the single cards.
            let fewest = (theme_left - avail[THEME_BIT])
                .max(unit_left - avail[UNIT_BIT])
                .max(0);
            let most = avail[THEME_BIT | UNIT_BIT].min(theme_left.max(unit_left));
            if fewest > most {
                continue;
            }
            let both = theme_left.min(unit_left).clamp(fewest, most);
            let cost = with_theme
                + with_unit
                + lean_only
                + both
                + (theme_left - both).max(0)
                + (unit_left - both).max(0);
            best = Some(best.map_or(cost, |best| best.min(cost)));
        }
    }
    best.map(|cost| all + cost)
}

fn owed_within(owed: [i32; 3], kept: usize) -> [i32; 3] {
    let mut within = [0; 3];
    for (at, bit) in FLOOR_BITS.into_iter().enumerate() {
        if kept & bit != 0 {
            within[at] = owed[at].max(0);
        }
    }
    within
}

fn narrow_leaning<'a>(
    remaining: &[&'a CardDef],
    slots_left: i32,
    owed: [i32; 3],
    theme: Option<&str>,
    lean: Option<SetName>,
) -> Vec<&'a CardDef> {
    match floor_takes(remaining, slots_left, owed, theme, lean) {
        None => remaining.to_vec(),
        Some(takes) => remaining
            .iter()
            .copied()
            .filter(|def| takes[class_of(def, theme, lean)])
            .collect(),
    }
}

/// R1370: the classes of card the next pick may take, `None` when it may take any. The floors kept are the
/// first set in `FLOORS_KEPT` the slots left can still meet; with a slot to spare any card may be taken, else
/// only a class some fewest way of meeting them takes.
fn floor_takes(
    remaining: &[&CardDef],
    slots_left: i32,
    owed: [i32; 3],
    theme: Option<&str>,
    lean: Option<SetName>,
) -> Option<[bool; CLASSES]> {
    let mut avail = [0; CLASSES];
    for def in remaining {
        avail[class_of(def, theme, lean)] += 1;
    }
    // A floor short of cards owes only the cards it has left.
    let mut owed = owed;
    for (at, bit) in FLOOR_BITS.into_iter().enumerate() {
        let left: i32 = (0..CLASSES)
            .filter(|class| class & bit != 0)
            .map(|class| avail[class])
            .sum();
        owed[at] = owed[at].max(0).min(left);
    }
    for kept in FLOORS_KEPT {
        let owed = owed_within(owed, kept);
        let Some(needed) = min_slots(owed, &avail) else {
            continue;
        };
        if needed > slots_left {
            continue;
        }
        if needed < slots_left {
            return None;
        }
        let mut takes = [false; CLASSES];
        for (class, takes) in takes.iter_mut().enumerate() {
            if avail[class] == 0 {
                continue;
            }
            let mut after = avail;
            after[class] -= 1;
            let mut owed_after = owed;
            for (at, bit) in FLOOR_BITS.into_iter().enumerate() {
                if class & bit != 0 {
                    owed_after[at] = (owed_after[at] - 1).max(0);
                }
            }
            *takes = min_slots(owed_after, &after) == Some(needed - 1);
        }
        return Some(takes);
    }
    None
}

/// R4784000: the cards a deck that leans on no set draws its pick again from, with the same roll, when
/// `picked` would leave the theme's and units' floors (`owed`) out of reach: those of `eligible` that
/// `floor_takes` keeps, else of `remaining`. `None` when `picked` keeps them.
fn unleaned_redraw<'a>(
    remaining: &[&'a CardDef],
    eligible: &[&'a CardDef],
    picked: &CardDef,
    slots_left: i32,
    owed: [i32; 3],
    theme: Option<&str>,
) -> Option<Vec<&'a CardDef>> {
    let takes = floor_takes(remaining, slots_left, owed, theme, None)?;
    if takes[class_of(picked, theme, None)] {
        return None;
    }
    let keeps = |def: &&CardDef| takes[class_of(def, theme, None)];
    let again: Vec<&CardDef> = eligible.iter().copied().filter(keeps).collect();
    if again.is_empty() {
        Some(remaining.iter().copied().filter(keeps).collect())
    } else {
        Some(again)
    }
}

/// #750: what a card's weight is multiplied by at `strength` (`AI_WIN_RATE`): 1.0 at strength 0, with no
/// table (R3049002) and for a card with no row or a row under `min_games` games; else `1 + strength ×
/// max_boost × (rate − 0.5) × 2`, held between `floor` and `1 + max_boost`.
fn win_rate_weight(table: Option<&WinRateTable>, id: &str, strength: f64) -> f64 {
    if strength <= 0.0 {
        return 1.0;
    }
    let Some(row) = table.and_then(|table| table.cards.iter().find(|row| row.id == id)) else {
        return 1.0;
    };
    if row.games < AI_WIN_RATE.min_games {
        return 1.0;
    }
    let rate = f64::from(row.wins) / f64::from(row.games);
    (1.0 + strength * AI_WIN_RATE.max_boost * (rate - 0.5) * 2.0)
        .clamp(AI_WIN_RATE.floor, 1.0 + AI_WIN_RATE.max_boost)
}

/// `build_ai_deck`'s deck and how many picks the leaned set's floor forced (R1370).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TracedAiDeck {
    pub deck: Vec<String>,
    pub lean_forced: i32,
}

/// Distinct non-token ids of every set (of the format's, R6368000), `size` of them; panics if the pool is too
/// small.
pub fn build_ai_deck(rng: &mut Rng, size: i32, options: &AiDeckOptions) -> Vec<String> {
    build_ai_deck_traced(rng, size, options).deck
}

pub fn build_ai_deck_traced(rng: &mut Rng, size: i32, options: &AiDeckOptions) -> TracedAiDeck {
    let banned: IndexSet<String> = match &options.banned {
        Some(banned) => banned.iter().cloned().collect(),
        None => SHADOW_BAN_IDS.iter().map(|id| id.to_string()).collect(),
    };
    let include: &[String] = options.include.as_deref().unwrap_or(&[]);
    let mana_cap = options.mana_cap.unwrap_or(MAX_MANA);
    let gated: &[SetName] = options.gated_sets.as_deref().unwrap_or(AI_DECK_GATED_SETS);
    // R6368000: the format narrows the pool where the gate does; no format holds every set.
    let in_format = |set: SetName| options.format.is_none_or(|format| format.holds(set));
    if let (Some(format), Some(lean)) = (options.format, options.lean_set)
        && !format.holds(lean)
    {
        panic!("buildAiDeck: the lean set {lean} is outside the {format} format");
    }

    // The deck-legal pool of every set (§2.6 L3, R184, R380).
    let every: Vec<&CardDef> = query(&CatalogQueryArgs::default());
    let by_id: IndexMap<&str, &CardDef> = every.iter().map(|def| (def.id.as_str(), *def)).collect();

    let mut include_defs: Vec<&CardDef> = Vec::new();
    let mut include_ids: IndexSet<String> = IndexSet::new();
    for id in include {
        let Some(def) = by_id.get(id.as_str()).copied() else {
            panic!("buildAiDeck: include \"{id}\" is not a non-token card");
        };
        if banned.contains(id) {
            panic!("buildAiDeck: include \"{id}\" is banned");
        }
        if !in_format(def.set) {
            panic!(
                "buildAiDeck: include \"{id}\" is of {}, outside the deck's format",
                def.set
            );
        }
        if include_ids.contains(id) {
            panic!("buildAiDeck: include \"{id}\" is listed twice");
        }
        include_ids.insert(id.clone());
        include_defs.push(def);
    }
    if include_defs.len() as i32 > size {
        panic!(
            "buildAiDeck: {} included cards do not fit a {size}-card deck",
            include_defs.len()
        );
    }

    let pool: Vec<&CardDef> = every
        .iter()
        .copied()
        .filter(|def| {
            !banned.contains(&def.id)
                && !include_ids.contains(&def.id)
                && !gated.contains(&def.set)
                && in_format(def.set)
        })
        .collect();
    if ((include_defs.len() + pool.len()) as i32) < size {
        panic!(
            "buildAiDeck: a {size}-card deck needs {size} distinct cards, but only {} non-token cards are unbanned",
            include_defs.len() + pool.len()
        );
    }

    let theme: Option<String> = match &options.theme {
        None => {
            // Always rolled, so later draws sit at the same cursor whatever the pool.
            let rolled = rng.chance(AI_DECK.theme_chance);
            let mut both: Vec<&CardDef> = include_defs.clone();
            both.extend(pool.iter().copied());
            let candidates = theme_candidates(&both);
            if rolled && options.even {
                // R9133000: by size, so a small tag's cards are dealt no more often than a large one's.
                let sizes: Vec<f64> = candidates
                    .iter()
                    .map(|tag| both.iter().filter(|def| has_tag(def, tag)).count() as f64)
                    .collect();
                weighted_index(&sizes, rng.next()).and_then(|at| candidates.get(at).cloned())
            } else if rolled && !candidates.is_empty() {
                rng.pick(&candidates).cloned()
            } else {
                None
            }
        }
        Some(theme) => theme.clone(),
    };

    let targets = curve_targets(size, mana_cap);
    let units_needed = if options.even {
        0
    } else {
        (f64::from(size) * AI_DECK.min_unit_share).ceil() as i32
    };
    let theme_needed = if theme.is_none() {
        0
    } else {
        (f64::from(size) * AI_DECK.theme_min_share).ceil() as i32
    };
    let lean = ungated_lean_in(options.lean_set, gated, options.format);
    let lean_needed = if lean.is_none() {
        0
    } else {
        (f64::from(size) * AI_DECK.lean_min_share).ceil() as i32
    };
    let castable_ceiling = mana_cap + AI_DECK.cost_slack;
    let boosted: IndexSet<String> = options
        .boost
        .as_ref()
        .map(|boost| boost.ids.iter().cloned().collect())
        .unwrap_or_default();
    let boost_by = options.boost.as_ref().map_or(1.0, |boost| boost.by);
    let strength = options
        .strength
        .filter(|strength| strength.is_finite())
        .unwrap_or(0.0)
        .clamp(0.0, 1.0);

    let mut deck: Vec<&CardDef> = include_defs.clone();
    let mut tally = Tally {
        counts: ByBucket::default(),
        units: 0,
        themed: 0,
        leaned: 0,
        quickdraw: 0,
        theme: theme.as_deref(),
        lean,
    };
    for def in &deck {
        tally.count(def);
    }

    let mut priming = options.primed.then(|| Priming::of(&pool, lean));
    let mut remaining: Vec<&CardDef> = pool;
    let mut lean_forced = 0;
    while (deck.len() as i32) < size {
        let slots_left = size - deck.len() as i32;
        // R817000: at `maxQuickdraw` Quickdraw cards (includes counted), no more are dealt.
        if tally.quickdraw >= AI_DECK.max_quickdraw {
            remaining.retain(|def| !is_quickdraw(def));
        }

        let eligible: Vec<&CardDef> = if lean.is_none() {
            narrow_unleaned(&remaining, slots_left, &tally, theme_needed, units_needed)
        } else {
            let owed = [
                lean_needed - tally.leaned,
                theme_needed - tally.themed,
                units_needed - tally.units,
            ];
            narrow_leaning(&remaining, slots_left, owed, theme.as_deref(), lean)
        };
        if eligible.len() < remaining.len() && eligible.iter().all(|def| is_leaned(def, lean)) {
            lean_forced += 1;
        }
        // R9288000: the primers come first, then the leaned set gives no more than its floor unless another
        // floor needs its cards.
        let eligible = match &priming {
            Some(priming) if priming.is_priming() => preferring(eligible, |def| priming.may_prime(def, lean)),
            Some(_) if lean.is_some() && tally.leaned >= lean_needed => {
                preferring(eligible, |def| !is_leaned(def, lean))
            }
            _ => eligible,
        };

        let weight_of = |def: &CardDef| -> f64 {
            let mut weight = 1.0;
            // R9133000: an even deal weighs no card by its cost, its type or the theme.
            let shaped = !options.even;
            let bucket = cost_bucket(def);
            if shaped {
                weight *= if tally.counts[bucket] < targets[bucket] {
                    AI_DECK.curve_boost
                } else {
                    AI_DECK.curve_overflow
                };
            }
            if shaped && is_unit(def) && tally.units < units_needed {
                weight *= AI_DECK.unit_boost;
            }
            if shaped
                && let Some(theme) = theme.as_deref()
                && has_tag(def, theme)
            {
                weight *= AI_DECK.theme_boost;
            }
            if priming.is_none() && is_leaned(def, lean) && tally.leaned < lean_needed {
                weight *= AI_DECK.lean_boost;
            }
            if shaped && query_cost(def) > castable_ceiling {
                weight *= AI_DECK.uncastable;
            }
            if boosted.contains(&def.id) {
                weight *= boost_by;
            }
            weight *= win_rate_weight(options.win_rates.as_ref(), &def.id, strength);
            weight
        };
        let weights_of = |defs: &[&CardDef]| -> Vec<f64> {
            let mut weights: Vec<f64> = defs.iter().map(|def| weight_of(def)).collect();
            if let Some(priming) = &priming {
                priming.share_out(defs, &mut weights, |def| {
                    is_leaned(def, lean) && tally.leaned < lean_needed
                });
            }
            weights
        };
        let weights = weights_of(&eligible);
        let roll = rng.next();
        let mut chosen = weighted_index(&weights, roll).and_then(|at| eligible.get(at).copied());
        // With no theme the units' narrowing already keeps the one floor.
        if lean.is_none()
            && theme.is_some()
            && let Some(picked) = chosen
            && let Some(again) = unleaned_redraw(
                &remaining,
                &eligible,
                picked,
                slots_left,
                [0, theme_needed - tally.themed, units_needed - tally.units],
                theme.as_deref(),
            )
        {
            let weights = weights_of(&again);
            chosen = weighted_index(&weights, roll).and_then(|at| again.get(at).copied());
        }
        let Some(chosen) = chosen else {
            panic!("buildAiDeck: ran out of cards at {} of {size}", deck.len());
        };
        deck.push(chosen);
        tally.count(chosen);
        if let Some(priming) = &mut priming {
            priming.count(chosen);
        }
        remaining.retain(|def| def.id != chosen.id);
    }

    TracedAiDeck {
        deck: deck.into_iter().map(|def| def.id.clone()).collect(),
        lean_forced,
    }
}
