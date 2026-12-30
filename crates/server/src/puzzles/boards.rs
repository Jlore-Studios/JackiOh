//! SPEC §17.13 (#8362): the puzzle leaderboards. `GET /api/puzzles/leaderboards?board=&tab=&after=` ranks the
//! counts and ratings `puzzle_profiles` keeps, a page at a time by a keyset cursor (R8362001), each page held in
//! memory for `PUZZLE_BOARD_CACHE_TTL_SECONDS` (R8362002) and the caller's own place read fresh beside it.

use std::sync::{Arc, Mutex};

use indexmap::IndexMap;
use serde::Serialize;

use super::{PuzzleProfile, ensure_open, whole};
use crate::api::cursor::{join_parts, split_parts, uuid_part};
use crate::api::http::{ApiError, ApiResult, Req, bad_request, lock, ok_of};
use crate::app::{App, now_ms};
use crate::config::{
    MS_PER_SECOND, PUZZLE_BOARD_CACHE_PAGES, PUZZLE_BOARD_CACHE_TTL_SECONDS, PUZZLE_BOARD_MIN_RATED,
    PUZZLE_BOARD_PAGE, RUSH_BOARD_MIN_BATTLES,
};

/// What a board ranks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Board {
    Daily,
    Rush,
    Solved,
    Rating,
    Battle,
}

impl Board {
    pub const ALL: [Board; 5] = [
        Board::Daily,
        Board::Rush,
        Board::Solved,
        Board::Rating,
        Board::Battle,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Board::Daily => "daily",
            Board::Rush => "rush",
            Board::Solved => "solved",
            Board::Rating => "rating",
            Board::Battle => "battle",
        }
    }

    /// Whether the board has a tab for each tier, or All alone.
    pub fn tiered(self) -> bool {
        matches!(self, Board::Daily | Board::Rush | Board::Solved)
    }
}

/// A board's tab: All is the sum of the tiers, or Mixed for Rush.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardTab {
    All,
    Easy,
    Medium,
    Hard,
}

impl BoardTab {
    pub const ALL: [BoardTab; 4] = [BoardTab::All, BoardTab::Easy, BoardTab::Medium, BoardTab::Hard];

    pub fn name(self) -> &'static str {
        match self {
            BoardTab::All => "all",
            BoardTab::Easy => "easy",
            BoardTab::Medium => "medium",
            BoardTab::Hard => "hard",
        }
    }
}

/// One board and tab, only ever a pair that exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoardKey {
    board: Board,
    tab: BoardTab,
}

impl BoardKey {
    pub fn new(board: Board, tab: BoardTab) -> Option<BoardKey> {
        (board.tiered() || tab == BoardTab::All).then_some(BoardKey { board, tab })
    }

    /// Every board and tab there is.
    pub fn every() -> Vec<BoardKey> {
        Board::ALL
            .into_iter()
            .flat_map(|board| {
                BoardTab::ALL
                    .into_iter()
                    .filter_map(move |tab| BoardKey::new(board, tab))
            })
            .collect()
    }

