//! R1367000 (amends R654): a card's statistics window and `windowed_card_stats`, which every reader of
//! public card figures calls (R3049000's snapshot among them).
//!
//! A window starts at the later of its X (the newest major or patch) and the last micro playing its
//! family (#1360). Short of R654's gate (`PUBLIC_STATS_MIN_LIVE_GAMES`), it shows the previous window if
//! that clears, else AI games pad it; a card still short of games shows an earlier window (R9151000,
//! `EarlierWindows`). `collapse_gameless` holds R1973001 and R3526000. Purity (CLAUDE.md
//! rule 4) makes the history an argument; versions are never ordered (R105).

use std::borrow::Cow;

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};

use super::{
    CardChoices, CardStats, CardStatsFilter, CreatedStats, GameFigures, GameSource, GameTotal, ModeFilter,
    PILOTS, Pilot, PilotFilter, RecordsKey, SourceFilter, StatsTotals, SwingRows, add_created, add_stats,
    add_swing_rows, card_stats_of, game_figures,
};
use crate::config::{CN_TECH_MIN_GAMES, PUBLIC_STATS_MIN_LIVE_GAMES};

/// R1365000: how far a shipped version moved the cards.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum PatchTier {
    Major,
    Patch,
    Micro,
}

/// R1367000: one shipped version.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct PatchStep {
    pub version: String,
    pub tier: PatchTier,
    /// The families (`card_family`) it plays differently; read only for a micro.
    pub plays: Vec<String>,
}

impl PatchStep {
    fn opens(&self, family: Option<&str>) -> bool {
        match self.tier {
            PatchTier::Major | PatchTier::Patch => true,
            PatchTier::Micro => family.is_some_and(|family| self.plays.iter().any(|plays| plays == family)),
        }
    }
}

/// R1365000: a card's family, its first two `-` fields (a token's is its card's).
pub fn card_family(id: &str) -> &str {
    match id.match_indices('-').nth(1) {
        Some((at, _)) => &id[..at],
        None => id,
    }
}

/// R1367000: which records a window's figures count.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum WindowSource {
    /// Its own live games: it cleared R654's gate, or the query asked.
    Live,
    /// The previous window's live games, its own being short.
    Previous,
    /// Its own live and development games: both windows short.
    Provisional,
    /// R9151000: an earlier window's live and development games, the card's own holding too few of it.
    #[serde(rename = "previousProvisional")]
    PreviousProvisional,
    /// Its own development games, as asked (below the gate only).
    Dev,
}

/// R1367000: what a query asks of the gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowRequest {
    /// R654's gate: live, else previous, else provisional.
    Gated,
    /// Below the gate, its live games alone; else as `Gated`.
    Live,
    /// Below the gate, its development games alone; else as `Gated`.
    Dev,
}

/// R1367000: a card's window at a version, and what it counts.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CardWindow {
    /// Its versions, oldest first, ending at the one asked.
    pub versions: Vec<String>,
    /// Their live games, which R654's gate counts.
    pub live_games: i64,
    pub source: WindowSource,
    /// The versions counted: `versions` or the previous window's.
    pub counted: Vec<String>,
    /// The live games on `counted`.
    pub counted_live_games: i64,
}

impl CardWindow {
    /// Whether its own live games reach R654's gate.
    pub fn cleared(&self) -> bool {
        self.live_games >= PUBLIC_STATS_MIN_LIVE_GAMES
    }

    /// The record sources the figures count.
    pub fn sources(&self) -> &'static [GameSource] {
        match self.source {
            WindowSource::Live | WindowSource::Previous => &[GameSource::Live],
            WindowSource::Provisional | WindowSource::PreviousProvisional => {
                &[GameSource::Live, GameSource::Dev]
            }
            WindowSource::Dev => &[GameSource::Dev],
        }
    }
}

/// A version the history lacks (a made-up `?patch=`) is a history of its own.
fn resolve<'a>(history: &'a [PatchStep], at: &str) -> (Cow<'a, [PatchStep]>, usize) {
    match history.iter().position(|step| step.version == at) {
        Some(index) => (Cow::Borrowed(history), index),
        None => (
            Cow::Owned(vec![PatchStep {
                version: at.to_string(),
                tier: PatchTier::Major,
                plays: Vec::new(),
            }]),
            0,
        ),
    }
}

fn window_start(history: &[PatchStep], at: usize, family: Option<&str>) -> usize {
    (0..=at)
        .rev()
        .find(|&index| history[index].opens(family))
        .unwrap_or(0)
}

fn versions_of(history: &[PatchStep], from: usize, to: usize) -> Vec<String> {
    history[from..=to]
        .iter()
        .map(|step| step.version.clone())
        .collect()
}

fn window_in(
    history: &[PatchStep],
    at: usize,
    family: Option<&str>,
    request: WindowRequest,
    live_games: &impl Fn(&str) -> i64,
) -> CardWindow {
    let count = |versions: &[String]| versions.iter().map(|version| live_games(version)).sum::<i64>();
    let start = window_start(history, at, family);
    let versions = versions_of(history, start, at);
    let own = count(&versions);
    let (source, counted) = if own >= PUBLIC_STATS_MIN_LIVE_GAMES {
        (WindowSource::Live, versions.clone())
    } else {
        match request {
            WindowRequest::Live => (WindowSource::Live, versions.clone()),
            WindowRequest::Dev => (WindowSource::Dev, versions.clone()),
            WindowRequest::Gated => {
                let previous = start
                    .checked_sub(1)
                    .map(|end| versions_of(history, window_start(history, end, family), end));
                match previous {
                    Some(previous) if count(&previous) >= PUBLIC_STATS_MIN_LIVE_GAMES => {
                        (WindowSource::Previous, previous)
                    }
                    _ => (WindowSource::Provisional, versions.clone()),
                }
            }
        }
    };
    let counted_live_games = count(&counted);
    CardWindow {
        versions,
        live_games: own,
        source,
        counted,
        counted_live_games,
    }
}

/// R9151000: the games a card needs in its own window before an earlier one stops standing in for it: the
/// floor below which `/stats` shows no rate (R654) and no tier pool reads one.
const OWN_WINDOW_MIN_GAMES: i64 = CN_TECH_MIN_GAMES as i64;

/// R9151000: the earlier windows a card short of games may show, at one version of a history.
struct EarlierWindows<'a, L: Fn(&str) -> i64> {
    history: &'a [PatchStep],
    at: usize,
    /// Where the window every card shared before the current one starts; no card shows an older game.
    oldest: usize,
    request: WindowRequest,
    live_games: &'a L,
}

