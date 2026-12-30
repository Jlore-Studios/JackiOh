//! Public card and player statistics page API (SPEC §9.11, R654).
//!
//! R1367000 (amends R654): `GET /api/stats/cards` reads each card over its own window
//! (`windowed_card_stats`); the drill-down's rates stay per patch. R978000: figures are kept
//! `CARD_STATS_CACHE_TTL_SECONDS`, per patch, `?source=`, `?pilot=` and `?mode=` (`KeptReports`).
//! R1044000: totals are the records folded as written (`db::store::Tx::stats_totals_load`). R2491000: one
//! drill-down history per `?pilot=` and `?mode=` (`KeptHistory`). R3067000 (amends R978000, R1367000,
//! R2491000): the build's windows are cut from one snapshot (`kept_snapshot`); a patch the server does not
//! ship reads its own totals, never kept.
//!
//! R1583000: `GET /api/stats/play-rates`, kept `PLAY_RATES_REFRESH_SECONDS`. R1771000: `PUT /api/stats/player`
//! keeps R1142000's summary inputs for catalog cards alone (`account_copy`). R1994000: `GET /api/stats/games`,
//! the patch's game figures (R1256000's counts) over the cards' shared window (`windowed_game_figures`, off
//! `StatsTotals.game_totals`, which outlive R1044001's purge).
//!
//! R4673000, R4673001: both card routes take `?face=all|normal|radiant` (All by default): a card's figures
//! are the seats that played it on that face, against that face's field and band (`face_fields`,
//! `card_figures`).
//!
//! R4677000: anyone but a dev account reads the newest patches alone (`public_patch_count`); an older one is
//! 403 `patch_dev_only` on `GET /api/stats/cards` and `GET /api/stats/games`. Kept figures are the same for
//! everyone; only what an answer lists is the caller's (`Reader`), and no cache keeps a dev's (`reader_ok`).
//!
//! R4675001: `GET /api/stats/versions`, every play version's figures (R4675000, `play_version_figures`).
//! R5040000: `?scope=major` cuts the live play versions to the newest major's line (`major_line_versions`).
//! R8230000: the tokens' play versions follow the deck cards', marked `token`, each read as a Created card
//! against a field of its own; the snapshot's folds and the roll-up file their totals as a deck card's.
//!
//! R5186000: the snapshot loads on its own task, so a read that gives up leaves it for the next, and
//! `GET /api/stats/loading` reports the load for the page's progress bar, never waiting, never cached.
//! R5225000: CPU-bound work runs off the runtime's worker threads (`blocking`). R5245000 (amends R978000,
//! R1583000, R3067000, R5186000): once a value is held no read waits on the next: one past its time gets the
//! held value and starts one refresh beside it (`kept_value`); one snapshot is held at a time.
//!
//! R5174000 (amends R4965000): the snapshot loads the card totals of the versions it keeps as filed alone
//! (`Reach::Kept`); the play versions' table and the Hall of Fame also read the older ones folded
//! (`Reach::Folded`).
//!
//! R5364000 (amends R3067000, R5174000): each snapshot load keeps the public answers it built in the
//! database (`answers_of`, migration 0105's `stats_answers`). A non-dev read while the server holds none of
//! its figures (`holds_figures`) answers the kept row at once, refreshing beside it when the totals'
//! generation or the build changed (`stored_response`). Fetch live drops every row.
//!
//! R5368000 (amends R4965000, R5174000): the retention loop rolls up the card totals of every shipped
//! version before the run kept as filed (`roll_up_totals`, `CardRows::reads_rollups`), then deletes them.
//!
//! R7748000: the snapshot folds the build's windows (`window_folds`); another patch loads its own.

use std::cmp::Ordering;
use std::future::Future;
use std::hash::Hash;
use std::sync::atomic::{self, AtomicBool};
use std::sync::{Arc, Mutex, OnceLock};

use axum::body::{Body, Bytes};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use indexmap::{IndexMap, IndexSet};
use serde::Serialize;
use serde_json::{Map, Value, json};
use tokio::runtime::{Handle, RuntimeFlavor};
use tokio::sync::{OnceCell, OwnedSemaphorePermit, Semaphore};

use jackioh_cards::{
    change_totals_since, deck_play_versions, patch_balance_lines, patch_history, patch_ship_dates,
    token_play_versions,
};
use jackioh_engine::catalog::{is_x_cost_card, rolls_outcomes};
use jackioh_engine::script::activation_decls;
use jackioh_engine::scripts::registered_entry;
use jackioh_engine::subsystems::{ChaosGroup, chaos_table_of, copies_text_by_id};
use jackioh_engine::wire::stats::PlayVersion;
use jackioh_engine::wire::stats::{
    CardChoices, CardDrill, CardStats, CardStatsFilter, CardStatsReport, CardTier, CardWindow, CreatedStats,
    GameFigures, GameMode, GameSource, HallPair, ModeFilter, PatchStep, PatchTier, PatchWindow, PilotFilter,
    PilotPairFigures, PlayVersionFigures, PlayVersionQuery, PlayVersionTable, RolledKind, SourceFilter,
    Sparse, StatsFace, StatsField, StatsTotals, SwingReport, SwingRows, SwingTally, Tally, TotalsKey,
    VariantKind, WindowQuery, WindowRequest, WindowSource, WindowedCreated, WindowedGames, WindowedReport,
    add_created, add_stats, card_family, card_stats_of, card_window, collapse_gameless,
    created_face_adjusted, created_face_field, created_face_side, face_adjusted, face_drills_of, face_side,
    face_stats_field, hall_of_fame, held_adjusted, major_line_versions, output_field, output_figures,
    patch_windows, play_rate, play_version_figures, radiant_gap, rolled_field, rolled_figures, round_share,
    seen, sources_of, stats_field, swing_baseline, swing_report, tier_in, variant_field, variant_figures,
    variant_rows, variant_sides, versions_before_newest_major, wilson_interval, win_rate,
    windowed_card_stats, windowed_game_figures, windowed_swing_rows,
};
use jackioh_engine::wire::stats::{CardTrait, card_traits};
use jackioh_engine::{
    CardCost, CardDef, CardDefs, Pilot, WinRateTable, made_by_a_rule, win_rates_from_report,
};

use crate::api::catalog::load_patch_versions;
use crate::api::collection::caller_profile;
use crate::api::cursor::{bad_before, count_part, join_parts, split_parts, time_part, uuid_part};
use crate::api::dev::{dev_caller, is_dev};
use crate::api::http::{
    ApiError, ApiErrorCode, ApiResult, Req, bad_request, lock, now_ms, ok_of, open_route_profile,
    parsed_body_bytes, query_trimmed, to_json, whole_number,
};
use crate::app::App;
use crate::config::{
    CARD_STATS_CACHE_TTL_SECONDS, CARD_STATS_CO_PLAYED_TOP, CARD_STATS_CURVE_TOP,
    CARD_STATS_KEPT_IDLE_SECONDS, CARD_STATS_KEPT_REPORTS, CARD_STATS_KEPT_WINDOWS_BYTES,
    CARD_STATS_LOADS_AT_ONCE, CARD_STATS_MAX_AGE_SECONDS, CARD_STATS_MIN_SAMPLE, HALL_OF_FAME_LIST_LEN,
    MS_PER_SECOND, PLAY_RATES_MIN_GAMES, PLAY_RATES_REFRESH_SECONDS, PLAYER_SEARCH_MAX_CHARS,
    PLAYER_STATS_BYTES_MAX, PLAYER_STATS_CACHE_TTL_SECONDS, PLAYER_STATS_CURSOR_FUTURE_MAX_MS,
    PLAYER_STATS_PAGE_BOUND, PLAYER_STATS_PAGE_LIMIT, PLAYER_STATS_PAGE_MAX, PLAYER_STATS_SEARCH_MIN_CHARS,
    PUBLIC_STATS_MIN_LIVE_GAMES, PUBLIC_STATS_PATCHES_LINE_BEFORE, PUBLIC_STATS_PATCHES_NEWEST,
    STATS_ROLL_UP_VERSIONS_PER_PASS,
};
use crate::db::stats_files::{StatsFilesAt, TotalsSource};
use crate::db::store::{
    CardFiling, CardFolds, CardRows, Db, PlayerStatsCursor, PlayerStatsListOptions, StatsAnswerRow,
    StatsTotalsQuery, StoreError,
};
use crate::env::js_number;
use crate::username::username_key;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicCardStat {
    pub id: String,
    pub name: String,
    pub cost: i32,
    pub rarity: String,
    pub set: String,
    pub games: i64,
    pub win_rate: Option<f64>,
    // R3185000: no client reads the drawn, played, face (R1147000), drawn-not-played or never-drawn
    // (R2427000) breakdowns or the played and drawn deltas; the adjusted rate, range and tier use them.
    /// R2777000: the drawn delta (games permitting), read from an even game: the page's headline rate and
    /// default order.
    pub adjusted_win_rate: Option<f64>,
    /// R2895000: the 95% Wilson interval of `win_rate`.
    pub win_rate_low: Option<f64>,
    pub win_rate_high: Option<f64>,
    pub adjusted_low: Option<f64>,
    pub adjusted_high: Option<f64>,
    /// R4552001, R4552003: how far a play typically moves its player's chance of winning, as a fraction
    /// shrunk toward the typical card's (`swing_report`); null with no turn rows. Swing and Board swing are
    /// not sent.
    pub decisiveness: Option<f64>,
    pub tier: Option<CardTier>,
    pub play_rate: f64,
    pub has_enough_games: bool,
    pub window: PublicCardWindow,
    /// R5694001: its Traits at the page's patch and face.
    pub traits: Vec<CardTrait>,
}

/// R2089000: a Created card's figures apart from the deck table: the seats that made a Created copy, once
/// a game. R4083000: only what `/stats` reads; the rest stays in the totals for `stats-cards` and
/// `stats report`.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicCreatedStat {
    pub id: String,
    pub name: String,
    pub cost: i32,
    pub rarity: String,
    pub set: String,
    pub games: i64,
    /// R4082000: the made games' win rate against the Created cards (`created_adjusted`). R4673000: on a
    /// face, the seats that used a copy on it, against that face's field.
    pub adjusted_win_rate: Option<f64>,
    pub adjusted_low: Option<f64>,
    pub adjusted_high: Option<f64>,
    /// R4552004: against the Created cards'.
    pub decisiveness: Option<f64>,
    pub tier: Option<CardTier>,
    pub has_enough_games: bool,
    pub window: PublicCardWindow,
    /// R5694001: its Traits, as a deck card's.
    pub traits: Vec<CardTrait>,
}

impl PublicCreatedStat {
    /// `created` is the face's Created field, `deck` the deck cards'. R4673000: on `face`, the seats that
    /// used a copy on it (`created_face_side`).
    fn of(
        def: &CardDef,
        row: &WindowedCreated,
        face: StatsFace,
        created: &StatsField,
        deck: &StatsField,
        swing: &SwingReport,
        traits: Vec<CardTrait>,
    ) -> PublicCreatedStat {
        let stats = &row.stats;
        let figures = PublicFaceFigures::created(stats, face, created, deck);
        PublicCreatedStat {
            id: stats.card.clone(),
            name: def.name.clone(),
            cost: numeric_cost(def),
            rarity: def.rarity.as_str().to_string(),
            set: def.set.as_str().to_string(),
            games: figures.games,
            adjusted_win_rate: figures.adjusted_win_rate,
            adjusted_low: figures.adjusted_low,
            adjusted_high: figures.adjusted_high,
            // R4673000: All's on every face, as a deck card's is.
            decisiveness: swing
                .created
                .get(&stats.card)
                .and_then(|figures| figures.decisiveness),
            tier: figures.tier,
            has_enough_games: figures.has_enough_games,
            window: PublicCardWindow::of(&row.window),
            traits,
        }
    }
}

/// R5694001: the definition's traits, then each section the drill-down at `face` shows (Outputs: a
/// relevant row, R5697000; Outcomes: R8850003), by the floor alone.
fn card_trait_list(
    defs: &CardDefs,
    report: &WindowedReport,
    id: &str,
    def: &CardDef,
    face: StatsFace,
    floor: &StatsField,
) -> Vec<CardTrait> {
    let mut traits = card_traits(def);
    let rolled = own_choices(report, id)
        .map(|choices| rolled_figures(id, choices, face, floor, chaos_table_of))
        .unwrap_or_default();
    let rolls = rolled.iter().any(|row| row.relevant);
    // R8850003: a card that rolled outcomes of its own has several, whatever its text says.
    if rolls && let Some(one) = traits.iter_mut().find(|kept| **kept == CardTrait::OneOutcome) {
        *one = CardTrait::MultipleOutcomes;
    }
    if let Some(choices) = report.choices.get(id) {
        choice_traits(&mut traits, defs, report, id, choices, face, floor);
    }
    if rolls || rolls_outcomes(def) {
        traits.push(CardTrait::Outcomes);
    }
    traits
}

/// R5694001: the Choices and Outputs sections `card_trait_list` adds.
fn choice_traits(
    traits: &mut Vec<CardTrait>,
    defs: &CardDefs,
    report: &WindowedReport,
    id: &str,
    choices: &CardChoices,
    face: StatsFace,
    floor: &StatsField,
) {
    let counted = report.card(id).is_some() || report.created.iter().any(|row| row.stats.card == id);
    if counted
        && !copies_text_by_id(id)
        && variant_rows(choices)
            .iter()
            .any(|row| row.games.on(face).games > 0)
    {
        traits.push(CardTrait::Choices);
    }
    if output_figures(choices, face, floor)
        .iter()
        .any(|row| row.relevant && defs.contains_key(&row.card))
    {
        traits.push(CardTrait::Outputs);
    }
}

/// R8850001: a card's choices and rolls, none for a copier (Classic #57 Echo): a record filed before it kept
/// the copied card's on the copier.
fn own_choices<'a>(report: &'a WindowedReport, id: &str) -> Option<&'a CardChoices> {
    // R5698000: a copier's flag and an edition's table are their scripts', in the registry.
    jackioh_cards::register_all();
    report.choices.get(id).filter(|_| !copies_text_by_id(id))
}

/// R5694001: the Traits filter's floor, `CARD_STATS_MIN_SAMPLE`'s.
fn sections_floor() -> StatsField {
    StatsField {
        drawn_floor: i32::try_from(CARD_STATS_MIN_SAMPLE).unwrap_or(i32::MAX),
        ..StatsField::PRIOR
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicCardWindow {
    pub from: String,
    /// The live games on the window's versions, which R654's gate counts.
    pub live_games: i64,
    pub source: PublicStatsSource,
    pub counted: Vec<String>,
}

impl PublicCardWindow {
    fn of(window: &CardWindow) -> PublicCardWindow {
        PublicCardWindow {
            from: window.versions.first().cloned().unwrap_or_default(),
            live_games: window.live_games,
            source: PublicStatsSource::of(window.source),
            counted: window.counted.clone(),
        }
    }
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum PublicStatsSource {
    Provisional,
    Live,
    Previous,
    /// R9151000: a card's alone, never a report's.
    PreviousProvisional,
    Dev,
}

impl PublicStatsSource {
    pub fn label(self) -> &'static str {
        match self {
            PublicStatsSource::Provisional => "AI games + live games (provisional)",
            PublicStatsSource::Live => "Live games",
            PublicStatsSource::Previous => "Live games (previous patch)",
            PublicStatsSource::PreviousProvisional => "AI games + live games (before the card's last update)",
            PublicStatsSource::Dev => "AI development games",
        }
    }

    fn of(source: WindowSource) -> PublicStatsSource {
        match source {
            WindowSource::Live => PublicStatsSource::Live,
            WindowSource::Previous => PublicStatsSource::Previous,
            WindowSource::PreviousProvisional => PublicStatsSource::PreviousProvisional,
            WindowSource::Provisional => PublicStatsSource::Provisional,
            WindowSource::Dev => PublicStatsSource::Dev,
        }
    }
}

/// `?source=` below R654's gate: both unless the query names `live`, or `dev`/`ai`. Above it live games
/// count whatever it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum SourceParam {
    Default,
    Live,
    Dev,
}

impl SourceParam {
    fn request(self) -> WindowRequest {
        match self {
            SourceParam::Default => WindowRequest::Gated,
            SourceParam::Live => WindowRequest::Live,
            SourceParam::Dev => WindowRequest::Dev,
        }
    }

    fn parse(raw: Option<&str>) -> SourceParam {
        match raw.map(|value| value.trim().to_lowercase()).as_deref() {
            Some("live") => SourceParam::Live,
            Some("dev") | Some("ai") => SourceParam::Dev,
            _ => SourceParam::Default,
        }
    }
}

/// Which seats the figures count (R807000): merged (every seat) is the default; human and ai split them.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum PublicStatsPilot {
    Merged,
    Human,
    Ai,
}

impl PublicStatsPilot {
    /// `?pilot=`: merged unless the query asks for a side.
    pub fn parse(raw: Option<&str>) -> PublicStatsPilot {
        match raw.map(|value| value.trim().to_lowercase()) {
            Some(value) if value == "human" => PublicStatsPilot::Human,
            Some(value) if value == "ai" => PublicStatsPilot::Ai,
            _ => PublicStatsPilot::Merged,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PublicStatsPilot::Merged => "Human and bot seats",
            PublicStatsPilot::Human => "Human seats",
            PublicStatsPilot::Ai => "Bot seats",
        }
    }

    pub fn filter(self) -> PilotFilter {
        match self {
            PublicStatsPilot::Merged => PilotFilter::Unified,
            PublicStatsPilot::Human => PilotFilter::Human,
            PublicStatsPilot::Ai => PilotFilter::Ai,
        }
    }
}

/// SPEC §11 R5040000: which play versions `GET /api/stats/versions` sends: each over its whole span, or with
/// `?scope=major` the live ones cut to the newest major's line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PublicStatsScope {
    All,
    Major,
}

impl PublicStatsScope {
    /// `?scope=`: `major`, else every play version.
    pub fn parse(raw: Option<&str>) -> PublicStatsScope {
        match raw.map(|value| value.trim().to_lowercase()).as_deref() {
            Some("major") => PublicStatsScope::Major,
            _ => PublicStatsScope::All,
        }
    }
}

/// Which match type the figures count (SPEC §9.11 Queries, R377): every mode (`All`, the default), one of
/// R257's three, or (R2777001) Constructed, Best of 1 and Conquest together.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "camelCase")]
pub enum PublicStatsMode {
    All,
    Bo1,
    Bo3,
    Random,
    Constructed,
}

impl PublicStatsMode {
    /// `?mode=`: one match type, `constructed`, or every mode when missing, `all`, or unrecognized.
    pub fn parse(raw: Option<&str>) -> PublicStatsMode {
        match raw.map(|value| value.trim().to_lowercase()).as_deref() {
            Some("bo1") => PublicStatsMode::Bo1,
            Some("bo3") => PublicStatsMode::Bo3,
            Some("random") => PublicStatsMode::Random,
            Some("constructed") => PublicStatsMode::Constructed,
            _ => PublicStatsMode::All,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PublicStatsMode::All => "All modes",
            PublicStatsMode::Bo1 => "Best of 1",
            PublicStatsMode::Bo3 => "Conquest",
            PublicStatsMode::Random => "All random",
            PublicStatsMode::Constructed => "Constructed",
        }
    }

    pub fn filter(self) -> ModeFilter {
        match self {
            PublicStatsMode::All => ModeFilter::All,
            PublicStatsMode::Bo1 => ModeFilter::Only(GameMode::Bo1),
            PublicStatsMode::Bo3 => ModeFilter::Only(GameMode::Bo3),
            PublicStatsMode::Random => ModeFilter::Only(GameMode::Random),
            PublicStatsMode::Constructed => ModeFilter::Constructed,
        }
    }

    /// R2777002: the games a card's figures count: under All Random (dealt decks) the decks that drew it
    /// (`seen`); else every deck that held it.
    pub fn counted(self, stats: &CardStats) -> Tally {
        match self {
            PublicStatsMode::Random => seen(stats),
            _ => stats.in_deck,
        }
    }

    pub fn counted_on(self, stats: &CardStats, face: StatsFace) -> Tally {
        match face {
            StatsFace::All => self.counted(stats),
            StatsFace::Normal | StatsFace::Radiant => face_side(stats, face),
        }
    }
}