    /// What a row is ranked by, as `puzzle_profiles p` holds it; each is an index's own expression (migrations
    /// 0124 and 0129).
    fn column(self) -> &'static str {
        match (self.board, self.tab) {
            (Board::Daily, BoardTab::All) => "(p.daily_easy + p.daily_medium + p.daily_hard)",
            (Board::Daily, BoardTab::Easy) => "p.daily_easy",
            (Board::Daily, BoardTab::Medium) => "p.daily_medium",
            (Board::Daily, BoardTab::Hard) => "p.daily_hard",
            (Board::Rush, BoardTab::All) => "p.rush_mixed",
            (Board::Rush, BoardTab::Easy) => "p.rush_easy",
            (Board::Rush, BoardTab::Medium) => "p.rush_medium",
            (Board::Rush, BoardTab::Hard) => "p.rush_hard",
            (Board::Solved, BoardTab::All) => "(p.solved_easy + p.solved_medium + p.solved_hard)",
            (Board::Solved, BoardTab::Easy) => "p.solved_easy",
            (Board::Solved, BoardTab::Medium) => "p.solved_medium",
            (Board::Solved, BoardTab::Hard) => "p.solved_hard",
            (Board::Rating, _) => "p.puzzle_rating",
            (Board::Battle, _) => "p.battle_rating",
        }
    }

    /// R8362000: who is listed, in SQL; `needed` is the same rule.
    fn listed_sql(self) -> String {
        match self.board {
            Board::Rating => format!("p.puzzle_rated >= {PUZZLE_BOARD_MIN_RATED}"),
            Board::Battle => format!("p.battle_games >= {RUSH_BOARD_MIN_BATTLES}"),
            Board::Daily | Board::Rush | Board::Solved => format!("{} > 0", self.column()),
        }
    }

    /// Whether the board ranks a rating, a `double precision`, rather than a count.
    fn is_rating(self) -> bool {
        matches!(self.board, Board::Rating | Board::Battle)
    }

    /// What the board ranks `row` by.
    pub fn value(self, row: &PuzzleProfile) -> f64 {
        let tier = |counts: super::TierCounts| match self.tab {
            BoardTab::All => counts.easy + counts.medium + counts.hard,
            BoardTab::Easy => counts.easy,
            BoardTab::Medium => counts.medium,
            BoardTab::Hard => counts.hard,
        };
        match self.board {
            Board::Daily => tier(row.dailies) as f64,
            Board::Solved => tier(row.solved) as f64,
            Board::Rush => match self.tab {
                BoardTab::All => row.rush_best.mixed as f64,
                BoardTab::Easy => row.rush_best.easy as f64,
                BoardTab::Medium => row.rush_best.medium as f64,
                BoardTab::Hard => row.rush_best.hard as f64,
            },
            Board::Rating => row.puzzle.rating,
            Board::Battle => row.battle.rating,
        }
    }

    /// R8362000: the rated games `row` still needs before a rating board lists it.
    pub fn needed(self, row: &PuzzleProfile) -> i64 {
        match self.board {
            Board::Rating => (PUZZLE_BOARD_MIN_RATED - row.puzzle_rated).max(0),
            Board::Battle => (RUSH_BOARD_MIN_BATTLES - row.battle_games).max(0),
            Board::Daily | Board::Rush | Board::Solved => 0,
        }
    }

    /// R8362000: whether the board lists `row` by its numbers.
    pub fn lists(self, row: &PuzzleProfile) -> bool {
        self.needed(row) == 0 && (self.is_rating() || self.value(row) > 0.0)
    }
}

/// R8362001: a page's edge, its last row's key.
#[derive(Clone, Debug, PartialEq)]
pub struct BoardCursor {
    pub value: f64,
    pub profile_id: String,
}

/// One listed player as the store reads it, best first, ties by profile id.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    pub profile_id: String,
    pub username: String,
    pub value: f64,
}

/// Where a key falls on a board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing {
    /// The players listed above its value.
    pub better: i64,
    /// The players listed before it, those tied with it and ahead by id among them.
    pub ahead: i64,
}

/// `$n` as the type of the board's column, so its index serves the comparison.
fn board_bound(key: BoardKey, n: usize) -> String {
    let cast = if key.is_rating() { "" } else { "::int" };
    format!("${n}::float8{cast}")
}

const BOARD_FROM: &str = "from public.puzzle_profiles p join public.profiles u on u.id = p.profile_id";

/// `board_page`'s statement: `$1` the hidden accounts, `$2` the limit, then the cursor's value and id.
/// Public for the plans test (`tests/store/puzzle_boards_plans.rs`).
pub fn board_page_sql(key: BoardKey, after: bool) -> String {
    let (column, listed) = (key.column(), key.listed_sql());
    let edge = if after {
        let bound = board_bound(key, 3);
        format!("and {column} <= {bound} and ({column} < {bound} or p.profile_id > $4::uuid)")
    } else {
        String::new()
    };
    format!(
        "select p.profile_id::text as profile_id, u.username_base, u.username_tag, {column}::float8 as value
           {BOARD_FROM}
          where {listed} and u.status <> 'banned' and not u.away and p.profile_id <> all($1::uuid[]) {edge}
          order by {column} desc, p.profile_id
          limit $2"
    )
}

/// `board_standing`'s statement: `$1` the hidden accounts, `$2` the value and `$3` the id.
pub fn board_standing_sql(key: BoardKey) -> String {
    let (column, listed, bound) = (key.column(), key.listed_sql(), board_bound(key, 2));
    format!(
        "select count(*) filter (where {column} > {bound}) as better, count(*) as ahead
           {BOARD_FROM}
          where {listed} and u.status <> 'banned' and not u.away and p.profile_id <> all($1::uuid[])
            and {column} >= {bound} and ({column} > {bound} or p.profile_id < $3::uuid)"
    )
}

/// One row as a page is kept.
#[derive(Clone, Debug)]
struct Placed {
    profile_id: String,
    username: String,
    rank: i64,
    value: i64,
}

#[derive(Debug)]
struct Page {
    rows: Vec<Placed>,
    next_after: Option<String>,
}

/// R8362002: the pages read lately, the oldest dropped past `PUZZLE_BOARD_CACHE_PAGES`.
#[derive(Default)]
pub struct KeptBoards {
    kept: Mutex<IndexMap<String, (i64, Arc<Page>)>>,
}

