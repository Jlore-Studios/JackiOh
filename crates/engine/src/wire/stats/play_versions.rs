//! R4675000: a card's play versions, runs of shipped versions over which it plays the same
//! (`jackioh_cards::play_versions`), and R4675001: each one's figures, R377's breakdowns summed over its span
//! against one field of every play version.
//!
//! No window (R1367000): only a change to its play ends one. It counts live games once they reach R654's
//! gate, `PUBLIC_STATS_MIN_LIVE_GAMES`, else live and development, never another's. No figure names its
//! source (R661); versions are compared, never parsed or ordered (R105).
//!
//! Id `<card>~<first version>` (`PLAY_VERSION_MARK`; `@` is a past version's, R3538002): its first never
//! moves.
//!
//! Rows also carry: R4678001, the patches reached (`patch_windows`, R1973002); R5033000, the first version's
//! ship position; R5037000, Win rate (R3185000) and Play rate (R3950000) as summed tallies; R5035000, the
//! iteration label, R5479000 with a sort key; R5036000, Decisiveness (R4552001) against one baseline.
//! R5040000: `major_line_versions` cuts them to the newest major's line. R8230000: the tokens' play versions
//! follow the deck cards', each read from its Created tallies against a Created field of their own; none
//! moves a deck card's row.

use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Serialize};

use super::window::{Part, PatchStep, PatchTier, part_of, patch_windows, versions_held};
use super::{
    CardStats, CardTier, CreatedStats, DECIMALS, DecisivenessRow, GameMode, GameSource, ModeFilter,
    NO_FIGURE, PilotFilter, StatsField, StatsTotals, SwingRows, SwingTally, Tally, add_created, add_stats,
    add_swing_rows, adjusted_interval, adjusted_win_rate, created_adjusted, created_field,
    decisiveness_rows_with_created, format_decisiveness, held_adjusted, percent, play_rate, seen,
    stats_field, swing_baseline, tier_of, to_fixed, win_rate,
};
use crate::catalog::RULE_MADE_DEF_IDS;
use crate::config::{PERCENT, PUBLIC_STATS_MIN_LIVE_GAMES, TIER_BAND_HIGH, TIER_BAND_LOW};

/// R4675000: joins a card's id to the first version.
pub const PLAY_VERSION_MARK: char = '~';

/// R5035000: an iteration label's prefix.
pub const ITERATION_MARK: char = 'v';

/// R5035000: a card's first play version's iteration.
pub const FIRST_ITERATION: u32 = 1;

/// R5479000: number, letter count, letters; the count first gives R3631000's order (`z` before `aa`).
pub type IterationSortKey = (u32, usize, String);

/// R4675000: the id of `card`'s play version from `first`.
pub fn play_version_id(card: &str, first: &str) -> String {
    format!("{card}{PLAY_VERSION_MARK}{first}")
}

/// R4675000: a run of shipped versions playing the same.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlayVersion {
    /// `play_version_id(card, first)`.
    pub id: String,
    pub card: String,
    /// The card's name at its last version.
    pub name: String,
    /// Its shipped versions, oldest first.
    pub versions: Vec<String>,
    /// Whether its last version is still open.
    pub live: bool,
    /// R5035000: its number, from `FIRST_ITERATION`; a new one where the face changed.
    pub iteration: u32,
    /// R5035000: its letters (R3631000's, b to z, then aa), `""` first: next where only play changed.
    pub iteration_letters: String,
}

impl PlayVersion {
    /// Its first shipped version.
    pub fn first(&self) -> &str {
        self.versions.first().map_or("", String::as_str)
    }

    /// Its last shipped version: the newest while live.
    pub fn last(&self) -> &str {
        self.versions.last().map_or("", String::as_str)
    }

    /// R5035000: its label: `v1`, `v1b`, `v2`.
    pub fn iteration_label(&self) -> String {
        format!("{ITERATION_MARK}{}{}", self.iteration, self.iteration_letters)
    }

    /// R5479000: the sort key sent beside `iteration_label`.
    pub fn iteration_sort_key(&self) -> IterationSortKey {
        (
            self.iteration,
            self.iteration_letters.len(),
            self.iteration_letters.clone(),
        )
    }
}

/// R4675001: what `play_version_figures` reads.
#[derive(Clone, Debug)]
pub struct PlayVersionQuery<'a> {
    /// The play versions, in table order.
    pub versions: &'a [PlayVersion],
    /// R8230000: the tokens' play versions, after `versions`, read from their Created tallies against their
    /// own Created field; none moves a row of `versions`.
    pub tokens: &'a [PlayVersion],
    /// R4678001: every shipped version in order, whose windows `patches` counts.
    pub history: &'a [PatchStep],
    /// A live record's seats (R807000); a development record counts both (R378).
    pub live_pilot: PilotFilter,
    /// R377: match types counted; R654's gate counts every mode.
    pub mode: ModeFilter,
    /// R654's floor for a tier, and never-drawn games for a drawn delta (R3070000).
    pub min_sample: i64,
}

/// R4675001: one play version's figures.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayVersionFigures {
    pub id: String,
    pub card: String,
    pub name: String,
    pub first: String,
    pub last: String,
    pub live: bool,
    /// R5035000: its `iteration_label()`, however read or cut.
    pub iteration: String,
    /// R5479000: its `iteration_sort_key()`.
    pub iteration_sort: IterationSortKey,
    /// R4678001: shared windows reached (`patch_windows`, R1973002; gameless ones fold, R1973001), each once.
    pub patches: usize,
    /// R5033000: its first version's ship position, `None` if absent: the client sorts by it, not by name
    /// (R105).
    pub first_shipped: Option<usize>,
    /// Games counted: decks holding it, under All Random decks seeing it (R2777002), rule-made the seats
    /// making one (R3070000).
    pub games: i64,
    /// R2777000, R3022000: adjusted win rate against the field, 95% range (R2895000).
    pub adjusted_win_rate: Option<f64>,
    pub adjusted_low: Option<f64>,
    pub adjusted_high: Option<f64>,
    /// R5036000: R4552001's Decisiveness; none below the floor or without turns.
    pub decisiveness: Option<f64>,
    /// R3022000: its tier, at the floor.
    pub tier: Option<CardTier>,
    pub has_enough_games: bool,
    /// R5037000: win rate over `games`, as R3185000 reads it; `None`, not 0%, with none. Floor (R654):
    /// `has_enough_games`.
    pub win_rate: Option<f64>,
    /// R5037000: played over seen (R3950000), rule-made used over made (R3070000); `None` if unseen, not 0%.
    pub play_rate: Option<f64>,
    /// R8230000: a token's play version (`PlayVersionQuery::tokens`), read as a Created card.
    pub token: bool,
}

/// R4675001: every play version's figures, field and band.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayVersionTable {
    /// R3022000: read from every play version.
    pub field: StatsField,
    pub band_low: f64,
    pub band_high: f64,
    /// R5036000: the typical Decisiveness (R4552001's `m`), for the tooltip.
    pub decisiveness: f64,
    /// R8230000: the token rows' typical Decisiveness, read as Created cards' (R4552002).
    pub created_decisiveness: f64,
    pub min_sample: i64,
    pub versions: Vec<PlayVersionFigures>,
}

/// Breakdowns over a span, Created figures (R2089000), and sources.
struct Summed {
    stats: Option<CardStats>,
    created: Option<CreatedStats>,
    sources: &'static [GameSource],
}

impl Summed {
    /// R5036000: `card`'s Decisiveness turns; rule-made, its Created copies' (R4552002), as games (R3070000).
    fn swing_row<'a>(&'a self, card: &str, empty: &'a SwingTally) -> DecisivenessRow<'a> {
        match self.created.as_ref() {
            Some(created) if RULE_MADE_DEF_IDS.contains(&card) => DecisivenessRow {
                tally: &created.swing,
                made: true,
            },
            _ => DecisivenessRow {
                tally: self.stats.as_ref().map_or(empty, |stats| stats.swing.or(empty)),
                made: false,
            },
        }
    }
}

/// A span's sources: live once past R654's gate, else with development (R1367000).
fn span_sources(live_games: i64) -> &'static [GameSource] {
    if live_games >= PUBLIC_STATS_MIN_LIVE_GAMES {
        &[GameSource::Live]
    } else {
        &[GameSource::Live, GameSource::Dev]
    }
}

/// SPEC §11 R8340002: every play version's sums, then every token's, a shipped version at a time: its parts
/// are read, its play versions' cards added, and let go before the next, so no table holds every version's
/// parts. A span reads its held versions' sources (`span_sources`). The swing buckets are read sorted, and the
/// rest are counts, so the order the parts are added in changes no figure.
fn sums_of(totals: &StatsTotals, query: &PlayVersionQuery) -> (Vec<Summed>, Vec<Summed>) {
    let held = versions_held(totals);
    let every: Vec<&PlayVersion> = query.versions.iter().chain(query.tokens).collect();
    let mut readers: IndexMap<&str, Vec<usize>> = IndexMap::new();
    let mut sums: Vec<Summed> = Vec::with_capacity(every.len());
    for (index, version) in every.iter().enumerate() {
        let spanned: Vec<&str> = version
            .versions
            .iter()
            .map(String::as_str)
            .filter(|shipped| held.contains(shipped))
            .collect();
        for shipped in &spanned {
            readers.entry(shipped).or_default().push(index);
        }
        sums.push(Summed {
            stats: None,
            created: None,
            sources: span_sources(spanned.iter().map(|shipped| totals.live_games(shipped)).sum()),
        });
    }
    for version in held {
        let Some(reading) = readers.get(version) else {
            continue;
        };
        for source in [GameSource::Live, GameSource::Dev] {
            if !reading.iter().any(|index| sums[*index].sources.contains(&source)) {
                continue;
            }
            let part = part_of(totals, version, source, query.live_pilot, query.mode);
            for index in reading {
                add_part(&mut sums[*index], &every[*index].card, source, &part);
            }
        }
    }
    let tokens = sums.split_off(query.versions.len());
    (sums, tokens)
}