fn face_of(req: &Req) -> StatsFace {
    req.query
        .get("face")
        .and_then(|value| value.trim().to_lowercase().parse().ok())
        .unwrap_or(StatsFace::All)
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicStatsGate {
    pub cleared: bool,
    pub live_games: i64,
    pub min_live_games: i64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicStatsExtreme {
    pub id: String,
    pub name: String,
    pub win_rate: f64,
    pub games: i64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicStatsSummary {
    pub total_games: i64,
    pub live_games: i64,
    pub active_patch: String,
    pub source: PublicStatsSource,
    pub pilot: PublicStatsPilot,
    pub mode: PublicStatsMode,
    pub best_card: Option<PublicStatsExtreme>,
    pub worst_card: Option<PublicStatsExtreme>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicStatsCardsResponse {
    pub patch: String,
    pub previous_patch: Option<String>,
    pub gate: PublicStatsGate,
    pub source: PublicStatsSource,
    pub source_label: String,
    pub pilot: PublicStatsPilot,
    pub pilot_label: String,
    pub mode: PublicStatsMode,
    pub mode_label: String,
    pub min_sample: i64,
    pub total_games: i64,
    pub cards: Vec<PublicCardStat>,
    pub created: Vec<PublicCreatedStat>,
    pub summary: PublicStatsSummary,
    pub tiers: PublicStatsTiers,
    /// R1973002: every patch the page can show, newest first: the shared window, its versions oldest first,
    /// its games and live games. R4677000: only those the caller reads.
    pub patches: Vec<PatchWindow>,
    pub older_patches_for_devs: bool,
}

/// R3070000: the seats that made a copy of `id`, used or not (R2089000). R4673000: on a face, those that
/// used one on it. `None` when no counted seat made one.
fn made_games(report: &WindowedReport, id: &str, face: StatsFace) -> Option<Tally> {
    let row = report.created.iter().find(|row| row.stats.card == id)?;
    Some(created_face_side(&row.stats, face))
}

/// R3022000, R4082000, R4673000: a face's fields: All's deck field (`all`, what a card a rule makes is read
/// against on every face), the face's deck field (`deck`) and Created field (`created`). Each reads every
/// catalog card of the report, whatever the filters.
struct FaceFields {
    all: StatsField,
    deck: StatsField,
    created: StatsField,
}

fn face_fields(defs: &CardDefs, report: &WindowedReport, face: StatsFace) -> FaceFields {
    // R3022000: every deckable card, its centre and spread from the cards whose drawn delta the page shows
    // (R2427000's floor). R3070000: every card counts toward the average deck's win rate.
    let floor = i32::try_from(CARD_STATS_MIN_SAMPLE).unwrap_or(i32::MAX);
    let deck_cards = || {
        defs.iter()
            .filter(|(_, def)| !def.token)
            .filter_map(|(id, _)| report.card(id))
            .map(|card| &card.stats)
    };
    let all = stats_field(deck_cards(), floor);
    let deck = match face {
        StatsFace::All => all,
        StatsFace::Normal | StatsFace::Radiant => face_stats_field(deck_cards(), face, floor),
    };
    let created = created_face_field(
        report
            .created
            .iter()
            .filter(|row| defs.contains_key(&row.stats.card))
            .map(|row| &row.stats),
        face,
        &all,
    );
    FaceFields { all, deck, created }
}

struct CardFigures {
    games: i64,
    win_rate: Option<f64>,
    win_range: Option<(f64, f64)>,
    adjusted: Option<(f64, (f64, f64))>,
    tier: Option<CardTier>,
    has_enough_games: bool,
}

/// R654, R2777000, R3022000, R4673000: a deck card's figures on `face`, read against `fields`.
fn card_figures(
    report: &WindowedReport,
    id: &str,
    def: &CardDef,
    mode: PublicStatsMode,
    face: StatsFace,
    fields: &FaceFields,
) -> CardFigures {
    let stat = report.card(id).map(|card| &card.stats);
    // R3070000: a card only a rule makes, the Dormant Starship (R1857001), is in no deck: its row reads the
    // seats that made one (R2089000).
    let made = made_by_a_rule(def)
        .then(|| made_games(report, id, face))
        .flatten();
    let counted = made.unwrap_or_else(|| stat.map(|stat| mode.counted_on(stat, face)).unwrap_or_default());
    let (games, wins) = tally_of(&counted);
    let rate = win_rate(&counted);
    let win_range = rate.map(|_| wilson_interval(wins, games));
    let has_enough_games = games >= CARD_STATS_MIN_SAMPLE;
    // R2777000: shrunk by its own games. R3022000: against the field; R3070000: a card a rule makes, against
    // the average deck, as its Created row (R4082000).
    let adjusted = match made {
        Some(made) => held_adjusted(&made, &fields.all),
        None => stat.and_then(|stat| face_adjusted(stat, face, &fields.deck)),
    };
    let tier = adjusted
        .filter(|_| has_enough_games)
        .map(|(rate, (low, high))| tier_in(rate, low, high, face.band()));
    CardFigures {
        games,
        win_rate: rate,
        win_range,
        adjusted,
        tier,
        has_enough_games,
    }
}

/// R3950000: a card's play rate: played games over seen games, in every mode. A card only a rule makes
/// (R3070000): used Created games over games a seat made one. 0 when never seen.
fn play_rate_of(report: &WindowedReport, id: &str, stat: Option<&CardStats>, made: Option<&Tally>) -> f64 {
    let created = report
        .created
        .iter()
        .find(|row| row.stats.card == id)
        .map(|row| &row.stats);
    play_rate(stat, created, made).unwrap_or(0.0)
}

/// R3022000: what `GET /api/stats/cards`' tiers are read against: the field (`stats_field`) of every card
/// in the report, whatever the filters, and the balance band.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicStatsTiers {
    pub center: f64,
    pub spread: f64,
    /// The cards read; 0 when too few were (R2777000's centre and prior are kept).
    pub cards: usize,
    /// R3070000: the average deck's win rate, which the Dormant Starship and a card with too few never-drawn
    /// games are read against.
    pub baseline: f64,
    /// Tier S is above `band_high`, F below `band_low` (`TIER_BAND_HIGH`, `TIER_BAND_LOW`; R4673000: per face).
    pub band_low: f64,
    pub band_high: f64,
    pub decisiveness: f64,
    pub created: PublicCreatedTiers,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicCreatedTiers {
    /// How much more often the seats making an average Created card win than the average deck, as a
    /// fraction; 0 when too few Created cards were read, each then read against the average deck.
    pub center: f64,
    /// The spread (one standard deviation) of real Created cards' lifts; the deck cards' when too few.
    pub spread: f64,
    /// The Created cards read; 0 when too few were.
    pub cards: usize,
    /// The win rate of the seats making an average Created card, read as an even game.
    pub baseline: f64,
    pub decisiveness: f64,
}

/// R1994000: `GET /api/stats/games`'s body: counts and shares only, naming no game and no player.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicStatsGamesResponse {
    pub patch: String,
    pub source: PublicStatsSource,
    pub source_label: String,
    pub mode: PublicStatsMode,
    pub mode_label: String,
    pub min_sample: i64,
    /// Every record the window counts, its whole game kept or not (folded before migration 0063).
    pub total_games: i64,
    pub figures: Option<GameFigures>,
    /// The same split by both seats' pilots, p1's first: a ladder bot's games (R1451) apart.
    pub pairs: Vec<PilotPairFigures>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DrillDownCard {
    pub id: String,
    pub name: String,
    pub cost: i32,
    pub rarity: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PatchRate {
    pub patch: String,
    pub games: i64,
    pub win_rate: Option<f64>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TurnRate {
    pub turn: i32,
    pub games: i64,
    pub win_rate: Option<f64>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoPlayedRate {
    pub id: String,
    pub name: String,
    pub games: i64,
    pub win_rate: Option<f64>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicFaceFigures {
    pub games: i64,
    pub adjusted_win_rate: Option<f64>,
    pub adjusted_low: Option<f64>,
    pub adjusted_high: Option<f64>,
    pub tier: Option<CardTier>,
    pub has_enough_games: bool,
}

impl PublicFaceFigures {
    /// R4082000, R4673000: a Created card's figures on `face`, the seats that used a copy on it
    /// (`created_face_side`), against `created` and `deck`: its Created row's (`PublicCreatedStat::of`) and
    /// the drill-down's face line alike.
    fn created(
        stats: &CreatedStats,
        face: StatsFace,
        created: &StatsField,
        deck: &StatsField,
    ) -> PublicFaceFigures {
        let games = i64::from(created_face_side(stats, face).games);
        let has_enough_games = games >= CARD_STATS_MIN_SAMPLE;
        let adjusted = created_face_adjusted(stats, face, created, deck);
        PublicFaceFigures {
            games,
            adjusted_win_rate: adjusted.map(|(rate, _)| rate),
            adjusted_low: adjusted.map(|(_, (low, _))| low),
            adjusted_high: adjusted.map(|(_, (_, high))| high),
            tier: adjusted
                .filter(|_| has_enough_games)
                .map(|(rate, (low, high))| tier_in(rate, low, high, face.band())),
            has_enough_games,
        }
    }

    fn shown(&self) -> Option<(f64, (f64, f64))> {
        let rate = self.adjusted_win_rate.filter(|_| self.has_enough_games)?;
        Some((rate, (self.adjusted_low?, self.adjusted_high?)))
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicRadiantGap {
    pub gap: f64,
    pub low: f64,
    pub high: f64,
}

/// R4673001: the drill-down's face line: Normal and Radiant figures, each against its face's field, and
/// their gap; null when either is below R654's floor.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicCardFaces {
    pub normal: PublicFaceFigures,
    pub radiant: PublicFaceFigures,
    pub gap: Option<PublicRadiantGap>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CardDrillDownResponse {
    pub card: DrillDownCard,
    pub patches: Vec<PatchRate>,
    pub by_turn: Vec<TurnRate>,
    pub co_played: Vec<CoPlayedRate>,
    pub face: StatsFace,
    pub faces: PublicCardFaces,
    pub variants: Vec<PublicVariantGroup>,
    pub outputs: Vec<PublicOutputRow>,
    /// R4707001: each outcome its plays rolled, a group per kind (table effects, coins, dice, crits), best
    /// adjusted first.
    pub rolled: Vec<PublicRolledGroup>,
    /// R8850003: whether the card's definition says it rolls outcomes, so the page shows its Outcomes before
    /// any came up.
    pub rolls_outcomes: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicVariantRow {
    pub key: String,
    pub label: String,
    /// A `mode` or `activate` row's options as recorded (`VariantRow::options`); absent for other kinds.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    pub games: i64,
    /// R9123001: an `activate` row's uses in each game that used it; absent for other rows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uses: Option<f64>,
    pub share: f64,
    pub adjusted_win_rate: Option<f64>,
    pub adjusted_low: Option<f64>,
    pub adjusted_high: Option<f64>,
    pub tier: Option<CardTier>,
    pub has_enough_games: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicVariantGroup {
    pub kind: VariantKind,
    pub rows: Vec<PublicVariantRow>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicOutputRow {
    pub key: String,
    pub label: String,
    pub cost: i32,
    pub rarity: String,
    pub games: i64,
    pub share: f64,
    pub adjusted_win_rate: Option<f64>,
    pub adjusted_low: Option<f64>,
    pub adjusted_high: Option<f64>,
    pub tier: Option<CardTier>,
    pub has_enough_games: bool,
    /// R5697000: shown under Relevant only: enough games of its own, or offered in as many seat-games.
    pub relevant: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offered: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pick_rate: Option<f64>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicRolledRow {
    pub key: String,
    pub label: String,
    pub expected: f64,
    pub share: f64,
    pub games: i64,
    pub adjusted_win_rate: Option<f64>,
    pub adjusted_low: Option<f64>,
    pub adjusted_high: Option<f64>,
    pub tier: Option<CardTier>,
    pub has_enough_games: bool,
    /// R5698000: under Relevant only: its own table's, coins', dice's or crits', not a Recursion-cast
    /// edition's nor a rare number of coins' (R8850001).
    pub relevant: bool,
    /// R5698000: a Call to Chaos entry's group and a Unique entry's number; absent for other outcomes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<ChaosGroup>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unique: Option<i32>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicRolledGroup {
    pub kind: RolledKind,
    pub rows: Vec<PublicRolledRow>,
}

/// R4676000: a card's played games on `face`, a variant's share's denominator: a deck card's plays and
/// (R8850004) its Created copies' used games (R2089000), as a variant counts both.
fn card_plays(report: &WindowedReport, id: &str, face: StatsFace) -> Option<i32> {
    let dealt = report.card(id).map(|card| match face {
        StatsFace::All => card.stats.played.games,
        StatsFace::Normal => card.stats.played_normal.games,
        StatsFace::Radiant => card.stats.played_radiant.games,
    });
    let created = report
        .created
        .iter()
        .find(|row| row.stats.card == id)
        .map(|row| match face {
            StatsFace::All => row.stats.created_played.games,
            StatsFace::Normal | StatsFace::Radiant => created_face_side(&row.stats, face).games,
        });
    (dealt.is_some() || created.is_some()).then(|| dealt.unwrap_or(0) + created.unwrap_or(0))
}

/// R9123001: an ability's words as the card prints them on `face` (either face's when that one lacks it: a card
/// turned Radiant in play), or its id for one the card no longer has.
fn ability_label(id: &str, ability: &str, face: StatsFace) -> String {
    jackioh_cards::register_all();
    let Some(entry) = registered_entry(id) else {
        return ability.to_string();
    };
    let faces = match face {
        StatsFace::Radiant => [&entry.radiant, &entry.base],
        StatsFace::All | StatsFace::Normal => [&entry.base, &entry.radiant],
    };
    faces
        .iter()
        .flat_map(|script| activation_decls(script))
        .find(|decl| decl.id == ability)
        .map_or_else(|| ability.to_string(), |decl| decl.label)
}

/// R4676000: the card's choices on `face`, each against its siblings (R5695000, `variant_sides`) in the
/// variant field of the report's catalog cards, whatever the filters (`variant_field`). Empty rows and kinds
/// are left out.
fn card_variants(app: &App, report: &WindowedReport, id: &str, face: StatsFace) -> Vec<PublicVariantGroup> {
    let Some(choices) = own_choices(report, id) else {
        return Vec::new();
    };
    let Some(played) = card_plays(report, id, face) else {
        return Vec::new();
    };
    let floor = i32::try_from(CARD_STATS_MIN_SAMPLE).unwrap_or(i32::MAX);
    let field = variant_field(
        report
            .choices
            .iter()
            .filter(|(card, _)| app.catalog.defs.contains_key(*card))
            .map(|(_, choices)| choices),
        face,
        floor,
    );
    let rows = variant_rows(choices);
    let sides = variant_sides(&rows, face);
    let mut groups: Vec<PublicVariantGroup> = Vec::new();
    for (row, (seen, siblings)) in rows.into_iter().zip(sides) {
        if seen.games == 0 {
            continue;
        }
        let figures = variant_figures(&seen, &siblings, face, &field);
        let options = row.options();
        let label = match row.ability() {
            Some(ability) if options.is_empty() => ability_label(id, ability, face),
            _ => row.label.clone(),
        };
        let public = PublicVariantRow {
            options,
            label,
            uses: row.uses_per_game(face),
            key: row.key,
            games: i64::from(figures.games),
            share: if played > 0 {
                round_share(f64::from(seen.games) / f64::from(played))
            } else {
                0.0
            },
            adjusted_win_rate: figures.adjusted.map(|(rate, _)| rate),
            adjusted_low: figures.adjusted.map(|(_, (low, _))| low),
            adjusted_high: figures.adjusted.map(|(_, (_, high))| high),
            tier: figures.tier,
            has_enough_games: figures.has_enough_games,
        };
        match groups.last_mut() {
            Some(group) if group.kind == row.kind => group.rows.push(public),
            _ => groups.push(PublicVariantGroup {
                kind: row.kind,
                rows: vec![public],
            }),
        }
    }
    for group in &mut groups {
        group.rows.sort_by_key(|row| std::cmp::Reverse(row.games));
    }
    groups
}

/// R4679000: each card the card made or offered on `face`, against its other outputs and the output field
/// of every catalog source in the report (`output_field`), in `output_figures`' order. A card the catalog
/// lacks is left out, so every row's drill-down opens.
fn card_outputs(app: &App, report: &WindowedReport, id: &str, face: StatsFace) -> Vec<PublicOutputRow> {
    let Some(choices) = report.choices.get(id) else {
        return Vec::new();
    };
    let floor = i32::try_from(CARD_STATS_MIN_SAMPLE).unwrap_or(i32::MAX);
    let field = output_field(
        report
            .choices
            .iter()
            .filter(|(card, _)| app.catalog.defs.contains_key(*card))
            .map(|(_, choices)| choices),
        face,
        floor,
    );
    output_figures(choices, face, &field)
        .into_iter()
        .filter_map(|row| {
            let def = app.catalog.defs.get(&row.card)?;
            Some(PublicOutputRow {
                label: def.name.clone(),
                cost: numeric_cost(def),
                rarity: def.rarity.as_str().to_string(),
                games: i64::from(row.games),
                share: row.share,
                adjusted_win_rate: row.adjusted.map(|(rate, _)| rate),
                adjusted_low: row.adjusted.map(|(_, (low, _))| low),
                adjusted_high: row.adjusted.map(|(_, (_, high))| high),
                tier: row.tier,
                has_enough_games: row.has_enough_games,
                relevant: row.relevant,
                offered: row.offered.map(i64::from),
                pick_rate: row.pick_rate,
                key: row.card,
            })
        })
        .collect()
}

/// R4707001: each outcome the card's plays rolled on `face`, against its group's other outcomes and the
/// rolled field of every catalog card in the report (`rolled_field`): a group per kind in `RolledKind`'s
/// order. Another edition's table's outcome (a Recursion's cast, R28) names that edition first.
fn card_rolled(app: &App, report: &WindowedReport, id: &str, face: StatsFace) -> Vec<PublicRolledGroup> {
    let Some(choices) = own_choices(report, id) else {
        return Vec::new();
    };
    let floor = i32::try_from(CARD_STATS_MIN_SAMPLE).unwrap_or(i32::MAX);
    let field = rolled_field(
        report
            .choices
            .iter()
            .filter(|(card, _)| app.catalog.defs.contains_key(*card))
            .map(|(_, choices)| choices),
        face,
        floor,
    );
    let rows = rolled_figures(id, choices, face, &field, chaos_table_of);
    RolledKind::ALL
        .iter()
        .map(|kind| PublicRolledGroup {
            kind: *kind,
            rows: rows
                .iter()
                .filter(|row| row.kind == *kind)
                .map(|row| PublicRolledRow {
                    key: format!("{}:{}", row.table, row.key),
                    label: match app.catalog.defs.get(&row.table) {
                        Some(def) if row.table != id => format!("{}: {}", def.name, row.label),
                        _ => row.label.clone(),
                    },
                    expected: row.expected,
                    share: row.share,
                    games: i64::from(row.games),
                    adjusted_win_rate: row.adjusted.map(|(rate, _)| rate),
                    adjusted_low: row.adjusted.map(|(_, (low, _))| low),
                    adjusted_high: row.adjusted.map(|(_, (_, high))| high),
                    tier: row.tier,
                    has_enough_games: row.has_enough_games,
                    relevant: row.relevant,
                    group: row.group,
                    unique: row.unique,
                })
                .collect(),
        })
        .filter(|group| !group.rows.is_empty())
        .collect()
}

/// A `public, max-age=…` answer for a route that knows nothing about its caller.
///
/// Only for an `AuthLevel::None` handler that never reads the caller: no `req.caller`,
/// `caller_of`/`caller_profile`, `Authorization`, `Cookie`, `Accept-Language`, `X-Forwarded-*`,
/// `X-Original-URL`/`X-Rewrite-URL` or other caller-carried header, and unknown query parameters stay
/// ignored. Shared caches key on the URL alone, so anything caller-shaped would poison them. A route that reads whether its caller is a dev account uses
/// `reader_ok` (R4677000).
pub(crate) fn cached_ok(body: Value, max_age_seconds: i64) -> Response {
    cached_bytes_ok(Bytes::from(body.to_string()), max_age_seconds)
}

fn cached_bytes_ok(body: Bytes, max_age_seconds: i64) -> Response {
    let mut response = Response::new(Body::from(body));
    *response.status_mut() = StatusCode::OK;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    if let Ok(value) = HeaderValue::from_str(&format!("public, max-age={max_age_seconds}")) {
        headers.insert(header::CACHE_CONTROL, value);
    }
    response
}

/// SPEC §11 R4677000: who reads `/stats`' patches: a dev account (`api::dev::is_dev`) every patch back to
/// v0.1.0, anyone else the newest (`public_patch_count`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reader {
    Anyone,
    Dev,
}

async fn reader_of(app: &App, req: &Req) -> Result<Reader, ApiError> {
    let profile = open_route_profile(app, &req.headers).await?;
    Ok(if profile.is_some_and(|profile| is_dev(app, &profile)) {
        Reader::Dev
    } else {
        Reader::Anyone
    })
}

fn patch_line(version: &str) -> &str {
    match version.match_indices('.').nth(1) {
        Some((at, _)) => &version[..at],
        None => version,
    }
}

/// SPEC §11 R4677000: how many of `patches`, newest first, anyone but a dev account may read: the longer of
/// every patch of the newest's line then the `PUBLIC_STATS_PATCHES_LINE_BEFORE` newest of the line before,
/// or the `PUBLIC_STATS_PATCHES_NEWEST` newest.
pub fn public_patch_count(patches: &[PatchWindow]) -> usize {
    let newest = |window: &PatchWindow| window.versions.first().cloned().unwrap_or_default();
    let versions: Vec<String> = patches.iter().map(newest).collect();
    public_count(&versions.iter().map(String::as_str).collect::<Vec<_>>())
}

/// `public_patch_count` of patches by version.
pub(crate) fn public_count(patches: &[&str]) -> usize {
    let run = |from: usize| match patches.get(from) {
        Some(first) => patches[from..]
            .iter()
            .take_while(|patch| patch_line(patch) == patch_line(first))
            .count(),
        None => 0,
    };
    let current = run(0);
    let before = run(current).min(PUBLIC_STATS_PATCHES_LINE_BEFORE);
    (current + before)
        .max(PUBLIC_STATS_PATCHES_NEWEST)
        .min(patches.len())
}

fn readable_count(patches: &[PatchWindow], reader: Reader) -> usize {
    match reader {
        Reader::Dev => patches.len(),
        Reader::Anyone => public_patch_count(patches),
    }
}

/// R4677000: whether `version` is a listed patch's past the first `readable`. A version no listed patch
/// holds is no shipped patch and reads its own totals (R3067000).
fn past_readable(patches: &[PatchWindow], readable: usize, version: &str) -> bool {
    patches
        .iter()
        .position(|window| window.versions.iter().any(|held| held == version))
        .is_some_and(|at| at >= readable)
}

const PATCH_DEV_ONLY_MESSAGE: &str = "Older patches are for dev accounts.";

fn refuse_past_readable(patches: &[PatchWindow], readable: usize, patch: &str) -> Result<(), ApiError> {
    if past_readable(patches, readable, patch) {
        return Err(ApiError::new(ApiErrorCode::PatchDevOnly, PATCH_DEV_ONLY_MESSAGE));
    }
    Ok(())
}

async fn listed_patches(app: &App, history: &[PatchStep]) -> Result<Arc<KeptWindow>, ApiError> {
    shipped_window(
        app,
        history,
        &app.catalog.version,
        SourceParam::Default,
        PublicStatsPilot::Merged,
        PublicStatsMode::All,
    )
    .await
}

/// R4677000: an answer that depends on who asks: anyone's is public for `CARD_STATS_MAX_AGE_SECONDS`
/// (R5274000), a dev account's `private, no-store`; each varies by `Authorization`, so no cache hands one
/// caller's answer to another.
fn reader_ok(body: Value, reader: Reader) -> Response {
    reader_bytes_ok(Bytes::from(body.to_string()), reader)
}

fn reader_bytes_ok(body: Bytes, reader: Reader) -> Response {
    let mut response = cached_bytes_ok(body, CARD_STATS_MAX_AGE_SECONDS);
    let headers = response.headers_mut();
    if reader == Reader::Dev {
        headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-store"),
        );
    }
    headers.insert(header::VARY, HeaderValue::from_static("Authorization"));
    response
}

/// 0 for X; the filter and badge read X apart (R5694000, `is_x_cost_card`).
fn numeric_cost(def: &CardDef) -> i32 {
    match def.cost {
        CardCost::Fixed(cost) => cost,
        CardCost::Embiggen { base, .. } => base,
        CardCost::X => 0,
    }
}

fn locale_compare(a: &str, b: &str) -> Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b))
}

fn tally_of(tally: &Tally) -> (i64, i64) {
    (tally.games as i64, tally.wins as i64)
}

/// R1044000: one patch's totals (`None`: every patch's) over both sources and every mode, turn and
/// co-played counts only with `drills`, and (R4965000) the card totals `cards` keeps.
async fn totals_for(
    app: &App,
    patch: Option<&str>,
    drills: bool,
    cards: CardRows,
) -> Result<StatsTotals, ApiError> {
    totals_in(&app.card_stats.totals_source(app), patch, drills, cards).await
}

/// R8150003: read where `totals` says, the development lanes' from the site's files when it names them.
async fn totals_in(
    totals: &TotalsSource,
    patch: Option<&str>,
    drills: bool,
    cards: CardRows,
) -> Result<StatsTotals, ApiError> {
    Ok(totals
        .load(&StatsTotalsQuery {
            source: SourceFilter::All,
            mode: None,
            patch: patch.map(str::to_string),
            drills,
            cards,
        })
        .await?)
}

/// R3067000: the snapshot as kept: one load when none finished in the last
/// `CARD_STATS_CACHE_TTL_SECONDS`, however many requests miss it; a failed load is kept for no one.
/// R4965000: the records and game totals first, then the card totals as `window_folds` folds them
/// (R7748000).
/// R5174000: only the versions kept as filed unless `reach` asks for the older ones too. R5186000: the load
/// runs on its own task, so a read that gives up leaves it for the next to join. R5245000: the one past its
/// time is let go as its next loads, so one is held at a time; meanwhile the figure `held` finds answers at
/// once (`CutFrom::Held`).
async fn kept_snapshot<T>(
    app: &App,
    reach: Reach,
    held: impl FnOnce(i64) -> Option<T>,
) -> Result<CutFrom<T>, ApiError> {
    let now = now_ms();
    let keep = app.card_stats.totals_cell(now, reach);
    if let Some(snapshot) = keep.cell.get() {
        return Ok(CutFrom::Snapshot(KeptTotals {
            made_at: snapshot.loaded_at,
            held: Arc::clone(snapshot),
        }));
    }
    let source = SnapshotSource::of(app, &keep, reach);
    if let Some(figure) = held(now) {
        refresh(keep, async move { source.load().await });
        return Ok(CutFrom::Held(figure));
    }
    let snapshot = kept_value(keep, async move { source.load().await }).await?;
    Ok(CutFrom::Snapshot(KeptTotals {
        made_at: snapshot.loaded_at,
        held: snapshot,
    }))
}

enum CutFrom<T> {
    Snapshot(KeptTotals),
    Held(T),
}

/// R5245000: a kept value: its cell, filled by the first read needing it; the value it replaced, served
/// while the cell fills; and whether a refresh is filling it.
#[derive(Clone)]
struct Keep<T> {
    cell: Arc<OnceCell<T>>,
    last: Option<T>,
    refreshing: Arc<AtomicBool>,
}

impl<T> Keep<T> {
    fn new(last: Option<T>) -> Keep<T> {
        Keep {
            cell: Arc::new(OnceCell::new()),
            last,
            refreshing: Arc::new(AtomicBool::new(false)),
        }
    }
}

/// R5245000: `keep`'s value: its cell's; else the one it replaced, at once, the cell then filled by `fill`
/// on its own task, one refresh at a time; else `fill`'s on its own task (R5186000), joined by every read
/// that misses it.
async fn kept_value<T, F>(keep: Keep<T>, fill: F) -> Result<T, ApiError>
where
    T: Clone + Send + Sync + 'static,
    F: Future<Output = Result<T, ApiError>> + Send + 'static,
{
    if let Some(value) = keep.cell.get() {
        return Ok(value.clone());
    }
    if let Some(last) = keep.last.clone() {
        refresh(keep, fill);
        return Ok(last);
    }
    let cell = keep.cell;
    tokio::spawn(async move { cell.get_or_try_init(|| fill).await.cloned() })
        .await
        .map_err(|error| ApiError::internal(format!("the card statistics stopped: {error}")))?
}

/// R5245000: fills `keep`'s cell with `fill` on its own task unless a refresh already is.
fn refresh<T, F>(keep: Keep<T>, fill: F)
where
    T: Send + Sync + 'static,
    F: Future<Output = Result<T, ApiError>> + Send + 'static,
{
    if keep.refreshing.swap(true, atomic::Ordering::SeqCst) {
        return;
    }
    tokio::spawn(async move {
        if let Err(error) = keep.cell.get_or_try_init(|| fill).await {
            tracing::warn!(event = "stats.refresh.failed", message = %error.message);
        }
        keep.refreshing.store(false, atomic::Ordering::SeqCst);
    });
}

#[derive(Clone, Copy)]
enum LoadStep {
    Records = 1,
    CardTotals = 2,
    Snapshot = 3,
}

const LOAD_STEPS: u32 = LoadStep::Snapshot as u32;

/// R5186000: what the snapshot's loads are doing, as `GET /api/stats/loading` answers: how many run, the
/// newest's step and start, and how long the last finished one took.
#[derive(Default)]
struct SnapshotLoad {
    running: u32,
    step: u32,
    started_at: i64,
    last_ms: Option<i64>,
}

struct LoadTicket {
    load: Arc<Mutex<SnapshotLoad>>,
    started_at: i64,
    done: bool,
}

impl LoadTicket {
    fn begin(load: Arc<Mutex<SnapshotLoad>>) -> LoadTicket {
        LoadTicket::begin_at(load, LoadStep::Records)
    }

    /// A load under way from `step`. R5225000: one that begins while another runs keeps the first's start,
    /// so the time shown never runs backwards.
    fn begin_at(load: Arc<Mutex<SnapshotLoad>>, step: LoadStep) -> LoadTicket {
        let started_at = now_ms();
        {
            let mut state = lock(&load);
            if state.running == 0 {
                state.started_at = started_at;
            }
            state.running += 1;
            state.step = step as u32;
        }
        LoadTicket {
            load,
            started_at,
            done: false,
        }
    }

    fn step(&self, step: LoadStep) {
        lock(&self.load).step = step as u32;
    }
}

impl Drop for LoadTicket {
    fn drop(&mut self) {
        let mut state = lock(&self.load);
        state.running = state.running.saturating_sub(1);
        if self.done {
            state.last_ms = Some((now_ms() - self.started_at).max(0));
        }
        if state.running == 0 {
            state.step = 0;
        }
    }
}

struct SnapshotSource {
    db: Db,
    /// R8150003.
    totals: TotalsSource,
    version: String,
    load: Arc<Mutex<SnapshotLoad>>,
    folds: bool,
    answers: Arc<AnswerSource>,
    /// R7809000.
    renews: RenewSlot,
}

impl SnapshotSource {
    fn of(app: &App, keep: &KeptTotalsCell, reach: Reach) -> SnapshotSource {
        SnapshotSource {
            db: app.db.clone(),
            totals: app.card_stats.totals_source(app),
            version: app.catalog.version.clone(),
            load: Arc::clone(&app.card_stats.load),
            folds: reach == Reach::Folded,
            answers: app.card_stats.answer_source(app),
            renews: app.card_stats.renew_slot(keep),
        }
    }

    /// R4965000, R5174000: the records and game totals, the card totals, then the snapshot, each a step
    /// `GET /api/stats/loading` reports (R5186000). R5364000: the totals' generation is read first and the
    /// public answers written with it in the last step.
    async fn load(&self) -> Result<Arc<Snapshot>, ApiError> {
        let mut ticket = LoadTicket::begin(Arc::clone(&self.load));
        let renews = lock(&self.renews).take();
        // R5364000: before any totals, so a kept answer never claims a fold its figures lack. A failure keeps
        // no answer and fails no load.
        let generation = generation_in(&self.totals)
            .await
            .inspect_err(|error| {
                tracing::warn!(event = "stats.answers.write_failed", message = %error.message);
            })
            .ok();
        // R7809000: no fold since, so kept from now.
        if let Some(renewed) = renews.and_then(|held| held.renewed(generation, now_ms())) {
            tracing::info!(event = "stats.snapshot.renewed", generation = renewed.generation);
            ticket.done = true;
            return Ok(Arc::new(renewed));
        }
        let history = patch_history();
        let records = totals_in(&self.totals, None, false, CardRows::None).await?;
        let plays = self.folds.then(filed_play_versions);
        let folds = window_folds(&history, &records, plays.as_deref(), &self.version);
        // R8714000: the tables below list every play version again, so this list goes before them.
        drop((records, plays));
        ticket.step(LoadStep::CardTotals);
        let totals = totals_in(&self.totals, None, false, CardRows::Folds(folds)).await?;
        ticket.step(LoadStep::Snapshot);
        let mut snapshot = Snapshot::new(totals, &self.version, now_ms());
        snapshot.generation = generation;
        // R5271001: the first-read window is cut here, in the last step, so a read that gave up before the
        // snapshot landed leaves no cut for the next to wait on. R8340000: never off the folding one.
        let key = shared_key(&self.version);
        if !self.folds && snapshot.holds(&key.patch) {
            let window = blocking(|| {
                window_over(
                    &snapshot.totals,
                    &history,
                    &key.patch,
                    key.source,
                    key.pilot,
                    key.mode,
                )
                .slim(&self.answers.defs)
            });
            snapshot.shared = Some((key, Arc::new(window)));
        }
        if let Some(generation) = generation {
            self.keep_answers(&snapshot, generation).await;
        }
        blocking(give_back);
        ticket.done = true;
        Ok(Arc::new(snapshot))
    }

    /// R5364000: `snapshot`'s public answers (`answers_of`), written over the kept ones in one
    /// transaction. A failure is logged and fails no load.
    async fn keep_answers(&self, snapshot: &Snapshot, generation: i64) {
        let versions = load_patch_versions().await;
        let rows = blocking(|| {
            answers_of(
                &self.answers,
                &self.version,
                self.folds,
                snapshot,
                generation,
                &versions,
            )
        });
        let written = match rows {
            Ok(rows) => write_answers(&self.db, &rows).await,
            Err(error) => Err(error),
        };
        if let Err(error) = written {
            tracing::warn!(event = "stats.answers.write_failed", message = %error.message);
        }
    }
}

/// SPEC §11 R5364000: the public answers kept in the database, one per route and query `/stats` reads
/// first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum StatsAnswer {
    Cards,
    Games,
    Versions,
    VersionsMajor,
    PlayRates,
}

impl StatsAnswer {
    fn key(self) -> &'static str {
        match self {
            StatsAnswer::Cards => "cards?mode=all&face=all",
            StatsAnswer::Games => "games?mode=all",
            StatsAnswer::Versions => "versions?mode=all&scope=all",
            StatsAnswer::VersionsMajor => "versions?mode=all&scope=major",
            StatsAnswer::PlayRates => "play-rates",
        }
    }

    /// The kept table answering `GET /api/stats/versions`: merged seats and every match type, either scope.
    fn versions_of(
        pilot: PublicStatsPilot,
        mode: PublicStatsMode,
        scope: PublicStatsScope,
    ) -> Option<StatsAnswer> {
        match (pilot, mode, scope) {
            (PublicStatsPilot::Merged, PublicStatsMode::All, PublicStatsScope::All) => {
                Some(StatsAnswer::Versions)
            }
            (PublicStatsPilot::Merged, PublicStatsMode::All, PublicStatsScope::Major) => {
                Some(StatsAnswer::VersionsMajor)
            }
            _ => None,
        }
    }

    fn kept_seconds(self) -> i64 {
        match self {
            StatsAnswer::PlayRates => PLAY_RATES_REFRESH_SECONDS,
            _ => CARD_STATS_CACHE_TTL_SECONDS,
        }
    }

    fn respond(self, body: Bytes) -> Response {
        match self {
            StatsAnswer::Cards | StatsAnswer::Games => reader_bytes_ok(body, Reader::Anyone),
            StatsAnswer::Versions | StatsAnswer::VersionsMajor => {
                cached_bytes_ok(body, CARD_STATS_MAX_AGE_SECONDS)
            }
            StatsAnswer::PlayRates => cached_bytes_ok(body, PLAY_RATES_REFRESH_SECONDS),
        }
    }
}

struct StoredAnswer {
    body: Bytes,
    stale: bool,
}

struct AnswerSource {
    defs: CardDefs,
    build: Option<String>,
}

/// R5364000, R8150003: the generation the kept answers are keyed by, the files' added when they are read.
async fn generation_in(totals: &TotalsSource) -> Result<i64, ApiError> {
    Ok(totals.generation().await?)
}

async fn write_answers(db: &Db, rows: &[StatsAnswerRow]) -> Result<(), ApiError> {
    if rows.is_empty() {
        return Ok(());
    }
    let mut tx = db.begin(None).await?;
    tx.stats_answers_put(rows).await?;
    tx.commit().await?;
    Ok(())
}

/// SPEC §11 R6004000: the key of the win-rate table each load keeps beside its answers (`answers_of`), the
/// one figure the bot pool and a match start read (`kept_win_rates`, R6004001); no route answers it.
const WIN_RATES_ANSWER_KEY: &str = "win-rates";

/// R6004000: the win-rate table the last load kept for this catalog version (R3049002); none before one,
/// and none, logged, when the store fails or the row does not parse.
pub async fn kept_win_rates(app: &App) -> Option<WinRateTable> {
    let read = async {
        let mut tx = app.db.begin(None).await?;
        let row = tx
            .stats_answers_get(WIN_RATES_ANSWER_KEY, &app.catalog.version)
            .await?;
        tx.commit().await?;
        Ok::<_, StoreError>(row)
    };
    let row = match read.await {
        Ok(row) => row?,
        Err(error) => {
            tracing::warn!(event = "stats.answers.read_failed", message = %error);
            return None;
        }
    };
    serde_json::from_slice(&row.body)
        .inspect_err(|error| tracing::warn!(event = "stats.answers.read_failed", message = %error))
        .ok()
}

/// SPEC §11 R5364000: the public answers a load's `snapshot` gives at `generation`, each by its route's
/// builder: the Cards tab's and game figures' off `Snapshot::shared`, and, with the older play versions
/// folded in, the Versions tab's two tables. R6004000: and the win-rate table off the same window.
fn answers_of(
    answers: &AnswerSource,
    version: &str,
    folds: bool,
    snapshot: &Snapshot,
    generation: i64,
    versions: &[String],
) -> Result<Vec<StatsAnswerRow>, ApiError> {
    let built_at = now_ms();
    let row = |key: &str, body: Value| StatsAnswerRow {
        key: key.to_string(),
        generation,
        catalog_version: version.to_string(),
        build: answers.build.clone(),
        built_at,
        body: body.to_string().into_bytes(),
    };
    let mut rows = Vec::new();
    if let Some((_, window)) = &snapshot.shared {
        let query = CardsQuery::stored(version, versions);
        let cards = cards_body(&answers.defs, &query, Reader::Anyone, window, window)?;
        rows.push(row(StatsAnswer::Cards.key(), cards));
        let games = games_body(&GamesQuery::stored(version), window)?;
        rows.push(row(StatsAnswer::Games.key(), games));
        // R6004000, R6004001: the win-rate table off this same window, for the bot pool and a match start.
        let table = serde_json::to_value(win_rates_from_report(&window.report))
            .map_err(|error| ApiError::internal(format!("the win-rate table: {error}")))?;
        rows.push(row(WIN_RATES_ANSWER_KEY, table));
    }
    if folds {
        for (answer, scope) in [
            (StatsAnswer::Versions, PublicStatsScope::All),
            (StatsAnswer::VersionsMajor, PublicStatsScope::Major),
        ] {
            let (pilot, mode) = (PublicStatsPilot::Merged, PublicStatsMode::All);
            let table = versions_table(&snapshot.totals, pilot, mode, scope);
            rows.push(row(answer.key(), versions_body(pilot, mode, &table)?));
        }
    }
    Ok(rows)
}

/// R5364000: whether the server holds figures for `answer`'s route: a snapshot to cut them from, or the
/// figure itself, past its time or not (R5245000, `held`).
fn holds_figures(app: &App, answer: StatsAnswer) -> bool {
    let kept = &app.card_stats;
    let now = now_ms();
    let versions = |scope| kept.held_versions(&(PublicStatsPilot::Merged, PublicStatsMode::All, scope), now);
    match answer {
        StatsAnswer::Cards | StatsAnswer::Games => {
            kept.snapshot_held(Reach::Kept)
                || kept.held_window(&shared_key(&app.catalog.version), now).is_some()
        }
        StatsAnswer::Versions => {
            kept.snapshot_held(Reach::Folded) || versions(PublicStatsScope::All).is_some()
        }
        StatsAnswer::VersionsMajor => {
            kept.snapshot_held(Reach::Folded) || versions(PublicStatsScope::Major).is_some()
        }
        StatsAnswer::PlayRates => kept.held_play_rates(now).is_some(),
    }
}

/// R5364000: `answer`'s row under this catalog version, and whether it is stale; none when no row is
/// kept. Read once however many miss it.
async fn stored_answer(app: &App, answer: StatsAnswer) -> Result<Option<Arc<StoredAnswer>>, ApiError> {
    let keep = app.card_stats.stored_cell(answer, now_ms());
    let totals = app.card_stats.totals_source(app);
    let version = app.catalog.version.clone();
    let build = app.catalog.commit.clone();
    kept_value(keep, async move {
        let mut tx = totals.db.begin(None).await?;
        let row = tx.stats_answers_get(answer.key(), &version).await?;
        tx.commit().await?;
        let generation = generation_in(&totals).await?;
        Ok::<_, ApiError>(row.map(|row| {
            Arc::new(StoredAnswer {
                stale: row.generation != generation || row.build != build,
                body: Bytes::from(row.body),
            })
        }))
    })
    .await
}

fn refresh_snapshot(app: &App, reach: Reach) {
    let keep = app.card_stats.totals_cell(now_ms(), reach);
    if keep.cell.get().is_some() {
        return;
    }
    let source = SnapshotSource::of(app, &keep, reach);
    refresh(keep, async move { source.load().await });
}

fn refresh_answer(app: &Arc<App>, answer: StatsAnswer) {
    match answer {
        StatsAnswer::Cards | StatsAnswer::Games => refresh_snapshot(app, Reach::Kept),
        StatsAnswer::Versions | StatsAnswer::VersionsMajor => refresh_snapshot(app, Reach::Folded),
        StatsAnswer::PlayRates => refresh(
            app.card_stats.play_rates_cell(now_ms()),
            play_rates_fill(Arc::clone(app)),
        ),
    }
}

/// SPEC §11 R5364000: `answer`'s route answered from the database when the server holds no figures for it
/// and a row is kept under this catalog version: at once, with one refresh beside it when the totals or
/// the build moved since. None when it holds them, no row is kept, or the store cannot answer.
async fn stored_response(app: &Arc<App>, answer: StatsAnswer) -> Option<Response> {
    if holds_figures(app, answer) {
        return None;
    }
    let stored = match stored_answer(app, answer).await {
        Ok(stored) => stored?,
        Err(error) => {
            tracing::warn!(event = "stats.answers.read_failed", message = %error.message);
            return None;
        }
    };
    if stored.stale {
        refresh_answer(app, answer);
    }
    Some(answer.respond(stored.body.clone()))
}

/// R5271001: the key of the window `/stats`' first read (`?mode=all`) asks for: the build's version,
/// default sources, merged seats, every match type.
fn shared_key(version: &str) -> ReportKey {
    ReportKey {
        patch: version.to_string(),
        source: SourceParam::Default,
        pilot: PublicStatsPilot::Merged,
        mode: PublicStatsMode::All,
    }
}

/// R5225000: CPU-bound work kept off the runtime's worker threads, so they keep answering other requests
/// (`GET /api/stats/loading` among them): on staging's quarter of a processor every request waited behind
/// it. A one-thread runtime (a test's paused clock) runs the work in place, as the blocking pool's threads
/// would race the paused clock's yields.
fn blocking<T>(work: impl FnOnce() -> T) -> T {
    match Handle::try_current().map(|runtime| runtime.runtime_flavor()) {
        Ok(RuntimeFlavor::MultiThread) => tokio::task::block_in_place(work),
        _ => work(),
    }
}

/// R8053000: hands what a load let go back to the system, which glibc would keep (#8053).
fn give_back() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // `malloc_trim(3)` touches nothing the program holds, so any thread may call it.
        unsafe extern "C" {
            safe fn malloc_trim(pad: usize) -> std::ffi::c_int;
        }
        malloc_trim(0);
    }
}

struct WindowCut {
    /// R8150003.
    totals: TotalsSource,
    held: Arc<Snapshot>,
    history: Vec<PatchStep>,
    at: String,
    source: SourceParam,
    pilot: PublicStatsPilot,
    mode: PublicStatsMode,
    load: Arc<Mutex<SnapshotLoad>>,
    permits: LoadPermits,
    /// R8053000.
    answers: Arc<AnswerSource>,
}

impl WindowCut {
    /// The window's figures, cut off the worker threads (`blocking`) from the snapshot's totals or, for
    /// another patch, its own reach loaded now (R4965000, R7748000). The cut is the load's last step, which
    /// `GET /api/stats/loading` reports.
    async fn window(&self) -> Result<Arc<KeptWindow>, ApiError> {
        let _ticket = LoadTicket::begin_at(Arc::clone(&self.load), LoadStep::Snapshot);
        let (own, _permit) = if self.held.holds(&self.at) {
            (None, None)
        } else {
            let permit = self.permits.take().await?;
            let query = StatsTotalsQuery {
                source: SourceFilter::All,
                mode: None,
                patch: None,
                drills: false,
                cards: self.held.reach_rows(&self.history, &self.at, self.source),
            };
            // R8340004: a live read counts no development card.
            let own = if matches!(self.source, SourceParam::Live) {
                self.totals.load_live_cards(&query).await?
            } else {
                self.totals.load(&query).await?
            };
            (Some(own), Some(permit))
        };
        let totals = own.as_ref().unwrap_or(&self.held.totals);
        let window = blocking(|| {
            window_over(
                totals,
                &self.history,
                &self.at,
                self.source,
                self.pilot,
                self.mode,
            )
            .slim(&self.answers.defs)
        });
        if own.is_some() {
            drop(own);
            blocking(give_back);
        }
        Ok(Arc::new(window))
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StatsLoading {
    pub loading: bool,
    pub step: u32,
    pub steps: u32,
    pub elapsed_ms: i64,
    /// How long the last finished load took, which the page shows as the time to expect; none before one
    /// has finished.
    pub expected_ms: Option<i64>,
    /// R5481000: how long ago the kept snapshot finished loading, in ms; none before a load has finished.
    pub loaded_ago_ms: Option<i64>,
}

/// SPEC §11 R4965000: how the kept snapshot files the card totals (R3067000), by the records' patches
/// (`patch_windows`, R1973002). It keeps as filed the totals of every version from the first of the window
/// before the oldest patch anyone may read (`public_patch_count`, R4677000) through the newest: the windows
/// every card's figures at a public patch reach (R1367000). Before them it keeps one total per deck card's
/// (R8230000: and token's) play version (R4675000) and key, filed under the play version's first version,
/// which the play versions' table sums (R4675001), and drops the rest. The build's own version, when it is
/// no shipped one, is kept.
pub fn snapshot_filing(
    history: &[PatchStep],
    records: &StatsTotals,
    plays: &[PlayVersion],
    current: &str,
) -> CardFiling {
    let windows = patch_windows(
        history,
        |version| records.games(version),
        |version| records.live_games(version),
    );
    let reach = (public_patch_count(&windows) + 1).min(windows.len());
    let versions: IndexSet<String> = history.iter().map(|step| step.version.clone()).collect();
    let kept_from = windows[..reach]
        .last()
        .and_then(|window| window.versions.first())
        .and_then(|first| versions.get_index_of(first))
        .unwrap_or(0);
    let mut folded: IndexMap<String, Vec<(usize, usize)>> = IndexMap::new();
    for play in plays {
        if let (Some(first), Some(last)) = (
            versions.get_index_of(play.first()),
            versions.get_index_of(play.last()),
        ) && first < kept_from
        {
            folded.entry(play.card.clone()).or_default().push((first, last));
        }
    }
    CardFiling {
        kept_to: versions.len().saturating_sub(1),
        also_kept: if versions.contains(current) {
            Vec::new()
        } else {
            vec![current.to_string()]
        },
        versions,
        kept_from,
        folded,
    }
}

/// SPEC §11 R4965000: the versions, as places in `versions`, whose card totals the figures at `at` read
/// (R1367000): from the first of the window every card shares before `at`'s own through `at`. `None` for a
/// version no window holds.
pub fn reach_of(windows: &[PatchWindow], versions: &IndexSet<String>, at: &str) -> Option<(usize, usize)> {
    let to = versions.get_index_of(at)?;
    let own = windows
        .iter()
        .position(|window| window.versions.iter().any(|version| version == at))?;
    let oldest = windows.get(own + 1).unwrap_or(&windows[own]);
    let from = versions.get_index_of(oldest.versions.first()?)?;
    Some((from, to))
}

/// SPEC §11 R7748000: the card totals' folds for `at`: each family's window and the one before over the
/// collapsed history (R1973001), and while both are short of R654's gate each earlier one, back to the start
/// of the shared window before the current one: the windows a card short of games may show (R9151000,
/// R9292000). With `plays`, every patch, each play version cut only at the newest major (R8714000), and
/// their cards' totals alone (R8340000). A version `history` lacks is kept as filed.
pub fn window_folds(
    history: &[PatchStep],
    records: &StatsTotals,
    plays: Option<&[PlayVersion]>,
    at: &str,
) -> CardFolds {
    let collapsed = collapse_gameless(history, |version| records.games(version));
    let mut folds = CardFolds {
        versions: history.iter().map(|step| step.version.clone()).collect(),
        plays: plays.map(|plays| plays.iter().map(|play| play.card.clone()).collect()),
        ..CardFolds::default()
    };
    match collapsed.iter().position(|step| step.version == at) {
        Some(to) => {
            let start = |place: usize, family: Option<&str>| {
                let window = card_window(
                    &collapsed,
                    &collapsed[place].version,
                    family,
                    WindowRequest::Live,
                    |_| 0,
                );
                place + 1 - window.versions.len().clamp(1, place + 1)
            };
            let oldest = start(to, None).checked_sub(1).map_or(0, |last| start(last, None));
            let live: IndexMap<&str, i64> = collapsed[..=to]
                .iter()
                .map(|step| (step.version.as_str(), records.live_games(&step.version)))
                .collect();
            let searches = |family: Option<&str>| {
                let live_games = |version: &str| live.get(version).copied().unwrap_or(0);
                let window = card_window(&collapsed, at, family, WindowRequest::Gated, live_games);
                window.source == WindowSource::Provisional
            };
            let spans = |family: Option<&str>| {
                let searched = searches(family);
                let mut first = start(to, family);
                let mut spans = vec![(first, to)];
                while first > oldest && (searched || spans.len() < 2) {
                    let last = first - 1;
                    first = start(last, family);
                    spans.push((first, last));
                }
                spans.reverse();
                spans
            };
            folds.shared = spans(None);
            let from = folds.shared.first().map_or(to, |(first, _)| *first);
            for step in &collapsed[from..=to] {
                if step.tier != PatchTier::Micro {
                    continue;
                }
                for family in &step.plays {
                    if folds.families.contains_key(family) {
                        continue;
                    }
                    let own = spans(Some(family));
                    if own != folds.shared {
                        folds.families.insert(family.clone(), own);
                    }
                }
            }
        }
        None => folds.also_kept.push(at.to_string()),
    }
    let newest_major = versions_before_newest_major(history).len();
    for play in plays.unwrap_or_default() {
        let (Some(first), Some(last)) = (
            folds.versions.get_index_of(play.first()),
            folds.versions.get_index_of(play.last()),
        ) else {
            continue;
        };
        let spans = folds.cards.entry(play.card.clone()).or_default();
        if first < newest_major && newest_major <= last {
            spans.extend([(first, newest_major - 1), (newest_major, last)]);
        } else {
            spans.push((first, last));
        }
    }
    folds
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RolledUp {
    pub versions: usize,
    pub rows: u64,
}

/// SPEC §11 R5368000: one pass of the card totals' roll-up, the retention loop's. The records are read as
/// the snapshot's load reads them, with its filing (`snapshot_filing`), in one transaction that also lists
/// the versions before its run still holding card rows. Those are rolled up oldest first, at most
/// `STATS_ROLL_UP_VERSIONS_PER_PASS` a pass, each in a transaction of its own (`Tx::stats_totals_roll_up`).
/// A second pass straight after the first moves no row.
pub async fn roll_up_totals(app: &App) -> Result<RolledUp, StoreError> {
    let history = patch_history();
    // R8150003: the records as the snapshot's load reads them, the files' among them.
    let records = (app.card_stats.totals_source(app))
        .load(&StatsTotalsQuery {
            source: SourceFilter::All,
            mode: None,
            patch: None,
            drills: false,
            cards: CardRows::None,
        })
        .await?;
    let filing = snapshot_filing(&history, &records, &filed_play_versions(), &app.catalog.version);
    let before: Vec<String> = filing.versions.iter().take(filing.kept_from).cloned().collect();
    let mut tx = app.db.begin(None).await?;
    let held = tx.stats_card_patches_held(&before).await?;
    tx.commit().await?;
    let mut rolled = RolledUp::default();
    for version in held.iter().take(STATS_ROLL_UP_VERSIONS_PER_PASS) {
        let mut tx = app.db.begin(None).await?;
        let rows = tx.stats_totals_roll_up(version, &filing).await?;
        tx.commit().await?;
        rolled.versions += 1;
        rolled.rows += rows;
    }
    Ok(rolled)
}

/// R1451, amended by R807000: the seats of a record the public figures count. Development games always
/// count both seats (R378); live games count what `?pilot=` asks for.
fn counted_pilot(source: GameSource, live_pilot: PilotFilter) -> PilotFilter {
    match source {
        GameSource::Live => live_pilot,
        GameSource::Dev => PilotFilter::Unified,
    }
}

/// R807000: whether one seat's side counts: a development seat always, a live seat when the requested
/// pilot is merged or names its pilot.
fn seat_counted(source: GameSource, seat_pilot: Pilot, live_pilot: PilotFilter) -> bool {
    match source {
        GameSource::Dev => true,
        GameSource::Live => live_pilot == PilotFilter::Unified || seat_pilot.as_str() == live_pilot.as_str(),
    }
}

/// R1451, amended by R807000: the public report over `totals` for `source`: the live records' report
/// counting the requested pilot's seats (`counted_pilot`) and the development records' counting both,
/// summed card by card in catalog-id order. R377: `mode` scopes both to one match type, or every mode;
/// R2777001: Constructed's two modes are read apart and summed as the two sources are.
fn public_report(
    totals: &StatsTotals,
    source: SourceFilter,
    patch: &str,
    live_pilot: PilotFilter,
    mode: ModeFilter,
) -> CardStatsReport {
    let filter = |source: SourceFilter, pilot: PilotFilter, mode: Option<GameMode>| CardStatsFilter {
        source,
        mode,
        patch: Some(patch.to_string()),
        pilot,
    };
    let mut parts: Vec<CardStatsReport> = Vec::new();
    for one in mode.modes() {
        if matches!(source, SourceFilter::Live | SourceFilter::All) {
            parts.push(card_stats_of(
                totals,
                &filter(
                    SourceFilter::Live,
                    counted_pilot(GameSource::Live, live_pilot),
                    *one,
                ),
            ));
        }
        if matches!(source, SourceFilter::Dev | SourceFilter::All) {
            parts.push(card_stats_of(
                totals,
                &filter(
                    SourceFilter::Dev,
                    counted_pilot(GameSource::Dev, live_pilot),
                    *one,
                ),
            ));
        }
    }
    let mut by_card: IndexMap<String, CardStats> = IndexMap::new();
    let mut by_created: IndexMap<String, CreatedStats> = IndexMap::new();
    let (mut games, mut decks) = (0, 0);
    for part in parts {
        games += part.games;
        decks += part.decks;
        for stat in part.cards {
            match by_card.get_mut(&stat.card) {
                None => {
                    by_card.insert(stat.card.clone(), stat);
                }
                Some(held) => add_stats(held, &stat),
            }
        }
        for stat in part.created {
            match by_created.get_mut(&stat.card) {
                None => {
                    by_created.insert(stat.card.clone(), stat);
                }
                Some(held) => add_created(held, &stat),
            }
        }
    }
    let mut cards: Vec<CardStats> = by_card.into_values().collect();
    cards.sort_by(|a, b| a.card.cmp(&b.card));
    let mut created: Vec<CreatedStats> = by_created.into_values().collect();
    created.sort_by(|a, b| a.card.cmp(&b.card));
    let one_mode = match mode.modes() {
        [one] => *one,
        _ => None,
    };
    CardStatsReport {
        filter: filter(
            source,
            if source == SourceFilter::Dev {
                PilotFilter::Unified
            } else {
                live_pilot
            },
            one_mode,
        ),
        games,
        decks,
        cards,
        created,
        choices: Vec::new(),
    }
}

struct PatchReport {
    /// The patch's live games, tutorials aside, which R654's gate counts.
    live_games: i64,
    report: CardStatsReport,
    /// Each card's drill-down over the same records, at most `CARD_STATS_CO_PLAYED_TOP` co-played cards
    /// each. Only the current patch's default-source report has them: `get_card` reads them there.
    /// R4673001: one set per face.
    drills: IndexMap<StatsFace, IndexMap<String, CardDrill>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ReportKey {
    patch: String,
    source: SourceParam,
    pilot: PublicStatsPilot,
    mode: PublicStatsMode,
}

type KeptCell = Keep<Arc<PatchReport>>;

type KeptTotalsCell = Keep<Arc<Snapshot>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    /// The build's window and the one before, folded into each card's own windows (R7748000, R9292000)
    /// and read alone: what the cards, games, drill-down and win-rate snapshot read.
    Kept,
    /// Every version read, each deck card's play versions folded in too (R4965000, R7748000): what the
    /// play versions' table (R4675001) and the Hall of Fame cut from it (R4681001) read, and nothing else
    /// (R8340000).
    Folded,
}

/// SPEC §11 R8340000: a snapshot cell per reach, each on its own time.
#[derive(Default)]
struct TotalsCells {
    kept: Option<KeptTotalsCell>,
    folded: Option<KeptTotalsCell>,
    /// R7809000: the snapshot `kept` replaces, until its load takes it.
    renews: RenewSlot,
}

/// SPEC §11 R7809000: taken by the load before any read, so one snapshot is held at a time (R5245000).
type RenewSlot = Arc<Mutex<Option<Arc<Snapshot>>>>;

/// R3067000: the snapshot, and when its load finished (R5245000).
struct KeptTotals {
    made_at: i64,
    held: Arc<Snapshot>,
}

/// R7748000: every patch's records, and the card totals folded for `at` (`window_folds`).
struct Snapshot {
    totals: Arc<StatsTotals>,
    at: String,
    loaded_at: i64,
    /// R7809000: the generation read before its load.
    generation: Option<i64>,
    /// R5271001: the window at `shared_key`, cut by the load; none for a version the snapshot does not hold.
    shared: Option<(ReportKey, Arc<KeptWindow>)>,
}

impl Snapshot {
    fn new(totals: StatsTotals, at: &str, loaded_at: i64) -> Snapshot {
        Snapshot {
            totals: Arc::new(totals),
            at: at.to_string(),
            loaded_at,
            generation: None,
            shared: None,
        }
    }

    /// SPEC §11 R7809000: kept from `now` when `generation` is the one read before its load.
    fn renewed(&self, generation: Option<i64>, now: i64) -> Option<Snapshot> {
        let generation = generation?;
        (self.generation? == generation).then(|| Snapshot {
            totals: Arc::clone(&self.totals),
            at: self.at.clone(),
            loaded_at: now,
            generation: Some(generation),
            shared: self.shared.clone(),
        })
    }

    /// R7748000: only the version it folds for.
    fn holds(&self, at: &str) -> bool {
        self.at == at
    }

    /// R7748000: another patch's own folds; R8340004: without the windows before for a read never falling back.
    fn reach_rows(&self, history: &[PatchStep], at: &str, source: SourceParam) -> CardRows {
        let mut folds = window_folds(history, &self.totals, None, at);
        if !matches!(source, SourceParam::Default) {
            folds.own_windows();
        }
        CardRows::Folds(folds)
    }
}

/// SPEC §11 R7748000: `CARD_STATS_LOADS_AT_ONCE` loads at once, none held awaiting a kept value.
#[derive(Clone)]
struct LoadPermits(Arc<Semaphore>);

impl Default for LoadPermits {
    fn default() -> LoadPermits {
        LoadPermits(Arc::new(Semaphore::new(CARD_STATS_LOADS_AT_ONCE)))
    }
}

impl LoadPermits {
    async fn take(&self) -> Result<OwnedSemaphorePermit, ApiError> {
        Arc::clone(&self.0)
            .acquire_owned()
            .await
            .map_err(|error| ApiError::internal(format!("the card statistics' loads stopped: {error}")))
    }
}

/// R978000: the computed per-patch reports, each with when it was first asked for, the one kept longest
/// ago first. One per `App`. The lock is never held across a computation.
#[derive(Default)]
pub struct KeptReports {
    entries: Kept<ReportKey, Arc<PatchReport>>,
    windows: Kept<ReportKey, Arc<KeptWindow>>,
    /// R2491000: the card drill-downs' patch histories, per `?pilot=` and `?mode=`.
    histories: Kept<(PublicStatsPilot, PublicStatsMode), Arc<KeptHistory>>,
    /// R4675001: the play versions' tables `GET /api/stats/versions` reads, per `?pilot=` and `?mode=`
    /// (R5040000: and `?scope=`).
    versions: Kept<(PublicStatsPilot, PublicStatsMode, PublicStatsScope), Arc<PlayVersionTable>>,
    hall: Kept<PublicStatsMode, Arc<HallOfFameBody>>,
    /// R3067000: the snapshot. R5174000: beside it, one folding the play versions in (R8340000).
    totals: Mutex<TotalsCells>,
    permits: LoadPermits,
    play_rates: Kept<(), Arc<PlayRatesResponse>>,
    load: Arc<Mutex<SnapshotLoad>>,
    stored: Kept<StatsAnswer, Option<Arc<StoredAnswer>>>,
    answers: OnceLock<Arc<AnswerSource>>,
    /// R8150003: the site's development statistics files, from `DEV_TOTALS_URL`, once.
    dev_totals: OnceLock<Option<StatsFilesAt>>,
}

type Kept<K, T> = Mutex<IndexMap<K, (i64, Keep<T>)>>;

/// The cell for `key` in `entries` at `now`: the one made less than `ttl_seconds` before, or one still
/// filling whatever its age (R5245000: one fill at a time); else a new empty one that serves the value it
/// replaces while it fills (`kept_value`). One past its time by `CARD_STATS_KEPT_IDLE_SECONDS` with no read
/// is dropped, and the one kept longest ago to stay within `CARD_STATS_KEPT_REPORTS`.
fn kept_cell<K: Hash + Eq, T: Clone>(entries: &Kept<K, T>, key: K, now: i64, ttl_seconds: i64) -> Keep<T> {
    let mut entries = lock(entries);
    entries.retain(|_, (made_at, _)| within_idle(*made_at, now, ttl_seconds));
    if let Some((made_at, keep)) = entries.get_mut(&key) {
        if keep.cell.get().is_none() {
            return keep.clone();
        }
        if now - *made_at < ttl_seconds * MS_PER_SECOND {
            keep.last = None;
            return keep.clone();
        }
    }
    let last = entries
        .shift_remove(&key)
        .and_then(|(_, keep)| keep.cell.get().cloned());
    while entries.len() >= CARD_STATS_KEPT_REPORTS {
        entries.shift_remove_index(0);
    }
    let keep = Keep::new(last);
    entries.insert(key, (now, keep.clone()));
    keep
}

/// R5245000: whether a value made at `made_at`, kept `ttl_seconds`, is within its time at `now`, or past it
/// by less than `CARD_STATS_KEPT_IDLE_SECONDS`.
fn within_idle(made_at: i64, now: i64, ttl_seconds: i64) -> bool {
    now - made_at < (ttl_seconds + CARD_STATS_KEPT_IDLE_SECONDS) * MS_PER_SECOND
}

/// R5245000: the value held for `key` at `now`: its cell's, or the one that cell replaced while it fills;
/// none once past its time by `CARD_STATS_KEPT_IDLE_SECONDS` with no read, so the read waits, as the first
/// read after a boot does.
fn held<K: Hash + Eq, T: Clone>(entries: &Kept<K, T>, key: &K, now: i64, ttl_seconds: i64) -> Option<T> {
    lock(entries)
        .get(key)
        .filter(|(made_at, _)| within_idle(*made_at, now, ttl_seconds))
        .and_then(|(_, keep)| keep.cell.get().cloned().or_else(|| keep.last.clone()))
}

impl KeptReports {
    /// SPEC §11 R8053000: the windows kept longest ago let go, but `spared` and any still being cut.
    fn bound_windows(&self, spared: &[&ReportKey]) {
        fn weight(keep: &KeptWindowCell) -> usize {
            keep.cell
                .get()
                .or(keep.last.as_ref())
                .map_or(0, |window| window.weight)
        }
        let mut windows = lock(&self.windows);
        let mut weighs: usize = windows
            .iter()
            .filter(|(key, _)| !spared.contains(key))
            .map(|(_, (_, keep))| weight(keep))
            .sum();
        let mut at = 0;
        while weighs > CARD_STATS_KEPT_WINDOWS_BYTES
            && let Some((key, (_, keep))) = windows.get_index(at)
        {
            if spared.contains(&key) || keep.cell.get().is_none() {
                at += 1;
                continue;
            }
            weighs -= weight(keep);
            windows.shift_remove_index(at);
        }
    }

    fn held_window(&self, key: &ReportKey, now: i64) -> Option<Arc<KeptWindow>> {
        held(&self.windows, key, now, CARD_STATS_CACHE_TTL_SECONDS)
    }

    fn held_history(&self, key: &(PublicStatsPilot, PublicStatsMode), now: i64) -> Option<Arc<KeptHistory>> {
        held(&self.histories, key, now, CARD_STATS_CACHE_TTL_SECONDS)
    }

    fn held_versions(
        &self,
        key: &(PublicStatsPilot, PublicStatsMode, PublicStatsScope),
        now: i64,
    ) -> Option<Arc<PlayVersionTable>> {
        held(&self.versions, key, now, CARD_STATS_CACHE_TTL_SECONDS)
    }

    fn held_hall(&self, key: &PublicStatsMode, now: i64) -> Option<Arc<HallOfFameBody>> {
        held(&self.hall, key, now, CARD_STATS_CACHE_TTL_SECONDS)
    }

    fn held_play_rates(&self, now: i64) -> Option<Arc<PlayRatesResponse>> {
        held(&self.play_rates, &(), now, PLAY_RATES_REFRESH_SECONDS)
    }

    fn snapshot_held(&self, reach: Reach) -> bool {
        let cells = lock(&self.totals);
        let cell = match reach {
            Reach::Kept => &cells.kept,
            Reach::Folded => &cells.folded,
        };
        cell.as_ref().is_some_and(|cell| cell.cell.get().is_some())
    }

    fn stored_cell(&self, answer: StatsAnswer, now: i64) -> Keep<Option<Arc<StoredAnswer>>> {
        kept_cell(&self.stored, answer, now, answer.kept_seconds())
    }

    /// R8150003: where the totals are read: the database, and the site's files for the development lanes'
    /// when `DEV_TOTALS_URL` names them.
    fn totals_source(&self, app: &App) -> TotalsSource {
        let dev = self.dev_totals.get_or_init(|| {
            (app.env.dev_totals_url.as_deref())
                .map(|setting| StatsFilesAt::at(setting, reqwest::Client::new()))
        });
        TotalsSource {
            db: app.db.clone(),
            dev: dev.clone(),
        }
    }

    fn answer_source(&self, app: &App) -> Arc<AnswerSource> {
        Arc::clone(self.answers.get_or_init(|| {
            Arc::new(AnswerSource {
                defs: app.catalog.defs.clone(),
                build: app.catalog.commit.clone(),
            })
        }))
    }

    fn cell(&self, key: ReportKey, now: i64) -> KeptCell {
        kept_cell(&self.entries, key, now, CARD_STATS_CACHE_TTL_SECONDS)
    }

    fn window_cell(&self, key: ReportKey, now: i64) -> KeptWindowCell {
        kept_cell(&self.windows, key, now, CARD_STATS_CACHE_TTL_SECONDS)
    }

    fn history_cell(&self, key: (PublicStatsPilot, PublicStatsMode), now: i64) -> KeptHistoryCell {
        kept_cell(&self.histories, key, now, CARD_STATS_CACHE_TTL_SECONDS)
    }

    fn versions_cell(
        &self,
        key: (PublicStatsPilot, PublicStatsMode, PublicStatsScope),
        now: i64,
    ) -> KeptVersionsCell {
        kept_cell(&self.versions, key, now, CARD_STATS_CACHE_TTL_SECONDS)
    }

    fn hall_cell(&self, key: PublicStatsMode, now: i64) -> KeptHallCell {
        kept_cell(&self.hall, key, now, CARD_STATS_CACHE_TTL_SECONDS)
    }

    pub fn loading(&self, now: i64) -> StatsLoading {
        // R5481000: taken before the load's lock, so two locks are never held at once.
        let loaded_ago_ms = self.loaded_at().map(|at| (now - at).max(0));
        let state = lock(&self.load);
        let loading = state.running > 0;
        StatsLoading {
            loading,
            step: if loading { state.step } else { 0 },
            steps: LOAD_STEPS,
            elapsed_ms: if loading {
                (now - state.started_at).max(0)
            } else {
                0
            },
            expected_ms: state.last_ms,
            loaded_ago_ms,
        }
    }

    /// R5481000: when the kept snapshot finished loading: the cell every read takes first, else the folding
    /// one's. It never waits on a load.
    fn loaded_at(&self) -> Option<i64> {
        let cells = lock(&self.totals);
        let held = |cell: &Option<KeptTotalsCell>| cell.as_ref().and_then(|cell| cell.cell.get().cloned());
        held(&cells.kept)
            .or_else(|| held(&cells.folded))
            .map(|snapshot| snapshot.loaded_at)
    }

    /// R3067000, R8340000: `reach`'s snapshot cell. R5245000: made again once its snapshot's load finished
    /// `CARD_STATS_CACHE_TTL_SECONDS` before `now`, never while it loads; the one past its time is let go.
    fn totals_cell(&self, now: i64, reach: Reach) -> KeptTotalsCell {
        let mut cells = lock(&self.totals);
        let TotalsCells { kept, folded, renews } = &mut *cells;
        let cell = match reach {
            Reach::Kept => kept,
            Reach::Folded => folded,
        };
        let past = |cell: &KeptTotalsCell| {
            cell.cell
                .get()
                .is_some_and(|held| now - held.loaded_at >= CARD_STATS_CACHE_TTL_SECONDS * MS_PER_SECOND)
        };
        if cell.as_ref().is_none_or(past) {
            let held = cell.take().and_then(|cell| cell.cell.get().cloned());
            // R7809000: only the kept cell's next load may renew the snapshot it replaces.
            if reach == Reach::Kept {
                *renews = Arc::new(Mutex::new(held));
            }
            *cell = Some(Keep::new(None));
        }
        cell.clone().expect("the cell was just made")
    }

    /// R7809000: what a load filling `keep` may renew; none but for the kept cell.
    fn renew_slot(&self, keep: &KeptTotalsCell) -> RenewSlot {
        let cells = lock(&self.totals);
        cells
            .kept
            .as_ref()
            .filter(|kept| Arc::ptr_eq(&kept.cell, &keep.cell))
            .map_or_else(RenewSlot::default, |_| Arc::clone(&cells.renews))
    }

    /// R1583000: the play rates' cell made less than `PLAY_RATES_REFRESH_SECONDS` before `now`, or a new
    /// empty one (R5245000: serving the rates it replaces while it fills).
    fn play_rates_cell(&self, now: i64) -> PlayRatesCell {
        kept_cell(&self.play_rates, (), now, PLAY_RATES_REFRESH_SECONDS)
    }

    /// R5274000: a dev account's Fetch live. Every figure kept is let go, and the snapshots with them, so the
    /// next read loads the totals again and waits; R5364000: and what was read of the kept answers, which
    /// `post_refresh` drops first. A load under way is kept, to be joined, either reach's (R8340000). The
    /// play rates are kept (`PLAY_RATES_REFRESH_SECONDS`). Nothing renews (R7809000).
    pub fn let_go(&self) {
        lock(&self.stored).clear();
        lock(&self.entries).clear();
        lock(&self.windows).clear();
        lock(&self.histories).clear();
        lock(&self.versions).clear();
        lock(&self.hall).clear();
        let mut totals = lock(&self.totals);
        let TotalsCells { kept, folded, renews } = &mut *totals;
        lock(renews).take();
        for cell in [kept, folded] {
            if cell.as_ref().is_some_and(|cell| cell.cell.get().is_some()) {
                *cell = None;
            }
        }
    }
}

struct KeptWindow {
    report: WindowedReport,
    games: WindowedGames,
    swing_rows: SwingRows,
    live_games: IndexMap<String, i64>,
    history: Vec<PatchStep>,
    patches: Vec<PatchWindow>,
    /// R8053000.
    swing: Option<SwingReport>,
    weight: usize,
}

impl KeptWindow {
    /// SPEC §11 R8053000: Decisiveness worked out once, the turns it reads let go, then weighed.
    fn slim(mut self, defs: &CardDefs) -> KeptWindow {
        self.swing = Some(swing_of(defs, &self.report, &self.swing_rows));
        for card in &mut self.report.cards {
            card.stats.swing = Sparse::default();
            card.stats.created_swing = Sparse::default();
        }
        for row in &mut self.report.created {
            row.stats.swing = SwingTally::default();
        }
        self.swing_rows = SwingRows::new();
        self.weight = window_weight(&self);
        self
    }
}

fn swing_of(defs: &CardDefs, report: &WindowedReport, swing_rows: &SwingRows) -> SwingReport {
    let empty = SwingTally::default();
    swing_report(
        defs.iter()
            .filter(|(_, def)| !def.token)
            .filter_map(|(id, _)| report.card(id))
            .map(|card| (card.stats.card.as_str(), card.stats.swing.or(&empty))),
        report
            .created
            .iter()
            .filter(|row| defs.contains_key(&row.stats.card))
            .map(|row| (row.stats.card.as_str(), &row.stats.swing)),
        &swing_baseline(swing_rows),
    )
}

struct Weighing(usize);

impl std::io::Write for Weighing {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn json_bytes(value: &impl Serialize) -> usize {
    let mut weighing = Weighing(0);
    let _ = serde_json::to_writer(&mut weighing, value);
    weighing.0
}

/// SPEC §11 R8053000.
fn window_weight(window: &KeptWindow) -> usize {
    json_bytes(&window.report)
        + json_bytes(&window.games)
        + json_bytes(&window.swing_rows)
        + json_bytes(&window.live_games)
        + json_bytes(&window.history)
        + json_bytes(&window.patches)
}

impl KeptWindow {
    fn window_of(&self, id: &str, request: WindowRequest) -> CardWindow {
        match self.report.card(id) {
            Some(card) => card.window.clone(),
            None => card_window(
                &self.history,
                &self.report.at,
                Some(card_family(id)),
                request,
                |version| self.live_games.get(version).copied().unwrap_or(0),
            ),
        }
    }
}

type KeptWindowCell = Keep<Arc<KeptWindow>>;

/// R1367000: the windowed figures at `at` over `totals`: the report and game figures (R1994000), each
/// patch's live games, and the patch lists (R1973001, R1973002). Pure, so a kept window is cut from the
/// snapshot as its own load was.
fn window_over(
    totals: &StatsTotals,
    history: &[PatchStep],
    at: &str,
    source: SourceParam,
    pilot: PublicStatsPilot,
    mode: PublicStatsMode,
) -> KeptWindow {
    let report = windowed_card_stats(
        totals,
        &WindowQuery {
            history,
            at,
            live_pilot: pilot.filter(),
            mode: mode.filter(),
            request: source.request(),
        },
    );
    let figures = windowed_game_figures(totals, history, at, mode.filter(), source.request());
    let swing_rows = windowed_swing_rows(totals, history, at, mode.filter(), source.request());
    let mut live_games: IndexMap<String, i64> = IndexMap::new();
    for key in totals.records.keys() {
        live_games
            .entry(key.patch.clone())
            .or_insert_with(|| totals.live_games(&key.patch));
    }
    let games = |version: &str| totals.games(version);
    KeptWindow {
        report,
        games: figures,
        swing_rows,
        live_games,
        history: collapse_gameless(history, games),
        patches: patch_windows(history, games, |version| totals.live_games(version)),
        swing: None,
        weight: 0,
    }
}

/// R3067000: the window of a patch the server ships, kept per `ReportKey` as long as the snapshot it is cut
/// from (its cell carries the snapshot's `made_at`), so no figure is older than
/// `CARD_STATS_CACHE_TTL_SECONDS`.
async fn shipped_window(
    app: &App,
    history: &[PatchStep],
    at: &str,
    source: SourceParam,
    pilot: PublicStatsPilot,
    mode: PublicStatsMode,
) -> Result<Arc<KeptWindow>, ApiError> {
    let key = ReportKey {
        patch: at.to_string(),
        source,
        pilot,
        mode,
    };
    let snapshot = match kept_snapshot(app, Reach::Kept, |now| app.card_stats.held_window(&key, now)).await? {
        CutFrom::Snapshot(snapshot) => snapshot,
        CutFrom::Held(window) => return Ok(window),
    };
    if let Some((shared, window)) = &snapshot.held.shared
        && *shared == key
    {
        let window = Arc::clone(window);
        let keep = app.card_stats.window_cell(key, snapshot.made_at);
        return kept_value(keep, async move { Ok(window) }).await;
    }
    let keep = app.card_stats.window_cell(key.clone(), snapshot.made_at);
    // R5225000: the cut runs on its own task, as the snapshot loads (R5186000), so a read that gives up
    // leaves it to finish for the next.
    let cut = WindowCut {
        totals: app.card_stats.totals_source(app),
        held: Arc::clone(&snapshot.held),
        history: history.to_vec(),
        at: at.to_string(),
        source,
        pilot,
        mode,
        load: Arc::clone(&app.card_stats.load),
        permits: app.card_stats.permits.clone(),
        answers: app.card_stats.answer_source(app),
    };
    let window = kept_value(keep, async move { cut.window().await }).await?;
    app.card_stats
        .bound_windows(&[&key, &shared_key(&app.catalog.version)]);
    Ok(window)
}

/// R1367000: the windowed report at `at`, as kept (`kept_snapshot`).
/// R978000, amended by R3067000: a patch the server does not ship is never kept, and its window is that
/// patch alone (the engine's `resolve`); the patch lists come from the kept window of the current patch.
async fn kept_window(
    app: &App,
    history: &[PatchStep],
    at: &str,
    source: SourceParam,
    pilot: PublicStatsPilot,
    mode: PublicStatsMode,
) -> Result<Arc<KeptWindow>, ApiError> {
    let known = at == app.catalog.version || history.iter().any(|step| step.version == at);
    if known {
        return shipped_window(app, history, at, source, pilot, mode).await;
    }
    let shared = shipped_window(
        app,
        history,
        &app.catalog.version,
        SourceParam::Default,
        PublicStatsPilot::Merged,
        PublicStatsMode::All,
    )
    .await?;
    let permit = app.card_stats.permits.take().await?;
    let own = totals_for(app, Some(at), false, CardRows::All).await?;
    let mut window = blocking(|| window_over(&own, history, at, source, pilot, mode).slim(&app.catalog.defs));
    drop(own);
    blocking(give_back);
    drop(permit);
    window.history.clone_from(&shared.history);
    window.patches.clone_from(&shared.patches);
    Ok(Arc::new(window))
}

/// SPEC §11 R6004001 (amends R3049000, R5351000): the win-rate snapshot a match starts with,
/// `/api/stats/cards`'s default (R654's gate) read off the row the last load kept (`kept_win_rates`), never
/// loaded; empty with none kept or no store (R3869005).
pub async fn match_win_rates(app: &App) -> WinRateTable {
    kept_win_rates(app).await.unwrap_or_default()
}

/// R978000, R654: the patch report for the requested filters and optional drill-downs. Tutorial games are
/// excluded (R654).
fn patch_report(
    totals: &StatsTotals,
    patch: &str,
    source_param: SourceParam,
    live_pilot: PilotFilter,
    mode: ModeFilter,
    with_drills: bool,
) -> PatchReport {
    let live_games = totals.live_games(patch);

    let cleared = live_games >= PUBLIC_STATS_MIN_LIVE_GAMES;

    let source = if cleared || source_param == SourceParam::Live {
        PublicStatsSource::Live
    } else if source_param == SourceParam::Dev {
        PublicStatsSource::Dev
    } else {
        PublicStatsSource::Provisional
    };
    let counted = match source {
        PublicStatsSource::Live | PublicStatsSource::Previous => SourceFilter::Live,
        PublicStatsSource::Dev => SourceFilter::Dev,
        PublicStatsSource::Provisional | PublicStatsSource::PreviousProvisional => SourceFilter::All,
    };

    let report = public_report(totals, counted, patch, live_pilot, mode);
    let drills = if with_drills {
        let sources = sources_of(counted);
        let counts = |key: &TotalsKey| {
            key.patch == patch
                && sources.contains(&key.source)
                && mode.counts(key.mode)
                && seat_counted(key.source, key.pilot, live_pilot)
        };
        StatsFace::ALL
            .iter()
            .map(|&face| {
                (
                    face,
                    face_drills_of(totals, counts, CARD_STATS_CO_PLAYED_TOP, face),
                )
            })
            .collect()
    } else {
        IndexMap::new()
    };
    PatchReport {
        live_games,
        report,
        drills,
    }
}

/// R978000: the cached report (`CARD_STATS_CACHE_TTL_SECONDS`). Unknown patches are computed, not kept.
async fn kept_report(
    app: &App,
    versions: &[String],
    patch: &str,
    source: SourceParam,
    pilot: PublicStatsPilot,
    mode: PublicStatsMode,
) -> Result<Arc<PatchReport>, ApiError> {
    let current = patch == app.catalog.version;
    let with_drills = current && source == SourceParam::Default;
    let compute = {
        let totals_at = app.card_stats.totals_source(app);
        let patch = patch.to_string();
        let permits = app.card_stats.permits.clone();
        async move {
            let _permit = permits.take().await?;
            let totals = totals_in(&totals_at, Some(&patch), with_drills, CardRows::All).await?;
            let report = patch_report(
                &totals,
                &patch,
                source,
                pilot.filter(),
                mode.filter(),
                with_drills,
            );
            drop(totals);
            blocking(give_back);
            Ok::<_, ApiError>(Arc::new(report))
        }
    };
    if !current && !versions.iter().any(|version| version == patch) {
        return compute.await;
    }
    let key = ReportKey {
        patch: patch.to_string(),
        source,
        pilot,
        mode,
    };
    kept_value(app.card_stats.cell(key, now_ms()), compute).await
}

/// R2491000: one `?pilot=` and `?mode=`'s patch history, which every card's drill-down reads: each shipped
/// patch whose live games clear R654's gate, in `patches.json`'s order, with each card's in-deck tally as
/// `patch_report` counts it (R2777002: under All Random, its seen tally; R4673001: on a face, the seats
/// that played it on that face).
struct KeptHistory {
    faces: IndexMap<StatsFace, Vec<HistoryPatch>>,
}

type HistoryPatch = (String, IndexMap<String, Tally>);

impl KeptHistory {
    fn patches(&self, face: StatsFace) -> &[HistoryPatch] {
        self.faces.get(&face).map_or(&[], Vec::as_slice)
    }
}

type KeptHistoryCell = Keep<Arc<KeptHistory>>;

/// R2491000: `version`'s history row on every face, none short of R654's gate.
fn history_row(
    totals: &StatsTotals,
    version: &str,
    pilot: PublicStatsPilot,
    mode: PublicStatsMode,
) -> Option<IndexMap<StatsFace, IndexMap<String, Tally>>> {
    let kept = patch_report(
        totals,
        version,
        SourceParam::Default,
        pilot.filter(),
        mode.filter(),
        false,
    );
    (kept.live_games >= PUBLIC_STATS_MIN_LIVE_GAMES).then(|| {
        StatsFace::ALL
            .iter()
            .map(|&face| {
                let cards = kept
                    .report
                    .cards
                    .iter()
                    .map(|stat| (stat.card.clone(), mode.counted_on(stat, face)))
                    .collect();
                (face, cards)
            })
            .collect()
    })
}

/// R2491000: the patch history of `versions`, as kept. R7748000: each listed patch read alone.
async fn kept_history(
    app: &App,
    versions: &[String],
    pilot: PublicStatsPilot,
    mode: PublicStatsMode,
) -> Result<Arc<KeptHistory>, ApiError> {
    let key = (pilot, mode);
    let snapshot = match kept_snapshot(app, Reach::Kept, |now| app.card_stats.held_history(&key, now)).await?
    {
        CutFrom::Snapshot(snapshot) => snapshot,
        CutFrom::Held(history) => return Ok(history),
    };
    let keep = app.card_stats.history_cell(key, snapshot.made_at);
    let versions = versions.to_vec();
    let totals_at = app.card_stats.totals_source(app);
    let build = app.catalog.version.clone();
    let permits = app.card_stats.permits.clone();
    kept_value(keep, async move {
        let records = &snapshot.held.totals;
        let mut filing =
            blocking(|| snapshot_filing(&patch_history(), records, &filed_play_versions(), &build));
        filing.folded.clear();
        let run: IndexSet<String> = filing.patches().unwrap_or_default().into_iter().collect();
        let listed: Vec<String> = versions
            .into_iter()
            .filter(|version| {
                run.contains(version) && records.live_games(version) >= PUBLIC_STATS_MIN_LIVE_GAMES
            })
            .collect();
        let mut faces: IndexMap<StatsFace, Vec<HistoryPatch>> =
            StatsFace::ALL.iter().map(|&face| (face, Vec::new())).collect();
        for version in listed {
            let _permit = permits.take().await?;
            let totals = totals_in(&totals_at, Some(&version), false, CardRows::All).await?;
            let Some(row) = blocking(|| history_row(&totals, &version, pilot, mode)) else {
                continue;
            };
            drop(totals);
            for (face, cards) in row {
                faces.entry(face).or_default().push((version.clone(), cards));
            }
        }
        blocking(give_back);
        Ok::<_, ApiError>(Arc::new(KeptHistory { faces }))
    })
    .await
}

type KeptVersionsCell = Keep<Arc<PlayVersionTable>>;

/// R4675001: every deck card's play versions' figures (R8230000: then every token's) for `pilot` and
/// `mode`, as kept: off the snapshot (R3067000: `kept_snapshot`; R5174000: with the play versions folded
/// in), kept as long as it. R5040000: under `PublicStatsScope::Major`, the live ones alone, each cut to the
/// newest major's line, read against their own field.
async fn kept_versions(
    app: &App,
    pilot: PublicStatsPilot,
    mode: PublicStatsMode,
    scope: PublicStatsScope,
) -> Result<Arc<PlayVersionTable>, ApiError> {
    let key = (pilot, mode, scope);
    let snapshot =
        match kept_snapshot(app, Reach::Folded, |now| app.card_stats.held_versions(&key, now)).await? {
            CutFrom::Snapshot(snapshot) => snapshot,
            CutFrom::Held(table) => return Ok(table),
        };
    let keep = app.card_stats.versions_cell(key, snapshot.made_at);
    kept_value(keep, async move {
        Ok::<_, ApiError>(Arc::new(versions_table(
            &snapshot.held.totals,
            pilot,
            mode,
            scope,
        )))
    })
    .await
}

/// R8230000: every play version whose totals the snapshot's folds and the roll-up file by span: the deck
/// cards' (R4965000) and the tokens', so a token's play version before the kept run keeps its totals.
pub fn filed_play_versions() -> Vec<PlayVersion> {
    let mut every = deck_play_versions();
    every.extend(token_play_versions());
    every
}

/// R4675001: the table `GET /api/stats/versions` sends: the deck cards' play versions, then (R8230000) the
/// tokens', each set cut alike under R5040000's scope.
fn versions_table(
    totals: &StatsTotals,
    pilot: PublicStatsPilot,
    mode: PublicStatsMode,
    scope: PublicStatsScope,
) -> PlayVersionTable {
    let every = deck_play_versions();
    let tokens = token_play_versions();
    let history = patch_history();
    let (versions, tokens) = match scope {
        PublicStatsScope::All => (every, tokens),
        PublicStatsScope::Major => (
            major_line_versions(&every, &history),
            major_line_versions(&tokens, &history),
        ),
    };
    play_version_figures(
        totals,
        &PlayVersionQuery {
            versions: &versions,
            tokens: &tokens,
            history: &history,
            live_pilot: pilot.filter(),
            mode: mode.filter(),
            min_sample: CARD_STATS_MIN_SAMPLE,
        },
    )
}

/// R4675001: `GET /api/stats/versions`' body: the query it answers and the table, figures only (R661).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PublicStatsVersionsResponse<'a> {
    pilot: PublicStatsPilot,
    mode: PublicStatsMode,
    #[serde(flatten)]
    table: &'a PlayVersionTable,
}

/// GET /api/stats/versions (R4675001): every play version of every deck card (R4675000) with its figures,
/// over `?pilot=` (R807000) and `?mode=` (R377), then every token's, marked `token` (R8230000). R5040000:
/// `?scope=major` cuts the live ones to the newest major's line; the body never names it.
pub async fn get_versions(app: &Arc<App>, req: Req) -> ApiResult {
    let pilot = PublicStatsPilot::parse(req.query.get("pilot").map(String::as_str));
    let mode = PublicStatsMode::parse(req.query.get("mode").map(String::as_str));
    let scope = PublicStatsScope::parse(req.query.get("scope").map(String::as_str));
    if let Some(answer) = StatsAnswer::versions_of(pilot, mode, scope)
        && let Some(response) = stored_response(app, answer).await
    {
        return Ok(response);
    }
    let table = kept_versions(app, pilot, mode, scope).await?;
    Ok(cached_ok(
        versions_body(pilot, mode, &table)?,
        CARD_STATS_MAX_AGE_SECONDS,
    ))
}

fn versions_body(
    pilot: PublicStatsPilot,
    mode: PublicStatsMode,
    table: &PlayVersionTable,
) -> Result<Value, ApiError> {
    to_json(&PublicStatsVersionsResponse { pilot, mode, table })
}

/// R4681001: one Hall of Fame entry: its before and after play-version rows with figures, their ship dates,
/// the patch's balance line, and, on the changed list alone, how many changes lie between.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicHallEntry {
    pub before: PlayVersionFigures,
    pub after: PlayVersionFigures,
    pub before_date: Option<String>,
    pub after_date: Option<String>,
    pub balance: Option<String>,
    pub changes_between: Option<usize>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HallOfFameBody {
    pub pilot: PublicStatsPilot,
    pub mode: PublicStatsMode,
    pub min_sample: i64,
    pub band_low: f64,
    pub band_high: f64,
    pub broken: Vec<PublicHallEntry>,
    pub nerfed: Vec<PublicHallEntry>,
    pub buffed: Vec<PublicHallEntry>,
    pub changed: Vec<PublicHallEntry>,
}

type KeptHallCell = Keep<Arc<HallOfFameBody>>;

/// R4681001: the Hall of Fame's body over `table`: R4681000's lists, each entry joined to its rows, dates
/// from `patches.json`, and the balance line.
fn hall_body_of(table: &PlayVersionTable, mode: PublicStatsMode) -> HallOfFameBody {
    let dates = patch_ship_dates();
    let mut firsts: IndexMap<String, String> = IndexMap::new();
    // R8230000: no token is in the Hall of Fame.
    for row in table.versions.iter().filter(|row| !row.token) {
        firsts
            .entry(row.card.clone())
            .or_insert_with(|| row.first.clone());
    }
    let hall = hall_of_fame(table, HALL_OF_FAME_LIST_LEN, &change_totals_since(&firsts));
    let by_id: IndexMap<&str, &PlayVersionFigures> =
        table.versions.iter().map(|row| (row.id.as_str(), row)).collect();
    let entry = |pair: &HallPair, changes_between: Option<usize>| {
        let before = by_id[pair.before.as_str()].clone();
        let after = by_id[pair.after.as_str()].clone();
        // The first `player.balance` line of the after patch naming the card; none where before equals after.
        let balance = if pair.before == pair.after {
            None
        } else {
            let wanted = after.name.to_lowercase();
            if wanted.is_empty() {
                None
            } else {
                patch_balance_lines(&after.first)
                    .into_iter()
                    .find(|line| line.to_lowercase().contains(&wanted))
            }
        };
        PublicHallEntry {
            before_date: dates.get(&before.first).cloned(),
            after_date: dates.get(&after.first).cloned(),
            before,
            after,
            balance,
            changes_between,
        }
    };
    HallOfFameBody {
        pilot: PublicStatsPilot::Merged,
        mode,
        min_sample: table.min_sample,
        band_low: table.band_low,
        band_high: table.band_high,
        broken: hall.broken.iter().map(|pair| entry(pair, None)).collect(),
        nerfed: hall.nerfed.iter().map(|pair| entry(pair, None)).collect(),
        buffed: hall.buffed.iter().map(|pair| entry(pair, None)).collect(),
        changed: hall
            .changed
            .iter()
            .map(|(pair, lines)| entry(pair, Some(*lines)))
            .collect(),
    }
}

/// R4681001: one `?mode=`'s Hall of Fame body, as kept: R4681000's lists over the kept versions' table
/// (`kept_versions`, R5174000).
async fn kept_hall(app: &App, mode: PublicStatsMode) -> Result<Arc<HallOfFameBody>, ApiError> {
    let snapshot = match kept_snapshot(app, Reach::Folded, |now| app.card_stats.held_hall(&mode, now)).await?
    {
        CutFrom::Snapshot(snapshot) => snapshot,
        CutFrom::Held(body) => return Ok(body),
    };
    let table = kept_versions(app, PublicStatsPilot::Merged, mode, PublicStatsScope::All).await?;
    let keep = app.card_stats.hall_cell(mode, snapshot.made_at);
    kept_value(keep, async move {
        Ok::<_, ApiError>(Arc::new(hall_body_of(&table, mode)))
    })
    .await
}

/// GET /api/stats/hall-of-fame (R4681001): the four lists (R4681000) over `?mode=` (R377), open to everyone
/// and cached as the versions are. Merged pilots: only `?mode=` is read.
pub async fn get_hall_of_fame(app: &Arc<App>, req: Req) -> ApiResult {
    let mode = PublicStatsMode::parse(req.query.get("mode").map(String::as_str));
    let body = kept_hall(app, mode).await?;
    Ok(cached_ok(to_json(&body)?, CARD_STATS_MAX_AGE_SECONDS))
}

/// GET /api/stats/cards: public card win rates (R654, R1367000), filtered by pilot (R1451, R807000, R1452)
/// and match mode (R377). R2777001: `?mode=constructed` reads Best of 1 and Conquest together. R2777002:
/// under `random` a card's games, rate and floor read the decks that saw it. R3950000: its play rate is
/// played over seen games in every mode. R2777000: each card carries its adjusted win rate, and the cards
/// are listed by it. R4673000: `?face=normal|radiant` reads every figure but the play rate on that face.
pub async fn get_cards(app: &Arc<App>, req: Req) -> ApiResult {
    let versions = load_patch_versions().await;
    let current = &app.catalog.version;
    let query = CardsQuery::of(&req, current, &versions);

    // R4677000: a patch past the caller's is refused before its figures are read.
    let history = patch_history();
    let reader = reader_of(app, &req).await?;
    // R5364000: anyone's first read, answered from the database while the server holds no figures.
    if reader == Reader::Anyone
        && query == CardsQuery::stored(current, &versions)
        && let Some(response) = stored_response(app, StatsAnswer::Cards).await
    {
        return Ok(response);
    }
    let listed = listed_patches(app, &history).await?;
    let readable = readable_count(&listed.patches, reader);
    refuse_past_readable(&listed.patches, readable, &query.patch)?;

    let kept = kept_window(app, &history, &query.patch, query.source, query.pilot, query.mode).await?;
    Ok(reader_ok(
        cards_body(&app.catalog.defs, &query, reader, &listed, &kept)?,
        reader,
    ))
}

/// What `GET /api/stats/cards` was asked: the patch (the build's when missing), the one before it in
/// `patches.json`, `?source=`, `?pilot=`, `?mode=`, `?face=` and the filters.
#[derive(Clone, Debug, PartialEq)]
struct CardsQuery {
    patch: String,
    previous_patch: Option<String>,
    source: SourceParam,
    pilot: PublicStatsPilot,
    mode: PublicStatsMode,
    face: StatsFace,
    set: Option<String>,
    rarity: Option<String>,
    /// `?cost=`: a number (`7+` is 7) or R5694000's `x`.
    cost: Option<CostFilter>,
    card: Option<String>,
}

/// R5694000: `?cost=`: a printed number (the top one and up) or X.
#[derive(Clone, Copy, Debug, PartialEq)]
enum CostFilter {
    Number(f64),
    X,
}

/// R5694000: `?cost=x`.
const COST_X: &str = "x";

impl CardsQuery {
    fn of(req: &Req, current: &str, versions: &[String]) -> CardsQuery {
        let patch = query_trimmed(req, "patch").unwrap_or_else(|| current.to_string());
        let lowered = |name: &str| {
            req.query
                .get(name)
                .map(|value| value.trim().to_lowercase())
                .filter(|value| !value.is_empty())
        };
        let cost = req
            .query
            .get("cost")
            .filter(|text| !text.is_empty())
            .and_then(|text| {
                if text.trim().eq_ignore_ascii_case(COST_X) {
                    return Some(CostFilter::X);
                }
                let number = js_number(&text.replacen('+', "", 1));
                (!number.is_nan()).then_some(CostFilter::Number(number))
            });
        CardsQuery {
            previous_patch: previous_of(versions, &patch),
            patch,
            source: SourceParam::parse(req.query.get("source").map(String::as_str)),
            pilot: PublicStatsPilot::parse(req.query.get("pilot").map(String::as_str)),
            mode: PublicStatsMode::parse(req.query.get("mode").map(String::as_str)),
            face: face_of(req),
            set: lowered("set"),
            rarity: lowered("rarity"),
            cost,
            card: query_trimmed(req, "card"),
        }
    }

    fn stored(current: &str, versions: &[String]) -> CardsQuery {
        CardsQuery {
            patch: current.to_string(),
            previous_patch: previous_of(versions, current),
            source: SourceParam::Default,
            pilot: PublicStatsPilot::Merged,
            mode: PublicStatsMode::All,
            face: StatsFace::All,
            set: None,
            rarity: None,
            cost: None,
            card: None,
        }
    }

    fn shows(&self, id: &str, def: &CardDef) -> bool {
        if self.card.as_ref().is_some_and(|card| id != card) {
            return false;
        }
        // A set is its cards' `set` alone: `classic` begins every Classic+ id.
        if let Some(set) = &self.set
            && def.set.as_str().to_lowercase() != *set
        {
            return false;
        }
        if let Some(rarity) = &self.rarity
            && def.rarity.as_str().to_lowercase() != *rarity
        {
            return false;
        }
        let cost = numeric_cost(def);
        match self.cost {
            None => {}
            // R5694000: X is not 0.
            Some(CostFilter::X) => return is_x_cost_card(def),
            Some(CostFilter::Number(_)) if is_x_cost_card(def) => return false,
            Some(CostFilter::Number(parsed_cost)) => {
                if parsed_cost >= CARD_STATS_CURVE_TOP as f64 {
                    if (cost as f64) < CARD_STATS_CURVE_TOP as f64 {
                        return false;
                    }
                } else if cost as f64 != parsed_cost {
                    return false;
                }
            }
        }
        true
    }
}

fn previous_of(versions: &[String], patch: &str) -> Option<String> {
    match versions.iter().position(|version| version == patch) {
        Some(index) if index > 0 => versions.get(index - 1).cloned(),
        _ => None,
    }
}

/// `GET /api/stats/cards`' body for `query` and `reader` over the kept window `kept`, the patch list read
/// off `listed` (R1973002). R5364000: the one builder, so the answer a load keeps is the one a read cuts.
fn cards_body(
    defs: &CardDefs,
    query: &CardsQuery,
    reader: Reader,
    listed: &KeptWindow,
    kept: &KeptWindow,
) -> Result<Value, ApiError> {
    let readable = readable_count(&listed.patches, reader);
    let previous_patch = query
        .previous_patch
        .clone()
        .filter(|version| !past_readable(&listed.patches, readable, version));
    let (pilot, mode, face) = (query.pilot, query.mode, query.face);
    let request = query.source.request();
    let report = &kept.report;
    let live_games_count = report.patch.live_games;
    let cleared = report.patch.cleared();
    let source = PublicStatsSource::of(report.patch.source);
    let shown = |id: &str, def: &CardDef| query.shows(id, def);
    // R5694001: the Traits filter's floor.
    let floor = sections_floor();

    // R3022000, R4082000: the fields every card's adjusted rate is read against, whatever the filters;
    // R4673000: the face's own.
    let fields = face_fields(defs, report, face);
    // R4552001, R4552002: every card's Decisiveness, read off the same cards as All's two fields, beside
    // the turns of the records the window counts. R4673000: All's on every face: a turn row names no face.
    // R8053000.
    let worked_out;
    let swing = match &kept.swing {
        Some(swing) => swing,
        None => {
            worked_out = swing_of(defs, report, &kept.swing_rows);
            &worked_out
        }
    };

    let mut cards: Vec<PublicCardStat> = Vec::new();
    for (id, def) in defs {
        if def.token {
            continue;
        }
        if !shown(id, def) {
            continue;
        }
        let cost = numeric_cost(def);

        let stat = report.card(id).map(|card| &card.stats);
        let window = kept.window_of(id, request);
        let figures = card_figures(report, id, def, mode, face, &fields);
        let made = made_by_a_rule(def)
            .then(|| made_games(report, id, StatsFace::All))
            .flatten();
        let play_rate = play_rate_of(report, id, stat, made.as_ref());
        let swung = if made.is_some() {
            swing.created.get(id.as_str())
        } else {
            swing.cards.get(id.as_str())
        };
        let decisiveness = swung.and_then(|figures| figures.decisiveness);

        cards.push(PublicCardStat {
            id: id.clone(),
            name: def.name.clone(),
            cost,
            rarity: def.rarity.as_str().to_string(),
            set: def.set.as_str().to_string(),
            games: figures.games,
            win_rate: figures.win_rate,
            adjusted_win_rate: figures.adjusted.map(|(rate, _)| rate),
            win_rate_low: figures.win_range.map(|(low, _)| low),
            win_rate_high: figures.win_range.map(|(_, high)| high),
            adjusted_low: figures.adjusted.map(|(_, (low, _))| low),
            adjusted_high: figures.adjusted.map(|(_, (_, high))| high),
            decisiveness,
            tier: figures.tier,
            play_rate,
            has_enough_games: figures.has_enough_games,
            window: PublicCardWindow::of(&window),
            traits: card_trait_list(defs, report, id, def, face, &floor),
        });
    }

    // Enough games first, then the higher rate, the more games and the name. R2777000: listed by adjusted
    // win rate; the summary's best and worst stay R654's raw rate's.
    let by = |rate: fn(&PublicCardStat) -> Option<f64>| {
        move |a: &&PublicCardStat, b: &&PublicCardStat| {
            if a.has_enough_games && !b.has_enough_games {
                return Ordering::Less;
            }
            if !a.has_enough_games && b.has_enough_games {
                return Ordering::Greater;
            }
            match (rate(a), rate(b)) {
                (Some(a_rate), Some(b_rate)) if a_rate != b_rate => {
                    return b_rate.partial_cmp(&a_rate).unwrap_or(Ordering::Equal);
                }
                (Some(_), None) => return Ordering::Less,
                (None, Some(_)) => return Ordering::Greater,
                _ => {}
            }
            b.games
                .cmp(&a.games)
                .then_with(|| locale_compare(&a.name, &b.name))
        }
    };
    let mut qualifying: Vec<&PublicCardStat> = cards
        .iter()
        .filter(|card| card.has_enough_games && card.win_rate.is_some())
        .collect();
    qualifying.sort_by(by(|card| card.win_rate));
    let extreme = |card: &PublicCardStat| PublicStatsExtreme {
        id: card.id.clone(),
        name: card.name.clone(),
        win_rate: card.win_rate.unwrap_or(0.0),
        games: card.games,
    };
    let best_card = qualifying.first().map(|card| extreme(card));
    let worst_card = qualifying.last().map(|card| extreme(card));
    let by_adjusted = by(|card| card.adjusted_win_rate);
    cards.sort_by(|a, b| by_adjusted(&a, &b));

    let mut created: Vec<PublicCreatedStat> = report
        .created
        .iter()
        .filter_map(|row| {
            let def = defs.get(&row.stats.card)?;
            shown(&row.stats.card, def).then(|| {
                let traits = card_trait_list(defs, report, &row.stats.card, def, face, &floor);
                PublicCreatedStat::of(def, row, face, &fields.created, &fields.all, swing, traits)
            })
        })
        .collect();
    created.sort_by(|a, b| {
        b.has_enough_games
            .cmp(&a.has_enough_games)
            .then_with(|| b.games.cmp(&a.games))
            .then_with(|| locale_compare(&a.name, &b.name))
    });

    let response = PublicStatsCardsResponse {
        patch: query.patch.clone(),
        previous_patch,
        gate: PublicStatsGate {
            cleared,
            live_games: live_games_count,
            min_live_games: PUBLIC_STATS_MIN_LIVE_GAMES,
        },
        source,
        source_label: source.label().to_string(),
        pilot,
        pilot_label: pilot.label().to_string(),
        mode,
        mode_label: mode.label().to_string(),
        min_sample: CARD_STATS_MIN_SAMPLE,
        total_games: report.games,
        cards,
        created,
        tiers: PublicStatsTiers {
            center: fields.deck.center,
            spread: fields.deck.spread,
            cards: fields.deck.cards,
            baseline: fields.deck.baseline,
            band_low: face.band().low,
            band_high: face.band().high,
            decisiveness: swing.deck_field.typical,
            created: PublicCreatedTiers {
                center: fields.created.center,
                spread: fields.created.spread,
                cards: fields.created.cards,
                baseline: fields.created.baseline,
                decisiveness: swing.created_field.typical,
            },
        },
        patches: listed.patches[..readable].to_vec(),
        older_patches_for_devs: reader == Reader::Anyone,
        summary: PublicStatsSummary {
            total_games: report.games,
            live_games: live_games_count,
            active_patch: query.patch.clone(),
            source,
            pilot,
            mode,
            best_card,
            worst_card,
        },
    };

    to_json(&response)
}

/// GET /api/stats/games (R1994000): game figures across windowed reports (R654, `PUBLIC_STATS_MIN_LIVE_GAMES`).
/// Pairs separates ladder bot games (R1451).
pub async fn get_games(app: &Arc<App>, req: Req) -> ApiResult {
    let query = GamesQuery::of(&req, &app.catalog.version);
    let history = patch_history();
    // R4677000: a patch past the caller's is refused before its figures are read.
    let reader = reader_of(app, &req).await?;
    // R5364000: anyone's first read, answered from the database while the server holds no figures.
    if reader == Reader::Anyone
        && query == GamesQuery::stored(&app.catalog.version)
        && let Some(response) = stored_response(app, StatsAnswer::Games).await
    {
        return Ok(response);
    }
    let listed = listed_patches(app, &history).await?;
    refuse_past_readable(
        &listed.patches,
        readable_count(&listed.patches, reader),
        &query.patch,
    )?;
    let kept = kept_window(
        app,
        &history,
        &query.patch,
        query.source,
        PublicStatsPilot::Merged,
        query.mode,
    )
    .await?;
    Ok(reader_ok(games_body(&query, &kept)?, reader))
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct GamesQuery {
    patch: String,
    source: SourceParam,
    mode: PublicStatsMode,
}

impl GamesQuery {
    fn of(req: &Req, current: &str) -> GamesQuery {
        GamesQuery {
            patch: query_trimmed(req, "patch").unwrap_or_else(|| current.to_string()),
            source: SourceParam::parse(req.query.get("source").map(String::as_str)),
            mode: PublicStatsMode::parse(req.query.get("mode").map(String::as_str)),
        }
    }

    fn stored(current: &str) -> GamesQuery {
        GamesQuery {
            patch: current.to_string(),
            source: SourceParam::Default,
            mode: PublicStatsMode::All,
        }
    }
}

fn games_body(query: &GamesQuery, kept: &KeptWindow) -> Result<Value, ApiError> {
    let games = &kept.games;
    let source = PublicStatsSource::of(games.window.source);
    let response = PublicStatsGamesResponse {
        patch: query.patch.clone(),
        source,
        source_label: source.label().to_string(),
        mode: query.mode,
        mode_label: query.mode.label().to_string(),
        min_sample: CARD_STATS_MIN_SAMPLE,
        total_games: games.records,
        figures: games.figures.clone(),
        pairs: games.pairs.clone(),
    };
    to_json(&response)
}

/// GET /api/stats/cards/:id: win rate by cleared patch and by turn played, and co-played cards. R4673001: on
/// `?face=`, of the seats that played it on that face; the Normal and Radiant figures and their gap at
/// `?patch=` come on every face.
pub async fn get_card(app: &Arc<App>, req: Req) -> ApiResult {
    let card_id = req.params.get("id").cloned().unwrap_or_default();
    let def = if card_id.is_empty() {
        None
    } else {
        app.catalog.defs.get(&card_id)
    };
    let Some(def) = def else {
        return Err(ApiError::new(
            ApiErrorCode::NotFound,
            format!("Card {card_id} not found"),
        ));
    };

    let pilot = PublicStatsPilot::parse(req.query.get("pilot").map(String::as_str));
    let mode = PublicStatsMode::parse(req.query.get("mode").map(String::as_str));
    let face = face_of(&req);
    let steps = patch_history();
    let patch = query_trimmed(&req, "patch").unwrap_or_else(|| app.catalog.version.clone());

    // R4677000: the history lists only the caller's patches, and R4673001: the face line's patch past them is
    // refused before any figure is read.
    let reader = reader_of(app, &req).await?;
    let listed = listed_patches(app, &steps).await?;
    let readable = readable_count(&listed.patches, reader);
    refuse_past_readable(&listed.patches, readable, &patch)?;

    // R2491000: every shipped patch's history reads one kept history, and R978000: the current patch's turn
    // and co-played figures its kept report.
    let versions = load_patch_versions().await;
    let history = kept_history(app, &versions, pilot, mode).await?;
    let patch_history: Vec<PatchRate> = history
        .patches(face)
        .iter()
        .filter(|(patch, _)| !past_readable(&listed.patches, readable, patch))
        .map(|(patch, cards)| {
            let tally = cards.get(&card_id);
            PatchRate {
                patch: patch.clone(),
                games: tally.map(|tally| tally_of(tally).0).unwrap_or(0),
                win_rate: tally.and_then(win_rate),
            }
        })
        .collect();

    let current = kept_report(
        app,
        &versions,
        &app.catalog.version,
        SourceParam::Default,
        pilot,
        mode,
    )
    .await?;
    let drill = current.drills.get(&face).and_then(|drills| drills.get(&card_id));

    let by_turn: Vec<TurnRate> = drill
        .map(|drill| drill.by_turn.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|(turn, tally)| TurnRate {
            turn: *turn,
            games: tally.games,
            win_rate: if tally.games > 0 {
                Some(tally.wins as f64 / tally.games as f64)
            } else {
                None
            },
        })
        .collect();

    let co_played: Vec<CoPlayedRate> = drill
        .map(|drill| drill.co_played.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|(id, tally)| CoPlayedRate {
            id: id.clone(),
            name: app
                .catalog
                .defs
                .get(id)
                .map(|def| def.name.clone())
                .unwrap_or_else(|| id.clone()),
            games: tally.games,
            win_rate: if tally.games > 0 {
                Some(tally.wins as f64 / tally.games as f64)
            } else {
                None
            },
        })
        .collect();

    // R4673001: the card's Normal and Radiant figures at the page's patch, off the window its row is
    // (R3067000: cut from the snapshot the history read).
    let window = kept_window(app, &steps, &patch, SourceParam::Default, pilot, mode).await?;
    let faces = card_faces(app, &window.report, &card_id, def, mode);
    let variants = card_variants(app, &window.report, &card_id, face);
    let outputs = card_outputs(app, &window.report, &card_id, face);
    let rolled = card_rolled(app, &window.report, &card_id, face);

    let body = CardDrillDownResponse {
        card: DrillDownCard {
            id: def.id.clone(),
            name: def.name.clone(),
            cost: numeric_cost(def),
            rarity: def.rarity.as_str().to_string(),
        },
        patches: patch_history,
        by_turn,
        co_played,
        face,
        faces,
        variants,
        outputs,
        rolled,
        rolls_outcomes: rolls_outcomes(def),
    };
    Ok(reader_ok(to_json(&body)?, reader))
}

/// R4673000: a card's figures on a face as its row shows them: a Created card no deck held (a token, say) by
/// its Created row, any other by its deck row (`card_figures`).
fn face_figures(
    app: &App,
    report: &WindowedReport,
    id: &str,
    def: &CardDef,
    mode: PublicStatsMode,
    face: StatsFace,
) -> PublicFaceFigures {
    let fields = face_fields(&app.catalog.defs, report, face);
    let created = report.created.iter().find(|row| row.stats.card == id);
    if let Some(row) = created.filter(|_| report.card(id).is_none() && !made_by_a_rule(def)) {
        return PublicFaceFigures::created(&row.stats, face, &fields.created, &fields.all);
    }
    let figures = card_figures(report, id, def, mode, face, &fields);
    PublicFaceFigures {
        games: figures.games,
        adjusted_win_rate: figures.adjusted.map(|(rate, _)| rate),
        adjusted_low: figures.adjusted.map(|(_, (low, _))| low),
        adjusted_high: figures.adjusted.map(|(_, (_, high))| high),
        tier: figures.tier,
        has_enough_games: figures.has_enough_games,
    }
}

/// R4673001: the drill-down's face line: Normal and Radiant figures and, when both are shown (R654's floor),
/// the Radiant gap.
fn card_faces(
    app: &App,
    report: &WindowedReport,
    id: &str,
    def: &CardDef,
    mode: PublicStatsMode,
) -> PublicCardFaces {
    let normal = face_figures(app, report, id, def, mode, StatsFace::Normal);
    let radiant = face_figures(app, report, id, def, mode, StatsFace::Radiant);
    let gap = normal.shown().zip(radiant.shown()).map(|(normal, radiant)| {
        let (gap, (low, high)) = radiant_gap(normal, radiant);
        PublicRadiantGap { gap, low, high }
    });
    PublicCardFaces { normal, radiant, gap }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayRate {
    pub id: String,
    pub rate: f64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayRatesResponse {
    pub decks: i64,
    pub cards: Vec<PlayRate>,
}

type PlayRatesCell = Keep<Arc<PlayRatesResponse>>;

/// R1583000: the play rates over `totals`. A ladder bot's seat (R1451) and a development game (R378) never
/// count; a card's rate is R377's `played` over every seat counted. `defs` holds only the shipped sets.
fn play_rates_of(totals: &StatsTotals, defs: &CardDefs) -> PlayRatesResponse {
    let report = card_stats_of(
        totals,
        &CardStatsFilter {
            source: SourceFilter::Live,
            mode: None,
            patch: None,
            pilot: PilotFilter::Human,
        },
    );
    let decks = i64::from(report.decks);
    let cards = report
        .cards
        .iter()
        .filter(|stat| defs.get(&stat.card).is_some_and(|def| !def.is_token()))
        .filter(|stat| tally_of(&stat.in_deck).0 >= PLAY_RATES_MIN_GAMES)
        .map(|stat| PlayRate {
            id: stat.card.clone(),
            rate: tally_of(&stat.played).0 as f64 / decks as f64,
        })
        .collect();
    PlayRatesResponse { decks, cards }
}

/// GET /api/stats/loading (R5186000): what the kept snapshot's load is doing, for the page's progress bar.
/// It never waits on a load, and no cache keeps it.
pub async fn get_loading(app: &Arc<App>, _req: Req) -> ApiResult {
    let mut response = ok_of(&app.card_stats.loading(now_ms()))?;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

/// POST /api/dev/stats-refresh (R5274000): `/stats`' Fetch live, for a dev account (anyone else gets 403).
/// Drops the answers kept in the database (R5364000) and lets go of the card statistics the server keeps
/// (`KeptReports::let_go`), and Battlegrounds' (R9259003), so the next reads wait for figures loaded now, and answers what the load is
/// doing, as `GET /api/stats/loading` does.
pub async fn post_refresh(app: &Arc<App>, req: Req) -> ApiResult {
    dev_caller(app, &req)?;
    // R5364000: the kept answers go too, so no server, this one or the next to boot, answers them again.
    let mut tx = app.db.begin(None).await?;
    tx.stats_answers_clear().await?;
    tx.commit().await?;
    app.card_stats.let_go();
    crate::battlegrounds::registry::registry(app).stats.let_go().await;
    tracing::info!(event = "stats.let_go");
    ok_of(&app.card_stats.loading(now_ms()))
}

/// GET /api/stats/play-rates (R1583000, `PLAY_RATES_REFRESH_SECONDS`). R5364000: answered from the database
/// while the server holds no play rates.
pub async fn get_play_rates(app: &Arc<App>, _req: Req) -> ApiResult {
    if let Some(response) = stored_response(app, StatsAnswer::PlayRates).await {
        return Ok(response);
    }
    let keep = app.card_stats.play_rates_cell(now_ms());
    let rates = kept_value(keep, play_rates_fill(Arc::clone(app))).await?;
    Ok(cached_ok(to_json(rates.as_ref())?, PLAY_RATES_REFRESH_SECONDS))
}

/// R1583000: the play rates read off every patch's live totals. R5364000: the totals' generation is read
/// first, and the answer is kept in the database with it; a failed keep is logged and fails no read.
async fn play_rates_fill(app: Arc<App>) -> Result<Arc<PlayRatesResponse>, ApiError> {
    let source = app.card_stats.totals_source(&app);
    let generation = generation_in(&source)
        .await
        .inspect_err(|error| {
            tracing::warn!(event = "stats.answers.write_failed", message = %error.message);
        })
        .ok();
    let totals = source
        .load(&StatsTotalsQuery {
            source: SourceFilter::Live,
            mode: None,
            patch: None,
            drills: false,
            // R4965000: every patch's live totals summed alike.
            cards: CardRows::Merged,
        })
        .await?;
    let rates = Arc::new(play_rates_of(&totals, &app.catalog.defs));
    if let Some(generation) = generation {
        let row = to_json(rates.as_ref()).map(|body| StatsAnswerRow {
            key: StatsAnswer::PlayRates.key().to_string(),
            generation,
            catalog_version: app.catalog.version.clone(),
            build: app.catalog.commit.clone(),
            built_at: now_ms(),
            body: body.to_string().into_bytes(),
        });
        let written = match row {
            Ok(row) => write_answers(&app.db, &[row]).await,
            Err(error) => Err(error),
        };
        if let Err(error) = written {
            tracing::warn!(event = "stats.answers.write_failed", message = %error.message);
        }
    }
    Ok(rates)
}

pub async fn get_player(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let row = tx.player_stats_get(&profile.id).await?;
    tx.commit().await?;
    let body = match row {
        Some(row) => {
            json!({ "stats": to_json(&row.stats)?, "isPrivate": row.is_private, "updatedAt": row.updated_at })
        }
        None => json!({ "stats": {}, "isPrivate": false, "updatedAt": null }),
    };
    ok_of(&body)
}

const ACCOUNT_STATS_TOTALS: [&str; 4] = ["games", "wins", "losses", "draws"];
const ACCOUNT_STATS_CARD_COUNTERS: [&str; 4] = ["played", "playedAgainst", "destroyed", "defeated"];

fn account_copy(stats: &Map<String, Value>, defs: &CardDefs) -> IndexMap<String, Value> {
    let mut copy = IndexMap::new();
    for key in ACCOUNT_STATS_TOTALS {
        if let Some(count) = stats.get(key).and_then(whole_number) {
            copy.insert(key.to_string(), Value::from(count));
        }
    }
    if let Some(Value::Object(entries)) = stats.get("cards") {
        let mut cards = Map::new();
        for (id, counters) in entries {
            if !defs.contains_key(id) {
                continue;
            }
            let mut kept = Map::new();
            for key in ACCOUNT_STATS_CARD_COUNTERS {
                if let Some(count) = counters
                    .get(key)
                    .and_then(whole_number)
                    .filter(|count| *count > 0)
                {
                    kept.insert(key.to_string(), Value::from(count));
                }
            }
            if !kept.is_empty() {
                cards.insert(id.clone(), Value::Object(kept));
            }
        }
        copy.insert("cards".to_string(), Value::Object(cards));
    }
    copy
}

pub async fn put_player(app: &Arc<App>, req: Req) -> ApiResult {
    let profile = caller_profile(&req)?;
    if parsed_body_bytes(&req.body) > PLAYER_STATS_BYTES_MAX {
        return Err(bad_request(format!(
            "player stats exceeds maximum payload size of {PLAYER_STATS_BYTES_MAX} bytes"
        )));
    }

    let mut tx = app.db.begin(Some(&profile.id)).await?;
    let existing = tx.player_stats_get(&profile.id).await?;
    let is_private = match req.body.get("isPrivate") {
        Some(Value::Bool(value)) => *value,
        _ => existing.as_ref().map(|row| row.is_private).unwrap_or(false),
    };

    let stats: IndexMap<String, Value> = match req.body.get("stats") {
        Some(Value::Object(map)) => account_copy(map, &app.catalog.defs),
        _ => existing.as_ref().map(|row| row.stats.clone()).unwrap_or_default(),
    };

    let now = now_ms();
    tx.player_stats_put(&profile.id, &stats, is_private, now).await?;
    tx.commit().await?;
    let stats_json: Map<String, Value> = stats.into_iter().collect();
    ok_of(&json!({ "stats": Value::Object(stats_json), "isPrivate": is_private, "updatedAt": now }))
}

/// R6388000: a page edge on the wire: `<games>_<updatedAt>_<profileId>`.
pub(super) fn players_cursor_text(cursor: &PlayerStatsCursor) -> String {
    join_parts(&[&cursor.games, &cursor.updated_at, &cursor.profile_id])
}

/// R6388000: a page edge exactly as written, or `None`; the id is validated here, as replays' is
/// (R768), so both stores answer one page with the same status.
pub(super) fn parse_players_cursor(text: &str, now: i64) -> Option<PlayerStatsCursor> {
    let [games, updated_at, profile_id] = split_parts(text)?;
    let cursor = PlayerStatsCursor {
        games: count_part(games)?,
        updated_at: time_part(updated_at, now, PLAYER_STATS_CURSOR_FUTURE_MAX_MS)?,
        profile_id: uuid_part(profile_id)?,
    };
    (players_cursor_text(&cursor) == text).then_some(cursor)
}

/// R7617000, R6745000, R8067000: the `page` of a players list that has no `before`. Absent reads
/// as 1; a present one must be all ASCII digits (no sign, point or space) in `1..=PLAYER_STATS_PAGE_BOUND`.
/// Digits that overflow `u64` are past the bound, not malformed. Past the bound the 400 names the bound
/// and points at the `before` cursor, which is how the list is walked further. R6745000's ceiling stays
/// below as the backstop its message names. The `Err` is the 400's message.
fn parse_players_page(text: Option<&str>) -> Result<u64, String> {
    let Some(text) = text else {
        return Ok(1);
    };
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(players_page_malformed());
    }
    let page = text.parse::<u64>().unwrap_or(u64::MAX);
    if page == 0 {
        return Err(players_page_malformed());
    }
    if page > PLAYER_STATS_PAGE_BOUND {
        return Err(players_page_past_bound());
    }
    if page > PLAYER_STATS_PAGE_MAX {
        return Err(format!("\"page\" must be at most {PLAYER_STATS_PAGE_MAX}"));
    }
    Ok(page)
}

fn players_page_malformed() -> String {
    format!("\"page\" must be a whole number from 1 to {PLAYER_STATS_PAGE_BOUND}")
}

fn players_page_past_bound() -> String {
    format!(
        "\"page\" must be at most {PLAYER_STATS_PAGE_BOUND}; walk further with `before` (the `nextBefore` a full page answers)"
    )
}

pub async fn get_players(app: &Arc<App>, req: Req) -> ApiResult {
    let search = query_trimmed(&req, "search");
    // A keyed term longer than any searchable stored string can never match (the store matches
    // `username_key(term)` by substring against `username_key || '#tag'`), so it is refused before
    // the store is read, mirroring the bad-`before` refusal below. The length is keyed, not raw: a
    // fold can widen a term (`ß` to `ss`) and NFKC can narrow one, so only the keyed length is
    // comparable to what the store holds.
    if search
        .as_deref()
        .is_some_and(|term| username_key(term).chars().count() > PLAYER_SEARCH_MAX_CHARS)
    {
        return Err(bad_request(format!(
            "\"search\" must be at most {PLAYER_SEARCH_MAX_CHARS} characters"
        )));
    }
    // R1436, R6080000: a keyed term under the username floor is refused too, before the cursor is
    // read, so a short `search` with a valid `before` is still a 400 (the floor is judged before
    // `before` wins over `page`).
    if search
        .as_deref()
        .is_some_and(|term| username_key(term).chars().count() < PLAYER_STATS_SEARCH_MIN_CHARS)
    {
        return Err(bad_request(format!(
            "\"search\" must be at least {PLAYER_STATS_SEARCH_MIN_CHARS} characters"
        )));
    }
    // R6388000: a present `before` wins over `page`.
    let before = match query_trimmed(&req, "before") {
        None => None,
        Some(text) => Some(parse_players_cursor(&text, now_ms()).ok_or_else(bad_before)?),
    };
    // R7617000, R8067000: a present `page` that is not a usable number, or one past the bound, is
    // refused, as a bad `before` is; only a present `before` skips the judgment (it wins over `page`).
    let page = if before.is_none() {
        parse_players_page(req.query.get("page").map(String::as_str)).map_err(bad_request)?
    } else {
        1
    };
    let limit = PLAYER_STATS_PAGE_LIMIT as u64;
    let offset = (page - 1).saturating_mul(limit);

    let mut tx = app.db.begin(None).await?;
    let players = tx
        .player_stats_list_public(&PlayerStatsListOptions {
            search,
            limit: limit as i64,
            offset: i64::try_from(offset).unwrap_or(i64::MAX),
            before,
        })
        .await?;
    tx.commit().await?;
    // R6388000: a full page's edge is its last row's key; a short page ends the list.
    let next_before = if players.len() as u64 == limit {
        players.last().map(|last| {
            players_cursor_text(&PlayerStatsCursor {
                games: last.games,
                updated_at: last.updated_at,
                profile_id: last.profile_id.clone(),
            })
        })
    } else {
        None
    };
    Ok(cached_ok(
        json!({ "players": to_json(&players)?, "page": page, "limit": limit, "nextBefore": next_before }),
        PLAYER_STATS_CACHE_TTL_SECONDS,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    const STUCK: Duration = Duration::from_secs(10);

    const TIMER: Duration = Duration::from_millis(10);

    const CURSOR_ID: &str = "67e55044-10b1-426f-9247-bb680e5fe0c8";

    /// R6388000: a cursor reads back only the text it was written as.
    #[test]
    fn r6388000_a_players_cursor_round_trips_and_only_its_own_text_reads() {
        let cursor = PlayerStatsCursor {
            games: 12,
            updated_at: 1_700_000_000_000,
            profile_id: CURSOR_ID.to_string(),
        };
        let text = players_cursor_text(&cursor);
        assert_eq!(text, format!("12_1700000000000_{CURSOR_ID}"));
        assert_eq!(parse_players_cursor(&text, 1_700_000_000_000), Some(cursor));
        let upper = CURSOR_ID.to_uppercase();
        for bad in [
            String::new(),
            "12".to_string(),
            format!("12_{CURSOR_ID}"),
            format!("-1_5_{CURSOR_ID}"),
            format!("12_-5_{CURSOR_ID}"),
            format!("012_5_{CURSOR_ID}"),
            format!("+12_5_{CURSOR_ID}"),
            format!("12_5_{upper}"),
            "12_5_not-a-uuid".to_string(),
            format!("12_5_{CURSOR_ID}_x"),
            format!("12_{}_{CURSOR_ID}", i64::MAX),
        ] {
            assert_eq!(parse_players_cursor(&bad, 1_700_000_000_000), None, "{bad:?}");
        }
    }

    /// R7617000: a present `page` that is not a usable number is refused; an absent one reads as 1.
    /// R8067000 (amends R7617000): the usable range ends at the bound, so the malformed message and
    /// the refusal name `PLAYER_STATS_PAGE_BOUND`.
    #[test]
    fn r7617000_page_parse_refuses_a_present_page_that_is_not_a_usable_number() {
        assert_eq!(parse_players_page(None), Ok(1));
        assert_eq!(parse_players_page(Some("1")), Ok(1));
        assert_eq!(parse_players_page(Some("007")), Ok(7));
        assert_eq!(
            parse_players_page(Some(&PLAYER_STATS_PAGE_BOUND.to_string())),
            Ok(PLAYER_STATS_PAGE_BOUND)
        );
        for bad in [
            "abc", "", "0", "00", "1.5", "-1", "+1", " 1", "1 ", "1e3", "\u{661}",
        ] {
            let message = parse_players_page(Some(bad)).expect_err(bad);
            assert_eq!(message, players_page_malformed(), "{bad:?}");
            assert!(message.contains("\"page\""), "{bad:?}");
        }
        for over in [
            (PLAYER_STATS_PAGE_BOUND + 1).to_string(),
            PLAYER_STATS_PAGE_MAX.to_string(),
            (PLAYER_STATS_PAGE_MAX + 1).to_string(),
            "99999999999999999999999".to_string(),
        ] {
            assert_eq!(
                parse_players_page(Some(&over)),
                Err(players_page_past_bound()),
                "{over:?}"
            );
        }
    }

    /// R8067000: a page past the bound is refused with a 400 naming the bound and the `before` cursor;
    /// the bound sits below the offset ceiling, so the worst accepted offset fits an `i32`.
    #[test]
    fn r8067000_page_parse_refuses_a_page_past_the_bound_before_any_store_read() {
        assert_eq!(
            parse_players_page(Some(&PLAYER_STATS_PAGE_BOUND.to_string())),
            Ok(PLAYER_STATS_PAGE_BOUND)
        );
        let message = parse_players_page(Some(&(PLAYER_STATS_PAGE_BOUND + 1).to_string()))
            .expect_err("one past the bound is refused");
        assert_eq!(message, players_page_past_bound());
        assert!(message.contains("\"page\""), "{message:?}");
        assert!(
            message.contains(&PLAYER_STATS_PAGE_BOUND.to_string()),
            "{message:?}"
        );
        assert!(message.contains("before"), "{message:?}");
        let limit = PLAYER_STATS_PAGE_LIMIT as u64;
        assert!((PLAYER_STATS_PAGE_BOUND - 1).saturating_mul(limit) <= i32::MAX as u64);
    }

    #[test]
    fn r6745000_the_highest_page_fits_the_int_offset_and_one_past_it_does_not() {
        let limit = PLAYER_STATS_PAGE_LIMIT as u64;
        assert!((PLAYER_STATS_PAGE_MAX - 1).saturating_mul(limit) <= i32::MAX as u64);
        assert!(PLAYER_STATS_PAGE_MAX.saturating_mul(limit) > i32::MAX as u64);
    }

    /// R6388000: a cursor's time leads the clock by a day at most.
    #[test]
    fn r6388000_a_players_cursor_time_may_lead_the_clock_by_a_day_at_most() {
        let now = 1_700_000_000_000;
        let at = |updated_at: i64| format!("1_{updated_at}_{CURSOR_ID}");
        assert!(parse_players_cursor(&at(now + PLAYER_STATS_CURSOR_FUTURE_MAX_MS), now).is_some());
        assert!(parse_players_cursor(&at(now + PLAYER_STATS_CURSOR_FUTURE_MAX_MS + 1), now).is_none());
    }

    /// R5225000: on a multi-thread runtime of one worker, the work and the timer it waits on are both that
    /// worker's tasks: `block_in_place` hands the timer to another thread, so it fires; work run in place
    /// would hold the worker and the timer would never fire.
    #[tokio::test(flavor = "multi_thread", worker_threads = 1)]
    async fn r5225000_heavy_work_leaves_the_runtime_free() {
        let (tell, heard) = mpsc::channel::<()>();
        let work = tokio::spawn(async move { blocking(move || heard.recv_timeout(STUCK).is_ok()) });
        let timer = tokio::spawn(async move {
            tokio::time::sleep(TIMER).await;
            tell.send(()).ok();
        });
        assert!(
            work.await.expect("the work ran"),
            "the work waited out its time: the runtime never ran the timer"
        );
        timer.await.expect("the timer ran");
    }

    /// R5225000: on a one-thread runtime (a test's paused clock among them) the work runs in place, so a test
    /// that yields a few turns finds it done. The blocking pool's real threads raced those turns: a series
    /// game the sweeper started wrote its match row too late for
    /// `r333_the_sweeper_runs_every_series_sweep_interval_seconds_on_its_own_and_a_failed_sweep_does_not_stop_it`.
    #[tokio::test(flavor = "current_thread")]
    async fn r5225000_a_one_thread_runtime_runs_the_work_in_place() {
        let asked = std::thread::current().id();
        assert_eq!(blocking(|| std::thread::current().id()), asked);
    }

    /// R5271001: the load cuts the first-read window inside the load, so a read that gave up before the
    /// snapshot landed leaves no cut to wait on. It is the one a cut of the same totals gives.
    #[tokio::test(flavor = "current_thread")]
    async fn r5271001_the_snapshots_load_cuts_the_shared_window() {
        let history = patch_history();
        let version = history.last().expect("a shipped patch").version.clone();
        let source = SnapshotSource {
            db: Db::fake(),
            totals: TotalsSource::db(Db::fake()),
            version: version.clone(),
            load: Arc::default(),
            folds: false,
            answers: Arc::new(AnswerSource {
                defs: CardDefs::default(),
                build: None,
            }),
            renews: RenewSlot::default(),
        };
        let snapshot = source.load().await.expect("the snapshot loaded");
        let (key, window) = snapshot.shared.as_ref().expect("the load cut no shared window");
        assert_eq!(*key, shared_key(&version));
        let cut = window_over(
            &snapshot.totals,
            &history,
            &version,
            key.source,
            key.pilot,
            key.mode,
        );
        assert_eq!(
            win_rates_from_report(&window.report),
            win_rates_from_report(&cut.report)
        );
        assert_eq!(window.live_games, cut.live_games);
        assert_eq!(window.patches.len(), cut.patches.len());
    }

    fn request_with(query: &[(&str, &str)]) -> Req {
        Req {
            caller: None,
            params: IndexMap::new(),
            query: query
                .iter()
                .map(|(name, value)| ((*name).to_string(), (*value).to_string()))
                .collect(),
            body: Value::Null,
            raw: String::new(),
            address: String::new(),
            network: Default::default(),
            headers: axum::http::HeaderMap::new(),
        }
    }

    /// R5364000: only the query `/stats`' first read asks is the one kept in the database: missing, `all` or
    /// unrecognized values read as it does; every other query is read as before.
    #[test]
    fn r5364000_only_the_first_reads_query_is_the_stored_one() {
        let history = patch_history();
        let versions: Vec<String> = history.iter().map(|step| step.version.clone()).collect();
        let current = versions.last().expect("a shipped patch").clone();
        let older = versions.first().expect("a shipped patch").clone();
        assert_ne!(current, older, "PREMISE: two shipped patches");
        let cards = |query: &[(&str, &str)]| CardsQuery::of(&request_with(query), &current, &versions);
        let stored = CardsQuery::stored(&current, &versions);
        assert!(
            stored.previous_patch.is_some(),
            "PREMISE: the build's patch has one before it"
        );
        for same in [
            &[][..],
            &[("mode", "all")][..],
            &[("mode", "all"), ("face", "all")][..],
            &[("mode", "ALL "), ("patch", current.as_str()), ("cost", "")][..],
        ] {
            assert_eq!(cards(same), stored, "{same:?}");
        }
        for other in [
            &[("mode", "bo1")][..],
            &[("face", "normal")][..],
            &[("pilot", "ai")][..],
            &[("source", "dev")][..],
            &[("set", "core")][..],
            &[("rarity", "rare")][..],
            &[("cost", "3")][..],
            &[("card", "core-001")][..],
            &[("patch", older.as_str())][..],
        ] {
            assert_ne!(cards(other), stored, "{other:?}");
        }

        let games = |query: &[(&str, &str)]| GamesQuery::of(&request_with(query), &current);
        let stored = GamesQuery::stored(&current);
        for same in [&[][..], &[("mode", "all")][..], &[("face", "normal")][..]] {
            assert_eq!(games(same), stored, "{same:?}");
        }
        for other in [
            &[("mode", "bo3")][..],
            &[("source", "live")][..],
            &[("patch", older.as_str())][..],
        ] {
            assert_ne!(games(other), stored, "{other:?}");
        }
    }

    const LOADED: i64 = (CARD_STATS_CACHE_TTL_SECONDS + 100) * MS_PER_SECOND;

    const HELD: u32 = 1;
    const FRESH: u32 = 2;

    const SETTLE_TURNS: usize = 100;

    fn ttl_ms() -> i64 {
        CARD_STATS_CACHE_TTL_SECONDS * MS_PER_SECOND
    }

    fn snapshot_at(loaded_at: i64) -> Arc<Snapshot> {
        Arc::new(Snapshot::new(StatsTotals::default(), "x", loaded_at))
    }

    #[test]
    fn r8053000_the_windows_past_their_weight_let_go_the_one_kept_longest_ago() {
        let reports = KeptReports::default();
        let key = |patch: &str| ReportKey {
            patch: patch.to_string(),
            source: SourceParam::Live,
            pilot: PublicStatsPilot::Merged,
            mode: PublicStatsMode::All,
        };
        let keep = |patch: &str, cut: bool| {
            let keep = reports.window_cell(key(patch), LOADED);
            if cut {
                let mut window = window_over(
                    &StatsTotals::default(),
                    &patch_history(),
                    patch,
                    SourceParam::Live,
                    PublicStatsPilot::Merged,
                    PublicStatsMode::All,
                );
                window.weight = CARD_STATS_KEPT_WINDOWS_BYTES / 2;
                assert!(keep.cell.set(Arc::new(window)).is_ok());
            }
        };
        for (patch, cut) in [
            ("shared", true),
            ("a", true),
            ("being cut", false),
            ("c", true),
            ("e", true),
            ("read", true),
        ] {
            keep(patch, cut);
        }
        let kept = || {
            lock(&reports.windows)
                .keys()
                .map(|key| key.patch.clone())
                .collect::<Vec<_>>()
        };

        reports.bound_windows(&[&key("read"), &key("shared")]);
        assert_eq!(kept(), ["shared", "being cut", "c", "e", "read"]);
        reports.bound_windows(&[&key("read"), &key("shared")]);
        assert_eq!(
            kept(),
            ["shared", "being cut", "c", "e", "read"],
            "two windows at the weight are kept"
        );
        reports.bound_windows(&[&key("e")]);
        assert_eq!(
            kept(),
            ["being cut", "c", "e", "read"],
            "the window spared before is let go now"
        );
    }

    /// R7809000.
    #[test]
    fn r7809000_a_snapshot_renews_only_at_the_generation_its_load_read() {
        let mut held = Snapshot::new(StatsTotals::default(), "x", 0);
        assert!(
            held.renewed(Some(7), LOADED).is_none(),
            "a snapshot with no generation renewed"
        );
        held.generation = Some(7);
        assert!(
            held.renewed(None, LOADED).is_none(),
            "an unread generation renewed"
        );
        assert!(held.renewed(Some(8), LOADED).is_none(), "a fold since renewed");
        let renewed = held
            .renewed(Some(7), LOADED)
            .expect("no fold since, so it renews");
        assert_eq!(renewed.loaded_at, LOADED);
        assert_eq!(renewed.generation, Some(7));
        assert_eq!(renewed.at, held.at);
        assert!(
            Arc::ptr_eq(&renewed.totals, &held.totals),
            "the renewal copied the totals"
        );
    }

    /// R7809000: only the kept cell past its time hands its load the held snapshot, once.
    #[test]
    fn r7809000_only_the_kept_cell_past_its_time_hands_its_load_the_held_snapshot() {
        let reports = KeptReports::default();
        let first = reports.totals_cell(0, Reach::Kept);
        let held = snapshot_at(0);
        assert!(first.cell.set(Arc::clone(&held)).is_ok());
        assert!(
            lock(&reports.renew_slot(&first)).is_none(),
            "the first load had one to renew"
        );

        let next = reports.totals_cell(ttl_ms(), Reach::Kept);
        let slot = reports.renew_slot(&next);
        let renews = lock(&slot).take().expect("the next load had nothing to renew");
        assert!(Arc::ptr_eq(&renews, &held));
        assert!(
            lock(&reports.renew_slot(&next)).is_none(),
            "a second load took the snapshot again"
        );

        let folded = reports.totals_cell(ttl_ms() + 1, Reach::Folded);
        assert!(
            !Arc::ptr_eq(&folded.cell, &next.cell),
            "PREMISE: the folding cell is the one beside"
        );
        assert!(
            lock(&reports.renew_slot(&folded)).is_none(),
            "the folding cell renews the kept snapshot"
        );

        assert!(next.cell.set(snapshot_at(ttl_ms())).is_ok());
        assert!(folded.cell.set(snapshot_at(ttl_ms())).is_ok());
        let again = reports.totals_cell(2 * ttl_ms(), Reach::Folded);
        assert!(
            lock(&reports.renew_slot(&again)).is_none(),
            "a folding load renews a snapshot that does not fold"
        );

        assert!(again.cell.set(snapshot_at(2 * ttl_ms())).is_ok());
        reports.let_go();
        let after = reports.totals_cell(4 * ttl_ms(), Reach::Kept);
        assert!(
            lock(&reports.renew_slot(&after)).is_none(),
            "a load after Fetch live renews"
        );
    }

    async fn settle<T>(keep: &Keep<T>) {
        for _ in 0..SETTLE_TURNS {
            tokio::task::yield_now().await;
            if !keep.refreshing.load(atomic::Ordering::SeqCst) {
                return;
            }
        }
        panic!("the refresh never finished");
    }

    /// R5245000: a snapshot still loading is joined however long it takes, never replaced by a second load
    /// once the TTL has passed since it was asked for.
    #[test]
    fn r5245000_a_snapshot_still_loading_is_joined_past_its_ttl() {
        let reports = KeptReports::default();
        let first = reports.totals_cell(0, Reach::Kept);
        let again = reports.totals_cell(ttl_ms() + 1, Reach::Kept);
        assert!(
            Arc::ptr_eq(&first.cell, &again.cell),
            "a second load began beside the first"
        );
    }

    /// R5245000: a snapshot is kept the TTL from when its load finished; past it the next cell is made empty
    /// and the snapshot let go, so the server never holds two.
    #[test]
    fn r5245000_a_snapshot_is_kept_from_when_its_load_finished_and_let_go_as_the_next_loads() {
        let reports = KeptReports::default();
        let first = reports.totals_cell(0, Reach::Kept);
        let held = snapshot_at(LOADED);
        assert!(first.cell.set(Arc::clone(&held)).is_ok());
        drop(first);

        let kept = reports.totals_cell(LOADED + ttl_ms() - 1, Reach::Kept);
        assert!(
            kept.cell
                .get()
                .is_some_and(|snapshot| Arc::ptr_eq(snapshot, &held))
        );
        drop(kept);

        let next = reports.totals_cell(LOADED + ttl_ms(), Reach::Kept);
        assert!(next.cell.get().is_none(), "no next snapshot was asked for");
        assert!(next.last.is_none());
        // R7809000: and its renew slot.
        assert_eq!(
            Arc::strong_count(&held),
            2,
            "the snapshot past its time is held by more than its renew slot"
        );
        drop(lock(&reports.renew_slot(&next)).take());
        assert_eq!(
            Arc::strong_count(&held),
            1,
            "the snapshot past its time is still held beside its next"
        );
    }

    /// R5274000: the snapshot is kept six hours from when its load finished, so a read every few minutes
    /// loads nothing; the first read at six hours starts the next load. At five minutes, each read past the
    /// fifth reloaded `card_totals`.
    #[test]
    fn r5274000_a_snapshot_is_kept_six_hours_and_the_reads_within_it_load_nothing() {
        const HOUR_MS: i64 = 3600 * MS_PER_SECOND;
        let reports = KeptReports::default();
        let first = reports.totals_cell(0, Reach::Kept);
        let held = snapshot_at(LOADED);
        assert!(first.cell.set(Arc::clone(&held)).is_ok());
        drop(first);

        for minutes in (5..360).step_by(5) {
            let kept = reports.totals_cell(LOADED + minutes * HOUR_MS / 60, Reach::Kept);
            assert!(
                kept.cell
                    .get()
                    .is_some_and(|snapshot| Arc::ptr_eq(snapshot, &held)),
                "a read {minutes} minutes after the load started another"
            );
        }
        let next = reports.totals_cell(LOADED + 6 * HOUR_MS, Reach::Kept);
        assert!(next.cell.get().is_none(), "the snapshot was kept past six hours");
    }

    /// R5274000: Fetch live lets go of the snapshot and every figure cut from it, so the next read waits for
    /// a load; a load under way is kept, to be joined.
    #[test]
    fn r5274000_fetch_live_lets_go_of_the_snapshot_and_its_figures_but_joins_a_load_under_way() {
        let reports = KeptReports::default();
        let loading = reports.totals_cell(0, Reach::Kept);
        reports.let_go();
        let joined = reports.totals_cell(1, Reach::Kept);
        assert!(
            Arc::ptr_eq(&loading.cell, &joined.cell),
            "a second load began beside the one under way"
        );

        let held = snapshot_at(LOADED);
        assert!(joined.cell.set(Arc::clone(&held)).is_ok());
        drop((loading, joined));
        let key = ReportKey {
            patch: "x".to_string(),
            source: SourceParam::Default,
            pilot: PublicStatsPilot::Merged,
            mode: PublicStatsMode::All,
        };
        let window = reports.window_cell(key.clone(), LOADED);
        let cut = window_over(
            &held.totals,
            &patch_history(),
            &key.patch,
            key.source,
            key.pilot,
            key.mode,
        );
        assert!(window.cell.set(Arc::new(cut)).is_ok());
        assert!(reports.held_window(&key, LOADED).is_some());

        reports.let_go();
        assert!(
            reports.held_window(&key, LOADED).is_none(),
            "a figure cut from the snapshot is still held"
        );
        let next = reports.totals_cell(LOADED + 1, Reach::Kept);
        assert!(next.cell.get().is_none(), "the snapshot was still held");
        assert_eq!(Arc::strong_count(&held), 1, "the snapshot let go is still held");

        assert!(next.cell.set(snapshot_at(LOADED + 1)).is_ok());
        let folding = reports.totals_cell(LOADED + 2, Reach::Folded);
        assert!(folding.cell.get().is_none());
        reports.let_go();
        let kept = reports.totals_cell(LOADED + 3, Reach::Kept);
        assert!(kept.cell.get().is_none(), "the kept snapshot was still held");
        let joined = reports.totals_cell(LOADED + 3, Reach::Folded);
        assert!(
            Arc::ptr_eq(&folding.cell, &joined.cell),
            "a second load began beside the folding one under way"
        );
    }

    /// R5245000: a folding load under way when the kept snapshot is made again is kept, to be joined.
    #[test]
    fn r5245000_a_folding_load_under_way_is_kept_when_the_snapshot_is_made_again() {
        let reports = KeptReports::default();
        let first = reports.totals_cell(0, Reach::Kept);
        assert!(first.cell.set(snapshot_at(LOADED)).is_ok());
        let folding = reports.totals_cell(LOADED + 1, Reach::Folded);
        assert!(folding.cell.get().is_none());

        let next = reports.totals_cell(LOADED + ttl_ms(), Reach::Kept);
        assert!(
            next.cell.get().is_none(),
            "the snapshot past its time is still held"
        );
        let joined = reports.totals_cell(LOADED + ttl_ms() + 1, Reach::Folded);
        assert!(
            Arc::ptr_eq(&folding.cell, &joined.cell),
            "the folding load under way was dropped"
        );
        assert!(
            !Arc::ptr_eq(&next.cell, &joined.cell),
            "the kept snapshot's next took the folding cell"
        );
    }

    /// R8340000: each reach keeps its own snapshot on its own time.
    #[test]
    fn r8340000_the_folding_snapshot_never_serves_the_cards_and_keeps_its_own_time() {
        let reports = KeptReports::default();
        let folding = reports.totals_cell(0, Reach::Folded);
        let kept = reports.totals_cell(1, Reach::Kept);
        assert!(
            !Arc::ptr_eq(&folding.cell, &kept.cell),
            "the cards took the folding cell"
        );
        let folded = snapshot_at(LOADED);
        assert!(folding.cell.set(Arc::clone(&folded)).is_ok());
        drop(folding);
        assert!(reports.snapshot_held(Reach::Folded));
        assert!(
            !reports.snapshot_held(Reach::Kept),
            "the folding snapshot was held for the cards"
        );
        let held = snapshot_at(LOADED + 1);
        assert!(kept.cell.set(Arc::clone(&held)).is_ok());
        drop(kept);

        let again = reports.totals_cell(LOADED + ttl_ms(), Reach::Folded);
        assert!(
            again.cell.get().is_none(),
            "the folding snapshot was kept past its time"
        );
        assert_eq!(
            Arc::strong_count(&folded),
            1,
            "the folding snapshot past its time is still held"
        );
        let still = reports.totals_cell(LOADED + ttl_ms(), Reach::Kept);
        assert!(
            still
                .cell
                .get()
                .is_some_and(|snapshot| Arc::ptr_eq(snapshot, &held)),
            "making the folding cell again let go of the kept snapshot"
        );

        assert!(again.cell.set(snapshot_at(LOADED + ttl_ms())).is_ok());
        let next = reports.totals_cell(LOADED + 1 + ttl_ms(), Reach::Kept);
        assert!(next.cell.get().is_none());
        let folding_next = reports.totals_cell(LOADED + 2 * ttl_ms(), Reach::Folded);
        assert!(folding_next.cell.get().is_none());
        let renews = lock(&reports.renew_slot(&next)).take();
        assert!(
            renews.is_some_and(|renews| Arc::ptr_eq(&renews, &held)),
            "making the folding cell again took the kept snapshot's renewal"
        );
    }

    /// R5245000: a kept figure still being cut is joined past its TTL; one cut and past it is replaced by a
    /// cell that serves it while its next is cut; one past `CARD_STATS_KEPT_IDLE_SECONDS` with no read is let go.
    #[test]
    fn r5245000_a_kept_figure_past_its_ttl_serves_itself_while_its_next_is_cut() {
        let entries: Kept<(), u32> = Mutex::default();
        let first = kept_cell(&entries, (), 0, CARD_STATS_CACHE_TTL_SECONDS);
        let joined = kept_cell(&entries, (), ttl_ms(), CARD_STATS_CACHE_TTL_SECONDS);
        assert!(Arc::ptr_eq(&first.cell, &joined.cell));

        assert!(first.cell.set(HELD).is_ok());
        let next = kept_cell(&entries, (), ttl_ms(), CARD_STATS_CACHE_TTL_SECONDS);
        assert!(!Arc::ptr_eq(&first.cell, &next.cell));
        assert_eq!(next.last, Some(HELD));

        let held_on = kept_cell(&entries, (), 2 * ttl_ms(), CARD_STATS_CACHE_TTL_SECONDS);
        assert_eq!(held_on.last, Some(HELD), "a figure just past its time was let go");
        let idle = ttl_ms() + (CARD_STATS_CACHE_TTL_SECONDS + CARD_STATS_KEPT_IDLE_SECONDS) * MS_PER_SECOND;
        let gone = kept_cell(&entries, (), idle, CARD_STATS_CACHE_TTL_SECONDS);
        assert_eq!(gone.last, None);
    }

    /// R5245000: a figure held is found until past its time by `CARD_STATS_KEPT_IDLE_SECONDS` with no read,
    /// then let go, so the next read waits for its figures.
    #[test]
    fn r5245000_a_held_figure_is_let_go_once_it_is_idle_past_its_time() {
        let entries: Kept<(), u32> = Mutex::default();
        let keep = kept_cell(&entries, (), LOADED, CARD_STATS_CACHE_TTL_SECONDS);
        assert!(keep.cell.set(HELD).is_ok());
        let idle = LOADED + (CARD_STATS_CACHE_TTL_SECONDS + CARD_STATS_KEPT_IDLE_SECONDS) * MS_PER_SECOND;
        assert_eq!(
            held(&entries, &(), LOADED + ttl_ms(), CARD_STATS_CACHE_TTL_SECONDS),
            Some(HELD)
        );
        assert_eq!(
            held(&entries, &(), idle - 1, CARD_STATS_CACHE_TTL_SECONDS),
            Some(HELD),
            "a figure inside its idle hour was let go"
        );
        assert_eq!(
            held(&entries, &(), idle, CARD_STATS_CACHE_TTL_SECONDS),
            None,
            "a figure idle past its time was still held"
        );
    }

    /// R5245000: a figure never cut from the snapshot let go waits for the next load, as the first read after
    /// a boot does, and joins the load a held figure's read started.
    #[tokio::test(flavor = "current_thread")]
    async fn r5245000_a_figure_never_cut_joins_the_refresh_under_way() {
        let keep: Keep<u32> = Keep::new(None);
        let gate = Arc::new(tokio::sync::Notify::new());
        let opened = Arc::clone(&gate);
        refresh(keep.clone(), async move {
            opened.notified().await;
            Ok::<_, ApiError>(FRESH)
        });
        tokio::task::yield_now().await;

        let second_ran = Arc::new(AtomicBool::new(false));
        let ran = Arc::clone(&second_ran);
        let read = tokio::spawn(kept_value(keep.clone(), async move {
            ran.store(true, atomic::Ordering::SeqCst);
            Ok::<_, ApiError>(HELD)
        }));
        tokio::task::yield_now().await;
        assert!(!read.is_finished(), "a figure never cut answered before the load");

        gate.notify_one();
        assert_eq!(read.await.expect("the read ran").ok(), Some(FRESH));
        assert!(
            !second_ran.load(atomic::Ordering::SeqCst),
            "a second load began beside the one under way"
        );
        settle(&keep).await;
    }

    /// R5245000: a held value answers at once while one refresh fills its cell. A failed refresh leaves the
    /// held value and the next read starts another; a read while one runs starts none.
    #[tokio::test(flavor = "current_thread")]
    async fn r5245000_a_held_value_answers_at_once_and_one_refresh_fills_it() {
        let keep = Keep::new(Some(HELD));
        let failed = kept_value(keep.clone(), async {
            Err::<u32, _>(ApiError::internal("the store is down"))
        })
        .await;
        assert_eq!(failed.ok(), Some(HELD));
        settle(&keep).await;
        assert!(keep.cell.get().is_none(), "a failed refresh filled the cell");

        let gate = Arc::new(tokio::sync::Notify::new());
        let opened = Arc::clone(&gate);
        let first = kept_value(keep.clone(), async move {
            opened.notified().await;
            Ok::<_, ApiError>(FRESH)
        })
        .await;
        assert_eq!(first.ok(), Some(HELD));
        tokio::task::yield_now().await;
        assert!(keep.refreshing.load(atomic::Ordering::SeqCst));

        let second_ran = Arc::new(AtomicBool::new(false));
        let ran = Arc::clone(&second_ran);
        let second = kept_value(keep.clone(), async move {
            ran.store(true, atomic::Ordering::SeqCst);
            Ok::<_, ApiError>(FRESH)
        })
        .await;
        assert_eq!(second.ok(), Some(HELD));

        gate.notify_one();
        settle(&keep).await;
        assert_eq!(keep.cell.get(), Some(&FRESH));
        assert!(
            !second_ran.load(atomic::Ordering::SeqCst),
            "a second refresh began beside the first"
        );
        let read = kept_value(keep.clone(), async { Ok::<_, ApiError>(HELD) }).await;
        assert_eq!(read.ok(), Some(FRESH));
    }

    /// SPEC §11 R5368000: where the run the snapshot keeps as filed begins, with one live game at each
    /// version `played` holds.
    fn kept_from_over(history: &[PatchStep], plays: &[PlayVersion], played: &IndexSet<String>) -> usize {
        let mut records = StatsTotals::default();
        for version in played {
            records.records.insert(
                jackioh_engine::wire::RecordsKey {
                    patch: version.clone(),
                    source: GameSource::Live,
                    mode: GameMode::Bo1,
                    pilots: (Pilot::Human, Pilot::Human),
                },
                1,
            );
        }
        let current = history.last().map_or("", |step| step.version.as_str());
        snapshot_filing(history, &records, plays, current).kept_from
    }

    /// SPEC §11 R5368000: a version before the run the snapshot keeps as filed never comes back into it, so
    /// nothing is rolled up twice. Over the shipped history, a version at a time: each ships with no games,
    /// then has its games, and where the run begins never moves back. Once with games at every version as it
    /// ships; once with every third version's games held back until all have shipped (a patch played late,
    /// which `collapse_gameless` splits from its window), then given oldest first and newest first.
    #[test]
    fn r5368000_a_version_before_the_kept_run_never_reenters_it() {
        let history = patch_history();
        let plays = deck_play_versions();
        assert!(history.len() > 20, "a shipped history to walk");
        let late = |at: usize| at % 3 == 1;
        for held_back in [false, true] {
            for newest_first in [false, true] {
                let mut played: IndexSet<String> = IndexSet::new();
                let mut kept_from = 0;
                let mut moved = |history: &[PatchStep], played: &IndexSet<String>, what: &str| {
                    let now = kept_from_over(history, &plays, played);
                    assert!(
                        now >= kept_from,
                        "{what}: the kept run began at {} and then at {}",
                        history[kept_from].version,
                        history[now].version
                    );
                    kept_from = now;
                };
                for (at, step) in history.iter().enumerate() {
                    let shipped = &history[..=at];
                    moved(shipped, &played, &format!("{} shipped", step.version));
                    if !(held_back && late(at)) {
                        played.insert(step.version.clone());
                        moved(shipped, &played, &format!("{} played", step.version));
                    }
                }
                let mut later: Vec<&PatchStep> = history
                    .iter()
                    .enumerate()
                    .filter(|(at, _)| held_back && late(*at))
                    .map(|(_, step)| step)
                    .collect();
                if newest_first {
                    later.reverse();
                }
                for step in later {
                    played.insert(step.version.clone());
                    moved(&history, &played, &format!("{} played late", step.version));
                }
                assert!(kept_from > 0, "the kept run moved on from the first version");
            }
        }
    }
}