impl KeptBoards {
    fn fresh(&self, key: &str, now: i64) -> Option<Arc<Page>> {
        lock(&self.kept)
            .get(key)
            .filter(|(read_at, _)| now - read_at < PUZZLE_BOARD_CACHE_TTL_SECONDS * MS_PER_SECOND)
            .map(|(_, page)| page.clone())
    }

    fn keep(&self, key: String, now: i64, page: Arc<Page>) {
        let mut kept = lock(&self.kept);
        kept.shift_remove(&key);
        kept.insert(key, (now, page));
        while kept.len() > PUZZLE_BOARD_CACHE_PAGES {
            kept.shift_remove_index(0);
        }
    }

    pub(super) fn clear(&self) {
        lock(&self.kept).clear();
    }

    pub fn held(&self) -> usize {
        lock(&self.kept).len()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RowAnswer<'a> {
    profile_id: &'a str,
    username: &'a str,
    rank: i64,
    value: i64,
    you: bool,
}

/// The caller's own place, whatever page is read.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OwnPlace {
    username: String,
    /// None while the board does not list the caller.
    rank: Option<i64>,
    value: i64,
    /// Rated games still to play before a rating board lists the caller.
    needed: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BoardAnswer<'a> {
    board: &'static str,
    tab: &'static str,
    rows: Vec<RowAnswer<'a>>,
    next_after: Option<&'a str>,
    /// None for a guest.
    you: Option<OwnPlace>,
}

fn read_key(req: &Req) -> Result<BoardKey, ApiError> {
    let board = req
        .query
        .get("board")
        .and_then(|text| Board::ALL.into_iter().find(|board| board.name() == text))
        .ok_or_else(|| {
            bad_request("\"board\" must be \"daily\", \"rush\", \"solved\", \"rating\" or \"battle\"")
        })?;
    let tab = match req.query.get("tab") {
        None => Some(BoardTab::All),
        Some(text) => BoardTab::ALL.into_iter().find(|tab| tab.name() == text),
    };
    tab.and_then(|tab| BoardKey::new(board, tab)).ok_or_else(|| {
        bad_request(if board.tiered() {
            "\"tab\" must be \"all\", \"easy\", \"medium\" or \"hard\""
        } else {
            "\"tab\" must be \"all\" on this board"
        })
    })
}

/// R8362001: `<value>_<profileId>`.
fn cursor_text(cursor: &BoardCursor) -> String {
    join_parts(&[&cursor.value, &cursor.profile_id])
}

/// R8362001: a cursor exactly as a page wrote it, or None: a count is a whole number the column can hold.
fn parse_cursor(key: BoardKey, text: &str) -> Option<BoardCursor> {
    let [value, profile_id] = split_parts::<2>(text)?;
    let value = value.parse::<f64>().ok().filter(|value| value.is_finite())?;
    if !key.is_rating() && (value.fract() != 0.0 || !(0.0..=f64::from(i32::MAX)).contains(&value)) {
        return None;
    }
    let cursor = BoardCursor {
        value,
        profile_id: uuid_part(profile_id)?,
    };
    (cursor_text(&cursor) == text).then_some(cursor)
}

/// Tied players share a place, and the next one's counts them all (R8362000).
fn placed(rows: Vec<Listed>, first: Standing) -> Vec<Placed> {
    let mut out: Vec<Placed> = Vec::with_capacity(rows.len());
    let mut last: Option<(f64, i64)> = None;
    for (at, row) in rows.into_iter().enumerate() {
        let rank = match last {
            None => first.better + 1,
            Some((value, rank)) if value == row.value => rank,
            Some(_) => first.ahead + at as i64 + 1,
        };
        last = Some((row.value, rank));
        out.push(Placed {
            profile_id: row.profile_id,
            username: row.username,
            rank,
            value: i64::from(whole(row.value)),
        });
    }
    out
}

async fn read_page(
    app: &App,
    key: BoardKey,
    hidden: &[String],
    after: Option<&BoardCursor>,
) -> Result<Page, ApiError> {
    let mut tx = app.db.begin(None).await?;
    let rows = tx
        .puzzle_board_page(key, hidden, after, PUZZLE_BOARD_PAGE as i64)
        .await?;
    let first = match (after, rows.first()) {
        (Some(_), Some(row)) => {
            let edge = BoardCursor {
                value: row.value,
                profile_id: row.profile_id.clone(),
            };
            tx.puzzle_board_standing(key, hidden, &edge).await?
        }
        _ => Standing { better: 0, ahead: 0 },
    };
    tx.commit().await?;
    let next_after = (rows.len() == PUZZLE_BOARD_PAGE)
        .then(|| rows.last())
        .flatten()
        .map(|row| {
            cursor_text(&BoardCursor {
                value: row.value,
                profile_id: row.profile_id.clone(),
            })
        });
    Ok(Page {
        rows: placed(rows, first),
        next_after,
    })
}