/// One part's `card`, if `sum` reads its source.
fn add_part(sum: &mut Summed, card: &str, source: GameSource, part: &Part) {
    if !sum.sources.contains(&source) {
        return;
    }
    if let Some(stats) = part.cards.get(card) {
        match sum.stats.as_mut() {
            None => sum.stats = Some(stats.clone()),
            Some(held) => add_stats(held, stats),
        }
    }
    if let Some(stats) = part.created.get(card) {
        match sum.created.as_mut() {
            None => sum.created = Some(stats.clone()),
            Some(held) => add_created(held, stats),
        }
    }
}

/// R5036000: every counted record's turns, each (version, source) once, every pilot, as
/// `windowed_swing_rows`.
fn counted_swing_rows(
    totals: &StatsTotals,
    versions: &[PlayVersion],
    sums: &[Summed],
    mode: ModeFilter,
) -> SwingRows {
    let counted: IndexSet<(&str, GameSource)> = versions
        .iter()
        .zip(sums)
        .flat_map(|(version, sum)| {
            version
                .versions
                .iter()
                .flat_map(|shipped| sum.sources.iter().map(move |source| (shipped.as_str(), *source)))
        })
        .collect();
    let mut rows = SwingRows::new();
    for (key, total) in &totals.game_totals {
        if counted.contains(&(key.patch.as_str(), key.source)) && mode.counts(key.mode) {
            add_swing_rows(&mut rows, &total.swing);
        }
    }
    rows
}

/// R4675001: every play version's figures over `totals`, read as `GET /api/stats/cards` reads a card's (R377,
/// R2777000, R2895000, R3022000, R3070000), against a field of every queried version. Versions before R376
/// add nothing.
pub fn play_version_figures(totals: &StatsTotals, query: &PlayVersionQuery) -> PlayVersionTable {
    let (sums, token_sums) = sums_of(totals, query);
    let floor = crate::capped_i32(query.min_sample);
    let field = stats_field(sums.iter().filter_map(|sum| sum.stats.as_ref()), floor);
    // R5036000: one baseline for every row.
    let empty = SwingTally::default();
    let rows: Vec<DecisivenessRow> = query
        .versions
        .iter()
        .zip(&sums)
        .map(|(version, sum)| sum.swing_row(&version.card, &empty))
        .collect();
    let baseline = swing_baseline(&counted_swing_rows(totals, query.versions, &sums, query.mode));
    // R8230000: the tokens' spans, read as Created cards against their own fields, on the deck rows'
    // baseline; the deck rows' field and figures are read as without them.
    let token_rows: Vec<(&str, &SwingTally)> = query
        .tokens
        .iter()
        .zip(&token_sums)
        .map(|(version, sum)| {
            let tally = sum.created.as_ref().map_or(&empty, |created| &created.swing);
            (version.card.as_str(), tally)
        })
        .collect();
    let decisive = decisiveness_rows_with_created(&rows, &token_rows, &baseline);
    let made_field = created_field(token_sums.iter().filter_map(|sum| sum.created.as_ref()), &field);
    // R4678001: each version's window (R1973002).
    let windows = patch_windows(
        query.history,
        |version| totals.games(version),
        |version| totals.live_games(version),
    );
    let window_of: IndexMap<&str, usize> = windows
        .iter()
        .enumerate()
        .flat_map(|(index, window)| {
            window
                .versions
                .iter()
                .map(move |version| (version.as_str(), index))
        })
        .collect();
    // R5033000: each version's ship position.
    let position_of: IndexMap<&str, usize> = query
        .history
        .iter()
        .enumerate()
        .map(|(index, step)| (step.version.as_str(), index))
        .collect();
    let tokens =
        query
            .tokens
            .iter()
            .zip(&token_sums)
            .zip(&decisive.created)
            .map(|((version, sum), decisiveness)| {
                token_figures_of(
                    version,
                    sum,
                    (&made_field, &field),
                    query,
                    (&window_of, &position_of),
                    *decisiveness,
                )
            });
    let versions = query
        .versions
        .iter()
        .zip(&sums)
        .zip(&decisive.read)
        .map(|((version, sum), decisiveness)| {
            figures_of(
                version,
                sum,
                &field,
                query,
                &window_of,
                &position_of,
                *decisiveness,
            )
        })
        .chain(tokens)
        .collect();
    PlayVersionTable {
        field,
        band_low: TIER_BAND_LOW,
        band_high: TIER_BAND_HIGH,
        decisiveness: decisive.field.typical,
        created_decisiveness: decisive.created_field.typical,
        min_sample: query.min_sample,
        versions,
    }
}

/// R5040000: the Major patch running view's live play versions, cut from the last `PatchTier::Major` of
/// `history` (R105: matched, not parsed); closed ones go. No major: all of `history`.
pub fn major_line_versions(versions: &[PlayVersion], history: &[PatchStep]) -> Vec<PlayVersion> {
    let from = newest_major_start(history);
    let line: IndexSet<&str> = history[from..].iter().map(|step| step.version.as_str()).collect();
    versions
        .iter()
        .filter(|version| version.live)
        .filter_map(|version| {
            let cut: Vec<String> = version
                .versions
                .iter()
                .filter(|shipped| line.contains(shipped.as_str()))
                .cloned()
                .collect();
            (!cut.is_empty()).then(|| PlayVersion {
                versions: cut,
                ..version.clone()
            })
        })
        .collect()
}

fn newest_major_start(history: &[PatchStep]) -> usize {
    history
        .iter()
        .rposition(|step| step.tier == PatchTier::Major)
        .unwrap_or(0)
}

/// R9533000: each version, closed ones too, cut to the `lines` major lines before `history`'s newest, one
/// cut spanning them all; fewer when the history holds fewer.
pub fn past_line_versions(versions: &[PlayVersion], history: &[PatchStep], lines: usize) -> Vec<PlayVersion> {
    let majors: Vec<usize> = history
        .iter()
        .enumerate()
        .filter(|(_, step)| step.tier == PatchTier::Major)
        .map(|(at, _)| at)
        .collect();
    let Some((&newest, before)) = majors.split_last() else {
        return Vec::new();
    };
    let from = before[before.len().saturating_sub(lines)..]
        .first()
        .copied()
        .unwrap_or(newest);
    let held: IndexSet<&str> = history[from..newest]
        .iter()
        .map(|step| step.version.as_str())
        .collect();
    versions
        .iter()
        .filter_map(|version| {
            let cut: Vec<String> = version
                .versions
                .iter()
                .filter(|shipped| held.contains(shipped.as_str()))
                .cloned()
                .collect();
            (!cut.is_empty()).then(|| PlayVersion {
                versions: cut,
                ..version.clone()
            })
        })
        .collect()
}

/// R6008000: the versions `history` ships before its newest major's line; no major, none.
pub fn versions_before_newest_major(history: &[PatchStep]) -> IndexSet<&str> {
    history[..newest_major_start(history)]
        .iter()
        .map(|step| step.version.as_str())
        .collect()
}

/// R4678001: shared windows `version` reaches; both run in order.
fn patches_of(version: &PlayVersion, window_of: &IndexMap<&str, usize>) -> usize {
    let mut reached: Vec<usize> = version
        .versions
        .iter()
        .filter_map(|shipped| window_of.get(shipped.as_str()).copied())
        .collect();
    reached.dedup();
    reached.len()
}

/// One row, as `get_cards` reads a card.
fn figures_of(
    version: &PlayVersion,
    sum: &Summed,
    field: &StatsField,
    query: &PlayVersionQuery,
    window_of: &IndexMap<&str, usize>,
    position_of: &IndexMap<&str, usize>,
    decisiveness: Option<f64>,
) -> PlayVersionFigures {
    let stats = sum.stats.as_ref();
    // R3070000: rule-made, in no deck: seats that made one (R2089000).
    let made = RULE_MADE_DEF_IDS
        .contains(&version.card.as_str())
        .then(|| sum.created.as_ref().map(CreatedStats::made))
        .flatten();
    // R2777002: All Random counts decks that saw it.
    let counted: Tally = made.unwrap_or_else(|| {
        stats
            .map(|stats| match query.mode {
                ModeFilter::Only(GameMode::Random) => seen(stats),
                _ => stats.in_deck,
            })
            .unwrap_or_default()
    });
    let games = i64::from(counted.games);
    let has_enough_games = games >= query.min_sample;
    let rate = win_rate(&counted);
    let played = play_rate(stats, sum.created.as_ref(), made.as_ref());
    let (adjusted, range) = match made {
        Some(made) => {
            held_adjusted(&made, field).map_or((None, None), |(rate, range)| (Some(rate), Some(range)))
        }
        None => (
            stats.and_then(|stats| adjusted_win_rate(stats, field)),
            stats.and_then(|stats| adjusted_interval(stats, field)),
        ),
    };
    let tier = adjusted
        .zip(range)
        .filter(|_| has_enough_games)
        .map(|(rate, (low, high))| tier_of(rate, low, high));
    PlayVersionFigures {
        id: version.id.clone(),
        card: version.card.clone(),
        name: version.name.clone(),
        first: version.first().to_string(),
        last: version.last().to_string(),
        live: version.live,
        iteration: version.iteration_label(),
        iteration_sort: version.iteration_sort_key(),
        patches: patches_of(version, window_of),
        first_shipped: position_of.get(version.first()).copied(),
        games,
        adjusted_win_rate: adjusted,
        adjusted_low: range.map(|(low, _)| low),
        adjusted_high: range.map(|(_, high)| high),
        decisiveness: decisiveness.filter(|_| has_enough_games),
        tier,
        has_enough_games,
        win_rate: rate,
        play_rate: played,
        token: false,
    }
}