impl<'a, L: Fn(&str) -> i64> EarlierWindows<'a, L> {
    fn new(history: &'a [PatchStep], at: usize, request: WindowRequest, live_games: &'a L) -> Self {
        let oldest = window_start(history, at, None)
            .checked_sub(1)
            .map_or(0, |end| window_start(history, end, None));
        EarlierWindows {
            history,
            at,
            oldest,
            request,
            live_games,
        }
    }

    /// `own`, unless it is provisional and `games` counts too few of the card in it: then the newest
    /// earlier window of `family` holding enough, if one does.
    fn shown(&self, family: &str, own: &CardWindow, games: impl Fn(&CardWindow) -> i64) -> CardWindow {
        if self.request != WindowRequest::Gated
            || own.source != WindowSource::Provisional
            || games(own) >= OWN_WINDOW_MIN_GAMES
        {
            return own.clone();
        }
        let mut start = window_start(self.history, self.at, Some(family));
        while start > self.oldest {
            let end = start - 1;
            start = window_start(self.history, end, Some(family));
            let counted = versions_of(self.history, start, end);
            let counted_live_games = counted.iter().map(|version| (self.live_games)(version)).sum();
            let earlier = CardWindow {
                source: if counted_live_games >= PUBLIC_STATS_MIN_LIVE_GAMES {
                    WindowSource::Previous
                } else {
                    WindowSource::PreviousProvisional
                },
                counted,
                counted_live_games,
                ..own.clone()
            };
            if games(&earlier) >= OWN_WINDOW_MIN_GAMES {
                return earlier;
            }
        }
        own.clone()
    }
}

/// R1367000: `family`'s window at `at` (`None`: the one every card shares) under `request`.
pub fn card_window(
    history: &[PatchStep],
    at: &str,
    family: Option<&str>,
    request: WindowRequest,
    live_games: impl Fn(&str) -> i64,
) -> CardWindow {
    let (history, at) = resolve(history, at);
    window_in(&history, at, family, request, &live_games)
}

/// R1973001: each patch replaced before any game read as a micro over its plays. R3526000 (amends
/// R1973001): its micros' games are its own (shipped in one commit, it had no build of its own); the
/// newest patch keeps its tier.
pub fn collapse_gameless(history: &[PatchStep], games: impl Fn(&str) -> i64) -> Vec<PatchStep> {
    history
        .iter()
        .enumerate()
        .map(|(index, step)| {
            let run = history[index + 1..]
                .iter()
                .take_while(|later| later.tier == PatchTier::Micro);
            let replaced = index + 1 + run.clone().count() < history.len();
            let gameless =
                || games(&step.version) == 0 && run.clone().all(|later| games(&later.version) == 0);
            if step.tier == PatchTier::Patch && replaced && gameless() {
                PatchStep {
                    tier: PatchTier::Micro,
                    ..step.clone()
                }
            } else {
                step.clone()
            }
        })
        .collect()
}

/// R1973002: a patch as the statistics page lists it, with what `collapse_gameless` folds in.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PatchWindow {
    /// Its versions, oldest first; ask its figures at the last.
    pub versions: Vec<String>,
    /// The records filed under them, and the live ones.
    pub games: i64,
    pub live_games: i64,
}

/// R1973002: every window the cards share, newest first, after `collapse_gameless` (R654).
pub fn patch_windows(
    history: &[PatchStep],
    games: impl Fn(&str) -> i64,
    live_games: impl Fn(&str) -> i64,
) -> Vec<PatchWindow> {
    let mut windows: Vec<PatchWindow> = Vec::new();
    for (index, step) in collapse_gameless(history, &games).iter().enumerate() {
        if index == 0 || step.opens(None) {
            windows.push(PatchWindow {
                versions: Vec::new(),
                games: 0,
                live_games: 0,
            });
        }
        if let Some(window) = windows.last_mut() {
            window.versions.push(step.version.clone());
            window.games += games(&step.version);
            window.live_games += live_games(&step.version);
        }
    }
    windows.reverse();
    windows
}

/// R1367000: what `windowed_card_stats` reads.
#[derive(Clone, Debug)]
pub struct WindowQuery<'a> {
    /// Every shipped version, in `patches.json`'s order.
    pub history: &'a [PatchStep],
    /// The version the figures are for.
    pub at: &'a str,
    /// Live seats counted (R807000: `unified` is every seat); development counts both (R378, R1451).
    pub live_pilot: PilotFilter,
    /// R377: one match type, every mode, or (R2777001) Constructed's two. R654's gate counts every mode.
    pub mode: ModeFilter,
    pub request: WindowRequest,
}

/// R1367000: one card's figures over its window.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WindowedCard {
    pub window: CardWindow,
    pub stats: CardStats,
    /// Counted records with a counted seat, and those seats: a play rate's denominator.
    pub games: i64,
    pub decks: i64,
}

/// R1367000: every card's figures, each over its own window.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WindowedReport {
    pub at: String,
    /// The window every card shares, the gate a page shows.
    pub patch: CardWindow,
    /// The games and decks `patch`'s counted records hold.
    pub games: i64,
    pub decks: i64,
    /// Every card a counted deck held, in catalog-id order.
    pub cards: Vec<WindowedCard>,
    /// R2089000: every card a counted seat made a Created copy of, ordered and windowed as `cards`.
    #[serde(default)]
    pub created: Vec<WindowedCreated>,
    /// R4676000: each card's choices (R4672003) by catalog id, windowed as its row.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub choices: IndexMap<String, CardChoices>,
}

/// R2089000: one Created card's figures over its window.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WindowedCreated {
    pub window: CardWindow,
    pub stats: CreatedStats,
}

impl WindowedReport {
    /// A card's row, if a counted deck held it.
    pub fn card(&self, id: &str) -> Option<&WindowedCard> {
        self.cards.iter().find(|card| card.stats.card == id)
    }
}

/// One version's figures from one source (`card_stats_of`).
pub(super) struct Part {
    pub(super) games: i64,
    pub(super) decks: i64,
    pub(super) cards: IndexMap<String, CardStats>,
    pub(super) created: IndexMap<String, CreatedStats>,
    pub(super) choices: IndexMap<String, CardChoices>,
}