/// `GET /api/puzzles/leaderboards?board=&tab=&after=` (`active or guest`), R8362000, R8362001, R8362002.
pub async fn get_boards(app: &Arc<App>, req: Req) -> ApiResult {
    ensure_open(app)?;
    let key = read_key(&req)?;
    let after = match req.query.get("after") {
        None => None,
        Some(text) => Some(
            parse_cursor(key, text)
                .ok_or_else(|| bad_request("\"after\" must be the nextAfter a page answered"))?,
        ),
    };
    // Dev accounts are never listed.
    let hidden = &app.env.dev_profile_ids;
    let now = now_ms();
    let kept_as = format!(
        "{} {} {}",
        key.board.name(),
        key.tab.name(),
        after.as_ref().map(cursor_text).unwrap_or_default()
    );
    let page = match app.puzzles.boards.fresh(&kept_as, now) {
        Some(page) => page,
        None => {
            let page = Arc::new(read_page(app, key, hidden, after.as_ref()).await?);
            app.puzzles.boards.keep(kept_as, now, page.clone());
            page
        }
    };
    let me = req.caller.as_ref().map(|caller| &caller.profile);
    let you = match me {
        None => None,
        Some(profile) => {
            let mut tx = app.db.begin(None).await?;
            let row = tx
                .puzzle_profiles_get(&profile.id)
                .await?
                .unwrap_or_else(|| PuzzleProfile::start(&profile.id, now));
            let rank = if key.lists(&row) && !hidden.contains(&profile.id) {
                let edge = BoardCursor {
                    value: key.value(&row),
                    profile_id: profile.id.clone(),
                };
                Some(tx.puzzle_board_standing(key, hidden, &edge).await?.better + 1)
            } else {
                None
            };
            tx.commit().await?;
            Some(OwnPlace {
                username: profile.username(),
                rank,
                value: i64::from(whole(key.value(&row))),
                needed: key.needed(&row),
            })
        }
    };
    ok_of(&BoardAnswer {
        board: key.board.name(),
        tab: key.tab.name(),
        rows: page
            .rows
            .iter()
            .map(|row| RowAnswer {
                profile_id: &row.profile_id,
                username: &row.username,
                rank: row.rank,
                value: row.value,
                you: me.is_some_and(|profile| profile.id == row.profile_id),
            })
            .collect(),
        next_after: page.next_after.as_deref(),
        you,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0b9d3a4e-5c1f-4a77-8e2d-6f1a9c3b7d10";

    fn key(board: Board) -> BoardKey {
        BoardKey::new(board, BoardTab::All).expect("every board has All")
    }

    #[test]
    fn r8362001_a_cursor_reads_back_only_the_text_a_page_wrote() {
        for value in [1_234.567_890_123, 1000.0, 0.1 + 0.2, -5.25] {
            let cursor = BoardCursor {
                value,
                profile_id: ID.to_string(),
            };
            assert_eq!(
                parse_cursor(key(Board::Rating), &cursor_text(&cursor)),
                Some(cursor)
            );
        }
        assert!(parse_cursor(key(Board::Daily), &format!("7_{ID}")).is_some());
        for bad in [
            "-1",
            "1.5",
            "2147483648",
            "NaN",
            "inf",
            "+7",
            "07",
            "7.0",
            "",
            "x",
        ] {
            let text = format!("{bad}_{ID}");
            assert_eq!(parse_cursor(key(Board::Daily), &text), None, "{text}");
        }
        for text in [
            "7".to_string(),
            format!("7_{}", ID.to_uppercase()),
            format!("7_{ID}_x"),
        ] {
            assert_eq!(parse_cursor(key(Board::Daily), &text), None, "{text}");
        }
    }

    #[test]
    fn r8362000_tied_players_share_a_place() {
        let rows = |values: &[f64]| {
            values
                .iter()
                .map(|value| Listed {
                    profile_id: ID.to_string(),
                    username: "A".to_string(),
                    value: *value,
                })
                .collect::<Vec<_>>()
        };
        let ranks = |values: &[f64], first: Standing| {
            placed(rows(values), first)
                .iter()
                .map(|row| row.rank)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            ranks(&[9.0, 7.0, 7.0, 5.0], Standing { better: 0, ahead: 0 }),
            [1, 2, 2, 4]
        );
        // A page that opens inside a tie keeps the tie's place.
        assert_eq!(
            ranks(&[7.0, 7.0, 5.0], Standing { better: 1, ahead: 3 }),
            [2, 2, 6]
        );
    }

    #[test]
    fn the_fourteen_boards() {
        assert_eq!(BoardKey::every().len(), 3 * BoardTab::ALL.len() + 2);
        assert_eq!(BoardKey::new(Board::Rating, BoardTab::Easy), None);
    }
}