/// R8230000: a token's row, as `get_cards` reads a Created card (R2089000, R3070000, R4082000): its games,
/// win rate and adjusted win rate the seats that made one over the span, against `fields`' Created field
/// (`created_field`), or the deck rows' for one a rule makes; its play rate the made seats that used one.
fn token_figures_of(
    version: &PlayVersion,
    sum: &Summed,
    (created, deck): (&StatsField, &StatsField),
    query: &PlayVersionQuery,
    (window_of, position_of): (&IndexMap<&str, usize>, &IndexMap<&str, usize>),
    decisiveness: Option<f64>,
) -> PlayVersionFigures {
    let made = sum.created.as_ref().map(CreatedStats::made).unwrap_or_default();
    let games = i64::from(made.games);
    let has_enough_games = games >= query.min_sample;
    let adjusted = sum
        .created
        .as_ref()
        .and_then(|stats| created_adjusted(stats, created, deck));
    let tier = adjusted
        .filter(|_| has_enough_games)
        .map(|(rate, (low, high))| tier_of(rate, low, high));
    PlayVersionFigures {
        id: version.id.clone(),
        card: version.card.clone(),
        name: version.name.clone(),
        first: version.first().to_string(),
        last: version.last().to_string(),
        live: version.live,
        iteration: version.iteration_label(),
        iteration_sort: version.iteration_sort_key(),
        patches: patches_of(version, window_of),
        first_shipped: position_of.get(version.first()).copied(),
        games,
        adjusted_win_rate: adjusted.map(|(rate, _)| rate),
        adjusted_low: adjusted.map(|(_, (low, _))| low),
        adjusted_high: adjusted.map(|(_, (_, high))| high),
        decisiveness: decisiveness.filter(|_| has_enough_games),
        tier,
        has_enough_games,
        win_rate: win_rate(&made),
        play_rate: play_rate(sum.stats.as_ref(), sum.created.as_ref(), Some(&made)),
        token: true,
    }
}

/// R4675001: the table as text: field, band, a line per version, counts.
pub fn format_play_versions(table: &PlayVersionTable) -> String {
    let field = &table.field;
    let mut lines = vec![format!(
        "Play versions read against a field of {} play versions (centre {} points, spread {} points); band {}–{}; a typical play version's Decisiveness {}; a tier from {} games.",
        field.cards,
        to_fixed(field.center * f64::from(PERCENT), DECIMALS),
        to_fixed(field.spread * f64::from(PERCENT), DECIMALS),
        percent(Some(table.band_low)),
        percent(Some(table.band_high)),
        format_decisiveness(Some(table.decisiveness)),
        table.min_sample
    )];
    for row in &table.versions {
        lines.push(format!(
            "{} {} {}..{}{} games {} adjusted {} ({}–{}) decisiveness {} tier {}",
            row.id,
            row.name,
            row.first,
            row.last,
            if row.live { " live" } else { "" },
            row.games,
            percent(row.adjusted_win_rate),
            percent(row.adjusted_low),
            percent(row.adjusted_high),
            format_decisiveness(row.decisiveness),
            row.tier.map_or(NO_FIGURE, CardTier::as_str)
        ));
    }
    let mut cards: Vec<&str> = table.versions.iter().map(|row| row.card.as_str()).collect();
    cards.sort_unstable();
    cards.dedup();
    let count =
        |keep: &dyn Fn(&PlayVersionFigures) -> bool| table.versions.iter().filter(|row| keep(row)).count();
    lines.push(format!(
        "{} play versions of {} cards ({} live); {} with games; {} with {} games or more ({} live, {} closed).",
        table.versions.len(),
        cards.len(),
        count(&|row| row.live),
        count(&|row| row.games > 0),
        count(&|row| row.has_enough_games),
        table.min_sample,
        count(&|row| row.has_enough_games && row.live),
        count(&|row| row.has_enough_games && !row.live)
    ));
    lines.join("\n")
}