/// Each version holding records or card totals, the records' first. R7748000: borrowed, never a copy of the
/// totals, so a cut holds no second snapshot: `part_of` reads a version's own keys in place.
pub(super) fn versions_held(totals: &StatsTotals) -> IndexSet<&str> {
    let records = totals.records.keys().map(|key| key.patch.as_str());
    let cards = totals.cards.keys().map(|key| key.patch.as_str());
    records.chain(cards).collect()
}

/// One version's figures from one source, read from `totals`' keys under `version` alone: live seats per
/// `live_pilot`, development both (R378, R1451).
pub(super) fn part_of(
    totals: &StatsTotals,
    version: &str,
    source: GameSource,
    live_pilot: PilotFilter,
    mode: ModeFilter,
) -> Part {
    let (filter_source, pilot) = match source {
        GameSource::Live => (SourceFilter::Live, live_pilot),
        GameSource::Dev => (SourceFilter::Dev, PilotFilter::Unified),
    };
    let mut part = Part {
        games: 0,
        decks: 0,
        cards: IndexMap::new(),
        created: IndexMap::new(),
        choices: IndexMap::new(),
    };
    // R2777001: each mode read, summed; a card's records in two modes are two decks.
    for read in mode.modes() {
        let report = card_stats_of(
            totals,
            &CardStatsFilter {
                source: filter_source,
                mode: *read,
                patch: Some(version.to_string()),
                pilot,
            },
        );
        part.games += i64::from(report.games);
        part.decks += i64::from(report.decks);
        for stats in report.cards {
            match part.cards.get_mut(&stats.card) {
                None => {
                    part.cards.insert(stats.card.clone(), stats);
                }
                Some(held) => add_stats(held, &stats),
            }
        }
        for stats in report.created {
            match part.created.get_mut(&stats.card) {
                None => {
                    part.created.insert(stats.card.clone(), stats);
                }
                Some(held) => add_created(held, &stats),
            }
        }
        // R4676000: choices likewise.
        for row in report.choices {
            part.choices.entry(row.card).or_default().add(&row.choices);
        }
    }
    part
}

/// R1367000 (amends R654): every card's figures (R377's breakdowns) over its own window at `query.at`;
/// R3049000's snapshot reads it. R9151000: a card short of games in it reads an earlier window's.
pub fn windowed_card_stats(totals: &StatsTotals, query: &WindowQuery) -> WindowedReport {
    let collapsed = collapse_gameless(query.history, |version| totals.games(version));
    let (history, at) = resolve(&collapsed, query.at);
    let live: IndexMap<&str, i64> = versions_held(totals)
        .into_iter()
        .map(|version| (version, totals.live_games(version)))
        .collect();
    let live_games = |version: &str| live.get(version).copied().unwrap_or(0);
    let part =
        |version: &str, source: GameSource| part_of(totals, version, source, query.live_pilot, query.mode);
    let mut parts: IndexMap<(String, GameSource), Part> = IndexMap::new();
    for step in &history[..=at] {
        for source in [GameSource::Live, GameSource::Dev] {
            parts.insert((step.version.clone(), source), part(&step.version, source));
        }
    }
    let counted_parts = |window: &CardWindow| {
        let mut chosen: Vec<&Part> = Vec::new();
        for version in &window.counted {
            for source in window.sources() {
                if let Some(part) = parts.get(&(version.clone(), *source)) {
                    chosen.push(part);
                }
            }
        }
        chosen
    };

    let patch = window_in(&history, at, None, query.request, &live_games);
    let (games, decks) = counted_parts(&patch).iter().fold((0, 0), |(games, decks), part| {
        (games + part.games, decks + part.decks)
    });

    let mut ids: Vec<&str> = parts
        .values()
        .flat_map(|part| part.cards.keys().map(String::as_str))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let earlier = EarlierWindows::new(&history, at, query.request, &live_games);
    let mut windows: IndexMap<&str, CardWindow> = IndexMap::new();
    let mut shown: IndexMap<&str, CardWindow> = IndexMap::new();
    let mut cards: Vec<WindowedCard> = Vec::new();
    for id in ids {
        let family = card_family(id);
        let own = windows
            .entry(family)
            .or_insert_with(|| window_in(&history, at, Some(family), query.request, &live_games));
        let window = earlier.shown(family, own, |window| {
            counted_parts(window)
                .iter()
                .filter_map(|part| part.cards.get(id))
                .map(|card| i64::from(card.in_deck.games))
                .sum()
        });
        let mut stats: Option<CardStats> = None;
        let (mut games, mut decks) = (0, 0);
        for part in counted_parts(&window) {
            games += part.games;
            decks += part.decks;
            if let Some(card) = part.cards.get(id) {
                match stats.as_mut() {
                    None => stats = Some(card.clone()),
                    Some(held) => add_stats(held, card),
                }
            }
        }
        if let Some(stats) = stats {
            shown.insert(id, window.clone());
            cards.push(WindowedCard {
                window,
                stats,
                games,
                decks,
            });
        }
    }
    // R2089000: the Created cards, likewise.
    let mut ids: Vec<&str> = parts
        .values()
        .flat_map(|part| part.created.keys().map(String::as_str))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let mut created: Vec<WindowedCreated> = Vec::new();
    for id in ids {
        let family = card_family(id);
        let own = windows
            .entry(family)
            .or_insert_with(|| window_in(&history, at, Some(family), query.request, &live_games));
        let window = earlier.shown(family, own, |window| {
            counted_parts(window)
                .iter()
                .filter_map(|part| part.created.get(id))
                .map(|card| i64::from(card.created_played.games + card.created_not_played.games))
                .sum()
        });
        let mut stats: Option<CreatedStats> = None;
        for part in counted_parts(&window) {
            if let Some(card) = part.created.get(id) {
                match stats.as_mut() {
                    None => stats = Some(card.clone()),
                    Some(held) => add_created(held, card),
                }
            }
        }
        if let Some(stats) = stats {
            shown.entry(id).or_insert_with(|| window.clone());
            created.push(WindowedCreated { window, stats });
        }
    }
    // R4676000: each card's choices, likewise.
    let mut ids: Vec<&str> = parts
        .values()
        .flat_map(|part| part.choices.keys().map(String::as_str))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let mut choices: IndexMap<String, CardChoices> = IndexMap::new();
    for id in ids {
        let family = card_family(id);
        let own = windows
            .entry(family)
            .or_insert_with(|| window_in(&history, at, Some(family), query.request, &live_games));
        // R9151000: the window the card's own figures were read over.
        let window = shown.get(id).unwrap_or(own).clone();
        let mut held = CardChoices::default();
        for part in counted_parts(&window) {
            if let Some(card) = part.choices.get(id) {
                held.add(card);
            }
        }
        if !held.is_empty() {
            held.sort();
            choices.insert(id.to_string(), held);
        }
    }
    WindowedReport {
        at: query.at.to_string(),
        patch,
        games,
        decks,
        cards,
        created,
        choices,
    }
}

/// R1994000: one pair of seat pilots' games over a window.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PilotPairFigures {
    /// p1's pilot, then p2's.
    pub pilots: (Pilot, Pilot),
    pub figures: GameFigures,
}

/// R1994000: the game figures over a version's shared window.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WindowedGames {
    /// The shared window, as `windowed_card_stats`' `patch`.
    pub window: CardWindow,
    /// The counted records, whole games kept or not.
    pub records: i64,
    /// The figures of those with whole games kept, if any.
    pub figures: Option<GameFigures>,
    /// The same per pilot pair with games, in `PILOTS` × `PILOTS` order.
    pub pairs: Vec<PilotPairFigures>,
}

/// R1994000: the game figures at `at` over the shared window (R654's gate, as R1367000 amends it).
pub fn windowed_game_figures(
    totals: &StatsTotals,
    history: &[PatchStep],
    at: &str,
    mode: ModeFilter,
    request: WindowRequest,
) -> WindowedGames {
    let collapsed = collapse_gameless(history, |version| totals.games(version));
    let (history, at) = resolve(&collapsed, at);
    let window = window_in(&history, at, None, request, &|version| totals.live_games(version));
    let counts = |key: &RecordsKey| {
        window.counted.contains(&key.patch) && window.sources().contains(&key.source) && mode.counts(key.mode)
    };
    let records = totals
        .records
        .iter()
        .filter(|(key, _)| counts(key))
        .map(|(_, records)| records)
        .sum();
    let mut all = GameTotal::default();
    let mut by_pair: IndexMap<(Pilot, Pilot), GameTotal> = IndexMap::new();
    for (key, total) in totals.game_totals.iter().filter(|(key, _)| counts(key)) {
        all.add(total);
        by_pair.entry(key.pilots).or_default().add(total);
    }
    let pairs = PILOTS
        .iter()
        .flat_map(|p1| PILOTS.iter().map(move |p2| (*p1, *p2)))
        .filter_map(|pilots| {
            Some(PilotPairFigures {
                pilots,
                figures: game_figures(by_pair.get(&pilots)?)?,
            })
        })
        .collect();
    WindowedGames {
        figures: game_figures(&all),
        window,
        records,
        pairs,
    }
}

/// R4552001: per bucket, every turn `windowed_game_figures` counts at `at` (for `swing_baseline`).
pub fn windowed_swing_rows(
    totals: &StatsTotals,
    history: &[PatchStep],
    at: &str,
    mode: ModeFilter,
    request: WindowRequest,
) -> SwingRows {
    let collapsed = collapse_gameless(history, |version| totals.games(version));
    let (history, at) = resolve(&collapsed, at);
    let window = window_in(&history, at, None, request, &|version| totals.live_games(version));
    let mut rows = SwingRows::new();
    for (key, total) in &totals.game_totals {
        if window.counted.contains(&key.patch)
            && window.sources().contains(&key.source)
            && mode.counts(key.mode)
        {
            add_swing_rows(&mut rows, &total.swing);
        }
    }
    rows
}