// R4675001: hand-written records, so each sum reads off the test.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{
        ADJUSTED_FIELD_MIN_CARDS, COIN_DEF_ID, DECISIVENESS_PRIOR_CENTER, DORMANT_STARSHIP_DEF_ID,
    };
    use crate::wire::catalog_types::{PerPlayer, PlayerId};
    use crate::wire::events::{GameOverReason, Winner};
    use crate::wire::stats::{
        CardStatsFilter, CreatedUse, FaceTally, GameRecord, GameSummary, OfferTally, PatchTier, Pilot,
        RecordsKey, SeatSummary, SourceFilter, Sparse, SwingReport, SwingTurn, WindowQuery, WindowRequest,
        card_stats_of, swing_report, swing_rows_of, windowed_card_stats, windowed_swing_rows,
    };

    const A: &str = "core-001";
    const B: &str = "core-002";
    const C: &str = "core-003";
    const D: &str = "core-004";
    /// The opponent's card, no play version's.
    const OTHER: &str = "core-099";

    fn version(card: &str, versions: &[&str], live: bool) -> PlayVersion {
        PlayVersion {
            id: play_version_id(card, versions[0]),
            card: card.to_string(),
            name: format!("{card} name"),
            versions: versions.iter().map(|version| version.to_string()).collect(),
            live,
            iteration: FIRST_ITERATION,
            iteration_letters: String::new(),
        }
    }

    /// A game on `patch` with `deck`, p1 winning when `won`.
    fn game(id: &str, source: GameSource, patch: &str, deck: &[&str], won: bool) -> GameRecord {
        let seat = |deck: &[&str]| SeatSummary {
            deck: deck.iter().map(|id| id.to_string()).collect(),
            opening: deck.iter().map(|id| id.to_string()).collect(),
            ..SeatSummary::default()
        };
        GameRecord {
            id: id.to_string(),
            source,
            mode: GameMode::Bo1,
            patch: patch.to_string(),
            pilots: PerPlayer::new(Pilot::Human, Pilot::Human),
            game: GameSummary {
                first: PlayerId::P1,
                winner: if won { Winner::P1 } else { Winner::P2 },
                reason: GameOverReason::HeroDeath,
                turns: 5,
                seats: PerPlayer::new(seat(deck), seat(&[OTHER])),
            },
            build: None,
            format: None,
        }
    }

    /// Card-less live games, for R654's gate.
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

    fn folded(records: &[GameRecord]) -> StatsTotals {
        let mut totals = StatsTotals::default();
        for record in records {
            totals.fold(record, false);
        }
        totals
    }

    /// Every source, mode, patch, seat.
    fn all() -> CardStatsFilter {
        CardStatsFilter {
            source: SourceFilter::All,
            mode: None,
            patch: None,
            pilot: PilotFilter::Unified,
        }
    }

    /// `card`'s breakdowns over `records`, summed by hand.
    fn by_hand(records: &[GameRecord], card: &str) -> CardStats {
        card_stats_of(&folded(records), &all())
            .cards
            .into_iter()
            .find(|stats| stats.card == card)
            .expect("the card is held")
    }

    fn query(versions: &[PlayVersion], min_sample: i64) -> PlayVersionQuery<'_> {
        PlayVersionQuery {
            versions,
            tokens: &[],
            history: &[],
            live_pilot: PilotFilter::Unified,
            mode: ModeFilter::All,
            min_sample,
        }
    }

    fn row<'a>(table: &'a PlayVersionTable, id: &str) -> &'a PlayVersionFigures {
        table
            .versions
            .iter()
            .find(|row| row.id == id)
            .expect("the play version has a row")
    }

    #[test]
    fn r4675001_a_versions_figures_sum_its_span_and_read_against_every_versions_field() {
        let a1 = version(A, &["v1", "v2"], false);
        let a2 = version(A, &["v3"], true);
        let b1 = version(B, &["v1", "v2", "v3"], true);
        let versions = [a1.clone(), a2.clone(), b1.clone()];
        let on_v1 = [
            game("m1", GameSource::Live, "v1", &[A, B], true),
            game("m2", GameSource::Live, "v1", &[A], false),
        ];
        let on_v2 = [game("m3", GameSource::Live, "v2", &[A, B], true)];
        let on_v3 = [game("m4", GameSource::Live, "v3", &[A, B], false)];
        let dev_v1 = [game("dev:v1:s:1", GameSource::Dev, "v1", &[A, B], true)];
        let dev_v3 = [
            game("dev:v3:s:1", GameSource::Dev, "v3", &[A, B], true),
            game("dev:v3:s:2", GameSource::Dev, "v3", &[A], false),
        ];
        let every: Vec<GameRecord> = [&on_v1[..], &on_v2, &on_v3, &dev_v1, &dev_v3].concat();
        let mut totals = folded(&every);
        // v1 reaches R654's gate: A1, B1 count live only; A2's v3 is short.
        add_live(&mut totals, "v1", PUBLIC_STATS_MIN_LIVE_GAMES);

        let table = play_version_figures(&totals, &query(&versions, 2));
        assert_eq!(
            table
                .versions
                .iter()
                .map(|row| row.id.as_str())
                .collect::<Vec<_>>(),
            ["core-001~v1", "core-001~v3", "core-002~v1"]
        );
        // A1: v1's and v2's live games.
        let a1_sum = by_hand(&[&on_v1[..], &on_v2].concat(), A);
        // A2: v3 is short, so development counts too.
        let a2_sum = by_hand(&[&on_v3[..], &dev_v3].concat(), A);
        // B1 clears the gate: v3's development game is out.
        let b1_sum = by_hand(&[&on_v1[..], &on_v2, &on_v3].concat(), B);
        assert_eq!(
            (a1_sum.in_deck.games, a2_sum.in_deck.games, b1_sum.in_deck.games),
            (3, 3, 3)
        );
        let field = stats_field([&a1_sum, &a2_sum, &b1_sum], 2);
        assert_eq!(table.field, field);
        // A2's losses move the field.
        assert_ne!(table.field, stats_field([&a1_sum, &b1_sum], 2));
        for (play, sum) in [(&a1, &a1_sum), (&a2, &a2_sum), (&b1, &b1_sum)] {
            let row = row(&table, &play.id);
            assert_eq!(row.games, i64::from(sum.in_deck.games), "{}", play.id);
            assert_eq!(
                row.adjusted_win_rate,
                adjusted_win_rate(sum, &field),
                "{}",
                play.id
            );
            let range = adjusted_interval(sum, &field);
            assert_eq!(
                (row.adjusted_low, row.adjusted_high),
                (range.map(|(low, _)| low), range.map(|(_, high)| high))
            );
            assert!(row.has_enough_games);
            assert!(row.tier.is_some(), "{}", play.id);
            assert_eq!(
                (row.first.as_str(), row.last.as_str()),
                (play.first(), play.last())
            );
            assert_eq!(row.live, play.live);
        }
        assert_eq!((table.band_low, table.band_high), (TIER_BAND_LOW, TIER_BAND_HIGH));

        // Below the floor: a rate, no tier.
        let table = play_version_figures(&totals, &query(&versions, 4));
        let a1_row = row(&table, &a1.id);
        assert!(!a1_row.has_enough_games);
        assert!(a1_row.adjusted_win_rate.is_some());
        assert_eq!(a1_row.tier, None);
    }

    #[test]
    fn r4675001_a_version_before_the_records_has_no_figures() {
        let old = version(A, &["v0", "v0b"], false);
        let now = version(A, &["v1"], true);
        let versions = [old.clone(), now.clone()];
        let totals = folded(&[game("m1", GameSource::Live, "v1", &[A], true)]);
        let table = play_version_figures(&totals, &query(&versions, 1));
        let row = row(&table, &old.id);
        assert_eq!(row.games, 0);
        assert_eq!(
            (
                row.adjusted_win_rate,
                row.adjusted_low,
                row.adjusted_high,
                row.tier
            ),
            (None, None, None, None)
        );
        assert!(!row.has_enough_games);
        assert_eq!(table.versions[1].games, 1);
    }

    // R3070000: the Dormant Starship reads the seats that made one.
    #[test]
    fn r4675001_a_card_only_a_rule_makes_reads_the_seats_that_made_one() {
        let starship = version(DORMANT_STARSHIP_DEF_ID, &["v1"], true);
        let mut made = game("m1", GameSource::Live, "v1", &[A], true);
        made.game.seats.p1.created_unused = Some(vec![DORMANT_STARSHIP_DEF_ID.to_string()]);
        let totals = folded(&[made]);
        let table = play_version_figures(&totals, &query(std::slice::from_ref(&starship), 1));
        let row = &table.versions[0];
        assert_eq!(row.games, 1);
        let held = held_adjusted(
            &Tally {
                games: 1,
                wins: 1,
                draws: 0,
            },
            &table.field,
        )
        .expect("a seat made one");
        assert_eq!(row.adjusted_win_rate, Some(held.0));
        assert!(row.tier.is_some());
    }

    #[test]
    fn r4675001_format_play_versions_lists_each_version_and_counts_those_with_enough_games() {
        let versions = [
            version(A, &["v0"], false),
            version(A, &["v1", "v2"], true),
            version(B, &["v0", "v1", "v2"], true),
        ];
        let totals = folded(&[
            game("m1", GameSource::Live, "v1", &[A, B], true),
            game("m2", GameSource::Live, "v2", &[A], true),
        ]);
        let text = format_play_versions(&play_version_figures(&totals, &query(&versions, 2)));
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 1 + versions.len() + 1, "{text}");
        assert!(
            lines[0].starts_with("Play versions read against a field of 0 play versions"),
            "{text}"
        );
        assert!(lines[0].ends_with("a tier from 2 games."), "{text}");
        assert_eq!(
            lines[1],
            format!(
                "core-001~v0 core-001 name v0..v0 games 0 adjusted {NO_FIGURE} ({NO_FIGURE}–{NO_FIGURE}) decisiveness — tier {NO_FIGURE}"
            )
        );
        assert!(
            lines[2].starts_with("core-001~v1 core-001 name v1..v2 live games 2 adjusted "),
            "{text}"
        );
        assert!(!lines[2].ends_with(&format!("tier {NO_FIGURE}")), "{text}");
        assert!(
            lines[3].starts_with("core-002~v0 core-002 name v0..v2 live games 1 "),
            "{text}"
        );
        assert!(lines[3].ends_with(&format!("tier {NO_FIGURE}")), "{text}");
        assert_eq!(
            lines[4],
            "3 play versions of 2 cards (2 live); 2 with games; 1 with 2 games or more (1 live, 0 closed)."
        );
    }

    // R4678001: shared windows reached: a micro is no patch, a gameless patch folds back (R1973001).
    #[test]
    fn r4678001_a_row_counts_the_patches_its_versions_reach() {
        let step = |version: &str, tier: PatchTier| PatchStep {
            version: version.to_string(),
            tier,
            plays: Vec::new(),
        };
        let history = [
            step("v1", PatchTier::Major),
            step("v1b", PatchTier::Micro),
            step("v2", PatchTier::Patch),
            step("v3", PatchTier::Patch),
            step("v4", PatchTier::Patch),
            step("v4b", PatchTier::Micro),
        ];
        // No game on v3: windows v1–v1b, v2–v3, v4–v4b.
        let totals = folded(&[
            game("m1", GameSource::Live, "v1", &[A, B], true),
            game("m2", GameSource::Live, "v2", &[A, B], false),
            game("m3", GameSource::Live, "v4", &[A, B], true),
        ]);
        let versions = [
            version(A, &["v1"], false),
            version(A, &["v1b", "v2", "v3", "v4", "v4b"], true),
            version(B, &["v1", "v1b", "v2", "v3", "v4", "v4b"], true),
            version("core-003", &["v3", "v4", "v4b"], true),
            version("core-004", &["v4b"], true),
            version("core-005", &["v0"], false),
        ];
        let read = |history: &[PatchStep]| -> Vec<usize> {
            let query = PlayVersionQuery {
                history,
                ..query(&versions, 1)
            };
            play_version_figures(&totals, &query)
                .versions
                .iter()
                .map(|row| row.patches)
                .collect()
        };
        assert_eq!(read(&history), [1, 3, 3, 2, 1, 0]);
        // A game on v3 makes it its own patch.
        let mut on_v3 = totals.clone();
        add_live(&mut on_v3, "v3", 1);
        let query = PlayVersionQuery {
            history: &history,
            ..query(&versions, 1)
        };
        let reached: Vec<usize> = play_version_figures(&on_v3, &query)
            .versions
            .iter()
            .map(|row| row.patches)
            .collect();
        assert_eq!(reached, [1, 4, 4, 2, 1, 0]);
        // No history names no window.
        assert_eq!(read(&[]), [0; 6]);
    }

    /// A live game on `patch` with `deck`, p1 winning when `won`, playing `played`, holding cards when
    /// `seen`.
    fn played_game(
        id: &str,
        patch: &str,
        deck: &[&str],
        won: bool,
        played: &[&str],
        seen: bool,
    ) -> GameRecord {
        let mut record = game(id, GameSource::Live, patch, deck, won);
        record.game.seats.p1.played = played.iter().map(|card| card.to_string()).collect();
        if !seen {
            record.game.seats.p1.opening = vec![];
        }
        record
    }

    // R5037000: one version reads the Cards tab's R3185000 win rate and R3950000 play rate.
    #[test]
    fn r5037000_a_one_version_play_versions_win_rate_and_play_rate_are_the_cards_tabs() {
        let a = version(A, &["v1"], true);
        let records = [
            played_game("m1", "v1", &[A], true, &[A], true),
            played_game("m2", "v1", &[A], false, &[], true),
            played_game("m3", "v1", &[A], true, &[], false),
            played_game("m4", "v1", &[A], false, &[A], true),
        ];
        let table = play_version_figures(&folded(&records), &query(std::slice::from_ref(&a), 1));
        let row = row(&table, &a.id);
        assert_eq!(row.games, 4);
        assert_eq!(row.win_rate, Some(0.5));
        // Played in two of three seen; one unseen.
        assert_eq!(row.play_rate, Some(2.0 / 3.0));
        let card = by_hand(&records, A);
        assert_eq!(row.win_rate, win_rate(&card.in_deck));
        assert_eq!(row.play_rate, play_rate(Some(&card), None, None));
    }

    // R5037000: a span sums tallies, not rates.
    #[test]
    fn r5037000_a_two_version_span_reads_the_summed_tallies() {
        let span = version(A, &["v1", "v2"], true);
        let first = version(B, &["v1"], false);
        let versions = [span.clone(), first.clone()];
        let records = [
            played_game("m1", "v1", &[A, B], true, &[A, B], true),
            played_game("m2", "v2", &[A], false, &[A], true),
            played_game("m3", "v2", &[A], false, &[], true),
            played_game("m4", "v2", &[A], false, &[], false),
        ];
        let table = play_version_figures(&folded(&records), &query(&versions, 1));
        let row_a = row(&table, &span.id);
        // One win in four; two plays in three seen.
        assert_eq!(
            (row_a.games, row_a.win_rate, row_a.play_rate),
            (4, Some(0.25), Some(2.0 / 3.0))
        );
        // v1 100%/100%, v2 0%/50%: the means would be 50%/75%.
        let v1 = row(&table, &first.id);
        assert_eq!((v1.win_rate, v1.play_rate), (Some(1.0), Some(1.0)));
        let card = by_hand(&records, A);
        assert_eq!(row_a.win_rate, win_rate(&card.in_deck));
        assert_eq!(row_a.play_rate, play_rate(Some(&card), None, None));
    }

    // R5037000, R3070000: the Dormant Starship: used over made.
    #[test]
    fn r5037000_a_card_only_a_rule_makes_reads_its_used_games_over_its_made_games() {
        let starship = version(DORMANT_STARSHIP_DEF_ID, &["v1"], true);
        let card = DORMANT_STARSHIP_DEF_ID.to_string();
        let mut used = game("m1", GameSource::Live, "v1", &[A], true);
        used.game.seats.p1.created_used = Some(vec![CreatedUse {
            card: card.clone(),
            turn: 5,
            radiant: false,
            variant: None,
            source: None,
        }]);
        let mut unused_won = game("m2", GameSource::Live, "v1", &[A], true);
        unused_won.game.seats.p1.created_unused = Some(vec![card.clone()]);
        let mut unused_lost = game("m3", GameSource::Live, "v1", &[A], false);
        unused_lost.game.seats.p1.created_unused = Some(vec![card]);
        let table = play_version_figures(
            &folded(&[used, unused_won, unused_lost]),
            &query(std::slice::from_ref(&starship), 1),
        );
        let row = &table.versions[0];
        assert_eq!(row.games, 3);
        assert_eq!(row.win_rate, Some(2.0 / 3.0));
        assert_eq!(row.play_rate, Some(1.0 / 3.0));
    }

    // R5037000: unseen has a win rate, no play rate; before the records, neither.
    #[test]
    fn r5037000_a_version_never_seen_reads_no_play_rate_and_one_before_the_records_reads_none() {
        let old = version(A, &["v0"], false);
        let now = version(A, &["v1"], true);
        let versions = [old.clone(), now.clone()];
        let records = [
            played_game("m1", "v1", &[A], true, &[], false),
            played_game("m2", "v1", &[A], false, &[], false),
        ];
        let table = play_version_figures(&folded(&records), &query(&versions, 1));
        let seen_never = row(&table, &now.id);
        assert_eq!((seen_never.games, seen_never.win_rate), (2, Some(0.5)));
        assert_eq!(seen_never.play_rate, None);
        let before = row(&table, &old.id);
        assert_eq!((before.games, before.win_rate, before.play_rate), (0, None, None));
    }

    // R5033000: ship order, not name order: v0.6.12b before v0.6.4d.
    #[test]
    fn r5033000_a_rows_first_shipped_is_its_first_versions_position_in_the_history() {
        let step = |version: &str, tier: PatchTier| PatchStep {
            version: version.to_string(),
            tier,
            plays: Vec::new(),
        };
        let history = [
            step("v0.6.0", PatchTier::Major),
            step("v0.6.12b", PatchTier::Micro),
            step("v0.6.4d", PatchTier::Micro),
        ];
        let versions = [
            version(A, &["v0.6.0"], false),
            version(A, &["v0.6.12b", "v0.6.4d"], true),
            version(B, &["v0.6.4d"], true),
            version(B, &["v9"], true),
        ];
        let query = PlayVersionQuery {
            history: &history,
            ..query(&versions, 1)
        };
        let positions: Vec<Option<usize>> = play_version_figures(&folded(&[]), &query)
            .versions
            .iter()
            .map(|row| row.first_shipped)
            .collect();
        assert_eq!(positions, [Some(0), Some(1), Some(2), None]);
    }

    #[test]
    fn r5033000_play_versions_shipped_on_one_day_keep_their_ship_order() {
        let step = |version: &str, tier: PatchTier| PatchStep {
            version: version.to_string(),
            tier,
            plays: Vec::new(),
        };
        let history = [
            step("v1", PatchTier::Major),
            step("v1b", PatchTier::Micro),
            step("v1c", PatchTier::Micro),
        ];
        let versions = [
            version(A, &["v1c"], true),
            version(B, &["v1b"], true),
            version(A, &["v1"], false),
        ];
        let read = |history: &[PatchStep]| -> Vec<(String, Option<usize>)> {
            let query = PlayVersionQuery {
                history,
                ..query(&versions, 1)
            };
            play_version_figures(&folded(&[]), &query)
                .versions
                .into_iter()
                .map(|row| (row.first, row.first_shipped))
                .collect()
        };
        let owned = |rows: &[(&str, Option<usize>)]| -> Vec<(String, Option<usize>)> {
            rows.iter()
                .map(|(first, position)| ((*first).to_string(), *position))
                .collect()
        };
        // Same-day micros by position; query order kept.
        assert_eq!(
            read(&history),
            owned(&[("v1c", Some(2)), ("v1b", Some(1)), ("v1", Some(0))])
        );
        // No history holds none.
        assert_eq!(read(&[]), owned(&[("v1c", None), ("v1b", None), ("v1", None)]));
    }

    fn shipped(version: &str, tier: PatchTier) -> PatchStep {
        PatchStep {
            version: version.to_string(),
            tier,
            plays: Vec::new(),
        }
    }

    /// R5040000: two majors, v1 and v3.
    fn two_majors() -> Vec<PatchStep> {
        vec![
            shipped("v1", PatchTier::Major),
            shipped("v1b", PatchTier::Micro),
            shipped("v2", PatchTier::Patch),
            shipped("v3", PatchTier::Major),
            shipped("v3b", PatchTier::Micro),
            shipped("v4", PatchTier::Patch),
        ]
    }

    /// R5040000: A spans both lines; B changed at v2, live across v3; C began after v3; D closed in the
    /// newer.
    fn line_versions() -> [PlayVersion; 5] {
        [
            version(A, &["v1", "v1b", "v2", "v3", "v3b", "v4"], true),
            version(B, &["v1", "v1b"], false),
            version(B, &["v2", "v3", "v3b", "v4"], true),
            version(C, &["v3b", "v4"], true),
            version(D, &["v2", "v3"], false),
        ]
    }

    /// R5040000: games before the newer major, and after.
    fn line_games() -> (Vec<GameRecord>, Vec<GameRecord>) {
        let before = vec![
            game("m1", GameSource::Live, "v1", &[A, B], true),
            game("m2", GameSource::Live, "v2", &[A, B, D], false),
        ];
        let after = vec![
            game("m3", GameSource::Live, "v3", &[A, B, D], true),
            game("m4", GameSource::Live, "v3b", &[A, B, C], true),
            game("m5", GameSource::Live, "v4", &[A, B, C], false),
        ];
        (before, after)
    }

    fn ids(versions: &[PlayVersion]) -> Vec<&str> {
        versions.iter().map(|version| version.id.as_str()).collect()
    }

    /// R9533000: closed versions too, each cut to the lines asked for; the newest line is never one.
    #[test]
    fn r9533000_the_past_lines_are_the_majors_before_the_newest_and_hold_closed_versions() {
        let mut history = two_majors();
        history.push(shipped("v5", PatchTier::Major));
        let read = |history: &[PatchStep], lines: usize| -> Vec<(String, Vec<String>)> {
            past_line_versions(&line_versions(), history, lines)
                .into_iter()
                .map(|version| (version.id, version.versions))
                .collect()
        };
        let row = |id: &str, versions: &[&str]| -> (String, Vec<String>) {
            (id.to_string(), versions.iter().map(ToString::to_string).collect())
        };
        let newer = [
            row("core-001~v1", &["v3", "v3b", "v4"]),
            row("core-002~v2", &["v3", "v3b", "v4"]),
            row("core-003~v3b", &["v3b", "v4"]),
            row("core-004~v2", &["v3"]),
        ];
        assert_eq!(read(&history, 1), newer);
        let both = [
            row("core-001~v1", &["v1", "v1b", "v2", "v3", "v3b", "v4"]),
            row("core-002~v1", &["v1", "v1b"]),
            row("core-002~v2", &["v2", "v3", "v3b", "v4"]),
            row("core-003~v3b", &["v3b", "v4"]),
            row("core-004~v2", &["v2", "v3"]),
        ];
        assert_eq!(read(&history, 2), both);
        assert_eq!(read(&history, 9), both, "no more lines than the history holds");
        let older = [
            row("core-001~v1", &["v1", "v1b", "v2"]),
            row("core-002~v1", &["v1", "v1b"]),
            row("core-002~v2", &["v2"]),
            row("core-004~v2", &["v2"]),
        ];
        assert_eq!(read(&two_majors(), 2), older, "the newest line is left out");
        assert!(read(&[], 2).is_empty());
    }

    // R5040000: each live version cut to the newest major's line: games, first version, patches and field off
    // the cut.
    #[test]
    fn r5040000_a_version_begun_before_the_newest_major_is_cut_to_start_at_it_and_read_off_the_cut_span_alone()
     {
        let history = two_majors();
        let (before, after) = line_games();
        let totals = folded(&[&before[..], &after].concat());
        let every = line_versions();
        let cut = major_line_versions(&every, &history);
        assert_eq!(ids(&cut), ["core-001~v1", "core-002~v2", "core-003~v3b"]);
        assert!(cut.iter().all(|version| version.live));
        assert_eq!(cut[0].versions, ["v3", "v3b", "v4"]);
        assert_eq!(cut[1].versions, ["v3", "v3b", "v4"]);
        assert_eq!((cut[0].card.as_str(), cut[0].name.as_str()), (A, "core-001 name"));

        let read = |versions: &[PlayVersion]| {
            play_version_figures(
                &totals,
                &PlayVersionQuery {
                    history: &history,
                    ..query(versions, 1)
                },
            )
        };
        let whole = read(&every);
        let major = read(&cut);
        let span = |table: &PlayVersionTable, id: &str| {
            let row = row(table, id);
            (row.first.clone(), row.last.clone(), row.games, row.patches)
        };
        // Windows v1–v1b, v2, v3–v3b, v4: A reaches two of four.
        assert_eq!(span(&major, "core-001~v1"), ("v3".into(), "v4".into(), 3, 2));
        assert_eq!(span(&whole, "core-001~v1"), ("v1".into(), "v4".into(), 5, 4));
        assert_eq!(span(&major, "core-002~v2"), ("v3".into(), "v4".into(), 3, 2));
        assert_eq!(span(&whole, "core-002~v2"), ("v2".into(), "v4".into(), 4, 3));
        // D closed: no row, nor B's first.
        assert_eq!(major.versions.len(), 3);
        assert_eq!(whole.versions.len(), 5);

        let field = stats_field([&by_hand(&after, A), &by_hand(&after, B), &by_hand(&after, C)], 1);
        assert_eq!(major.field, field);
        assert_ne!(major.field, whole.field);
        let a = by_hand(&after, A);
        assert_eq!(
            row(&major, "core-001~v1").adjusted_win_rate,
            adjusted_win_rate(&a, &field)
        );
    }

    // R5040000: begun after the newest major, the same in both scopes, each against its field.
    #[test]
    fn r5040000_a_version_begun_after_the_newest_major_is_the_same_in_both_scopes() {
        let history = two_majors();
        let (before, after) = line_games();
        let totals = folded(&[&before[..], &after].concat());
        let every = line_versions();
        let cut = major_line_versions(&every, &history);
        assert_eq!(cut[2], every[3]);
        for versions in [&every[..], &cut] {
            let table = play_version_figures(
                &totals,
                &PlayVersionQuery {
                    history: &history,
                    ..query(versions, 1)
                },
            );
            let c = row(&table, "core-003~v3b");
            assert_eq!(
                (
                    c.first.as_str(),
                    c.last.as_str(),
                    c.games,
                    c.patches,
                    c.has_enough_games
                ),
                ("v3b", "v4", 2, 2, true)
            );
        }
    }

    // R5040000: a new major restarts rows: no games, no tier.
    #[test]
    fn r5040000_a_third_major_restarts_every_row() {
        let mut history = two_majors();
        history.push(shipped("v5", PatchTier::Major));
        let every = line_versions().map(|mut version| {
            if version.live {
                version.versions.push("v5".to_string());
            }
            version
        });
        let (before, after) = line_games();
        let totals = folded(&[&before[..], &after].concat());
        let cut = major_line_versions(&every, &history);
        assert_eq!(ids(&cut), ["core-001~v1", "core-002~v2", "core-003~v3b"]);
        assert!(cut.iter().all(|version| version.versions == ["v5"]));
        let table = play_version_figures(
            &totals,
            &PlayVersionQuery {
                history: &history,
                ..query(&cut, 1)
            },
        );
        for row in &table.versions {
            assert_eq!(
                (
                    row.first.as_str(),
                    row.last.as_str(),
                    row.games,
                    row.patches,
                    row.has_enough_games,
                    row.tier
                ),
                ("v5", "v5", 0, 1, false, None),
                "{}",
                row.id
            );
        }
        // No major: only closed versions go.
        let unmajored: Vec<PatchStep> = history
            .iter()
            .map(|step| shipped(&step.version, PatchTier::Patch))
            .collect();
        let live: Vec<PlayVersion> = every.iter().filter(|version| version.live).cloned().collect();
        assert_eq!(major_line_versions(&every, &unmajored), live);
        // C has no version in the line up to v2: no row.
        assert_eq!(
            ids(&major_line_versions(&line_versions(), &two_majors()[..3])),
            ["core-001~v1", "core-002~v2"]
        );
    }

    #[test]
    fn r6008000_staging_leaves_out_only_the_versions_before_the_newest_major() {
        fn before(history: &[PatchStep]) -> Vec<&str> {
            versions_before_newest_major(history).into_iter().collect()
        }
        assert_eq!(before(&two_majors()), ["v1", "v1b", "v2"]);
        assert_eq!(before(&two_majors()[..3]), Vec::<&str>::new());
        assert_eq!(before(&two_majors()[1..3]), Vec::<&str>::new());
        assert_eq!(before(&[]), Vec::<&str>::new());
    }

    /// R5036000: `game` on live `patch`, p1 playing `played` turn one, turns read at `evals`.
    fn swung(
        id: &str,
        patch: &str,
        deck: &[&str],
        won: bool,
        played: &[&str],
        evals: [i64; 2],
    ) -> GameRecord {
        let mut record = game(id, GameSource::Live, patch, deck, won);
        let p1 = &mut record.game.seats.p1;
        p1.played = played.iter().map(|card| card.to_string()).collect();
        p1.played_turns = Some(vec![1; played.len()]);
        p1.swing_turns = Some(
            [(1, evals[0]), (3, evals[1])]
                .map(|(turn, eval)| SwingTurn {
                    turn,
                    eval,
                    acting: Vec::new(),
                    facing: Vec::new(),
                })
                .to_vec(),
        );
        record
    }

    /// R5036000: the Cards tab's Decisiveness at `at` (R4552001), as `GET /api/stats/cards` reads it.
    fn cards_tab(totals: &StatsTotals, at: &str) -> SwingReport {
        let history = [PatchStep {
            version: at.to_string(),
            tier: PatchTier::Major,
            plays: Vec::new(),
        }];
        let report = windowed_card_stats(
            totals,
            &WindowQuery {
                history: &history,
                at,
                live_pilot: PilotFilter::Unified,
                mode: ModeFilter::All,
                request: WindowRequest::Gated,
            },
        );
        let empty = SwingTally::default();
        swing_report(
            report
                .cards
                .iter()
                .map(|card| (card.stats.card.as_str(), card.stats.swing.or(&empty))),
            report
                .created
                .iter()
                .map(|row| (row.stats.card.as_str(), &row.stats.swing)),
            &swing_baseline(&windowed_swing_rows(
                totals,
                &history,
                at,
                ModeFilter::All,
                WindowRequest::Gated,
            )),
        )
    }

    // R5036000: one version matches the Cards tab; below the floor, none. Under `ADJUSTED_FIELD_MIN_CARDS`
    // rows, both read the priors and agree to the bit.
    #[test]
    fn r5036000_a_play_versions_decisiveness_over_one_version_is_the_cards_tabs() {
        let versions = [version(A, &["v1"], true), version(B, &["v1"], true)];
        let totals = folded(&[
            swung("m1", "v1", &[A, B], true, &[A], [0, 30_000]),
            swung("m2", "v1", &[A, B], false, &[B], [0, -20_000]),
            swung("m3", "v1", &[A, B], true, &[A, B], [5_000, 10_000]),
            swung("m4", "v1", &[A, B], false, &[A], [-10_000, 0]),
        ]);
        let swing = cards_tab(&totals, "v1");
        let table = play_version_figures(&totals, &query(&versions, 1));
        for play in &versions {
            let read = row(&table, &play.id).decisiveness;
            assert!(read.is_some(), "{}", play.id);
            assert_eq!(read, swing.cards[play.card.as_str()].decisiveness, "{}", play.id);
        }
        assert_eq!(table.decisiveness, swing.deck_field.typical);

        let table = play_version_figures(&totals, &query(&versions, 5));
        for row in &table.versions {
            assert_eq!(
                (row.has_enough_games, row.decisiveness),
                (false, None),
                "{}",
                row.id
            );
        }
    }

    // R8340001: the server's folding load drops the choices and the made cards' turns; no figure moves.
    #[test]
    fn r8340001_the_figures_read_neither_the_choices_nor_the_made_cards_turns() {
        let versions = [version(A, &["v1"], true), version(B, &["v1"], true)];
        let mut totals = folded(&[
            swung("m1", "v1", &[A, B], true, &[A], [0, 30_000]),
            swung("m2", "v1", &[A, B], false, &[B], [0, -20_000]),
            swung("m3", "v1", &[A, B], true, &[A, B], [5_000, 10_000]),
        ]);
        let tally = Tally {
            games: 3,
            wins: 1,
            draws: 0,
        };
        let face = FaceTally {
            radiant: tally,
            normal: tally,
        };
        for total in totals.cards.values_mut().flat_map(IndexMap::values_mut) {
            for part in [&mut total.stats.swing, &mut total.stats.created_swing] {
                part.get_mut().made_acting.insert(COIN_DEF_ID.to_string(), 4);
            }
            let offer = OfferTally {
                offered: face,
                picked: face,
            };
            total.stats.choices.get_mut().offers.insert(C.to_string(), offer);
        }
        let with = play_version_figures(&totals, &query(&versions, 1));
        assert!(
            with.versions.iter().all(|row| row.decisiveness.is_some()),
            "{with:?}"
        );
        for total in totals.cards.values_mut().flat_map(IndexMap::values_mut) {
            total.stats.choices = Sparse::default();
            for part in [&mut total.stats.swing, &mut total.stats.created_swing] {
                part.get_mut().made_acting.clear();
            }
        }
        assert_eq!(play_version_figures(&totals, &query(&versions, 1)), with);
    }

    // R8340002: a shipped version's parts at a time, in whatever order the totals hold the versions.
    #[test]
    fn r8340002_a_table_sums_alike_whatever_order_the_totals_hold_its_versions_in() {
        let versions = [
            version(A, &["v1", "v2"], false),
            version(A, &["v3"], true),
            version(B, &["v1", "v2", "v3"], true),
        ];
        let held = folded(&[
            swung("m1", "v1", &[A, B], true, &[A], [0, 30_000]),
            swung("m2", "v2", &[A, B], false, &[A, B], [5_000, -10_000]),
            swung("m3", "v2", &[A, B], true, &[B], [-5_000, 20_000]),
            swung("m4", "v3", &[A, B], false, &[A, B], [-30_000, 30_000]),
        ]);
        let table = play_version_figures(&held, &query(&versions, 1));
        assert!(table.versions.iter().all(|row| row.games > 0), "{table:?}");
        assert!(
            table.versions.iter().any(|row| row.decisiveness.is_some()),
            "{table:?}"
        );
        let mut reversed = held.clone();
        reversed.records.reverse();
        reversed.cards.reverse();
        for cards in reversed.cards.values_mut() {
            cards.reverse();
        }
        let order = |totals| versions_held(totals).into_iter().collect::<Vec<&str>>();
        assert_eq!(order(&reversed), ["v3", "v2", "v1"]);
        assert_eq!(play_version_figures(&reversed, &query(&versions, 1)), table);
    }

    // R5036000: two versions sum (R1044000), against every counted record's baseline.
    #[test]
    fn r5036000_over_two_versions_a_play_version_reads_its_summed_tallies_against_one_baseline() {
        let a = version(A, &["v1", "v2"], true);
        let b = version(B, &["v3"], true);
        let on_v1 = [
            swung("m1", "v1", &[A], true, &[A], [0, 30_000]),
            swung("m2", "v1", &[A], false, &[A], [5_000, -10_000]),
        ];
        let on_v2 = [swung("m3", "v2", &[A], true, &[A], [-5_000, 20_000])];
        let on_v3 = [swung("m4", "v3", &[B], false, &[B], [-30_000, 30_000])];
        let spanned = [&on_v1[..], &on_v2].concat();
        let every = [&spanned[..], &on_v3].concat();
        let table = play_version_figures(&folded(&every), &query(&[a.clone(), b], 1));
        let empty = SwingTally::default();
        // A's Decisiveness over `records`, beside `beside`.
        let read = |records: &[GameRecord], beside: &[GameRecord]| {
            let held = by_hand(records, A);
            swing_report(
                [(A, held.swing.or(&empty))],
                std::iter::empty(),
                &swing_baseline(&swing_rows_of(&folded(beside), &all())),
            )
            .cards[A]
                .decisiveness
        };
        let decisiveness = row(&table, &a.id).decisiveness;
        assert!(decisiveness.is_some());
        assert_eq!(decisiveness, read(&spanned, &every));
        assert_ne!(decisiveness, read(&on_v1, &every));
        assert_ne!(decisiveness, read(&spanned, &spanned));
    }

    // R5036000: pre-R4552000 records carry no turns: no Decisiveness, the typical value the prior's.
    #[test]
    fn r5036000_a_span_with_no_swing_rows_has_no_decisiveness() {
        let versions = [version(A, &["v1"], true)];
        let totals = folded(&[
            game("m1", GameSource::Live, "v1", &[A], true),
            game("m2", GameSource::Live, "v1", &[A], false),
        ]);
        let table = play_version_figures(&totals, &query(&versions, 1));
        let row = &table.versions[0];
        assert!(row.has_enough_games);
        assert!(row.tier.is_some());
        assert_eq!(row.decisiveness, None);
        assert_eq!(table.decisiveness, DECISIVENESS_PRIOR_CENTER);
    }

    // R5036000, R4552002: the Dormant Starship reads its Created copies' turns.
    #[test]
    fn r5036000_a_card_only_a_rule_makes_reads_its_created_copies_turns() {
        let starship = version(DORMANT_STARSHIP_DEF_ID, &["v1"], true);
        let mut made = swung("m1", "v1", &[A], true, &[], [0, 30_000]);
        // p1 made one, played it turn one.
        let used = vec![CreatedUse {
            card: DORMANT_STARSHIP_DEF_ID.to_string(),
            turn: 1,
            radiant: false,
            variant: None,
            source: None,
        }];
        made.game.seats.p1.created_used = Some(used.clone());
        made.game.seats.p1.created_played = Some(used);
        let totals = folded(&[made]);
        let table = play_version_figures(&totals, &query(std::slice::from_ref(&starship), 1));
        let created = card_stats_of(&totals, &all())
            .created
            .into_iter()
            .find(|row| row.card == DORMANT_STARSHIP_DEF_ID)
            .expect("a seat made one");
        let swing = swing_report(
            std::iter::empty(),
            [(DORMANT_STARSHIP_DEF_ID, &created.swing)],
            &swing_baseline(&swing_rows_of(&totals, &all())),
        );
        let read = table.versions[0].decisiveness;
        assert!(read.is_some());
        assert_eq!(read, swing.created[DORMANT_STARSHIP_DEF_ID].decisiveness);
    }

    #[test]
    fn r4675000_a_play_versions_id_is_its_card_and_first_version() {
        let play = version("meditative-097", &["v0.3.0", "v0.3.0b"], false);
        assert_eq!(play.id, "meditative-097~v0.3.0");
        assert_eq!((play.first(), play.last()), ("v0.3.0", "v0.3.0b"));
        assert_eq!(
            play_version_id("core-001", "v1"),
            format!("core-001{PLAY_VERSION_MARK}v1")
        );
    }

    // R5035000: the label is kept when cut: the card's own number.
    #[test]
    fn r5035000_a_row_sends_its_play_versions_iteration_label() {
        let numbered =
            |card: &str, versions: &[&str], live: bool, iteration: u32, letters: &str| PlayVersion {
                iteration,
                iteration_letters: letters.to_string(),
                ..version(card, versions, live)
            };
        let versions = [
            numbered(A, &["v1"], false, FIRST_ITERATION, ""),
            numbered(A, &["v1b", "v2"], false, FIRST_ITERATION, "b"),
            numbered(A, &["v3", "v3b", "v4"], true, FIRST_ITERATION + 1, ""),
        ];
        assert_eq!(versions[1].iteration_label(), format!("{ITERATION_MARK}1b"));
        let labels = |table: &PlayVersionTable| -> Vec<String> {
            table.versions.iter().map(|row| row.iteration.clone()).collect()
        };
        let whole = play_version_figures(&StatsTotals::default(), &query(&versions, 1));
        assert_eq!(labels(&whole), ["v1", "v1b", "v2"]);
        let cut = major_line_versions(&versions, &two_majors());
        let major = play_version_figures(&StatsTotals::default(), &query(&cut, 1));
        assert_eq!(labels(&major), ["v2"]);
    }

    #[test]
    fn r5479000_a_rows_iteration_sort_key_orders_number_then_spreadsheet_letters() {
        let numbered = |iteration: u32, letters: &str| PlayVersion {
            iteration,
            iteration_letters: letters.to_string(),
            ..version(A, &["v1"], false)
        };
        let versions = [
            numbered(10, ""),
            numbered(1, "aa"),
            numbered(2, ""),
            numbered(1, "z"),
            numbered(1, "b"),
            numbered(1, ""),
        ];
        let table = play_version_figures(&StatsTotals::default(), &query(&versions, 1));
        let mut rows: Vec<(IterationSortKey, String)> = table
            .versions
            .into_iter()
            .map(|row| (row.iteration_sort, row.iteration))
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            rows.into_iter().map(|(_, label)| label).collect::<Vec<_>>(),
            ["v1", "v1b", "v1z", "v1aa", "v2", "v10"]
        );
    }

    /// R8230000: `token`'s id, the `n`th of the tokens below.
    fn token_id(n: usize) -> String {
        format!("core-t-{n:02}")
    }

    /// R8230000: `swung`, p1 making `token` and, when `used`, playing it turn one.
    fn made(id: &str, patch: &str, won: bool, token: &str, used: bool, evals: [i64; 2]) -> GameRecord {
        let mut record = swung(id, patch, &[A, B], won, &[A], evals);
        let p1 = &mut record.game.seats.p1;
        if used {
            let copy = vec![CreatedUse {
                card: token.to_string(),
                turn: 1,
                radiant: false,
                variant: None,
                source: None,
            }];
            p1.created_used = Some(copy.clone());
            p1.created_played = Some(copy);
        } else {
            p1.created_unused = Some(vec![token.to_string()]);
        }
        record
    }

    /// R8230000: `ADJUSTED_FIELD_MIN_CARDS` tokens on v2, the first spanning v1 too, `extra` after them; each
    /// made in a few games, won and used unevenly, so the Created field differs from the deck field.
    fn token_games(extra: &[&str]) -> (Vec<PlayVersion>, Vec<GameRecord>) {
        let mut ids: Vec<String> = (0..ADJUSTED_FIELD_MIN_CARDS).map(token_id).collect();
        ids.extend(extra.iter().map(|id| id.to_string()));
        let mut versions = Vec::new();
        let mut records = Vec::new();
        for (n, token) in ids.iter().enumerate() {
            let span: &[&str] = if n == 0 { &["v1", "v2"] } else { &["v2"] };
            versions.push(version(token, span, true));
            for game in 0..(3 + n % 4) {
                let won = (n + game) % 3 != 0;
                let eval = i64::try_from((n * 7 + game * 13) % 40).unwrap_or(0) * 1_000 - 20_000;
                records.push(made(
                    &format!("{token}:{game}"),
                    span[game % span.len()],
                    won,
                    token,
                    game % 2 == 0,
                    [eval, -eval / 2],
                ));
            }
        }
        (versions, records)
    }

    /// R8230000: deck rows A and B over v1 and v2, beside the tokens' games.
    fn deck_rows() -> (Vec<PlayVersion>, Vec<GameRecord>) {
        let versions = vec![version(A, &["v1", "v2"], true), version(B, &["v2"], true)];
        let records = vec![
            swung("d1", "v1", &[A, B], true, &[A], [0, 30_000]),
            swung("d2", "v2", &[A, B], false, &[B], [0, -20_000]),
            swung("d3", "v2", &[A, B], true, &[A, B], [5_000, 10_000]),
        ];
        (versions, records)
    }

    fn created_of(records: &[GameRecord], token: &str) -> CreatedStats {
        card_stats_of(&folded(records), &all())
            .created
            .into_iter()
            .find(|row| row.card == token)
            .expect("a seat made one")
    }

    #[test]
    fn r8230000_a_token_reads_its_created_tallies_against_the_created_field() {
        let (deck, deck_games) = deck_rows();
        let (tokens, token_games) = token_games(&[]);
        let records = [&deck_games[..], &token_games].concat();
        let totals = folded(&records);
        let table = play_version_figures(
            &totals,
            &PlayVersionQuery {
                tokens: &tokens,
                ..query(&deck, 1)
            },
        );
        assert_eq!(table.versions.len(), deck.len() + tokens.len());
        assert!(table.versions[..deck.len()].iter().all(|row| !row.token));
        let token_rows = &table.versions[deck.len()..];
        assert_eq!(
            token_rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
            ids(&tokens)
        );
        let created: Vec<CreatedStats> = tokens
            .iter()
            .map(|version| created_of(&records, &version.card))
            .collect();
        let field = created_field(&created, &table.field);
        assert_eq!(field.cards, ADJUSTED_FIELD_MIN_CARDS);
        assert_ne!(field.baseline, table.field.baseline);
        // The first token's span reaches v1's games too.
        assert!(created[0].made().games > created_of(&token_games[1..], &tokens[0].card).made().games);
        let empty = SwingTally::default();
        let held_deck: Vec<CardStats> = deck
            .iter()
            .map(|version| by_hand(&records, &version.card))
            .collect();
        let swing = swing_report(
            deck.iter()
                .zip(&held_deck)
                .map(|(version, held)| (version.card.as_str(), held.swing.or(&empty))),
            created.iter().map(|stats| (stats.card.as_str(), &stats.swing)),
            &swing_baseline(&swing_rows_of(&totals, &all())),
        );
        for (row, stats) in token_rows.iter().zip(&created) {
            let made = stats.made();
            assert!(row.token, "{}", row.id);
            assert_eq!(row.games, i64::from(made.games), "{}", row.id);
            assert_eq!(row.win_rate, win_rate(&made), "{}", row.id);
            assert_eq!(
                row.play_rate,
                play_rate(None, Some(stats), Some(&made)),
                "{}",
                row.id
            );
            let adjusted = created_adjusted(stats, &field, &table.field);
            assert_eq!(
                row.adjusted_win_rate,
                adjusted.map(|(rate, _)| rate),
                "{}",
                row.id
            );
            assert_eq!(
                (row.adjusted_low, row.adjusted_high),
                (
                    adjusted.map(|(_, (low, _))| low),
                    adjusted.map(|(_, (_, high))| high)
                )
            );
            assert_ne!(adjusted, held_adjusted(&made, &table.field), "{}", row.id);
            assert!(row.tier.is_some(), "{}", row.id);
            // R4552002: its Decisiveness the Cards tab's Created reading, on one baseline.
            assert_eq!(
                row.decisiveness,
                swing.created[row.card.as_str()].decisiveness,
                "{}",
                row.id
            );
        }
        assert!(token_rows.iter().any(|row| row.decisiveness.is_some()));
        assert_eq!(table.created_decisiveness, swing.created_field.typical);
    }

    #[test]
    fn r8230000_a_deck_rows_figures_are_identical_with_and_without_tokens() {
        let (deck, deck_games) = deck_rows();
        let (tokens, token_games) = token_games(&[COIN_DEF_ID]);
        let totals = folded(&[&deck_games[..], &token_games].concat());
        let without = play_version_figures(&totals, &query(&deck, 1));
        let with = play_version_figures(
            &totals,
            &PlayVersionQuery {
                tokens: &tokens,
                ..query(&deck, 1)
            },
        );
        assert_eq!(with.field, without.field);
        assert_eq!(with.decisiveness, without.decisiveness);
        assert_eq!(with.versions[..deck.len()], without.versions[..]);
        assert!(without.versions.iter().all(|row| row.decisiveness.is_some()));
        assert_eq!(with.versions.len(), deck.len() + tokens.len());
        // No token row: the typical Created Decisiveness is the prior's.
        assert_eq!(without.created_decisiveness, DECISIVENESS_PRIOR_CENTER);
    }

    #[test]
    fn r8230000_a_rule_made_token_reads_against_the_deck_field() {
        let (deck, deck_games) = deck_rows();
        let (tokens, token_games) = token_games(&[COIN_DEF_ID]);
        let records = [&deck_games[..], &token_games].concat();
        let totals = folded(&records);
        let read = |tokens: &[PlayVersion]| {
            play_version_figures(
                &totals,
                &PlayVersionQuery {
                    tokens,
                    ..query(&deck, 1)
                },
            )
        };
        let table = read(&tokens);
        let coin = table.versions.last().expect("the Coin's row");
        assert_eq!(coin.card, COIN_DEF_ID);
        let made = created_of(&records, COIN_DEF_ID).made();
        let held = held_adjusted(&made, &table.field).expect("a seat made one");
        assert_eq!(coin.adjusted_win_rate, Some(held.0));
        // Every other token reads as without the Coin.
        let alone = read(&tokens[..ADJUSTED_FIELD_MIN_CARDS]);
        assert_eq!(table.versions[..alone.versions.len()], alone.versions[..]);
        assert_eq!(table.created_decisiveness, alone.created_decisiveness);
        // Its Decisiveness reads against the deck rows' field, as the Cards tab's.
        let created: Vec<CreatedStats> = tokens
            .iter()
            .map(|version| created_of(&records, &version.card))
            .collect();
        let empty = SwingTally::default();
        let held_deck: Vec<CardStats> = deck
            .iter()
            .map(|version| by_hand(&records, &version.card))
            .collect();
        let swing = swing_report(
            deck.iter()
                .zip(&held_deck)
                .map(|(version, held)| (version.card.as_str(), held.swing.or(&empty))),
            created.iter().map(|stats| (stats.card.as_str(), &stats.swing)),
            &swing_baseline(&swing_rows_of(&totals, &all())),
        );
        assert_eq!(coin.decisiveness, swing.created[COIN_DEF_ID].decisiveness);
    }

    #[test]
    fn r8230000_the_major_scope_cuts_token_rows_too() {
        let history = two_majors();
        let (before, after) = line_games();
        let token = "core-t-rush";
        let made_on = |id: &str, patch: &str, won: bool| {
            let mut record = game(id, GameSource::Live, patch, &[A, B], won);
            record.game.seats.p1.created_unused = Some(vec![token.to_string()]);
            record
        };
        let token_records = [
            made_on("t1", "v1", true),
            made_on("t2", "v2", true),
            made_on("t3", "v4", false),
        ];
        let totals = folded(&[&before[..], &after, &token_records].concat());
        let tokens = [
            version(token, &["v1", "v1b", "v2", "v3", "v3b", "v4"], true),
            version("core-t-gone", &["v1", "v1b"], false),
        ];
        let every = line_versions();
        let read = |deck: &[PlayVersion], tokens: &[PlayVersion]| {
            play_version_figures(
                &totals,
                &PlayVersionQuery {
                    history: &history,
                    tokens,
                    ..query(deck, 1)
                },
            )
        };
        let whole = read(&every, &tokens);
        let cut = major_line_versions(&tokens, &history);
        assert_eq!(ids(&cut), ["core-t-rush~v1"]);
        let major = read(&major_line_versions(&every, &history), &cut);
        let span = |table: &PlayVersionTable| {
            let row = row(table, "core-t-rush~v1");
            assert!(row.token);
            (row.first.clone(), row.last.clone(), row.games, row.win_rate)
        };
        assert_eq!(span(&whole), ("v1".into(), "v4".into(), 3, Some(2.0 / 3.0)));
        assert_eq!(span(&major), ("v3".into(), "v4".into(), 1, Some(0.0)));
        assert!(major.versions.iter().all(|row| row.card != "core-t-gone"));
        // The deck rows read as without the tokens.
        let deck_major = read(&major_line_versions(&every, &history), &[]);
        assert_eq!(
            major.versions[..deck_major.versions.len()],
            deck_major.versions[..]
        );
    }
}