// R1367000: hand-written histories and records, so each count reads off the test.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::catalog_types::{PerPlayer, PlayerId};
    use crate::wire::events::{GameOverReason, Winner};
    use crate::wire::stats::{
        CreatedUse, GameMode, GameRecord, GameSummary, Pilot, RecordsKey, SeatSummary, SwingTurn,
    };

    const A: &str = "core-001";
    const B: &str = "core-002";

    fn step(version: &str, tier: PatchTier, plays: &[&str]) -> PatchStep {
        PatchStep {
            version: version.to_string(),
            tier,
            plays: plays.iter().map(|family| family.to_string()).collect(),
        }
    }

    fn versions(window: &CardWindow) -> Vec<&str> {
        window.versions.iter().map(String::as_str).collect()
    }

    fn counted(window: &CardWindow) -> Vec<&str> {
        window.counted.iter().map(String::as_str).collect()
    }

    fn none(_: &str) -> i64 {
        0
    }

    fn seat(deck: &[&str]) -> SeatSummary {
        SeatSummary {
            deck: deck.iter().map(|id| id.to_string()).collect(),
            ..SeatSummary::default()
        }
    }

    /// A game p1 won holding `deck` against a card no test reads.
    fn game(id: &str, source: GameSource, patch: &str, deck: &[&str]) -> GameRecord {
        GameRecord {
            id: id.to_string(),
            source,
            mode: GameMode::Bo1,
            patch: patch.to_string(),
            pilots: PerPlayer::new(Pilot::Human, Pilot::Human),
            game: GameSummary {
                first: PlayerId::P1,
                winner: Winner::P1,
                reason: GameOverReason::HeroDeath,
                turns: 5,
                seats: PerPlayer::new(seat(deck), seat(&["core-099"])),
            },
            build: None,
            format: None,
        }
    }

    /// Live games on `patch` that hold no card, so only R654's gate reads them.
    fn add_live(totals: &mut StatsTotals, patch: &str, games: i64) {
        *totals
            .records
            .entry(RecordsKey {
                patch: patch.to_string(),
                source: GameSource::Live,
                mode: GameMode::Bo1,
                pilots: (Pilot::Human, Pilot::Human),
            })
            .or_default() += games;
    }

    fn query<'a>(history: &'a [PatchStep], at: &'a str) -> WindowQuery<'a> {
        WindowQuery {
            history,
            at,
            live_pilot: PilotFilter::Unified,
            mode: ModeFilter::All,
            request: WindowRequest::Gated,
        }
    }

    #[test]
    fn r1367000_a_micro_touching_a_card_reopens_its_window_and_leaves_the_others_alone() {
        let history = [
            step("v1", PatchTier::Major, &[]),
            step("v2", PatchTier::Micro, &[A]),
            step("v3", PatchTier::Micro, &[]),
        ];
        let window = |family| card_window(&history, "v3", family, WindowRequest::Gated, none);
        assert_eq!(versions(&window(Some(A))), ["v2", "v3"]);
        assert_eq!(versions(&window(Some(B))), ["v1", "v2", "v3"]);
        assert_eq!(versions(&window(None)), ["v1", "v2", "v3"]);
        // Before the micro, A's window is its X's.
        assert_eq!(
            versions(&card_window(&history, "v1", Some(A), WindowRequest::Gated, none)),
            ["v1"]
        );
        assert_eq!(card_family("core-001-2"), A);
        assert_eq!(card_family(A), A);
    }

    #[test]
    fn r1367000_a_patch_or_a_major_reopens_every_cards_window() {
        for tier in [PatchTier::Patch, PatchTier::Major] {
            let history = [
                step("v1", PatchTier::Major, &[]),
                step("v2", PatchTier::Micro, &[A]),
                step("v3", tier, &[]),
                step("v4", PatchTier::Micro, &[B]),
            ];
            let window = |family| card_window(&history, "v4", family, WindowRequest::Gated, none);
            assert_eq!(versions(&window(Some(A))), ["v3", "v4"]);
            assert_eq!(versions(&window(Some(B))), ["v4"]);
            assert_eq!(versions(&window(None)), ["v3", "v4"]);
        }
    }

    #[test]
    fn r1367000_a_window_at_999_live_games_falls_back_and_at_1000_it_does_not() {
        let history = [
            step("v1", PatchTier::Major, &[]),
            step("v2", PatchTier::Micro, &[A]),
        ];
        let short = PUBLIC_STATS_MIN_LIVE_GAMES - 1;
        let live = |v2: i64| {
            move |version: &str| {
                if version == "v1" {
                    PUBLIC_STATS_MIN_LIVE_GAMES
                } else {
                    v2
                }
            }
        };

        let fallen = card_window(&history, "v2", Some(A), WindowRequest::Gated, live(short));
        assert_eq!(versions(&fallen), ["v2"]);
        assert_eq!(fallen.live_games, short);
        assert!(!fallen.cleared());
        assert_eq!(fallen.source, WindowSource::Previous);
        assert_eq!(counted(&fallen), ["v1"]);
        assert_eq!(fallen.counted_live_games, PUBLIC_STATS_MIN_LIVE_GAMES);
        // B's window holds both versions' games, and clears.
        let b = card_window(&history, "v2", Some(B), WindowRequest::Gated, live(short));
        assert_eq!((b.source, counted(&b)), (WindowSource::Live, vec!["v1", "v2"]));

        let cleared = card_window(
            &history,
            "v2",
            Some(A),
            WindowRequest::Gated,
            live(PUBLIC_STATS_MIN_LIVE_GAMES),
        );
        assert!(cleared.cleared());
        assert_eq!(
            (cleared.source, counted(&cleared)),
            (WindowSource::Live, vec!["v2"])
        );
    }

    #[test]
    fn r1367000_ai_games_pad_a_window_only_when_its_previous_window_is_short_too() {
        let history = [
            step("v1", PatchTier::Major, &[]),
            step("v2", PatchTier::Micro, &[A]),
        ];
        let short = |_: &str| PUBLIC_STATS_MIN_LIVE_GAMES - 1;
        let padded = card_window(&history, "v2", Some(A), WindowRequest::Gated, short);
        assert_eq!(
            (padded.source, counted(&padded)),
            (WindowSource::Provisional, vec!["v2"])
        );
        assert_eq!(padded.sources(), [GameSource::Live, GameSource::Dev]);
        // The first window has no previous one.
        let first = card_window(&history, "v1", Some(A), WindowRequest::Gated, short);
        assert_eq!(first.source, WindowSource::Provisional);
        // Below the gate, a named source reads the window's own.
        let live = card_window(&history, "v2", Some(A), WindowRequest::Live, short);
        assert_eq!((live.source, counted(&live)), (WindowSource::Live, vec!["v2"]));
        let dev = card_window(&history, "v2", Some(A), WindowRequest::Dev, short);
        assert_eq!((dev.source, counted(&dev)), (WindowSource::Dev, vec!["v2"]));
        // An unknown version is a window of its own.
        let unknown = card_window(&history, "v9", Some(A), WindowRequest::Gated, short);
        assert_eq!(
            (versions(&unknown), unknown.source),
            (vec!["v9"], WindowSource::Provisional)
        );
    }

    #[test]
    fn r1367000_windowed_card_stats_counts_each_card_over_its_own_window() {
        let history = [
            step("v1", PatchTier::Major, &[]),
            step("v2", PatchTier::Micro, &[A]),
        ];
        let mut totals = StatsTotals::default();
        totals.fold(&game("m1", GameSource::Live, "v1", &[A, B]), false);
        totals.fold(&game("m2", GameSource::Live, "v2", &[A, B]), false);
        totals.fold(&game("dev:v2:s:1", GameSource::Dev, "v2", &[A]), false);
        add_live(&mut totals, "v1", PUBLIC_STATS_MIN_LIVE_GAMES);
        add_live(&mut totals, "v2", PUBLIC_STATS_MIN_LIVE_GAMES);

        let report = windowed_card_stats(&totals, &query(&history, "v2"));
        assert_eq!(report.at, "v2");
        assert_eq!(versions(&report.patch), ["v1", "v2"]);
        assert_eq!(report.patch.source, WindowSource::Live);
        // The two folded plus those added on each version.
        assert_eq!(report.games, 2 * PUBLIC_STATS_MIN_LIVE_GAMES + 2);
        let a = report.card(A).expect("A is held");
        assert_eq!(versions(&a.window), ["v2"]);
        assert_eq!((a.stats.in_deck.games, a.stats.in_deck.wins), (1, 1));
        assert_eq!(a.games, PUBLIC_STATS_MIN_LIVE_GAMES + 1);
        assert_eq!(a.decks, 2 * a.games);
        let b = report.card(B).expect("B is held");
        assert_eq!(b.stats.in_deck.games, 2);
        assert_eq!(
            report
                .cards
                .iter()
                .map(|card| card.stats.card.as_str())
                .collect::<Vec<_>>(),
            [A, B, "core-099"]
        );

        // v2 short: A falls back to v1's live games; v1 short too: v2's development game pads A.
        let mut short = StatsTotals::default();
        short.fold(&game("m1", GameSource::Live, "v1", &[A, B]), false);
        short.fold(&game("m2", GameSource::Live, "v2", &[A, B]), false);
        short.fold(&game("dev:v2:s:1", GameSource::Dev, "v2", &[A]), false);
        add_live(&mut short, "v1", PUBLIC_STATS_MIN_LIVE_GAMES - 1);
        let report = windowed_card_stats(&short, &query(&history, "v2"));
        let a = report.card(A).expect("A is held");
        assert_eq!(
            (a.window.source, counted(&a.window)),
            (WindowSource::Previous, vec!["v1"])
        );
        assert_eq!(a.stats.in_deck.games, 1);
        add_live(&mut short, "v1", -1);
        let report = windowed_card_stats(&short, &query(&history, "v2"));
        let a = report.card(A).expect("A is held");
        assert_eq!(a.window.source, WindowSource::Provisional);
        assert_eq!(a.stats.in_deck.games, 2);
        // The window every card shares holds v1's 999 and v2's one, and clears.
        assert_eq!(report.patch.source, WindowSource::Live);
    }

    /// `games` development games of A and B on `patch`.
    fn add_dev(totals: &mut StatsTotals, patch: &str, games: i64) {
        for n in 0..games {
            let id = format!("dev:{patch}:s:{n}");
            totals.fold(&game(&id, GameSource::Dev, patch, &[A, B]), false);
        }
    }

    #[test]
    fn r9151000_a_card_short_of_games_shows_its_newest_earlier_window_with_enough() {
        let history = [
            step("v1", PatchTier::Major, &[]),
            step("v2", PatchTier::Patch, &[]),
            step("v3", PatchTier::Micro, &[A]),
            step("v4", PatchTier::Micro, &[A]),
        ];
        let mut totals = StatsTotals::default();
        add_dev(&mut totals, "v1", 50);
        add_dev(&mut totals, "v2", 30);
        add_dev(&mut totals, "v3", OWN_WINDOW_MIN_GAMES - 1);
        let read = |totals: &StatsTotals, request| {
            let report = windowed_card_stats(
                totals,
                &WindowQuery {
                    request,
                    ..query(&history, "v4")
                },
            );
            let card = report.card(A).cloned();
            (report, card)
        };

        // v4 holds no game of A and v3 one short of the floor, so A shows v2's. Its own window stays v4.
        let (report, a) = read(&totals, WindowRequest::Gated);
        let a = a.expect("A is held");
        assert_eq!(versions(&a.window), ["v4"]);
        assert_eq!(
            (a.window.source, counted(&a.window)),
            (WindowSource::PreviousProvisional, vec!["v2"])
        );
        assert_eq!((a.stats.in_deck.games, a.games, a.decks), (30, 30, 60));
        // B, which no micro touched, keeps the window every card shares.
        let b = report.card(B).expect("B is held");
        assert_eq!(b.window.source, WindowSource::Provisional);
        assert_eq!(counted(&b.window), ["v2", "v3", "v4"]);

        // A named source reads the card's own window alone, as before.
        for request in [WindowRequest::Live, WindowRequest::Dev] {
            assert!(read(&totals, request).1.is_none(), "{request:?}");
        }

        // One game more on v3 and it is the newest with enough; at the floor in its own, A shows its own.
        totals.fold(&game("dev:v3:s:x", GameSource::Dev, "v3", &[A]), false);
        let (_, a) = read(&totals, WindowRequest::Gated);
        assert_eq!(counted(&a.expect("A is held").window), ["v3"]);
        add_dev(&mut totals, "v4", OWN_WINDOW_MIN_GAMES);
        let (_, a) = read(&totals, WindowRequest::Gated);
        let a = a.expect("A is held");
        assert_eq!(
            (a.window.source, counted(&a.window)),
            (WindowSource::Provisional, vec!["v4"])
        );
    }

    #[test]
    fn r9151000_no_card_shows_a_game_older_than_the_patch_before() {
        let history = [
            step("v1", PatchTier::Major, &[]),
            step("v2", PatchTier::Patch, &[]),
            step("v3", PatchTier::Patch, &[]),
        ];
        let mut totals = StatsTotals::default();
        add_dev(&mut totals, "v1", 50);
        add_dev(&mut totals, "v2", 5);
        // `collapse_gameless` keeps the newest patch's tier, so v3 is a window of its own with no game.
        let report = windowed_card_stats(&totals, &query(&history, "v3"));
        assert!(report.card(A).is_none(), "v1 is two patches back");
        add_dev(&mut totals, "v2", 50);
        let report = windowed_card_stats(&totals, &query(&history, "v3"));
        let a = report.card(A).expect("A is held");
        assert_eq!(
            (a.window.source, counted(&a.window)),
            (WindowSource::PreviousProvisional, vec!["v2"])
        );
    }

    #[test]
    fn r2089000_windowed_card_stats_reads_each_created_card_over_its_own_window() {
        // A's token is of A's family, which v2 touched; B is a deck card also made in play.
        const TOKEN: &str = "core-001-1";
        let history = [
            step("v1", PatchTier::Major, &[]),
            step("v2", PatchTier::Micro, &[A]),
        ];
        let made = |id: &str, patch: &str| {
            let mut record = game(id, GameSource::Live, patch, &[B]);
            record.game.seats.p1.created_used = Some(vec![
                CreatedUse {
                    card: TOKEN.to_string(),
                    turn: 2,
                    radiant: false,
                    variant: None,
                    source: None,
                },
                CreatedUse {
                    card: B.to_string(),
                    turn: 3,
                    radiant: true,
                    variant: None,
                    source: None,
                },
            ]);
            record
        };
        let mut totals = StatsTotals::default();
        totals.fold(&made("m1", "v1"), false);
        totals.fold(&made("m2", "v2"), false);
        add_live(&mut totals, "v1", PUBLIC_STATS_MIN_LIVE_GAMES);
        add_live(&mut totals, "v2", PUBLIC_STATS_MIN_LIVE_GAMES);

        let report = windowed_card_stats(&totals, &query(&history, "v2"));
        let ids: Vec<&str> = report.created.iter().map(|row| row.stats.card.as_str()).collect();
        assert_eq!(ids, [TOKEN, B]);
        let token = &report.created[0];
        assert_eq!(versions(&token.window), ["v2"]);
        assert_eq!(
            (token.stats.created_played.games, token.stats.created_played.wins),
            (1, 1)
        );
        assert_eq!(token.stats.created_played_normal.games, 1);
        let b = &report.created[1];
        assert_eq!(versions(&b.window), ["v1", "v2"]);
        assert_eq!(b.stats.created_played.games, 2);
        assert_eq!(b.stats.created_played_radiant.games, 2);
        // B's deck row counts its dealt copies alone; the token, in no deck, has none.
        let deck_b = report.card(B).expect("B is held");
        assert_eq!(deck_b.stats.in_deck.games, 2);
        assert_eq!(deck_b.stats.created_played.games, 0);
        assert!(report.card(TOKEN).is_none());
    }

    #[test]
    fn r1973001_a_patch_no_game_was_played_on_is_read_as_a_micro_over_its_plays() {
        let history = [
            step("v1", PatchTier::Major, &[]),
            step("v2", PatchTier::Patch, &[A]),
            step("v3", PatchTier::Patch, &[]),
            step("v4", PatchTier::Patch, &[]),
        ];
        // v2 had no game before v3 replaced it; v3 had one; v4, the newest, has none yet.
        let games = |version: &str| i64::from(version == "v1" || version == "v3");
        let tiers: Vec<PatchTier> = collapse_gameless(&history, games)
            .iter()
            .map(|step| step.tier)
            .collect();
        assert_eq!(
            tiers,
            [
                PatchTier::Major,
                PatchTier::Micro,
                PatchTier::Patch,
                PatchTier::Patch
            ]
        );
        // A major keeps its tier, games or none.
        let majors = [
            step("v1", PatchTier::Major, &[]),
            step("v2", PatchTier::Major, &[]),
        ];
        assert_eq!(collapse_gameless(&majors, none), majors);

        // v3 had a game, so at v3 it opens every card's window.
        let mut totals = StatsTotals::default();
        totals.fold(&game("m1", GameSource::Live, "v1", &[A, B]), false);
        totals.fold(&game("m3", GameSource::Live, "v3", &[A, B]), false);
        let report = windowed_card_stats(&totals, &query(&history[..3], "v3"));
        assert_eq!(versions(&report.patch), ["v3"]);
        let b = report.card(B).expect("B is held");
        assert_eq!(versions(&b.window), ["v3"]);
        // At v2, read after v3 shipped: v2 is a micro of v1's window, so B keeps v1's game.
        let report = windowed_card_stats(&totals, &query(&history[..3], "v2"));
        assert_eq!(versions(&report.patch), ["v1", "v2"]);
        let b = report.card(B).expect("B is held");
        assert_eq!(
            (versions(&b.window), b.stats.in_deck.games),
            (vec!["v1", "v2"], 1)
        );
        let a = report.card(A);
        assert!(a.is_none_or(|a| versions(&a.window) == ["v2"]));
        // A development game counts: v2 with one keeps its tier.
        totals.fold(&game("dev:v2:s:1", GameSource::Dev, "v2", &[B]), false);
        let report = windowed_card_stats(&totals, &query(&history[..3], "v2"));
        assert_eq!(versions(&report.patch), ["v2"]);
    }

    #[test]
    fn r1973002_patch_windows_lists_each_shared_window_newest_first_with_its_games() {
        let history = [
            step("v1", PatchTier::Major, &[]),
            step("v1b", PatchTier::Micro, &[A]),
            step("v2", PatchTier::Patch, &[A]),
            step("v3", PatchTier::Patch, &[B]),
            step("v3b", PatchTier::Micro, &[]),
        ];
        let games = |version: &str| match version {
            "v1" => 10,
            "v1b" => 5,
            "v3" => 7,
            "v3b" => 1,
            _ => 0,
        };
        let live = |version: &str| i64::from(version == "v3");
        let windows = patch_windows(&history, games, live);
        let listed: Vec<(Vec<&str>, i64, i64)> = windows
            .iter()
            .map(|window| {
                (
                    window.versions.iter().map(String::as_str).collect(),
                    window.games,
                    window.live_games,
                )
            })
            .collect();
        // v2 had no game, so it folds into v1's window.
        assert_eq!(
            listed,
            [(vec!["v3", "v3b"], 8, 1), (vec!["v1", "v1b", "v2"], 15, 0)]
        );
        assert!(patch_windows(&[], none, none).is_empty());
    }

    #[test]
    fn r3526000_a_patch_counts_the_games_of_its_micros_and_the_newest_patch_keeps_its_tier() {
        // As v0.5.11 and v0.5.12 shipped: each patch with its micro in one commit, so every game was filed
        // under the micro.
        let history = [
            step("v1", PatchTier::Major, &[]),
            step("v2", PatchTier::Patch, &[A]),
            step("v2b", PatchTier::Micro, &[]),
            step("v3", PatchTier::Patch, &[]),
            step("v3b", PatchTier::Micro, &[]),
            step("v4", PatchTier::Patch, &[B]),
            step("v4b", PatchTier::Micro, &[]),
            step("v4c", PatchTier::Micro, &[]),
        ];
        // v2's micro had games; v3 and its micro none before v4 replaced them; v4, the newest, none yet.
        let games = |version: &str| match version {
            "v1" => 4,
            "v2b" => 3,
            _ => 0,
        };
        let tiers: Vec<PatchTier> = collapse_gameless(&history, games)
            .iter()
            .map(|step| step.tier)
            .collect();
        assert_eq!(
            tiers,
            [
                PatchTier::Major,
                PatchTier::Patch,
                PatchTier::Micro,
                PatchTier::Micro,
                PatchTier::Micro,
                PatchTier::Patch,
                PatchTier::Micro,
                PatchTier::Micro
            ]
        );
        let windows = patch_windows(&history, games, none);
        let listed: Vec<(Vec<&str>, i64)> = windows
            .iter()
            .map(|window| (window.versions.iter().map(String::as_str).collect(), window.games))
            .collect();
        assert_eq!(
            listed,
            [
                (vec!["v4", "v4b", "v4c"], 0),
                (vec!["v2", "v2b", "v3", "v3b"], 3),
                (vec!["v1"], 4)
            ]
        );

        // At v2b every card's window opens at v2, so B no longer counts v1's game.
        let mut totals = StatsTotals::default();
        totals.fold(&game("m1", GameSource::Live, "v1", &[A, B]), false);
        totals.fold(&game("m2", GameSource::Live, "v2b", &[A, B]), false);
        let report = windowed_card_stats(&totals, &query(&history, "v2b"));
        assert_eq!(versions(&report.patch), ["v2", "v2b"]);
        let b = report.card(B).expect("B is held");
        assert_eq!(versions(&b.window), ["v2", "v2b"]);
    }

    #[test]
    fn r4552001_the_turns_an_ordinary_turn_is_read_off_are_the_window_every_card_shares() {
        let history = [
            step("v1", PatchTier::Major, &[]),
            step("v2", PatchTier::Patch, &[]),
            step("v3", PatchTier::Micro, &[A]),
        ];
        // One record a version, its p1 two turns (one row of each bucket), the second ending at its win.
        let with_rows = |id: &str, patch: &str| {
            let mut record = game(id, GameSource::Live, patch, &[A]);
            record.game.seats.p1.swing_turns = Some(vec![
                SwingTurn {
                    turn: 1,
                    eval: 0,
                    acting: Vec::new(),
                    facing: Vec::new(),
                },
                SwingTurn {
                    turn: 3,
                    eval: 0,
                    acting: Vec::new(),
                    facing: Vec::new(),
                },
            ]);
            record
        };
        let mut totals = StatsTotals::default();
        for record in [
            with_rows("m1", "v1"),
            with_rows("m2", "v2"),
            with_rows("m3", "v3"),
        ] {
            totals.fold(&record, false);
        }
        let rows = windowed_swing_rows(&totals, &history, "v3", ModeFilter::All, WindowRequest::Gated);
        // v2's patch opened the window: v2's and v3's records, not v1's.
        assert_eq!(rows.keys().copied().collect::<Vec<i32>>(), [1, 2]);
        assert_eq!(rows[&1][0], 2);
        assert_eq!(rows[&2][0], 2);
        // A mode the records are not under counts none.
        assert!(
            windowed_swing_rows(
                &totals,
                &history,
                "v3",
                ModeFilter::Only(GameMode::Random),
                WindowRequest::Gated
            )
            .is_empty()
        );
    }

    #[test]
    fn r1994000_game_figures_at_a_version_count_the_window_every_card_shares() {
        let history = [
            step("v1", PatchTier::Major, &[]),
            step("v2", PatchTier::Patch, &[]),
            step("v3", PatchTier::Micro, &[A]),
        ];
        let piloted = |record: GameRecord, p1: Pilot, p2: Pilot| GameRecord {
            pilots: PerPlayer::new(p1, p2),
            ..record
        };
        let mut totals = StatsTotals::default();
        for record in [
            game("m1", GameSource::Live, "v2", &[A]),
            piloted(game("m2", GameSource::Live, "v3", &[A]), Pilot::Human, Pilot::Ai),
            piloted(
                game("dev:v3:s:1", GameSource::Dev, "v3", &[B]),
                Pilot::Ai,
                Pilot::Ai,
            ),
        ] {
            totals.fold(&record, false);
        }
        let at = |totals: &StatsTotals, mode| {
            windowed_game_figures(totals, &history, "v3", mode, WindowRequest::Gated)
        };

        // Two live games in v2's window, none before: provisional, padded by the AI game.
        let games = at(&totals, ModeFilter::All);
        assert_eq!(
            games.window,
            windowed_card_stats(&totals, &query(&history, "v3")).patch
        );
        assert_eq!(versions(&games.window), ["v2", "v3"]);
        assert_eq!(games.window.source, WindowSource::Provisional);
        let figures = games.figures.as_ref().expect("the window has games");
        assert_eq!((games.records, figures.games, figures.first_wins), (3, 3, 3));
        let pairs: Vec<((Pilot, Pilot), i64)> = games
            .pairs
            .iter()
            .map(|pair| (pair.pilots, pair.figures.games))
            .collect();
        assert_eq!(
            pairs,
            [
                ((Pilot::Human, Pilot::Human), 1),
                ((Pilot::Human, Pilot::Ai), 1),
                ((Pilot::Ai, Pilot::Ai), 1)
            ]
        );

        // At the gate live games alone count; records without games (folded before figures were kept) count
        // in `records` only.
        add_live(&mut totals, "v2", PUBLIC_STATS_MIN_LIVE_GAMES);
        let games = at(&totals, ModeFilter::All);
        assert_eq!(games.window.source, WindowSource::Live);
        assert_eq!(games.records, PUBLIC_STATS_MIN_LIVE_GAMES + 2);
        assert_eq!(games.figures.map(|figures| figures.games), Some(2));
        assert_eq!(games.pairs.len(), 2);

        // A mode no record was played in has no figures.
        let conquest = at(&totals, ModeFilter::Only(GameMode::Bo3));
        assert_eq!(
            (conquest.records, conquest.figures, conquest.pairs),
            (0, None, Vec::new())
        );
    }

    #[test]
    fn r2777001_constructed_counts_best_of_one_and_conquest_together_and_no_all_random_game() {
        let history = [step("v1", PatchTier::Major, &[])];
        let in_mode = |record: GameRecord, mode: GameMode| GameRecord { mode, ..record };
        let mut totals = StatsTotals::default();
        for record in [
            in_mode(game("m1", GameSource::Live, "v1", &[A]), GameMode::Bo1),
            in_mode(game("m2", GameSource::Live, "v1", &[A]), GameMode::Bo3),
            in_mode(game("m3", GameSource::Live, "v1", &[A, B]), GameMode::Random),
        ] {
            totals.fold(&record, false);
        }
        // Every mode's live games still count toward R654's gate.
        add_live(&mut totals, "v1", PUBLIC_STATS_MIN_LIVE_GAMES - 3);
        let read = |mode: ModeFilter| {
            windowed_card_stats(
                &totals,
                &WindowQuery {
                    mode,
                    ..query(&history, "v1")
                },
            )
        };

        let constructed = read(ModeFilter::Constructed);
        assert_eq!(constructed.patch.source, WindowSource::Live);
        let a = constructed.card(A).expect("A was in two constructed decks");
        assert_eq!((a.stats.in_deck.games, a.stats.in_deck.wins), (2, 2));
        assert!(
            constructed.card(B).is_none(),
            "B was only ever dealt in All Random"
        );

        let random = read(ModeFilter::Only(GameMode::Random));
        assert_eq!(random.card(A).map(|card| card.stats.in_deck.games), Some(1));
        assert_eq!(random.patch.source, WindowSource::Live);

        // The pair of modes reads each mode's own figures, summed.
        let one = |mode| {
            read(ModeFilter::Only(mode))
                .card(A)
                .map_or(0, |card| card.stats.in_deck.games)
        };
        assert_eq!(one(GameMode::Bo1) + one(GameMode::Bo3), 2);
        assert!(
            ModeFilter::Constructed.counts(GameMode::Bo3)
                && !ModeFilter::Constructed.counts(GameMode::Random)
        );

        let games = windowed_game_figures(
            &totals,
            &history,
            "v1",
            ModeFilter::Constructed,
            WindowRequest::Gated,
        );
        assert_eq!(games.records, PUBLIC_STATS_MIN_LIVE_GAMES - 1);
    }
}
